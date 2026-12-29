// SPDX-License-Identifier: MIT
#include "Catalog.hpp"

#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QSet>
#include <utility>

namespace {
const QString helper = QStringLiteral("/usr/bin/seven-catalog");
constexpr qsizetype outputLimit = 512 * 1024;

bool executable(const QString &path)
{
    const QFileInfo file(path);
    return file.isFile() && file.isExecutable();
}
} // namespace

Catalog::Catalog(QObject *parent) : QObject(parent)
{
    connectTask(m_task);
    connectTask(m_launcher);
    connectTask(m_list);
    connectTask(m_refresh);
    // Retrying local helper status must not wait for a network refresh or
    // trigger a second transaction. A running install will reload on exit.
    m_listRetry.setSingleShot(true);
    connect(&m_listRetry, &QTimer::timeout, this, [this] {
        if (m_task.operation.isEmpty() && m_list.operation.isEmpty()) load();
    });
    m_poll.setSingleShot(true);
    connect(&m_poll, &QTimer::timeout, this, [this] {
        if (!m_task.operation.isEmpty() || !m_list.operation.isEmpty() || !m_refresh.operation.isEmpty())
            m_poll.start(30000);
        else if (m_localFirst) load();
        else refresh();
    });
}

void Catalog::connectTask(Task &task)
{
    task.process.setStandardInputFile(QProcess::nullDevice());
    task.process.setStandardErrorFile(QProcess::nullDevice());
    connect(&task.process, &QProcess::readyReadStandardOutput, this, [this, &task] { readOutput(task); });
    connect(&task.process, &QProcess::finished, this, [this, &task](int code, QProcess::ExitStatus status) {
        finish(task, code, status);
    });
    connect(&task.process, &QProcess::errorOccurred, this, [this, &task](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) finish(task, -1, QProcess::CrashExit);
    });
    task.timeout.setSingleShot(true);
    task.timeout.setTimerType(Qt::PreciseTimer);
    connect(&task.timeout, &QTimer::timeout, this, [&task] {
        task.invalid = true;
        task.process.kill();
    });
}

bool Catalog::available() const { return executable(helper); }

bool Catalog::guardAvailable() const
{
    return executable(QStringLiteral("/usr/bin/seven-guard-center"))
        || executable(QStringLiteral("/usr/bin/seven-settings"));
}

void Catalog::load() { start(QStringLiteral("list")); }
void Catalog::refresh() { start(QStringLiteral("refresh")); }
void Catalog::update(const QString &id) { start(QStringLiteral("update"), id); }
void Catalog::install(const QString &id) { start(QStringLiteral("install"), id); }
void Catalog::launch(const QString &id) { start(QStringLiteral("launch"), id); }

void Catalog::start(const QString &operation, const QString &id)
{
    const bool probe = operation == "list" || operation == "refresh";
    Task &task = operation == "list" ? m_list : operation == "refresh" ? m_refresh
                        : operation == "launch" ? m_launcher : m_task;
    if (!task.operation.isEmpty()) {
        if (operation == "list" && task.operation == "list") m_reload = true;
        return;
    }
    if (!id.isEmpty() && (id == m_task.id || id == m_launcher.id)) return;
    QStringList arguments{operation};
    if (!probe) {
        // Accept only IDs from the validated local catalog in the expected state.
        bool found = false;
        for (const auto &item : std::as_const(m_apps)) {
            const auto app = item.toMap();
            if (app.value("id").toString() == id && id != "steam" && app.value("available").toBool()
                && app.value("installed").toBool() == (operation != "install")
                && (operation != "update" || app.value("updateAvailable").toBool())) {
                found = true;
                break;
            }
        }
        if (!found) {
            emit result(operation, false, tr("O estado do aplicativo mudou. A lista será recarregada."));
            load();
            return;
        }
        arguments << id;
    }
    task.operation = operation;
    task.id = id;
    task.output.clear();
    task.invalid = false;
    if (operation == "list") m_listRetry.stop();
    if (!probe) emit stateChanged();
    // The background probe checks installed publishers in sequence. Give the
    // service time to finish, even on emulated CPUs. Install/update have no
    // UI deadline and use a separate process from these probes.
    if (operation == "refresh") task.timeout.start(31 * 60 * 1000);
    else if (operation == "list") task.timeout.start(90000);
    else if (operation == "launch") task.timeout.start(30000);
    task.process.start(helper, arguments, QIODevice::ReadOnly);
}

