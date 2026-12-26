#pragma once

#include <QObject>
#include <QString>
#include <QStringList>
#include <QUrl>

class SystemBridge : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString hostname READ hostname CONSTANT)
    Q_PROPERTY(QString osName READ osName CONSTANT)
    Q_PROPERTY(QString kernel READ kernel CONSTANT)
    Q_PROPERTY(double cpuPercent READ cpuPercent NOTIFY metricsChanged)
    Q_PROPERTY(double memoryPercent READ memoryPercent NOTIFY metricsChanged)
    Q_PROPERTY(double diskPercent READ diskPercent NOTIFY metricsChanged)
    Q_PROPERTY(bool wineInstalled READ wineInstalled NOTIFY metricsChanged)
    Q_PROPERTY(bool powerPending READ powerPending NOTIFY powerPendingChanged)

public:
    explicit SystemBridge(QObject *parent = nullptr);

    [[nodiscard]] QString hostname() const;
    [[nodiscard]] QString osName() const;
    [[nodiscard]] QString kernel() const;
    [[nodiscard]] double cpuPercent() const;
    [[nodiscard]] double memoryPercent() const;
    [[nodiscard]] double diskPercent() const;
    [[nodiscard]] bool wineInstalled() const;
    [[nodiscard]] bool powerPending() const { return m_powerPending; }

    static bool startClient(const QString &program, const QStringList &arguments = {});

    static bool openWebLink(const QUrl &url);

    Q_INVOKABLE bool openBrowser(const QString &address, bool newWindow);
    Q_INVOKABLE bool launch(const QString &program);
    Q_INVOKABLE bool isInstalled(const QString &program) const;
    Q_INVOKABLE void refreshMetrics();
    Q_INVOKABLE void powerOff();
    Q_INVOKABLE void reboot();

signals:
    void metricsChanged();
    void operationFailed(const QString &message);
    void powerPendingChanged();

private slots:
    void handleWebAddress(const QUrl &url);

private:
    quint64 m_previousCpuTotal{0};
    quint64 m_previousCpuIdle{0};
    double m_cpuPercent{0.0};
    double m_memoryPercent{0.0};
    double m_diskPercent{0.0};
    void requestPower(const QString &method);
    bool m_powerPending{false};
};
