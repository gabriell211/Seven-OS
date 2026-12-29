#pragma once

#include "SystemBridge.hpp"
#include <QUrl>
#include <QVariantList>

class SystemInfo final : public SystemBridge
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap guard READ guard NOTIFY guardChanged)
    Q_PROPERTY(bool guardBusy READ guardBusy NOTIFY guardChanged)
    Q_PROPERTY(QString guardError READ guardError NOTIFY guardChanged)
    Q_PROPERTY(QString uptime READ uptime NOTIFY changed)
    Q_PROPERTY(QString memoryUsage READ memoryUsage NOTIFY metricsChanged)
    Q_PROPERTY(QString diskUsage READ diskUsage NOTIFY metricsChanged)
    Q_PROPERTY(QString architecture READ architecture CONSTANT)
    Q_PROPERTY(int logicalProcessors READ logicalProcessors CONSTANT)
    Q_PROPERTY(QVariantList networkInterfaces READ networkInterfaces NOTIFY networkInterfacesChanged)
    Q_PROPERTY(QString platform READ platform CONSTANT)
    Q_PROPERTY(QString account READ account CONSTANT)
    Q_PROPERTY(bool hasWindowsComponents READ hasWindowsComponents CONSTANT)
    Q_PROPERTY(int visualCppProgress READ visualCppProgress NOTIFY visualCppChanged)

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

    QVariantMap guard() const { return m_guard; }
    bool guardBusy() const { return m_guardBusy; }
    QString guardError() const { return m_guardError; }
    Q_INVOKABLE bool launchOffline(const QString &program);
    Q_INVOKABLE void guardRequest(const QString &operation, const QString &value);
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void refreshInterfaces();
    Q_INVOKABLE bool openGamepads();
    Q_INVOKABLE bool installWindows(const QUrl &url);
    bool hasWindowsComponents() const;
    int visualCppProgress() const { return m_visualCppProgress; }
    Q_INVOKABLE void installVisualCpp(const QUrl &url, const QString &arch);

signals:
    void guardChanged();
    void changed();
    void networkInterfacesChanged();
    void visualCppChanged();
    void visualCppFinished(const QString &message, bool failed);

private:
    bool m_guardBusy{false};
    int m_visualCppProgress{-1};
    QVariantMap m_guard;
    QString m_guardError;
    QString m_uptime;
    QVariantList m_interfaces;
};
