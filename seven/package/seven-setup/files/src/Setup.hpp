#pragma once
#include <QDBusConnection>
#include <QJsonObject>
#include <QObject>
#include <QTimer>
#include <QVariantList>

class Setup final : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool welcome READ welcome CONSTANT)
    Q_PROPERTY(QVariantList disks READ disks NOTIFY changed)
    Q_PROPERTY(QVariantMap selection READ selection NOTIFY changed)
    Q_PROPERTY(QString stage READ stage NOTIFY changed)
    Q_PROPERTY(QString layout READ layout NOTIFY changed)
    Q_PROPERTY(bool encrypted READ encrypted NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    Q_PROPERTY(bool active READ active NOTIFY changed)
    Q_PROPERTY(qint64 written READ written NOTIFY changed)
    Q_PROPERTY(qint64 size READ size NOTIFY changed)
public:
    Setup(bool welcome, QDBusConnection bus);
    bool welcome() const { return m_welcome; }
    QVariantList disks() const { return m_disks; }
    QVariantMap selection() const { return m_selection; }
    QString stage() const { return m_stage; }
    QString error() const { return m_error; }
    QString layout() const { return m_layout; }
    bool encrypted() const { return m_encrypted; }
    bool busy() const { return m_busy; }
    bool active() const;
    qint64 written() const { return m_written; }
    qint64 size() const { return m_size; }
    Q_INVOKABLE void connectInstaller();
    Q_INVOKABLE void choose(int row);
    Q_INVOKABLE void review();
    Q_INVOKABLE void back();
    Q_INVOKABLE bool validPassphrase(const QString &value) const;
    Q_INVOKABLE void start(const QString &word, bool agreed, const QString &passphrase,
                           const QString &confirmation);
    Q_INVOKABLE void reboot();
    Q_INVOKABLE bool validName(const QString &name) const;
    Q_INVOKABLE bool saveProfile(const QString &name, const QString &locale,
                                 const QString &keyboard, const QString &wallpaper, bool light);
    Q_INVOKABLE QString capacity(qint64 bytes) const;
signals:
    void changed();
    void discardPassphrases();
private:
    void request(const QString &method, const QVariantList &arguments = {});
    void reply(const QString &method, const QJsonObject &result);
    void issue(const QString &message);
    QDBusConnection m_bus;
    QTimer m_timer;
    const bool m_welcome;
    bool m_busy = false;
    bool m_encrypted = false;
    qint64 m_size = 0, m_written = 0;
    QString m_stage, m_error, m_layout;
    QVariantList m_disks;
    QVariantMap m_selection;
};
