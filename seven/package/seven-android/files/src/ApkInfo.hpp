#pragma once

#include <QString>
#include <QStringList>

struct ApkInfo {
    QString packageName;
    QString versionName;
    QString versionCode;
    QStringList abis;
    qint64 size = 0;
    quint32 minSdk = 0;
};

// Reads metadata only. The Android package manager still needs to verify the APK.
bool inspectApk(const QString &path, ApkInfo &info, QString &error);
