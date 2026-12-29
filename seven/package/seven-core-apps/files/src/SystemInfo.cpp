#include "SystemInfo.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QJsonDocument>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QLocale>
#include <QNetworkInterface>
#include <QProcess>
#include <QStorageInfo>
#include <QSysInfo>
#include <QThread>
#include <unistd.h>

SystemInfo::SystemInfo(QObject *parent)
    : SystemBridge(parent)
{
    refresh();
}

QString SystemInfo::platform() const
{
    return QGuiApplication::platformName();
}

QString SystemInfo::account() const
{
    return QDir::homePath();
}

void SystemInfo::refresh()
{
    refreshMetrics();
    QFile uptimeFile(QStringLiteral("/proc/uptime"));
    if (uptimeFile.open(QIODevice::ReadOnly | QIODevice::Text)) {
        bool ok = false;
        const double seconds = QString::fromUtf8(uptimeFile.readAll())
            .section(' ', 0, 0)
            .toDouble(&ok);

        if (ok) {
            const quint64 totalMinutes = static_cast<quint64>(seconds / 60.0);
            const quint64 days = totalMinutes / 1440;
            const quint64 hours = (totalMinutes % 1440) / 60;
            const quint64 minutes = totalMinutes % 60;

            m_uptime = days > 0
                ? QStringLiteral("%1d %2h %3min").arg(days).arg(hours).arg(minutes)
                : QStringLiteral("%1h %2min").arg(hours).arg(minutes);
        }
    }

    emit changed();
}

static QString usageLabel(qint64 capacity, double percent)
{
    if (capacity <= 0) {
        return SystemInfo::tr("Capacidade indisponível");
    }
    const QLocale locale(QLocale::Portuguese, QLocale::Brazil);
    const auto format = [&locale](qint64 bytes) {
        return locale.formattedDataSize(bytes, 1, QLocale::DataSizeTraditionalFormat);
    };
    const auto used = static_cast<qint64>(capacity * qBound(0.0, percent, 100.0) / 100.0);
    return SystemInfo::tr("%1 de %2").arg(format(used), format(capacity));
}

QString SystemInfo::memoryUsage() const
{
    const qint64 pages = sysconf(_SC_PHYS_PAGES);
    const qint64 pageSize = sysconf(_SC_PAGESIZE);
    return usageLabel(pages > 0 && pageSize > 0 ? pages * pageSize : 0, memoryPercent());
}

QString SystemInfo::diskUsage() const
{
    return usageLabel(QStorageInfo::root().bytesTotal(), diskPercent());
}

QString SystemInfo::architecture() const
{
    return QSysInfo::currentCpuArchitecture();
}

int SystemInfo::logicalProcessors() const
{
    return QThread::idealThreadCount();
}

void SystemInfo::refreshInterfaces()
{
    QVariantList interfaces;
    const auto devices = QNetworkInterface::allInterfaces();
    for (const auto &device : devices) {
        if (!device.isValid() || device.flags().testFlag(QNetworkInterface::IsLoopBack)) {
            continue;
        }
        QStringList addresses;
        const auto entries = device.addressEntries();
        for (const auto &entry : entries) {
            addresses << entry.ip().toString();
        }
        const bool active = device.flags().testFlag(QNetworkInterface::IsRunning);
        interfaces << QVariantMap{
            {QStringLiteral("name"), device.humanReadableName()},
            {QStringLiteral("active"), active},
            {QStringLiteral("addresses"), addresses.join(QLatin1Char('\n'))}
        };
    }
    if (m_interfaces != interfaces) {
        m_interfaces = interfaces;
        emit networkInterfacesChanged();
    }
}

bool SystemInfo::openGamepads()
{
    return startClient(QStringLiteral("/usr/bin/seven-controles"));
}

bool SystemInfo::hasWindowsComponents() const
{
    return QFileInfo(QStringLiteral("/usr/bin/seven-visualcpp")).isExecutable()
        && QFileInfo(QStringLiteral("/opt/wine-stable/share/wine/mono/wine-mono-10.4.1")).isDir();
}

