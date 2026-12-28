#pragma once

#include "Device.hpp"
#include <QObject>
#include <QTemporaryDir>
#include <QThread>
#include <QUrl>
#include <QVariantMap>
#include <memory>

class Phone final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)
    Q_PROPERTY(int percent READ percent NOTIFY changed)
    Q_PROPERTY(QVariantMap package READ package NOTIFY changed)
    Q_PROPERTY(bool ready READ ready NOTIFY changed)
    Q_PROPERTY(bool volatileStorage READ volatileStorage CONSTANT)
public:
    explicit Phone(QString directory);
    ~Phone() override;
    QString state() const { return m_state; }
    QString message() const { return m_message; }
    int percent() const { return m_percent; }
    QVariantMap package() const { return m_package; }
    bool ready() const { return m_ready; }
    bool volatileStorage() const;
    bool busy() const { return m_worker != nullptr; }
    void openInstalled(const QString &id);
    Q_INVOKABLE void review(const QUrl &url);
    Q_INVOKABLE void servicesPage(bool versions);
    Q_INVOKABLE void reviewServices(const QUrl &url);
    Q_INVOKABLE void accept();
    Q_INVOKABLE void dismiss();
signals:
    void changed();
    void notify(QString text);
private:
    void show(QString state, QString message = {}, int percent = -1);
    void progress(const QString &message, int percent);
    void reviewLocal(const QUrl &url, bool services);
    void launch();
    void installOrOpen();
    void run(std::function<QString()> job, std::function<void()> done);
    void forget();
    void refreshApps();
    QString m_directory, m_state = "home", m_message;
    int m_percent = -1;
    QVariantMap m_package;
    QThread *m_worker = nullptr;
    std::unique_ptr<QTemporaryDir> m_staging;
    bool m_ready = false;
    bool m_cancelled = false;
};
