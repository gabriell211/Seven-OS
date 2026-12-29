#include "Steam.hpp"

Steam::Steam(QObject *parent) : QObject(parent)
{
    m_retry.setSingleShot(true);
    connect(&m_retry, &QTimer::timeout, this, &Steam::refresh);
    m_process.setProcessChannelMode(QProcess::MergedChannels);
    connect(&m_process, &QProcess::readyRead, this, [this] {
        // Limit the buffer even if the game client is noisy. Do not display its logs.
        m_output.append(m_process.readAll());
        m_output = m_output.right(4096);
        if (m_state == "prepare" && m_output.endsWith('\n'))
            update(m_state, QString::fromUtf8(m_output).trimmed().section('\n', -1).left(240));
    });
    connect(&m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart)
            update("error", tr("O suporte à Steam não está instalado nesta imagem do Seven OS."));
    });
    connect(&m_process, &QProcess::finished, this, [this](int code, QProcess::ExitStatus status) {
        const auto message = QString::fromUtf8(m_output).trimmed().section('\n', -1).left(240);
        if (status != QProcess::NormalExit)
            update("error", tr("O processo foi interrompido. Verifique o sistema e tente novamente."));
        else if (m_state == "launch" && code == 0)
            refresh();
        else if (code == 0)
            update("ready", message);
        else if (m_action == "status" && code == 1)
            update("install", message);
        else
            update("error", message.isEmpty() ? tr("Não foi possível abrir a Steam.") : message);
    });
}

void Steam::update(const QString &state, const QString &message)
{
    m_state = state;
    m_message = message;
    if (state == "error") {
        // A local status probe never downloads or starts the client. Keep the
        // last requirements visible while retrying, even with a dialog open.
        m_retry.start(m_action == "status" ? m_retryMs : 1500);
        if (m_action == "status") m_retryMs = qMin(300000, m_retryMs * 2);
    } else if (state == "install" || state == "ready") {
        m_retry.stop();
        m_retryMs = 30000;
    }
    emit changed();
}

void Steam::run(const QString &action, const QString &label)
{
    if (m_process.state() != QProcess::NotRunning) return;
    m_output.clear();
    m_action = action;
    if (action != "status" || m_state != "error") update(action, label);
    m_process.start("/usr/bin/seven-steam", {action}, QIODevice::ReadOnly);
}

void Steam::refresh() { run("status", tr("Consultando os requisitos…")); }

void Steam::prepare()
{
    if (m_state == "install") run("prepare", tr("Preparando o ambiente de jogos…"));
}

void Steam::launch()
{
    if (m_state == "ready") run("launch", tr("Sessão em andamento. Para encerrar, saia pela Steam."));
}
