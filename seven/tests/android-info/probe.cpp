#include "ApkInfo.hpp"
#include "AndroidImage.hpp"

#include <QCoreApplication>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QTemporaryDir>
#include <QThread>
#include <cstdio>
#include <memory>

static bool imageFailures()
{
    QTemporaryDir dir;
    if (!dir.isValid() || AndroidImage::ready(dir.path())) return false;
    QString error;
    QFile source(dir.filePath("android.download"));
    if (!source.open(QIODevice::WriteOnly) || source.write("incomplete") != 10) return false;
    source.close();
    if (AndroidImage::prepare(dir.path(), source.fileName(), {}, error) || error.isEmpty()) return false;

    // The worker cancels immediately after the first chunk of a sparse file.
    if (!source.resize(2342518784LL)) return false;
    bool cancelled = false;
    const auto cancel = [&cancelled](int) {
        cancelled = true;
        QThread::currentThread()->requestInterruption();
    };
    bool result = false;
    std::unique_ptr<QThread> thread(QThread::create([&] {
        result = AndroidImage::prepare(dir.path(), source.fileName(), cancel, error);
    }));
    thread->start();
    thread->wait();
    if (!cancelled || result || error.isEmpty() || !source.exists() || AndroidImage::ready(dir.path())
        || QFile::exists(dir.filePath("system.iso")) || QFile::exists(dir.filePath("data.img"))) return false;

    QFile data(dir.filePath("data.img"));
    if (!data.open(QIODevice::NewOnly | QIODevice::WriteOnly) || data.write("preserve") != 8) return false;
    data.close();
    bool attempted = false;
    if (AndroidImage::prepare(dir.path(), source.fileName(), [&](int) { attempted = true; }, error))
        return false;
    return !attempted && !error.isEmpty() && data.open(QIODevice::ReadOnly) && data.readAll() == "preserve";
}

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    if (argc == 1) {
        if (!imageFailures()) {
            std::fputs("Failed to preserve Android image files on error or cancellation.\n", stderr);
            return 1;
        }
        std::puts("Android image cancellation and data preservation tests passed.");
        return 0;
    }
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