void Catalog::readOutput(Task &task)
{
    const auto bytes = task.process.readAllStandardOutput();
    if (task.output.size() + bytes.size() > outputLimit) task.invalid = true;
    if (!task.invalid) task.output += bytes;
}

bool Catalog::updateApps(const QJsonObject &reply)
{
    if (!reply.value("apps").isArray() || !reply.value("live").isBool()) return false;
    const auto entries = reply.value("apps").toArray();
    if (entries.size() > 512) return false;
    static const QRegularExpression validId(QRegularExpression::anchoredPattern(
        QStringLiteral("[a-z0-9][a-z0-9+._-]{0,63}")));
    QSet<QString> ids;
    QVariantList apps;
    for (const auto &item : entries) {
        const auto obj = item.toObject();
        const auto id = obj.value("id").toString();
        const auto title = obj.value("title").toString().simplified();
        const auto description = obj.value("description").toString().simplified();
        const auto category = obj.value("category").toString().simplified();
        if (!validId.match(id).hasMatch() || ids.contains(id) || !obj.value("installed").isBool()
            || title.isEmpty() || title.size() > 100 || description.size() > 800
            || category.isEmpty() || category.size() > 50) return false;
        const bool available = !obj.contains("available") || obj.value("available").toBool();
        const bool installed = obj.value("installed").toBool();
        const bool canUpdate = available && installed && obj.value("updateAvailable").toBool(false);
        ids.insert(id);
        apps.append(QVariantMap{{"id", id}, {"title", title}, {"description", description},
                                {"category", category}, {"available", available}, {"installed", installed},
                                {"updateAvailable", canUpdate}});
    }
    if (m_apps == apps && m_live == reply.value("live").toBool()) return true;
    m_apps = apps;
    m_live = reply.value("live").toBool();
    emit appsChanged();
    return true;
}

void Catalog::finish(Task &task, int exitCode, QProcess::ExitStatus status)
{
    task.timeout.stop();
    readOutput(task);
    const auto reply = QJsonDocument::fromJson(task.output).object();
    const bool valid = !task.invalid && status == QProcess::NormalExit && reply.value("ok").isBool();
    bool ok = valid && exitCode == 0 && reply.value("ok").toBool();
    const auto operation = task.operation;
    if (operation == "list" && std::exchange(m_reload, false)) {
        // A foreground transaction finished after this snapshot started.
        task.operation.clear();
        load();
        return;
    }
    if (operation == "list") {
        if (ok) ok = updateApps(reply);
        if (!ok || reply.value("partial").toBool()) {
            m_listRetry.start(m_listRetryMs);
            m_listRetryMs = qMin(120000, m_listRetryMs * 2);
        } else {
            m_listRetryMs = 5000;
        }
    }
    if (ok && (operation == "install" || operation == "update")) {
        // The helper confirms success before returning. Apply that state now
        // so a slow status request cannot leave a second install button.
        for (auto &item : m_apps) {
            auto app = item.toMap();
            if (app.value("id").toString() != task.id) continue;
            app.insert("available", true);
            app.insert("installed", true);
            app.insert("updateAvailable", false);
            item = app;
            emit appsChanged();
            break;
        }
    }
    auto message = valid && reply.value("ok").toBool() == ok
        ? reply.value("message").toString().simplified().left(500) : QString();
    if (!ok && message.isEmpty())
        message = tr("A loja não recebeu uma resposta válida.");
    task.id.clear();
    task.operation.clear();
    if (&task == &m_task || &task == &m_launcher) emit stateChanged();
    if (operation != "refresh") emit result(operation, ok, message);
    // A successful index is cached for 15 minutes. The service limits
    // retries to one every two minutes. Only read-only operations repeat.
    constexpr int pollMs = 15 * 60 * 1000;
    if (operation == "refresh") {
        m_localFirst = false;
        m_poll.start(ok ? pollMs : m_retryMs);
        m_retryMs = ok ? 130000 : qMin(pollMs, m_retryMs * 2);
    }
    if (operation == "refresh" || operation == "update" || operation == "install") {
        load();
    } else if (operation == "list" && ok) {
        bool installed = false;
        for (const auto &item : std::as_const(m_apps)) {
            if (item.toMap().value("installed").toBool()) {
                installed = true;
                break;
            }
        }
        if (!installed) {
            m_localFirst = true;
            m_poll.start(pollMs);
        } else if (m_localFirst) {
            m_localFirst = false;
            m_poll.stop();
            refresh();
        }
    }
}
