#pragma once

#include <QObject>
#include <QProcess>

// The GUI can start three predefined operations, never an arbitrary command.
class Steam final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString message READ message NOTIFY changed)

public:
    explicit Steam(QObject *parent = nullptr);
    QString state() const { return m_state; }
    QString message() const { return m_message; }
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void prepare();
    Q_INVOKABLE void launch();

signals:
    void changed();

private:
    void run(const QString &action, const QString &label);
    void update(const QString &state, const QString &message);
    QProcess m_process;
    QString m_state = "idle";
    QString m_message;
    QByteArray m_output;
};
