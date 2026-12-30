#include "SystemBridge.hpp"
#include "Catalog.hpp"
#include "Steam.hpp"
#include "Transfer.hpp"

#include <QDir>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QElapsedTimer>
#include <QFile>
#include <QGuiApplication>
#include <QLocale>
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

static void checkStoreShortcuts()
{
    SystemBridge bridge;
    Catalog catalog;
    Steam steam;
    Transfer transfer(catalog, steam);
    QObject::connect(&transfer, &Transfer::installed, &bridge, &SystemBridge::createStoreShortcut);
    const auto find = [&](const QString &id) {
        for (const auto &entry : bridge.desktopItems()) {
            const auto item = entry.toMap();
            if (item.value("app") == "store:" + id) return item;
        }
        return QVariantMap{};
    };
    auto home = QDir::home();
    bridge.refreshDesktop();
    catalog.load();
    CHECK(waitUntil([&] { return !catalog.apps().isEmpty(); }));
    CHECK(bridge.showShortcuts() && bridge.desktopItems().size() == 3);
    catalog.install("galculator");
    CHECK(!transfer.packageId().isEmpty());
    CHECK(waitUntil([&] { return transfer.packageId().isEmpty(); }));
    CHECK(find("galculator").isEmpty() && bridge.showShortcuts());
    CHECK(QFile(home.filePath("online")).open(QIODevice::WriteOnly));
    catalog.install("galculator");
    CHECK(waitUntil([&] { return !find("galculator").isEmpty(); }));
    auto item = find("galculator");
    CHECK(bridge.showShortcuts() && item["name"] == "Galculator" && item["kind"] == "shortcut");
    CHECK(bridge.desktopItemAction(item["path"].toString(), "rename", "Minha calculadora"));
    CHECK(bridge.createStoreShortcut("galculator", "Galculator"));
    CHECK(bridge.desktopItems().size() == 4);
    item = find("galculator");
    CHECK(item["name"] == "Minha calculadora");
    const QString path = item["path"].toString();
    CHECK(bridge.openDesktopItem(path));
    CHECK(waitUntil([&] { return home.exists("galculator-launched"); }));
    CHECK(bridge.desktopItemAction(path, "trash", {}));
    CHECK(waitUntil([&] { return catalog.apps().first().toMap()["updateAvailable"].toBool(); }));
    catalog.update("galculator");
    CHECK(transfer.packageId() == "galculator");
    CHECK(waitUntil([&] { return transfer.packageId().isEmpty(); }));
    CHECK(find("galculator").isEmpty());

    bridge.setShowShortcuts(false);
    steam.refresh();
    CHECK(waitUntil([&] { return steam.state() == "install"; }));
    CHECK(find("steam").isEmpty());
    steam.prepare();
    CHECK(waitUntil([&] { return steam.state() == "ready"; }));
    CHECK(!bridge.showShortcuts());
    const QString steamPath = find("steam")["path"].toString();
    CHECK(bridge.openDesktopItem(steamPath));
    CHECK(waitUntil([&] { return home.exists("steam-launched"); }));
    CHECK(!bridge.createStoreShortcut("../steam", "Steam"));
    CHECK(bridge.createStoreShortcut("other", "Steam"));
    CHECK(find("other")["name"] == "Steam (2)" && find("steam")["path"] == steamPath);
    QFile malformed(steamPath);
    CHECK(malformed.open(QIODevice::WriteOnly | QIODevice::Truncate));
    CHECK(malformed.write("store:steam; whoami") > 0);
    malformed.close();
    CHECK(!bridge.openDesktopItem(steamPath));
    qInfo("SEVEN_STORE_SHORTCUTS_OK");
}

