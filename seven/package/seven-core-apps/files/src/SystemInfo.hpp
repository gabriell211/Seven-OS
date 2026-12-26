#pragma once

#include "SystemBridge.hpp"
#include <QUrl>

class SystemInfo final : public SystemBridge
{
    Q_OBJECT
    Q_PROPERTY(QString uptime READ uptime NOTIFY changed)
    Q_PROPERTY(QString deviceStatus READ deviceStatus NOTIFY changed)
    Q_PROPERTY(bool deviceBusy READ deviceBusy NOTIFY changed)
    Q_PROPERTY(QString platform READ platform CONSTANT)
    Q_PROPERTY(QString account READ account CONSTANT)

public:
    explicit SystemInfo(QObject *parent = nullptr);

    QString uptime() const { return m_uptime; }
    QString deviceStatus() const { return m_deviceStatus; }
    bool deviceBusy() const { return m_deviceBusy; }
    QString platform() const;
    QString account() const;

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void checkAudio();
    Q_INVOKABLE void adjustVolume(int direction);
    Q_INVOKABLE void checkNetwork();
    Q_INVOKABLE void setWifi(bool enabled);
    Q_INVOKABLE bool installWindows(const QUrl &url);

signals:
    void changed();

private:
    enum class Device { Audio, Network };
    void query(Device device, const QStringList &arguments, bool modifying = false);
    QString m_uptime;
    QString m_deviceStatus;
    bool m_deviceBusy{false};
    Device m_requestedDevice{Device::Audio};
};
