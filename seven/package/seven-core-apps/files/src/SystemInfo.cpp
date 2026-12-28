#include "SystemInfo.hpp"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QProcess>
#include <QTimer>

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

void SystemInfo::checkAudio()
{
    query(Device::Audio, {"get-volume", "@DEFAULT_AUDIO_SINK@"});
}

void SystemInfo::adjustVolume(int direction)
{
    if (direction == 0) {
        query(Device::Audio, {"set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"}, true);
    } else {
        query(Device::Audio, {"set-volume", "--limit", "1.0", "@DEFAULT_AUDIO_SINK@",
                              direction > 0 ? "5%+" : "5%-"}, true);
    }
}

void SystemInfo::checkNetwork()
{
    query(Device::Network, {"--colors", "no", "--fields", "DEVICE,TYPE,STATE", "device", "status"});
}

void SystemInfo::setWifi(bool enabled)
{
    query(Device::Network, {"radio", "wifi", enabled ? "on" : "off"}, true);
}

void SystemInfo::query(Device device, const QStringList &arguments, bool modifying)
{
    m_requestedDevice = device;
    if (m_deviceBusy) {
        return;
    }
    const QString tool = device == Device::Audio ? "/usr/bin/wpctl" : "/usr/bin/nmcli";
    if (!QFileInfo(tool).isExecutable()) {
        m_deviceStatus = tr("Ferramenta indisponível nesta imagem. %1").arg(tool);
        emit changed();
        return;
    }

    m_deviceBusy = true;
    m_deviceStatus = tr("Aguarde…");
    emit changed();

    auto *process = new QProcess(this);
    connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) {
            m_deviceStatus = process->errorString();
            m_deviceBusy = false;
            emit changed();
            process->deleteLater();
        }
    });
    connect(process, &QProcess::finished, this,
            [this, process, device, modifying](int code, QProcess::ExitStatus status) {
        process->deleteLater();
        m_deviceBusy = false;
        if (device != m_requestedDevice) {
            m_requestedDevice == Device::Audio ? checkAudio() : checkNetwork();
            return;
        }
        if (status != QProcess::NormalExit || code != 0) {
            m_deviceStatus = QString::fromUtf8(process->readAllStandardError()).trimmed().left(400);
            if (m_deviceStatus.isEmpty()) {
                m_deviceStatus = tr("O serviço não respondeu. Tente novamente.");
            }
        } else if (modifying) {
            device == Device::Audio ? checkAudio() : checkNetwork();
            return;
        } else {
            m_deviceStatus = QString::fromUtf8(process->readAllStandardOutput()).trimmed();
            if (m_deviceStatus.isEmpty()) {
                m_deviceStatus = tr("Nenhum dispositivo encontrado.");
            }
        }
        emit changed();
    });
    QTimer::singleShot(6000, process, &QProcess::kill);
    process->start(tool, arguments);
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
    if (!startClient(QStringLiteral("/usr/bin/seven-wininstall"), {path})) {
        emit operationFailed(tr("Não foi possível iniciar o instalador."));
        return false;
    }
    return true;
}
