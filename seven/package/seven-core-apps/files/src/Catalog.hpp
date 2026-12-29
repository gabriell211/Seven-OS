// SPDX-License-Identifier: MIT
#pragma once

#include <QObject>
#include <QProcess>
#include <QTimer>
#include <QVariantList>

class Catalog final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool available READ available CONSTANT)
    Q_PROPERTY(bool guardAvailable READ guardAvailable CONSTANT)
    Q_PROPERTY(bool live READ live NOTIFY appsChanged)
    Q_PROPERTY(QVariantList apps READ apps NOTIFY appsChanged)
    Q_PROPERTY(QString operation READ operation NOTIFY stateChanged)
    Q_PROPERTY(QString currentId READ currentId NOTIFY stateChanged)
    Q_PROPERTY(QString launching READ launching NOTIFY stateChanged)

public:
    explicit Catalog(QObject *parent = nullptr);
    bool available() const;
    bool guardAvailable() const;
    bool live() const { return m_live; }
    QVariantList apps() const { return m_apps; }
    QString operation() const { return m_task.operation; }
    QString currentId() const { return m_task.id; }

    QString launching() const { return m_launcher.id; }

    Q_INVOKABLE void load();
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void update(const QString &id);
    Q_INVOKABLE void install(const QString &id);
    Q_INVOKABLE void launch(const QString &id);

signals:
    void appsChanged();
    void stateChanged();
    void result(const QString &operation, bool success, const QString &message);

private:
    // Read-only probes must not take over the installation or launch controls.
    struct Task {
        QProcess process;
        QTimer timeout;
        QByteArray output;
        QString operation, id;
        bool invalid = false;
    };
    void connectTask(Task &task);
    void start(const QString &operation, const QString &id = {});
    void readOutput(Task &task);
    void finish(Task &task, int exitCode, QProcess::ExitStatus status);
    bool updateApps(const QJsonObject &reply);

    Task m_task, m_launcher, m_list, m_refresh;
    bool m_reload = false;
    QVariantList m_apps;
    bool m_live = false;
    QTimer m_poll;
    QTimer m_listRetry;
    int m_listRetryMs = 5000;
    bool m_localFirst = true;
    int m_retryMs = 130000;
};
