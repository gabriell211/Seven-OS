#include "SystemBridge.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDesktopServices>
#include <QFile>
#include <QFileInfo>
#include <QProcessEnvironment>
#include <QProcess>
#include <QStorageInfo>
#include <QSysInfo>
#include <QTextStream>

#include <algorithm>

SystemBridge::SystemBridge(QObject *parent)
    : QObject(parent)
{
    QDesktopServices::setUrlHandler(QStringLiteral("http"), this, "handleWebAddress");
    QDesktopServices::setUrlHandler(QStringLiteral("https"), this, "handleWebAddress");
    refreshMetrics();
}

QString SystemBridge::hostname() const
{
    return QSysInfo::machineHostName().isEmpty()
        ? QStringLiteral("seven")
        : QSysInfo::machineHostName();
}

QString SystemBridge::osName() const
{
    const QString pretty = QSysInfo::prettyProductName();
    return pretty.isEmpty() ? QStringLiteral("Seven OS") : pretty;
}

QString SystemBridge::kernel() const
{
    return QSysInfo::kernelType() + QStringLiteral(" ") + QSysInfo::kernelVersion();
}

double SystemBridge::cpuPercent() const
{
    return m_cpuPercent;
}

double SystemBridge::memoryPercent() const
{
    return m_memoryPercent;
}

double SystemBridge::diskPercent() const
{
    return m_diskPercent;
}

static bool executableFile(const QString &path)
{
    const QFileInfo file(path);
    return file.isFile() && file.isExecutable();
}

bool SystemBridge::wineInstalled() const
{
    return executableFile(QStringLiteral("/usr/bin/wine"))
        && executableFile(QStringLiteral("/usr/bin/seven-winexec"))
        && executableFile(QStringLiteral("/usr/bin/seven-wininstall"));
}

bool SystemBridge::isInstalled(const QString &program) const
{
    static const QStringList apps = {
        QStringLiteral("seven-files"), QStringLiteral("seven-settings"),
        QStringLiteral("seven-monitor"), QStringLiteral("seven-store"),
        QStringLiteral("seven-terminal"), QStringLiteral("seven-browser")
    };
    return apps.contains(program)
        && executableFile(QStringLiteral("/usr/bin/") + program)
        && (program != QStringLiteral("seven-terminal") || executableFile(QStringLiteral("/usr/bin/foot")));
}

bool SystemBridge::startClient(const QString &program, const QStringList &arguments)
{
    // The compositor owns EGLFS. Its clients must connect to the Wayland socket.
    QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
    env.insert(QStringLiteral("QT_QPA_PLATFORM"), QStringLiteral("wayland"));
    env.insert(QStringLiteral("WAYLAND_DISPLAY"), QStringLiteral("wayland-0"));
    env.remove(QStringLiteral("QT_QPA_EGLFS_ALWAYS_SET_MODE"));
    QProcess process;
    process.setProcessEnvironment(env);
    process.setProgram(program);
    process.setArguments(arguments);
    return process.startDetached();
}

static bool isWebAddress(const QUrl &url)
{
    return url.isValid() && !url.host().isEmpty() && !url.authority().contains('@')
        && (url.scheme() == QStringLiteral("https") || url.scheme() == QStringLiteral("http"));
}

bool SystemBridge::openWebLink(const QUrl &url)
{
    // Let GIO resolve the user's preferred browser for links and .url files.
    return isWebAddress(url)
        && startClient(QStringLiteral("/usr/bin/xdg-open"), {url.toString(QUrl::FullyEncoded)});
}

void SystemBridge::handleWebAddress(const QUrl &url)
{
    if (!openWebLink(url)) {
        emit operationFailed(tr("Não foi possível abrir o link no navegador padrão."));
    }
}

bool SystemBridge::openBrowser(const QString &address, bool newWindow)
{
    QStringList arguments;
    if (newWindow) {
        arguments << QStringLiteral("--new-window");
    }
    if (!address.isEmpty()) {
        const QUrl url(address.trimmed(), QUrl::StrictMode);
        if (!isWebAddress(url)) {
            emit operationFailed(tr("Informe um endereço HTTP ou HTTPS válido, sem credenciais."));
            return false;
        }
        arguments << url.toString(QUrl::FullyEncoded);
    }

    if (isInstalled(QStringLiteral("seven-browser"))
        && startClient(QStringLiteral("/usr/bin/seven-browser"), arguments)) {
        return true;
    }
    emit operationFailed(tr("Não foi possível abrir o Seven Browser."));
    return false;
}

