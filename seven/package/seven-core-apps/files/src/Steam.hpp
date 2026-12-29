#pragma once

#include <QElapsedTimer>
#include <QObject>
#include <QProcess>
#include <QSet>
#include <QTimer>
#include <QVariantList>

// The GUI can only invoke predefined operations of the Steam helper.
class Steam final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)
    Q_PROPERTY(QVariantList games READ games NOTIFY gamesChanged)

public:
    explicit Steam(QObject *parent = nullptr);
    ~Steam() override;
    QString state() const { return m_state; }
    QString message() const { return m_message; }
    QVariantList games() const { return m_games; }
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void prepare();
    Q_INVOKABLE void launch();
    Q_INVOKABLE void refreshGames();
    Q_INVOKABLE void play(const QString &id);

signals:
    void changed();
    void gamesChanged();
    void gamesFailed(const QString &reason);
    void playFailed(const QString &reason);

private:
    void run(const QString &action, const QString &label);
    void update(const QString &state, const QString &message);
    void readGames();
    void finishGames(int code, QProcess::ExitStatus status);
    QProcess m_process;
    QTimer m_retry;
    int m_retryMs = 30000;
    QString m_action;
    QString m_state = "idle";
    QString m_message;
    QByteArray m_output;
    QProcess m_gameQuery;
    QTimer m_gameTimeout;
    QElapsedTimer m_lastPlay;
    qint64 m_lastGamePid = -1;
    QByteArray m_gameOutput;
    QVariantList m_games;
    QSet<QString> m_gameIds;
    bool m_gamesLoaded = false;
};
