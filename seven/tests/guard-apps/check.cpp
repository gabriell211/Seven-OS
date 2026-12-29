// SPDX-License-Identifier: MIT
#include <glib.h>
#include "Phone.hpp"
#include "download.hpp"
#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QTest>

#define REQUIRE(expr) do { if (!(expr)) qFatal("Failed at line %d: %s", __LINE__, #expr); } while (false)

static void write(const QString &name, const QByteArray &bytes)
{
    QFile file(name);
    REQUIRE(file.open(QFile::WriteOnly));
    REQUIRE(file.write(bytes) == bytes.size());
}

static QByteArray read(const QString &name)
{
    QFile file(name);
    REQUIRE(file.open(QFile::ReadOnly));
    return file.readAll();
}

using Result = Download::Result;

static Result check(Download &file)
{
    std::optional<Result> result;
    file.scan([&](Result verdict) { result = verdict; });
    REQUIRE(QTest::qWaitFor([&] {
        g_main_context_iteration(nullptr, false);
        return result.has_value();
    }, 8000));
    return *result;
}

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    // A newer minimum SDK prevents any attempt to provision or start Android
    // even when the scanner approves this synthetic, non-executable fixture.
    const auto apk = QFileInfo("Future.apk").absoluteFilePath();
    const QString target = QDir::current().filePath("Download 1.txt");
    const Result expected[] = {Result::Clear, Result::Blocked, Result::Unverified, Result::Unavailable};
    for (int code : {0, 1, 2, 3}) {
        if (code == 3) REQUIRE(QFile::rename("seven-scan", "disabled"));
        write("verdict", QByteArray::number(code));
        write(target, "old");
        {
            Download file;
            REQUIRE(file.prepare(target.toStdString()));
            const QString path = QString::fromStdString(file.path());
            REQUIRE((path == target) == (code == 3));
            write(path, "sample");
            REQUIRE(check(file) == expected[code]);
            if (code != 3) REQUIRE(read(target) == "old");
            if (code == 0 || code == 3) REQUIRE(file.publish());
            if (code == 1) REQUIRE(read("quarantine") == "sample");
        }
        REQUIRE(read(target) == ((code == 0 || code == 3) ? "sample" : "old"));
        REQUIRE(QDir().entryList({".seven-browser-*"}, QDir::Hidden | QDir::Dirs).isEmpty());

        Phone phone(QDir::currentPath(), [](const QString &) { qFatal("Unexpected provisioning"); });
        const auto message = phone.openApk(apk);
        if (code == 0) REQUIRE(message.contains("versão mais recente"));
        else REQUIRE(message.contains("Seven Guard"));
        if (code == 1) REQUIRE(read("quarantine") == read(apk));
        REQUIRE(QDir().entryList({"install-*"}, QDir::Dirs).isEmpty());
        qInfo("Browser and Android passed for %s", code == 3 ? "absent scanner" : qPrintable(QString::number(code)));
    }
    REQUIRE(QFile::rename("disabled", "seven-scan"));
    for (bool changeDestination : {true, false}) {
        Download file;
        write("verdict", "0");
        REQUIRE(file.prepare(target.toStdString()));
        const QString path = QString::fromStdString(file.path());
        write(path, "sample");
        REQUIRE(check(file) == Result::Clear);
        write(changeDestination ? target : path, "unrelated");
        REQUIRE(!file.publish());
    }

    qInfo("Download changes and mandatory APK scanning passed");
}