bool SystemBridge::launch(const QString &program)
{
    if (isInstalled(program) && startClient(QStringLiteral("/usr/bin/") + program)) {
        return true;
    }
    emit operationFailed(tr("Não foi possível abrir %1.").arg(program));
    return false;
}

void SystemBridge::refreshMetrics()
{
    QFile stat(QStringLiteral("/proc/stat"));
    if (stat.open(QIODevice::ReadOnly | QIODevice::Text)) {
        const QString line = QString::fromUtf8(stat.readLine()).trimmed();
        const QStringList fields = line.split(' ', Qt::SkipEmptyParts);

        if (fields.size() >= 5 && fields[0] == QStringLiteral("cpu")) {
            quint64 values[8]{}; // guest and guest_nice are already included in user and nice.
            const int valueCount = std::min(8, static_cast<int>(fields.size() - 1));

            for (int i = 0; i < valueCount; ++i) {
                bool ok = false;
                values[i] = fields[i + 1].toULongLong(&ok);
                if (!ok) {
                    values[i] = 0;
                }
            }

            const quint64 idle = values[3] + values[4];
            quint64 total = 0;
            for (int i = 0; i < valueCount; ++i) {
                total += values[i];
            }

            if (m_previousCpuTotal > 0 && total > m_previousCpuTotal) {
                const quint64 totalDelta = total - m_previousCpuTotal;
                const quint64 idleDelta = idle >= m_previousCpuIdle
                    ? idle - m_previousCpuIdle
                    : 0;

                if (totalDelta > 0) {
                    m_cpuPercent = std::clamp(
                        (1.0 - (static_cast<double>(idleDelta) / static_cast<double>(totalDelta))) * 100.0,
                        0.0,
                        100.0
                    );
                }
            }

            m_previousCpuTotal = total;
            m_previousCpuIdle = idle;
        }
    }

    QFile meminfo(QStringLiteral("/proc/meminfo"));
    if (meminfo.open(QIODevice::ReadOnly | QIODevice::Text)) {
        quint64 totalKb = 0;
        quint64 availableKb = 0;

        // procfs reports a zero file size, so atEnd() can be true before the first read.
        QTextStream stream(&meminfo);
        QString line;
        bool hasAvailable = false;
        while (stream.readLineInto(&line)) {
            const auto parts = line.split(':');
            if (parts.size() != 2) {
                continue;
            }

            bool ok = false;
            const quint64 value = parts[1].trimmed().section(' ', 0, 0).toULongLong(&ok);
            if (!ok) {
                continue;
            }

            if (parts[0] == QStringLiteral("MemTotal")) {
                totalKb = value;
            } else if (parts[0] == QStringLiteral("MemAvailable")) {
                availableKb = value;
                hasAvailable = true;
            }
        }

        if (totalKb > 0 && hasAvailable) {
            const double used = static_cast<double>(totalKb - std::min(totalKb, availableKb));
            m_memoryPercent = std::clamp(
                (used / static_cast<double>(totalKb)) * 100.0,
                0.0,
                100.0
            );
        }
    }

    const QStorageInfo root = QStorageInfo::root();
    if (root.isValid() && root.bytesTotal() > 0) {
        const auto used = root.bytesTotal() - root.bytesAvailable();
        m_diskPercent = std::clamp(
            (static_cast<double>(used) / static_cast<double>(root.bytesTotal())) * 100.0,
            0.0,
            100.0
        );
    }

    emit metricsChanged();
}

void SystemBridge::powerOff()
{
    requestPower(QStringLiteral("PowerOff"));
}

void SystemBridge::reboot()
{
    requestPower(QStringLiteral("Reboot"));
}

void SystemBridge::requestPower(const QString &method)
{
    if (m_powerPending) {
        return;
    }
    const auto bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) {
        emit operationFailed(tr("A conexão com o D-Bus do sistema está indisponível."));
        return;
    }
    auto call = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.login1"),
        QStringLiteral("/org/freedesktop/login1"),
        QStringLiteral("org.freedesktop.login1.Manager"), method);
    // Do not bypass inhibitors or request an interactive authorization prompt.
    call << false;
    m_powerPending = true;
    emit powerPendingChanged();
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call, 10000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this](QDBusPendingCallWatcher *pending) {
        const QDBusPendingReply<> reply = *pending;
        pending->deleteLater();
        m_powerPending = false;
        emit powerPendingChanged();
        if (reply.isError()) {
            emit operationFailed(tr("Falha no controle de energia. %1").arg(reply.error().message()));
        }
    });
}
