#pragma once

#include "SystemBridge.hpp"
#include <QUrl>
#include <QVariantList>

class SystemInfo final : public SystemBridge
{
    Q_OBJECT
    Q_PROPERTY(QString uptime READ uptime NOTIFY changed)
    Q_PROPERTY(QString memoryUsage READ memoryUsage NOTIFY metricsChanged)
    Q_PROPERTY(QString diskUsage READ diskUsage NOTIFY metricsChanged)
    Q_PROPERTY(QString architecture READ architecture CONSTANT)
    Q_PROPERTY(int logicalProcessors READ logicalProcessors CONSTANT)
    Q_PROPERTY(QVariantList networkInterfaces READ networkInterfaces NOTIFY networkInterfacesChanged)
    Q_PROPERTY(QString platform READ platform CONSTANT)
    Q_PROPERTY(QString account READ account CONSTANT)

public:
    explicit SystemInfo(QObject *parent = nullptr);

    QString uptime() const { return m_uptime; }
    QString memoryUsage() const;
    QString diskUsage() const;
    QString architecture() const;
    int logicalProcessors() const;
    QVariantList networkInterfaces() const { return m_interfaces; }
    QString platform() const;
    QString account() const;

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void refreshInterfaces();
    Q_INVOKABLE bool installWindows(const QUrl &url);

signals:
    void changed();
    void networkInterfacesChanged();

private:
    QString m_uptime;
    QVariantList m_interfaces;
};
