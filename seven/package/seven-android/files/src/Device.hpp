#pragma once

#include <QString>
#include <functional>

namespace Device {
using Progress = std::function<void(const QString &, int)>;

struct App {
    QString id;
    QString path;
    QString versionCode;
    QString previousToken;
};

struct Result {
    QString error;
    QString label;
    QString token;
    bool missing = false;
};

bool ready();
bool validId(const QString &id);
QString prepare(const Progress &report);
QString start(const Progress &report);
Result open(const App &app, const Progress &report);
}