static void checkSession()
{
    using Session = SystemBridge::Session;
    const auto write = [](const QString &name, const QByteArray &value) {
        QFile file(QDir::home().filePath(name));
        CHECK(file.open(QIODevice::WriteOnly | QIODevice::Truncate));
        CHECK(file.write(value) == value.size());
    };
    const auto request = [](const QByteArray &expected) {
        QFile file(QDir::home().filePath("setup-request"));
        CHECK(waitUntil([&] {
            if (!file.open(QIODevice::ReadOnly)) return false;
            const auto contents = file.readAll();
            file.close();
            return contents == expected + '\n';
        }));
        CHECK(file.remove());
    };
    CHECK(QDir::home().mkpath(".config/seven"));
    const QByteArray disk = "root=PARTUUID=4e34a8f4-7ef0-48c8-b16a-860bd251e70a rootwait ro";
    write("cmdline", "seven.live=10 seven.setup=1");
    CHECK(SystemBridge::desktopSession() == Session::Normal);
    write("cmdline", "seven.live=1 seven.setup=1 seven.recovery=1");
    CHECK(SystemBridge::desktopSession() == Session::Normal);
    write("cmdline", "rdinit=/init seven.live=1 quiet\n");
    CHECK(SystemBridge::desktopSession() == Session::Live);
    SystemBridge live(nullptr, SystemBridge::desktopSession());
    CHECK(live.liveSession() && live.launch("seven-setup"));
    request("--install");
    CHECK(!live.recentApps().contains("seven-setup"));
    write("cmdline", "seven.live=1 seven.setup=1");
    CHECK(SystemBridge::desktopSession() == Session::Install);
    SystemBridge installer(nullptr, SystemBridge::desktopSession());
    installer.startSetup();
    request("--install");
    write("product", "SevenOS-Validation\n");
    CHECK(SystemBridge::desktopSession() == Session::Live);
    write("cmdline", disk);
    write("first-boot", "");
    CHECK(SystemBridge::desktopSession() == Session::Normal);
    write("product", "Seven\n");
    CHECK(SystemBridge::desktopSession() == Session::Welcome);
    SystemBridge welcome(nullptr, SystemBridge::desktopSession());
    CHECK(!welcome.liveSession() && !welcome.launch("seven-setup"));
    welcome.startSetup();
    request("--welcome");
    write("cmdline", disk + " seven.recovery=1");
    CHECK(SystemBridge::desktopSession() == Session::Normal);
    write("cmdline", disk);
    int localeChanges = 0;
    QStringList layouts;
    QObject::connect(&welcome, &SystemBridge::regionalLocaleChanged, [&] { ++localeChanges; });
    QObject::connect(&welcome, &SystemBridge::keyboardLayoutChanged, [&](const QString &key) { layouts << key; });
    qputenv("LANG", "pt_BR.UTF-8");
    qputenv("XKB_DEFAULT_LAYOUT", "br");
    write(".config/seven/locale", "en_US.UTF-8\n");
    write(".config/seven/keymap", "us\n");
    write(".config/seven/desktop.ini", "[General]\ndisplayName=Ana\n");
    CHECK(waitUntil([&] { return welcome.desktopUser() == "Ana"; }));
    CHECK(welcome.regionalLocale() == "pt_BR" && layouts.isEmpty() && localeChanges == 0);
    write(".config/seven/welcome-complete", "1\n");
    CHECK(waitUntil([&] { return welcome.regionalLocale() == "en_US" && layouts == QStringList{"us"}; }));
    CHECK(QLocale().name() == "en_US" && qgetenv("XKB_DEFAULT_LAYOUT") == "us");
    write(".config/seven/desktop.ini", "[General]\ndisplayName=Alice\n");
    CHECK(waitUntil([&] { return welcome.desktopUser() == "Alice"; }));
    CHECK(layouts.size() == 1 && localeChanges == 1);
    CHECK(SystemBridge::desktopSession() == Session::Normal);
    CHECK(QFile::remove(QDir::home().filePath(".config/seven/welcome-complete")));
    CHECK(QFile::remove(QDir::home().filePath("first-boot")));
    CHECK(SystemBridge::desktopSession() == Session::Normal);

    write(".config/seven/keymap", "br\n");
    write(".config/seven/locale", "pt_BR.UTF-8\n");
    CHECK(SystemBridge::configureRegion() == "br");
    CHECK(qgetenv("XKB_DEFAULT_LAYOUT") == "br" && qgetenv("LC_ALL") == "pt_BR.UTF-8");
    write(".config/seven/keymap", "us");
    write(".config/seven/locale", "en_US.UTF-8\n");
    CHECK(SystemBridge::configureRegion() == "us");
    CHECK(qgetenv("XKB_DEFAULT_LAYOUT") == "us" && qgetenv("LANG") == "en_US.UTF-8");
    write(".config/seven/keymap", "br\nus\n");
    write(".config/seven/locale", "pt_BR.UTF-8;id");
    CHECK(SystemBridge::configureRegion().isEmpty());
    CHECK(qgetenv("XKB_DEFAULT_LAYOUT") == "us" && qgetenv("LANG") == "en_US.UTF-8");
    qInfo("Seven live installer, first boot, regional settings and Wayland launch passed.");
}

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    const QString mode = app.arguments().value(1);
    if (mode == "store-shortcuts") {
        checkStoreShortcuts();
        return 0;
    }
    if (mode == "desktop-items") {
        SystemBridge bridge;
        bridge.refreshDesktop();
        CHECK(bridge.desktopItems().size() == 3);
        CHECK(!bridge.createDesktopItem("shortcut", "bad-command"));
        CHECK(!bridge.createDesktopItem("run", "/bin/false"));
        CHECK(bridge.createDesktopItem("folder", {}));
        CHECK(bridge.createDesktopItem("text", {}));
        CHECK(bridge.createDesktopItem("text", {}));
        CHECK(bridge.showShortcuts());
        CHECK(bridge.desktopItems().size() == 6);
        QString text, folder;
        for (const auto &entry : bridge.desktopItems()) {
            const auto item = entry.toMap();
            if (item["name"] == "Novo documento de texto (2).txt") text = item["path"].toString();
            if (item["kind"] == "folder") folder = item["path"].toString();
        }
        CHECK(!text.isEmpty() && !folder.isEmpty());
        CHECK(bridge.desktopAction("canUndo"));
        QFile f(text);
        CHECK(f.open(QIODevice::Append));
        CHECK(f.write("conteudo") == 8);
        f.close();
        CHECK(!bridge.desktopAction("undo") && f.exists());
        CHECK(!bridge.desktopItemAction(text, "rename", "../fora.txt"));
        CHECK(!bridge.desktopItemAction(text, "rename", "Novo documento de texto.txt"));
        CHECK(bridge.desktopItemAction(text, "copy", {}));
        CHECK(bridge.desktopAction("canPaste"));
        CHECK(bridge.desktopAction("paste"));
        CHECK(bridge.desktopItems().size() == 7);
        CHECK(bridge.desktopAction("undo"));
        CHECK(bridge.desktopItems().size() == 6);
        CHECK(bridge.createDesktopItem("shortcut", "seven-files"));
        CHECK(bridge.desktopItems().size() == 7);
        CHECK(bridge.moveDesktopItem("seven-browser", 100, 90));
        CHECK(!bridge.moveDesktopItem("../../foo", 1, 1));
        CHECK(bridge.desktopItemAction(folder, "rename", "Minha pasta"));
        CHECK(bridge.desktopItemAction(text, "rename", "Notas.txt"));
        bridge.setDesktopIconSize(64);
        bridge.setDesktopIconSize(450);
        bridge.setDesktopSort("size");
        bridge.setDesktopAutoArrange(true);
        bridge.setDesktopSnapToGrid(false);
        SystemBridge again;
        CHECK(again.desktopIconSize() == 64 && again.desktopSort() == "size");
        CHECK(again.desktopAutoArrange() && !again.desktopSnapToGrid());
        CHECK(!again.moveDesktopItem("seven-files", 50, 60));
        CHECK(again.desktopItems().first().toMap()["size"].toInt() > 0);
        CHECK(!again.openDesktopItem("/etc/passwd"));
        CHECK(!again.desktopItemAction(QDir::homePath(), "trash", {}));
        CHECK(!again.desktopAction("arbitrary"));
        qInfo("SEVEN_DESKTOP_ITEMS_OK");
        return 0;
    }
    if (mode == "session") {
        checkSession();
        return 0;
    }
    if (mode == "android-notices") {
        app.setApplicationName("Seven Desktop");
        SystemBridge desktop;
        QStringList messages;
        QList<int> stages;
        QObject::connect(&desktop, &SystemBridge::androidMessage,
                         [&](const QString &message) { messages << message; });
        QObject::connect(&desktop, &SystemBridge::androidScanProgress,
                         [&](int stage) { stages << stage; });
        const auto send = [](const QString &signal, const QVariant &message) {
            auto notice = QDBusMessage::createSignal("/org/seven/Desktop", "org.seven.Desktop", signal);
            notice << message;
            CHECK(QDBusConnection::sessionBus().send(notice));
        };
        send("AndroidRequested", "Obsoleto");
        send("AndroidMessage", "\n\t\u202e");
        send("AndroidMessage", " Preparando\r\n  o\u202e aplicativo. ");
        send("AndroidMessage", QString(300, 'a'));
        for (const int value : {-20, 0, 12, 30, 31, 35, 42, 85, 100, 103, -1})
            send("AndroidScanProgress", value);
        CHECK(waitUntil([&] {
            // Let the desktop's initial device probes finish in the isolated session.
            for (auto *probe : desktop.findChildren<QProcess *>())
                if (probe->state() != QProcess::NotRunning) return false;
            return messages.size() >= 2 && stages.size() >= 7;
        }));
        CHECK(stages == QList<int>({0, 12, 30, 35, 85, 100, -1}));
        CHECK(messages == QStringList({"Preparando o aplicativo.", QString(180, 'a')}));
        qInfo("Android session notices passed.");
        return 0;
    }
    app.setApplicationName(mode.isEmpty() ? "bridge-observer" : "bridge-writer");
    SystemBridge bridge;
    CHECK(!bridge.liveSession() && !bridge.launch("seven-setup"));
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
        bridge.setShowShortcuts(true);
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
    CHECK(bridge.accent() == "#58d6c7" && bridge.wallpaper() == "aura");
    CHECK(bridge.pinnedApps() == QStringList({"seven-browser", "seven-files", "seven-terminal",
                                             "seven-store", "seven-games", "seven-settings"}));
    CHECK(bridge.rememberApps() && bridge.recentApps().isEmpty() && !bridge.desktopUser().isEmpty());

    const auto defaults = bridge.pinnedApps();
    const QString androidKey = "android:org.example.App_2";
    QSettings apps(QDir(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation))
                       .filePath("seven/android-apps.ini"), QSettings::IniFormat);
    apps.setValue("apps/org.example.App_2", "Câmera");
    apps.setValue("apps/com.google.android.gms", "Google Play Services");
    apps.setValue("apps/org.example.invalid;command", "Inválido");
    apps.setValue("apps/org.7invalid", "Inválido");
    apps.setValue("apps/noPackage", "Inválido");
    apps.setValue("apps/org.example.empty", "   ");
    apps.setValue("other/org.example.other", "Outro grupo");
    apps.sync();
    const auto catalog = bridge.androidApps();
    CHECK(catalog.size() == 1 && catalog.value(androidKey).toString() == "Câmera");
    CHECK(!bridge.isInstalled("seven-android") && !bridge.launch("seven-android"));
    CHECK(!bridge.launch("android:com.google.android.gms"));
    CHECK(!bridge.launch("android:org.example.invalid;command"));
    CHECK(!bridge.launch("android:org.example.unknown"));
    CHECK(bridge.launch(androidKey));
    CHECK(waitUntil([] {
        QFile file(QDir::home().filePath("android-package"));
        return file.open(QIODevice::ReadOnly) && file.readAll() == "org.example.App_2\n";
    }));
    bridge.setPinnedApps(defaults + QStringList{androidKey, "seven-android"});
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
    CHECK(bridge.showShortcuts());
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
    const QString fallback = bridge.desktopUser();
    int profileChanges = 0;
    QObject::connect(&bridge, &SystemBridge::desktopUserChanged, [&] { ++profileChanges; });
    persisted.setValue("displayName", "  João   D’Ávila  ");
    persisted.sync();
    CHECK(waitUntil([&] { return bridge.desktopUser() == "João D’Ávila"; }));
    persisted.setValue("displayName", "<b>João</b>");
    persisted.sync();
    CHECK(waitUntil([&] { return bridge.desktopUser() == fallback; }));
    persisted.setValue("displayName", QString(40, 'A'));
    persisted.sync();
    CHECK(waitUntil([&] { return bridge.desktopUser() == QString(40, 'A'); }));
    persisted.setValue("displayName", QString(41, 'A'));
    persisted.sync();
    CHECK(waitUntil([&] { return bridge.desktopUser() == fallback; }));
    CHECK(profileChanges == 4);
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
