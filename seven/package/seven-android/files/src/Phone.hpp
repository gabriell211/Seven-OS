#pragma once

#include "Device.hpp"

#include <QObject>
#include <QProcess>
#include <QTemporaryDir>
#include <QThread>
#include <QUrl>
#include <QVariantMap>

class Phone final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)
    Q_PROPERTY(int percent READ percent NOTIFY changed)
    Q_PROPERTY(QVariantMap package READ package NOTIFY changed)
    Q_PROPERTY(bool running READ running NOTIFY changed)
    Q_PROPERTY(bool ready READ ready NOTIFY changed)
    Q_PROPERTY(QString storage READ storage NOTIFY changed)
    Q_PROPERTY(bool volatileStorage READ volatileStorage NOTIFY changed)
    Q_PROPERTY(bool accelerated READ accelerated CONSTANT)
    Q_PROPERTY(QString socketPath READ socketPath NOTIFY changed)
public:
    explicit Phone(QString directory, QString runtime);
    ~Phone() override;

    QString state() const { return m_state; }
    QString message() const { return m_message; }
    int percent() const { return m_percent; }
    QVariantMap package() const { return m_package; }
    bool running() const { return m_vm.state() == QProcess::Running; }
    bool ready() const { return m_ready; }
    QString storage() const { return m_directory; }
    bool volatileStorage() const;
    Q_INVOKABLE void selectStorage(const QUrl &url);
    bool accelerated() const { return m_device.accelerated; }
    QString socketPath() const { return running() ? m_socket : QString(); }

    void openInstalled(const QString &id);
    Q_INVOKABLE void review(const QUrl &url);
    Q_INVOKABLE void accept();
    Q_INVOKABLE void importImage(const QUrl &url);
    Q_INVOKABLE void dismiss();
    Q_INVOKABLE void key(int code);
    Q_INVOKABLE void shutdown(bool force);
    bool busy() const;

signals:
    void changed();
    void notify(QString text);

private:
    void show(QString state, QString message = {}, int percent = -1);
    void progress(const QString &message, int percent = -1);
    void download();
    void provision(const QString &source);
    void launch();
    void install();
    void run(std::function<QString()> job, std::function<void()> done);
    void forget();
    void cleanupAdb();
    void refreshApps();

    QString m_directory, m_socket;
    QString m_state = "home", m_message;
    int m_percent = -1;
    QVariantMap m_package;
    Device m_device;
    QProcess m_vm;
    QThread *m_worker = nullptr;
    std::unique_ptr<QTemporaryDir> m_staging;
    bool m_ready = false;
    bool m_closing = false;
    bool m_cancelled = false;
    bool m_adbUsed = false;
};
