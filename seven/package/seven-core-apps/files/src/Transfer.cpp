// SPDX-License-Identifier: MIT
#include "Transfer.hpp"
#include "Catalog.hpp"
#include "Steam.hpp"

#include <QJsonDocument>
#include <QJsonObject>

Transfer::Transfer(Catalog &catalog, Steam &steam)
    : m_catalog(catalog), m_steam(steam)
{
    m_poll.setSingleShot(true);
    connect(&m_poll, &QTimer::timeout, this, [this] { request(false); });
    connect(&catalog, &Catalog::stateChanged, this, [this] {
        if (m_catalog.operation() == "install" || m_catalog.operation() == "update")
            begin(m_catalog.currentId());
    });
    connect(&catalog, &Catalog::result, this, [this](const QString &op, bool ok, const QString &) {
        if (m_id != "steam" && (op == "install" || op == "update")) finish(ok, op == "install");
    });
    connect(&steam, &Steam::changed, this, [this] {
        const QString state = m_steam.state();
        if (state == "prepare") begin(QStringLiteral("steam"));
        else if (m_id == "steam") finish(state == "ready", true);
    });
}

void Transfer::resetProgress()
{
    m_phase = QStringLiteral("preparing");
    m_received = m_total = 0;
    m_cancellable = false;
}

void Transfer::begin(const QString &id)
{
    if (id.isEmpty() || !m_id.isEmpty()) return;
    m_id = id;
    resetProgress();
    m_warning.clear();
    m_autoOpen = m_cancelling = false;
    emit changed();
    m_poll.start(350);
}

void Transfer::setAutoOpen(bool enabled)
{
    if (m_id.isEmpty() || m_cancelling || m_autoOpen == enabled) return;
    m_autoOpen = enabled;
    emit changed();
}

void Transfer::finish(bool success, bool installation)
{
    if (m_id.isEmpty()) return;
    // A complete byte count never implies success. Only the installer result does.
    const bool open = success && m_autoOpen && !m_cancelling;
    const QString id = m_id;
    m_poll.stop();
    stopRequest();
    m_id.clear();
    m_warning.clear();
    m_autoOpen = m_cancelling = false;
    resetProgress();
    emit changed();
    // Only a completed install may add a shortcut. Never recreate one the
    // user deleted during a later update or a background catalog refresh.
    if (success && installation) {
        if (id == "steam") {
            emit installed(id, QStringLiteral("Steam"));
        } else {
            for (const auto &item : m_catalog.apps()) {
                const auto app = item.toMap();
                if (app.value("id").toString() == id) {
                    emit installed(id, app.value("title").toString());
                    break;
                }
            }
        }
    }
    if (open) {
        QTimer::singleShot(0, this, [this, id] {
            if (id == "steam") m_steam.launch();
            else m_catalog.launch(id);
        });
    }
}

void Transfer::cancel()
{
    if (m_id.isEmpty() || !cancellable()) return;
    m_autoOpen = false;
    m_cancelling = true;
    m_warning.clear();
    m_poll.stop();
    stopRequest();
    emit changed();
    request(true);
}

void Transfer::stopRequest()
{
    // This is only the short progress/cancel query, never the installer.
    if (!m_request) return;
    auto *process = m_request;
    m_request = nullptr;
    process->disconnect(this);
    if (process->state() == QProcess::NotRunning) {
        process->deleteLater();
        return;
    }
    // kill() is asynchronous. Defer destruction until the helper has exited.
    connect(process, &QProcess::finished, process, &QObject::deleteLater);
    connect(process, &QProcess::errorOccurred, process, [process](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) process->deleteLater();
    });
    process->kill();
}

void Transfer::request(bool cancel)
{
    if (m_id.isEmpty() || m_request) return;
    auto *process = new QProcess(this);
    m_request = process;
    m_output.clear();
    process->setStandardInputFile(QProcess::nullDevice());
    process->setStandardErrorFile(QProcess::nullDevice());
    connect(process, &QProcess::readyReadStandardOutput, this, [this, process] {
        if (process != m_request) return;
        m_output += process->readAllStandardOutput();
        if (m_output.size() > 8192) process->kill();
    });
    connect(process, &QProcess::finished, this, [this, process, cancel](int code, QProcess::ExitStatus status) {
        if (process == m_request) handleReply(cancel, status == QProcess::NormalExit, code);
    });
    connect(process, &QProcess::errorOccurred, this, [this, process, cancel](QProcess::ProcessError error) {
        if (process == m_request && error == QProcess::FailedToStart) handleReply(cancel, false, -1);
    });
    // Account for the catalog helper's own 25 s subprocess timeout plus
    // Python startup on a slow VM. A timed-out query never kills the installer.
    QTimer::singleShot(45000, Qt::PreciseTimer, process, [this, process, cancel] {
        if (m_request == process) handleReply(cancel, false, -1);
    });
    const QString action = cancel ? QStringLiteral("cancel") : QStringLiteral("progress");
    if (m_id == "steam") process->start("/usr/bin/seven-steam", {action}, QIODevice::ReadOnly);
    else process->start("/usr/bin/seven-catalog", {action, m_id}, QIODevice::ReadOnly);
}

void Transfer::handleReply(bool cancel, bool normal, int code)
{
    m_output += m_request->readAllStandardOutput();
    stopRequest();
    const auto reply = normal && m_output.size() <= 8192
        ? QJsonDocument::fromJson(m_output).object() : QJsonObject{};
    const bool ok = code == 0 && reply.value("ok").toBool();
    resetProgress();
    if (cancel) {
        m_cancelling = ok;
        if (!ok) {
            m_warning = reply.value("message").toString().simplified().left(200);
            if (m_warning.isEmpty()) m_warning = tr("Não foi possível cancelar a operação.");
        }
    } else if (ok && reply.value("id").toString() == m_id) {
        const auto phase = reply.value("phase").toString();
        const auto received = reply.value("received").toInteger(-1);
        const auto total = reply.value("total").toInteger(-1);
        if ((phase == "preparing" || phase == "download" || phase == "installing")
            && received >= 0 && total >= 0 && (!total || received <= total)) {
            m_phase = phase;
            m_received = received;
            m_total = total;
            m_cancellable = phase != "installing" && reply.value("cancellable").toBool();
        }
    }
    emit changed();
    if (!m_id.isEmpty() && !m_cancelling) m_poll.start(1250);
}
