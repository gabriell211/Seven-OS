// SPDX-License-Identifier: MIT
#pragma once

#include <QObject>
#include <QProcess>
#include <QTimer>

class Catalog;
class Steam;

// Tracks only the transaction initiated in this Seven Store instance.
class Transfer final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString packageId READ packageId NOTIFY changed)
    Q_PROPERTY(QString phase READ phase NOTIFY changed)
    Q_PROPERTY(qint64 received READ received NOTIFY changed)
    Q_PROPERTY(qint64 total READ total NOTIFY changed)
    Q_PROPERTY(bool cancellable READ cancellable NOTIFY changed)
    Q_PROPERTY(bool cancelling READ cancelling NOTIFY changed)
    Q_PROPERTY(QString warning READ warning NOTIFY changed)
    Q_PROPERTY(bool autoOpen READ autoOpen WRITE setAutoOpen NOTIFY changed)

public:
    Transfer(Catalog &catalog, Steam &steam);
    QString packageId() const { return m_id; }
    QString phase() const { return m_phase; }
    qint64 received() const { return m_received; }
    qint64 total() const { return m_total; }
    bool cancellable() const { return m_cancellable && !m_cancelling; }
    bool cancelling() const { return m_cancelling; }
    QString warning() const { return m_warning; }
    bool autoOpen() const { return m_autoOpen; }
    void setAutoOpen(bool enabled);
    Q_INVOKABLE void cancel();

signals:
    void changed();
    void installed(const QString &id, const QString &title);

private:
    void begin(const QString &id);
    void finish(bool success, bool installation);
    void request(bool cancel);
    void stopRequest();
    void handleReply(bool cancel, bool normal, int code);
    void resetProgress();

    Catalog &m_catalog;
    Steam &m_steam;
    QTimer m_poll;
    QProcess *m_request = nullptr;
    QByteArray m_output;
    QString m_id, m_phase, m_warning;
    qint64 m_received = 0, m_total = 0;
    bool m_cancellable = false, m_cancelling = false, m_autoOpen = false;
};
