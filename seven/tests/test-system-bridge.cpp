#include "SystemBridge.hpp"

#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QGuiApplication>
#include <QProcess>
#include <QSettings>
#include <QStandardPaths>
#include <QThread>

#define CHECK(test) do { if (!(test)) qFatal("Bridge test failed at line %d: %s", __LINE__, #test); } while (false)

static bool waitUntil(auto predicate)
{
    QElapsedTimer elapsed;
    elapsed.start();
    while (!predicate() && elapsed.elapsed() < 1800) {
        QCoreApplication::processEvents();
        QThread::msleep(5);
    }
    return predicate();
}

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    const QString mode = app.arguments().value(1);
    app.setApplicationName(mode.isEmpty() ? "bridge-observer" : "bridge-writer");
    SystemBridge bridge;
    if (mode == "write") {
        CHECK(bridge.setProperty("lightTheme", true));
        CHECK(bridge.setProperty("showClock", false));
        CHECK(bridge.setProperty("showShortcuts", false));
        CHECK(bridge.setProperty("accent", "#73aaff"));
        CHECK(bridge.setProperty("wallpaper", "horizonte"));
        bridge.setPinnedApps({"seven-files", "seven-browser", "seven-files", "../bad"});
        return 0;
    }
    if (mode == "replace") {
        CHECK(bridge.lightTheme() && !bridge.showClock() && !bridge.showShortcuts());
        bridge.setPinnedApps({});
        bridge.setWallpaper("aurora");
        return 0;
    }
    if (mode == "pause") {
        CHECK(bridge.rememberApps() && !bridge.recentApps().isEmpty());
        bridge.setRememberApps(false);
        CHECK(!bridge.rememberApps() && bridge.recentApps().isEmpty());
        return 0;
    }
    if (mode == "paused") {
        CHECK(!bridge.rememberApps() && bridge.recentApps().isEmpty());
        CHECK(bridge.launch("seven-files") && bridge.recentApps().isEmpty());
        return 0;
    }
    if (mode == "verify") {
        CHECK(bridge.pinnedApps().isEmpty());
        CHECK(bridge.wallpaper() == "aurora");
        CHECK(bridge.recentApps() == QStringList({"seven-files", "seven-browser"}));
        return 0;
    }

    CHECK(!bridge.lightTheme() && bridge.showClock() && bridge.showShortcuts());
    CHECK(bridge.accent() == "#58d6c7" && bridge.wallpaper() == "laguna");
    CHECK(bridge.pinnedApps() == QStringList({"seven-browser", "seven-files", "seven-terminal",
                                             "seven-store", "seven-monitor", "seven-settings"}));
    CHECK(bridge.rememberApps() && bridge.recentApps().isEmpty() && !bridge.desktopUser().isEmpty());

    const auto defaults = bridge.pinnedApps();
    const QString androidKey = "android:org.example.App_2";
    QSettings apps(QDir(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation))
                       .filePath("seven/android-apps.ini"), QSettings::IniFormat);
    apps.setValue("apps/org.example.App_2", "Câmera");
    apps.setValue("apps/org.example.invalid;command", "Inválido");
    apps.setValue("apps/org.7invalid", "Inválido");
    apps.setValue("apps/noPackage", "Inválido");
    apps.setValue("apps/org.example.empty", "   ");
    apps.setValue("other/org.example.other", "Outro grupo");
    apps.sync();
    const auto catalog = bridge.androidApps();
    CHECK(catalog.size() == 1 && catalog.value(androidKey).toString() == "Câmera");
    CHECK(!bridge.launch("android:org.example.invalid;command"));
    CHECK(!bridge.launch("android:org.example.unknown"));
    CHECK(bridge.launch(androidKey));
    CHECK(waitUntil([] {
        QFile file(QDir::home().filePath("android-package"));
        return file.open(QIODevice::ReadOnly) && file.readAll() == "org.example.App_2\n";
    }));
    bridge.setPinnedApps(defaults + QStringList{androidKey});
    CHECK(bridge.pinnedApps() == defaults && bridge.recentApps().isEmpty());
    apps.remove("apps/org.example.App_2");
    apps.sync();
    CHECK(bridge.androidApps().isEmpty() && !bridge.launch(androidKey));

    int notifications = 0;
    QObject::connect(&bridge, &SystemBridge::wallpaperChanged, [&] { ++notifications; });
    CHECK(QProcess::execute(app.applicationFilePath(), {"write"}) == 0);
    CHECK(waitUntil([&] { return bridge.wallpaper() == "horizonte" && bridge.lightTheme(); }));
    CHECK(!bridge.showClock() && !bridge.showShortcuts() && bridge.accent() == "#73aaff");
    CHECK(bridge.pinnedApps() == QStringList({"seven-files", "seven-browser"}));
    CHECK(QProcess::execute(app.applicationFilePath(), {"replace"}) == 0);
    CHECK(waitUntil([&] { return bridge.wallpaper() == "aurora" && bridge.pinnedApps().isEmpty(); }));
    bridge.setWallpaper("../../etc/passwd");
    bridge.setAccent("not-a-color");
    CHECK(notifications == 2 && bridge.wallpaper() == "aurora" && bridge.accent() == "#73aaff");

    CHECK(!bridge.launch("../bad") && !bridge.launch("seven-store"));
    CHECK(!bridge.openBrowser("file:///etc/passwd", false));
    CHECK(bridge.openPrivateBrowser() && bridge.recentApps().isEmpty());
    CHECK(bridge.launch("seven-files"));
    CHECK(bridge.openBrowser("https://example.org", true));
    CHECK(bridge.launch("seven-files"));
    CHECK(QProcess::execute(app.applicationFilePath(), {"verify"}) == 0);

    // The old observer has not processed file notifications when this launch happens.
    CHECK(QProcess::execute(app.applicationFilePath(), {"pause"}) == 0);
    CHECK(bridge.openBrowser("https://example.org/private", false));
    CHECK(waitUntil([&] { return !bridge.rememberApps() && bridge.recentApps().isEmpty(); }));
    CHECK(QProcess::execute(app.applicationFilePath(), {"paused"}) == 0);
    const auto path = QDir(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation))
                          .filePath("seven/desktop.ini");
    QSettings persisted(path, QSettings::IniFormat);
    CHECK(!persisted.contains("recentApps") && !persisted.value("rememberApps", true).toBool());
    bridge.setRememberApps(true);
    CHECK(bridge.recentApps().isEmpty() && bridge.launch("seven-files"));
    CHECK(bridge.recentApps() == QStringList{"seven-files"});
    bridge.clearRecentApps();
    persisted.sync();
    CHECK(bridge.rememberApps() && bridge.recentApps().isEmpty() && !persisted.contains("recentApps"));
    CHECK(bridge.openBrowser("https://example.org/another", false));
    persisted.sync();
    CHECK(persisted.value("recentApps").toStringList() == QStringList{"seven-browser"});

    bridge.refreshDevices();
    CHECK(waitUntil([&] { return bridge.desktopWifi() == 1 && bridge.desktopVolume() == 30; }));
    bridge.toggleDesktopWifi();
    bridge.toggleMute();
    for (int value = 10; value <= 73; ++value) bridge.setDesktopVolume(value);
    CHECK(waitUntil([&] {
        return bridge.desktopWifi() == 0 && bridge.desktopMuted() && bridge.desktopVolume() == 73;
    }));
    QFile requests(QDir::home().filePath("requests"));
    CHECK(requests.open(QIODevice::ReadOnly) && requests.readAll() == "73%\n");
    CHECK(QFile::remove(QDir::home().filePath("volume")));
    CHECK(QFile::remove(QDir::home().filePath("wifi")));
    bridge.refreshDevices();
    CHECK(waitUntil([&] { return bridge.desktopVolume() == -1 && bridge.desktopWifi() == -1; }));
    qInfo("Seven desktop settings, cross-process notifications, launch history and device controls passed.");
}
