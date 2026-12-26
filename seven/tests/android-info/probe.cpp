#include "ApkInfo.hpp"

#include <QCoreApplication>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <cstdio>

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    if (argc != 2) return 2;
    ApkInfo info{"previous.app", "stale", "99", {"old"}, 1};
    QString error = "stale";
    if (!inspectApk(app.arguments().at(1), info, error)) {
        if (error.isEmpty() || !info.packageName.isEmpty() || !info.versionName.isEmpty()
            || !info.versionCode.isEmpty() || !info.abis.isEmpty() || info.size) return 2;
        std::fprintf(stderr, "%s\n", qPrintable(error));
        return 1;
    }
    if (!error.isEmpty()) return 2;
    const QJsonObject result{
        {"packageName", info.packageName}, {"versionName", info.versionName},
        {"versionCode", info.versionCode}, {"abis", QJsonArray::fromStringList(info.abis)},
        {"size", info.size}
    };
    std::puts(QJsonDocument(result).toJson(QJsonDocument::Compact).constData());
}
