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
    Task &task = operation == "launch" ? m_launcher : m_task;
    if (!task.operation.isEmpty()) return;
    if (!id.isEmpty() && (id == m_task.id || id == m_launcher.id)) return;
    QStringList arguments{operation};
    if (operation != "list" && operation != "refresh") {
        // Accept only IDs from the validated local catalog in the expected state.
        bool found = false;
        for (const auto &item : std::as_const(m_apps)) {
            const auto app = item.toMap();
            if (app.value("id").toString() == id && id != "steam"
                && app.value("installed").toBool() == (operation != "install")
                && (operation != "update" || app.value("updateAvailable").toBool())) {
                found = true;
                break;
            }
        }
        if (!found) {
            emit result(operation, false, tr("O estado do aplicativo mudou. Atualize o catálogo."));
            return;
        }
        arguments << id;
    }
    task.operation = operation;
    task.id = id;
    task.output.clear();
    task.invalid = false;
    emit stateChanged();
    // A package transaction must not be interrupted by a UI deadline.
    if (operation == "refresh") task.timeout.start(550000);
    else if (operation == "list" || operation == "launch") task.timeout.start(30000);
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
        const bool installed = obj.value("installed").toBool();
        const bool canUpdate = installed && obj.value("updateAvailable").toBool(false);
        ids.insert(id);
        apps.append(QVariantMap{{"id", id}, {"title", title}, {"description", description},
                                {"category", category}, {"installed", installed},
                                {"updateAvailable", canUpdate}});
    }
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
    if (ok && operation == "list") ok = updateApps(reply);
    auto message = valid && reply.value("ok").toBool() == ok
        ? reply.value("message").toString().simplified().left(500) : QString();
    if (!ok && message.isEmpty() && operation == "refresh")
        message = tr("Não foi possível verificar atualizações. Confira sua conexão e tente de novo.");
    if (!ok && message.isEmpty())
        message = tr("A loja não recebeu uma resposta válida. Atualize o catálogo e tente novamente.");
    task.id.clear();
    task.operation.clear();
    emit stateChanged();
    emit result(operation, ok, message);
    // Always re-read local state after a transaction, even if it was only partially applied.
    if (operation == "refresh" || operation == "update" || operation == "install") {
        load();
    } else if (operation == "list" && std::exchange(m_firstList, false) && ok) {
        for (const auto &item : std::as_const(m_apps)) {
            if (item.toMap().value("installed").toBool()) {
                refresh();
                break;
            }
        }
    }
}
