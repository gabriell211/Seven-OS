#include "Device.hpp"

#include <QCoreApplication>
#include <QDebug>
#include <QFile>
#include <QFileInfo>

#define CHECK(test) do { if (!(test)) { qCritical() << #test << __LINE__; return 1; } } while (false)

int main(int argc, char **argv)
{
    QCoreApplication application(argc, argv);
    QFile journal(qEnvironmentVariable("DEVICE_LOG"));
    const QString id = "org.example.notes";
    const QString apk = QFileInfo(journal).absolutePath() + "/Folder with spaces/package.apk";
    const auto silent = [](const QString &, int) {};
    const auto run = [&](const QByteArray &scenario, bool known = false) {
        qputenv("DEVICE_TEST", scenario);
        return Device::open({id, known ? QString() : apk, "12", {}}, silent);
    };
    CHECK(Device::ready());
    qputenv("DEVICE_TEST", "start");
    CHECK(Device::start(silent).isEmpty());
    CHECK(!Device::open({"org.example.bad name", apk, {}, {}}, silent).error.isEmpty());
    CHECK(!Device::open({id, "/tmp/bad.apk", {}, {}}, silent).error.isEmpty());
    const auto fresh = run("fresh");
    CHECK(fresh.error.isEmpty() && fresh.label == "Notes" && fresh.token.endsWith('2'));
    CHECK(run("update").error.isEmpty());
    CHECK(run("known", true).error.isEmpty());
    CHECK(run("gone", true).missing);
    CHECK(!run("rejected").error.isEmpty());
    CHECK(!run("wrong").error.isEmpty());
    CHECK(!run("stale").error.isEmpty());
    CHECK(!run("other").error.isEmpty());
    CHECK(!run("denied").error.isEmpty());
    qputenv("DEVICE_TEST", "changed");
    CHECK(Device::open({id, {}, {}, fresh.token}, silent).missing);
    qputenv("DEVICE_TEST", "services");
    const auto services = Device::open({"com.google.android.gms", apk, "12", {}}, silent);
    CHECK(services.error.isEmpty() && services.token.endsWith('2') && services.label.isEmpty());
    CHECK(journal.open(QIODevice::ReadOnly));
    const auto log = journal.readAll();
    CHECK(!log.split('\n').contains("invalid"));
    CHECK(log.count("fresh app install") == 1 && log.count("fresh app launch") == 1);
    CHECK(!log.contains("known app install") && log.count("known app launch") == 1);
    CHECK(log.count("services app install") == 1 && !log.contains("services app list")
          && !log.contains("services app launch"));
    for (const auto &test : {"gone", "changed", "rejected", "wrong", "stale", "other"})
        CHECK(!log.contains(QByteArray(test) + " app launch"));
    qInfo("Android installation, dispatch, stale update, identity and shortcut tests passed.");
}
