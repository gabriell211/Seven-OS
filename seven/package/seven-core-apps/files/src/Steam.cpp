#include "Steam.hpp"

#include <QCoreApplication>
#include <QDir>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPointer>
#include <QScopeGuard>
#include <QUrl>
#include <cerrno>
#include <fcntl.h>
#include <spawn.h>
#include <sys/wait.h>
#include <unistd.h>
#include <utility>

namespace {
constexpr auto maxGameBytes = 8 * 1024 * 1024;

QString gameIcon(const QString &text)
{
    if (!text.startsWith("file:///")) return {};
    const QUrl url(text, QUrl::StrictMode);
    const auto path = url.toLocalFile();
    if (!url.isValid() || !url.isLocalFile() || !url.authority().isEmpty()
        || url.hasQuery() || url.hasFragment() || !path.startsWith('/')
        || path.contains(QChar::Null) || path != QDir::cleanPath(path))
        return {};
    return url.toString(QUrl::FullyEncoded);
}

// The helper can own the Steam session for hours. A QProcess owned by this
// window would kill it on close. Start a separate session with no inherited
// descriptors, but retain the exit status while the UI is still running.
pid_t startGame(QByteArray id)
{
    posix_spawnattr_t attributes;
    if (posix_spawnattr_init(&attributes)) return -1;
    const auto releaseAttributes = qScopeGuard([&] { posix_spawnattr_destroy(&attributes); });
    posix_spawn_file_actions_t files;
    if (posix_spawn_file_actions_init(&files)) return -1;
    const auto releaseFiles = qScopeGuard([&] { posix_spawn_file_actions_destroy(&files); });
    if (posix_spawnattr_setflags(&attributes, POSIX_SPAWN_SETSID)
        || posix_spawn_file_actions_addopen(&files, 0, "/dev/null", O_RDWR, 0)
        || posix_spawn_file_actions_adddup2(&files, 0, 1)
        || posix_spawn_file_actions_adddup2(&files, 0, 2)
        || posix_spawn_file_actions_addclosefrom_np(&files, 3))
        return -1;

    char helper[] = "/usr/bin/seven-steam";
    char action[] = "play";
    char *args[] = {helper, action, id.data(), nullptr};
    pid_t pid = -1;
    return posix_spawn(&pid, helper, &files, &attributes, args, environ) == 0 ? pid : -1;
}
}

Steam::Steam(QObject *parent) : QObject(parent)
{
    m_gameTimeout.setSingleShot(true);
    m_gameQuery.setStandardInputFile(QProcess::nullDevice());
    m_gameQuery.setStandardErrorFile(QProcess::nullDevice());
    connect(&m_gameTimeout, &QTimer::timeout, &m_gameQuery, &QProcess::kill);
    connect(&m_gameQuery, &QProcess::readyReadStandardOutput, this, &Steam::readGames);
    connect(&m_gameQuery, &QProcess::finished, this, &Steam::finishGames);
    connect(&m_gameQuery, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) finishGames(-1, QProcess::CrashExit);
    });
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

Steam::~Steam()
{
    m_process.disconnect(this);
    m_gameQuery.disconnect(this);
    if (m_gameQuery.state() != QProcess::NotRunning) {
        m_gameQuery.kill();
        m_gameQuery.waitForFinished(500);
    }
}

void Steam::refreshGames()
{
    if (m_gameQuery.state() != QProcess::NotRunning) return;
    m_gameOutput.clear();
    m_gameTimeout.start(15000);
    m_gameQuery.start("/usr/bin/seven-steam", {"games"}, QIODevice::ReadOnly);
}

void Steam::readGames()
{
    m_gameOutput += m_gameQuery.readAllStandardOutput();
    if (m_gameOutput.size() > maxGameBytes) m_gameQuery.kill();
}

void Steam::finishGames(int code, QProcess::ExitStatus status)
{
    m_gameTimeout.stop();
    readGames();
    const auto doc = code == 0 && status == QProcess::NormalExit && m_gameOutput.size() <= maxGameBytes
        ? QJsonDocument::fromJson(m_gameOutput) : QJsonDocument();
    m_gameOutput.clear();
    if (!doc.isArray()) {
        m_gamesLoaded = false;
        emit gamesFailed(tr("Não foi possível consultar os jogos instalados. Tente novamente."));
        return;
    }

    QVariantList games;
    QSet<QString> ids;
    for (const auto &item : doc.array()) {
        const auto row = item.toObject();
        const auto id = row.value("id").toString();
        const auto name = row.value("name").toString().simplified().left(256);
        const auto number = id.toUInt();
        if (!number || QString::number(number) != id || ids.contains(id) || name.isEmpty()) continue;
        ids.insert(id);
        games.append(QVariantMap{{"id", id}, {"name", name}, {"icon", gameIcon(row.value("icon").toString())}});
    }
    if (m_gamesLoaded && m_games == games) return;
    m_gamesLoaded = true;
    m_games = std::move(games);
    m_gameIds = std::move(ids);
    emit gamesChanged();
}

void Steam::play(const QString &id)
{
    if (!m_gameIds.contains(id)) {
        emit playFailed(tr("Este jogo não está na lista de jogos instalados."));
        return;
    }
    if (m_lastPlay.isValid() && m_lastPlay.elapsed() < 2000) {
        emit playFailed(tr("Aguarde um instante antes de abrir outro jogo."));
        return;
    }
    const pid_t pid = startGame(id.toLatin1());
    if (pid < 0) {
        emit playFailed(tr("Não foi possível iniciar a Steam."));
        return;
    }
    m_lastPlay.start();
    m_lastGamePid = pid;
    auto *watch = new QTimer(QCoreApplication::instance());
    connect(watch, &QTimer::timeout, watch, [watch, pid, owner = QPointer<Steam>(this)] {
        int status = 0;
        const auto result = waitpid(pid, &status, WNOHANG);
        if (!result || (result < 0 && errno == EINTR)) return;
        watch->stop();
        watch->deleteLater();
        if (owner && result == pid && (!WIFEXITED(status) || WEXITSTATUS(status) != 0)) {
            if (pid == owner->m_lastGamePid) owner->m_lastPlay.invalidate();
            emit owner->playFailed(tr("Não foi possível abrir o jogo pela Steam. Tente novamente."));
        }
    });
    watch->start(500);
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