void SystemInfo::installVisualCpp(const QUrl &url, const QString &arch)
{
    if (m_visualCppProgress >= 0)
        return;
    const QFileInfo target(url.toLocalFile());
    const QString suffix = target.suffix().toLower();
    if (!hasWindowsComponents() || !wineInstalled() || !url.isLocalFile() || !url.host().isEmpty()
        || !target.isFile() || !target.isReadable() || (suffix != "exe" && suffix != "msi")
        || (arch != "x86" && arch != "x64")) {
        emit visualCppFinished(tr("Escolha um programa local .exe ou .msi acessível."), true);
        return;
    }

    auto *task = new QProcess(this);
    task->setStandardErrorFile(QProcess::nullDevice());
    m_visualCppProgress = 0;
    emit visualCppChanged();
    auto read = [this, task] {
        while (task->canReadLine()) {
            const auto line = task->readLine().trimmed();
            bool ok = false;
            const int progress = line.toInt(&ok);
            if (ok && progress >= m_visualCppProgress && progress <= 100) {
                m_visualCppProgress = progress;
                emit visualCppChanged();
            } else if (!line.isEmpty() && !ok) {
                task->setProperty("failure", QString::fromUtf8(line.left(240)));
            }
        }
    };
    auto finish = [this, task, read](int code, QProcess::ExitStatus status) {
        read();
        const bool failed = status != QProcess::NormalExit || code != 0 || m_visualCppProgress != 100;
        QString message = task->property("failure").toString();
        if (!failed)
            message = tr("Instalador encerrado. Confira o resultado na janela da Microsoft.");
        else if (message.isEmpty())
            message = tr("Não foi possível iniciar ou concluir o instalador do Visual C++.");
        m_visualCppProgress = -1;
        emit visualCppChanged();
        emit visualCppFinished(message, failed);
        task->deleteLater();
    };
    connect(task, &QProcess::readyReadStandardOutput, this, read);
    connect(task, &QProcess::finished, this, finish);
    connect(task, &QProcess::errorOccurred, this, [finish](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart)
            finish(-1, QProcess::CrashExit);
    });
    task->start(QStringLiteral("/usr/bin/seven-visualcpp"), {arch, target.canonicalFilePath()});
}

bool SystemInfo::installWindows(const QUrl &url)
{
    if (!url.isLocalFile() || !url.host().isEmpty() || !wineInstalled()) {
        emit operationFailed(tr("Escolha um instalador local em uma imagem com Wine instalado."));
        return false;
    }
    const QFileInfo file(url.toLocalFile());
    const QString path = file.canonicalFilePath();
    const QString extension = QFileInfo(path).suffix().toLower();
    if (path.isEmpty() || !file.isFile() || !file.isReadable()
        || (extension != "exe" && extension != "msi")) {
        emit operationFailed(tr("Selecione um arquivo .exe ou .msi acessível."));
        return false;
    }
    if (!openWindowsFile(file.absoluteFilePath())) {
        emit operationFailed(tr("Não foi possível iniciar o instalador."));
        return false;
    }
    return true;
}

bool SystemInfo::launchOffline(const QString &program)
{
    if (program != "seven-terminal" && program != "seven-browser")
        return false;
    QStringList arguments{QStringLiteral("/usr/bin/") + program};
    if (program == "seven-browser")
        arguments.append(QStringLiteral("--private"));
    return startClient(QStringLiteral("/usr/bin/seven-guard-run"), arguments);
}

void SystemInfo::guardRequest(const QString &operation, const QString &value)
{
    if (m_guardBusy) return;
    m_guardBusy = true;
    emit guardChanged();
    auto request = QDBusMessage::createMethodCall("org.seven.Guard", "/org/seven/Guard",
                                                   "org.seven.Guard", "Request");
    request << operation << value;
    auto *watcher = new QDBusPendingCallWatcher(QDBusConnection::systemBus().asyncCall(request, 45000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, operation](QDBusPendingCallWatcher *call) {
        QDBusPendingReply<QString> reply = *call;
        call->deleteLater();
        m_guardBusy = false;
        const auto data = reply.isError() ? QVariantMap{} :
            QJsonDocument::fromJson(reply.value().toUtf8()).toVariant().toMap();
        if (data.contains("error")) {
            if (operation == "status") m_guard.clear();
            m_guardError = data.value("error").toString();
        } else if (!data.contains("active") || !data.contains("mode")) {
            m_guard.clear();
            m_guardError = tr("Não foi possível consultar o Seven Guard. Verifique o serviço do sistema.");
        } else {
            if (operation != "status" || m_guard.isEmpty()) m_guardError.clear();
            m_guard = data;
        }
        emit guardChanged();
    });
}
