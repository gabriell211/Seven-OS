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

public:
    explicit Catalog(QObject *parent = nullptr);
    bool available() const;
    bool guardAvailable() const;
    bool live() const { return m_live; }
    QVariantList apps() const { return m_apps; }
    QString operation() const { return m_operation; }
    QString currentId() const { return m_id; }

    Q_INVOKABLE void refresh();
    Q_INVOKABLE void install(const QString &id);
    Q_INVOKABLE void launch(const QString &id);

signals:
    void appsChanged();
    void stateChanged();
    void result(const QString &operation, bool success, const QString &message);

private:
    void start(const QString &operation, const QString &id = {});
    void readOutput();
    void finish(int exitCode, QProcess::ExitStatus status);
    bool updateApps(const QJsonObject &reply);

    QProcess m_process;
    QTimer m_timeout;
    QByteArray m_output;
    QVariantList m_apps;
    QString m_operation, m_id;
    bool m_live = false;
    bool m_invalid = false;
};
