#pragma once

#include <QString>
#include <QStringList>
#include <functional>

namespace Device {
using Progress = std::function<void(const QString &, int)>;

struct App {
    QString id;
    QString path;
    QString versionCode;
    QString previousToken;
    QStringList abis = {};
};

struct Result {
    QString error;
    QString label;
    QString token;
    QString notice;
    bool missing = false;
};

bool ready();
bool validId(const QString &id);
bool validToken(const QString &token);
bool nativeAbi(const QStringList &abis);
bool armOnly(const QStringList &abis);
QString checkArchitecture(const QStringList &abis);
QString prepare(const Progress &report);
QString start(const Progress &report);
Result open(const App &app, const Progress &report);
}
