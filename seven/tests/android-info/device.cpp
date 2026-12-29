#include "Device.hpp"
#include "Phone.hpp"

#include <QCoreApplication>
#include <QDebug>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QSettings>
#include <QTemporaryDir>

#define CHECK(test) do { if (!(test)) { qCritical() << #test << __LINE__; return 1; } } while (false)

int main(int argc, char **argv)
{
    QTemporaryDir storage;
    CHECK(storage.isValid());
    qputenv("XDG_CONFIG_HOME", QFile::encodeName(storage.path()));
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
    // A previous version may have written the background service to both
    // catalogs. Rebuilding the menu must keep the regular launchers only.
    const QString servicesId = "com.google.android.gms";
    QSettings catalog(storage.filePath("native-apps.ini"), QSettings::IniFormat);
    QSettings menu(storage.filePath("seven/android-apps.ini"), QSettings::IniFormat);
    catalog.setValue("apps/" + id, "Notes");
    catalog.setValue("apps/" + servicesId, "Google Play Services");
    catalog.sync();
    menu.setValue("apps/" + servicesId, "Google Play Services");
    menu.sync();
    Phone phone(storage.path());
    menu.sync();
    CHECK(phone.ready() && menu.value("apps/" + id) == "Notes");
    CHECK(!menu.contains("apps/" + servicesId));
    phone.openInstalled(servicesId);
    CHECK(phone.state() == "error" && !phone.busy() && phone.package().isEmpty());
    phone.dismiss();
    // A compatibility check starts Android but never submits the APK.
    const auto waitForPhone = [&] {
        QElapsedTimer timer;
        timer.start();
        while (phone.busy() && timer.elapsed() < 4000) {
            application.processEvents();
            QThread::msleep(5);
        }
        return !phone.busy();
    };
    qputenv("DEVICE_TEST", "checkonly");
    CHECK(argc == 2);
    phone.review(QUrl::fromLocalFile(application.arguments().at(1)));
    CHECK(waitForPhone() && phone.state() == "review" && phone.package().value("armOnly").toBool());
    phone.accept();
    CHECK(waitForPhone() && phone.state() == "review" && phone.package().value("armChecked").toBool());
    // The bridge may go away by the time the user confirms installation.
    qputenv("DEVICE_TEST", "nobridge");
    phone.accept();
    CHECK(waitForPhone() && phone.state() == "error" && phone.message().contains("universal"));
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
    const auto services = Device::open({servicesId, apk, "12", {}}, silent);
    CHECK(services.error.isEmpty() && services.token.endsWith('2') && services.label.isEmpty());
    CHECK(services.notice.contains("Falta o Google Services Framework"));
    qputenv("DEVICE_TEST", "gsfready");
    CHECK(Device::open({servicesId, apk, "12", {}}, silent).notice.contains("está presente"));
    qputenv("DEVICE_TEST", "gsferror");
    CHECK(Device::open({servicesId, apk, "12", {}}, silent).notice.contains("Não foi possível consultar"));
    const auto withAbis = [&](const QByteArray &scenario, const QStringList &abis) {
        qputenv("DEVICE_TEST", scenario);
        return Device::open({id, apk, "12", {}, abis}, silent);
    };
    CHECK(withAbis("universal", {}).error.isEmpty());
    CHECK(withAbis("mixed", {"armeabi-v7a", "x86"}).error.isEmpty());
    CHECK(withAbis("mixed64", {"arm64-v8a", "x86_64"}).error.isEmpty());
    CHECK(withAbis("arm64", {"arm64-v8a"}).error.isEmpty());
    CHECK(withAbis("arm32", {"armeabi-v7a"}).error.isEmpty());
    CHECK(withAbis("botharm", {"armeabi-v7a", "arm64-v8a"}).error.isEmpty());
    CHECK(!withAbis("unsupported", {"mips"}).error.isEmpty());
    CHECK(!withAbis("wrongarm", {"armeabi-v7a"}).error.isEmpty());
    for (const auto scenario : {"missingabi", "failedabi", "emptyabi", "nobridge",
                                "emptybridge", "invalidbridge", "failedbridge"})
        CHECK(withAbis(scenario, {"arm64-v8a"}).error.contains("universal"));
    CHECK(journal.open(QIODevice::ReadOnly));
    const auto log = journal.readAll();
    CHECK(!log.split('\n').contains("invalid"));
    CHECK(log.count("fresh app install") == 1 && log.count("fresh app launch") == 1);
    CHECK(!log.contains("known app install") && log.count("known app launch") == 1);
    CHECK(log.count("services app install") == 1 && !log.contains("services app list")
          && !log.contains("services app launch"));
    CHECK(log.contains("services app version com.google.android.gsf"));
    CHECK(!log.contains("fresh app version com.google.android.gsf"));
    CHECK(!log.contains("mixed prop get") && !log.contains("mixed64 prop get") && !log.contains("universal prop get"));
    CHECK(log.contains("checkonly prop get ro.dalvik.vm.native.bridge"));
    for (const auto scenario : {"checkonly", "unsupported", "wrongarm", "missingabi", "failedabi", "emptyabi",
                                "nobridge", "emptybridge", "invalidbridge", "failedbridge"})
        CHECK(!log.contains(QByteArray(scenario) + " app install"));
    for (const auto &test : {"gone", "changed", "rejected", "wrong", "stale", "other"})
        CHECK(!log.contains(QByteArray(test) + " app launch"));
    qInfo("Android installation, dispatch, stale update, identity and shortcut tests passed.");
}
