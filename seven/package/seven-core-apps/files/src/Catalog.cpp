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
    m_process.setStandardInputFile(QProcess::nullDevice());
    m_process.setStandardErrorFile(QProcess::nullDevice());
    connect(&m_process, &QProcess::readyReadStandardOutput, this, &Catalog::readOutput);
    connect(&m_process, &QProcess::finished, this, &Catalog::finish);
    connect(&m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) finish(-1, QProcess::CrashExit);
    });
    m_timeout.setSingleShot(true);
    connect(&m_timeout, &QTimer::timeout, this, [this] {
        m_invalid = true;
        m_process.kill();
    });
}

bool Catalog::available() const { return executable(helper); }

bool Catalog::guardAvailable() const
{
    return executable(QStringLiteral("/usr/bin/seven-guard-center"))
        || executable(QStringLiteral("/usr/bin/seven-settings"));
}

void Catalog::refresh() { start(QStringLiteral("list")); }
void Catalog::install(const QString &id) { start(QStringLiteral("install"), id); }
void Catalog::launch(const QString &id) { start(QStringLiteral("launch"), id); }

void Catalog::start(const QString &operation, const QString &id)
{
    if (!m_operation.isEmpty()) return;
    QStringList arguments{operation};
    if (operation != "list") {
        // Accept only IDs from the validated local catalog in the expected state.
        bool found = false;
        for (const auto &item : std::as_const(m_apps)) {
            const auto app = item.toMap();
            if (app.value("id").toString() == id && app.value("installed").toBool() == (operation == "launch")) {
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
    m_operation = operation;
    m_id = id;
    m_output.clear();
    m_invalid = false;
    emit stateChanged();
    // A package transaction must not be interrupted by a UI deadline.
    if (operation != "install") m_timeout.start(30000);
    m_process.start(helper, arguments, QIODevice::ReadOnly);
}

void Catalog::readOutput()
{
    const auto bytes = m_process.readAllStandardOutput();
    if (m_output.size() + bytes.size() > outputLimit) m_invalid = true;
    if (!m_invalid) m_output += bytes;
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
        ids.insert(id);
        apps.append(QVariantMap{{"id", id}, {"title", title}, {"description", description},
                                {"category", category}, {"installed", obj.value("installed").toBool()}});
    }
    m_apps = apps;
    m_live = reply.value("live").toBool();
    emit appsChanged();
    return true;
}

void Catalog::finish(int exitCode, QProcess::ExitStatus status)
{
    m_timeout.stop();
    readOutput();
    const auto reply = QJsonDocument::fromJson(m_output).object();
    const bool valid = !m_invalid && status == QProcess::NormalExit && reply.value("ok").isBool();
    bool ok = valid && exitCode == 0 && reply.value("ok").toBool();
    const auto operation = m_operation;
    if (ok && operation == "list") ok = updateApps(reply);
    auto message = valid && reply.value("ok").toBool() == ok
        ? reply.value("message").toString().simplified().left(500) : QString();
    if (!ok && message.isEmpty())
        message = tr("A loja não recebeu uma resposta válida. Atualize o catálogo e tente novamente.");
    m_id.clear();
    m_operation.clear();
    emit stateChanged();
    emit result(operation, ok, message);
    if (ok && operation == "install") refresh();
}
