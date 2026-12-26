#pragma once

#include <QString>
#include <QStringList>
#include <functional>

struct Device {
    quint16 transport = 0;
    quint16 server = 0;
    bool accelerated = false;

    static bool validId(const QString &id);
    QString serial() const;
    QStringList arguments(const QString &socket, bool audio) const;
    QStringList adbArguments(const QStringList &args) const;
    QString install(const QString &package, const QString &apk, bool known,
                    const std::function<void(QString)> &status) const;
};
