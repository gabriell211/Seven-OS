#include "SystemBridge.hpp"

#include <QGuiApplication>
#include <QDir>
#include <QImage>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSettings>
#include <QTemporaryDir>
#include <QtTest/QTest>
#include <QtTest/QSignalSpy>

#define CHECK(condition) do { if (!(condition)) qFatal("Desktop test failed at line %d: %s", __LINE__, #condition); } while (false)

static QQuickItem *findTile(QQuickItem *parent, const QString &name)
{
    if (parent->objectName() == name) return parent;
    for (auto *child : parent->childItems())
        if (auto *tile = findTile(child, name)) return tile;
    return nullptr;
}

static void checkDesktopMenus(QQuickWindow *window, QQuickItem *desk, SystemBridge &system, bool capture)
{
    const auto mouse = [&](Qt::MouseButton button, QPoint point) {
        QTest::mouseMove(window, point);
        QTest::mouseClick(window, button, Qt::NoModifier, point);
        QTest::qWait(35); // Let the positioners lay out the newly visible rows.
    };
    const auto target = [&](const QString &name) {
        QQuickItem *tile = nullptr;
        if (!QTest::qWaitFor([&] {
            tile = findTile(desk, name);
            return tile && tile->isVisible() && tile->isEnabled();
        }, 1800)) qFatal("Missing menu item: %s", qPrintable(name));
        return tile;
    };
    const auto click = [&](const QString &name, Qt::MouseButton button = Qt::LeftButton) {
        auto *tile = target(name);
        mouse(button, tile->mapToScene(tile->boundingRect().center()).toPoint());
    };
    const auto menu = [&](const QString &name) {
        auto *popup = target(name);
        CHECK(QTest::qWaitFor([&] {
            return popup->opacity() == 1 && popup->height() > 70
                && popup->x() >= 0 && popup->y() >= 0 && popup->x() + popup->width() <= desk->width()
                && popup->y() + popup->height() <= desk->property("floorY").toReal();
        }));
        return popup;
    };
    const auto closed = [&](int line) {
        if (!QTest::qWaitFor([&] { return desk->property("panel").toString().isEmpty(); }, 800))
            qFatal("Desktop panel %s remained open at line %d", qPrintable(desk->property("panel").toString()), line);
    };
    const auto save = [&](const QString &name) {
        if (!capture || !qEnvironmentVariableIsSet("SEVEN_DESKTOP_CAPTURE_DIR")) return;
        QTest::qWait(240);
        CHECK(window->grabWindow().save(qEnvironmentVariable("SEVEN_DESKTOP_CAPTURE_DIR") + "/" + name + ".png"));
    };
    const auto onWallpaper = QPoint(window->width() * 0.39, window->height() * 0.24);
    const auto outside = QPoint(window->width() - 10, 16);
    mouse(Qt::RightButton, QPoint(2, 2));
    auto *background = menu("desktopMenu");
    const QPointF first = background->position();
    mouse(Qt::RightButton, QPoint(window->width() - 2, desk->property("floorY").toInt() - 2));
    CHECK(menu("desktopMenu")->position().x() > first.x() && background->position().y() > first.y());
    QTest::keyClick(window, Qt::Key_Escape);
    closed(__LINE__);
    mouse(Qt::RightButton, onWallpaper);
    menu("desktopMenu");
    click("desktopView");
    auto *branch = menu("desktopSubmenu");
    CHECK(!branch->mapRectToScene(branch->boundingRect()).intersects(background->mapRectToScene(background->boundingRect())));
    if (!system.showShortcuts()) click("desktopIconsVisible");
    CHECK(system.showShortcuts());
    save("desktop-context");
    click("desktopSize64");
    CHECK(system.desktopIconSize() == 64);
    click("desktopSize32");
    CHECK(system.desktopIconSize() == 32);
    click("desktopSize48");
    CHECK(system.desktopIconSize() == 48);
    const bool grid = system.desktopSnapToGrid();
    click("desktopGrid");
    CHECK(system.desktopSnapToGrid() != grid);
    click("desktopGrid");
    const bool automatic = system.desktopAutoArrange();
    click("desktopArrange");
    CHECK(system.desktopAutoArrange() != automatic);
    click("desktopArrange");
    click("desktopSort");
    menu("desktopSubmenu");
    click("desktopSort-modified");
    closed(__LINE__);
    CHECK(system.desktopSort() == "modified");
    system.setDesktopSort("name");
    mouse(Qt::RightButton, onWallpaper);
    menu("desktopMenu");
    mouse(Qt::LeftButton, outside);
    closed(__LINE__);
    click("shortcut-seven-browser", Qt::RightButton);
    auto *application = menu("applicationMenu");
    CHECK(!application->property("docked").toBool() && application->property("key") == "seven-browser");
    CHECK(target("appPrivate")->isVisible());
    save("desktop-icon-menu");
    click("shortcut-seven-files", Qt::RightButton);
    CHECK(menu("applicationMenu")->property("key") == "seven-files");
    CHECK(!findTile(desk, "appPrivate")->isVisible());
    click("dock-seven-browser", Qt::RightButton);
    CHECK(menu("applicationMenu")->property("docked").toBool());
    CHECK(application->y() + application->height() == desk->property("floorY").toReal());
    const auto pins = system.pinnedApps();
    click("appPin");
    closed(__LINE__);
    CHECK(!system.pinnedApps().contains("seven-browser"));
    system.setPinnedApps(pins);
    mouse(Qt::LeftButton, outside);
    QTest::keyClick(window, Qt::Key_F10, Qt::ShiftModifier);
    CHECK(menu("desktopMenu")->property("title") == "Mais opções");
    click("toggleClock");
    CHECK(!system.showClock());
    click("toggleClock");
    CHECK(system.showClock());
    click("desktopMore");
    click("desktopNew");
    menu("desktopSubmenu");
    click("desktopNewShortcut");
    CHECK(menu("desktopSubmenu")->property("title") == "Criar atalho");
    QTest::keyClick(window, Qt::Key_Escape);
    closed(__LINE__);
    const auto count = system.desktopItems().size();
    CHECK(desk->property("desktopFocused").toBool());
    QSignalSpy errors(&system, &SystemBridge::desktopError);
    QTest::keyClick(window, Qt::Key_N, Qt::ControlModifier | Qt::ShiftModifier);
    if (!errors.isEmpty()) qFatal("Creating folder failed: %s", qPrintable(errors.first().first().toString()));
    CHECK(QTest::qWaitFor([&] { return system.desktopItems().size() == count + 1; }, 1000));
    mouse(Qt::RightButton, onWallpaper);
    menu("desktopMenu");
    click("desktopUndo");
    closed(__LINE__);
    if (!errors.isEmpty()) qFatal("Undo failed: %s", qPrintable(errors.last().first().toString()));
    CHECK(system.desktopItems().size() == count);
    QSignalSpy updates(&system, &SystemBridge::desktopItemsChanged);
    QTest::keyClick(window, Qt::Key_F5);
    CHECK(!updates.isEmpty());
    QTest::keyClick(window, Qt::Key_Escape, Qt::ControlModifier);
    CHECK(QTest::qWaitFor([&] { return target("startMenu")->opacity() == 1; }));
    click("start-seven-browser", Qt::RightButton);
    CHECK(menu("applicationMenu")->property("key") == "seven-browser");
    CHECK(pins == system.pinnedApps());
    QTest::keyClick(window, Qt::Key_Escape);
    closed(__LINE__);
    system.setShowShortcuts(false);
    qInfo("Desktop context menus, clicks and keyboard shortcuts passed at %dx%d.", window->width(), window->height());
}

int main(int argc, char **argv)
{
    QTemporaryDir config;
    CHECK(config.isValid());
    CHECK(QDir().mkpath(config.filePath("data")));
    qputenv("HOME", config.path().toUtf8());
    qputenv("XDG_DATA_HOME", config.filePath("data").toUtf8());
    qputenv("XDG_CONFIG_HOME", config.path().toUtf8());
    QGuiApplication app(argc, argv);
    CHECK(SystemBridge::desktopSession() == SystemBridge::Session::Normal);
    const bool live = app.arguments().contains("--live");
    QSettings previous(config.filePath("seven/desktop.ini"), QSettings::IniFormat);
    const QStringList previousPins = {"seven-browser", "seven-files", "seven-terminal",
                                      "seven-store", "seven-games", "seven-settings", "seven-android"};
    previous.setValue("pinnedApps", previousPins);
    previous.setValue("recentApps", QStringList{"seven-android"});
    previous.sync();
    SystemBridge system(nullptr, live ? SystemBridge::Session::Live : SystemBridge::Session::Normal);
    CHECK(system.pinnedApps() == previousPins.mid(0, 6) && system.recentApps().isEmpty());
    previous.sync();
    CHECK(previous.value("pinnedApps").toStringList() == previousPins);
    CHECK(previous.value("recentApps").toStringList() == QStringList{"seven-android"});
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("SevenSystem", &system);
    // Isolate the shell from the Wayland socket. The boot test exercises the
    // compositor with real clients, including their first frame.
    engine.loadData(R"(
        import QtQuick
        import QtQuick.Window
        Window {
            visible: true
            width: 800
            height: 600
            Desktop { objectName: "desktop"; anchors.fill: parent }
        }
    )", QUrl("qrc:/seven/qml/Test.qml"));
    CHECK(!engine.rootObjects().isEmpty());
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    CHECK(window && QTest::qWaitForWindowExposed(window));
    auto *desk = window->findChild<QQuickItem *>("desktop");
    auto *bar = window->findChild<QQuickItem *>("taskbar");
    auto *start = window->findChild<QQuickItem *>("startMenu");
    auto *theme = window->findChild<QQuickItem *>("startTheme");
    auto *search = window->findChild<QQuickItem *>("startSearch");
    auto *apps = window->findChild<QQuickItem *>("startApps");
    auto *actions = window->findChild<QQuickItem *>("startActions");
    auto *notice = window->findChild<QQuickItem *>("desktopNotice");
    auto *feedback = window->findChild<QQuickItem *>("desktopNoticeText");
    auto *install = window->findChild<QQuickItem *>("startInstaller");
    CHECK(desk && bar && start && theme && search && apps && actions && install && notice && feedback);
    // Both normal and Live sessions must start with icons, before any menu interaction.
    CHECK(system.showShortcuts());
    for (const auto *name : {"shortcut-seven-files", "shortcut-seven-browser", "shortcut-seven-settings"}) {
        CHECK(QTest::qWaitFor([&] {
            const auto *tile = findTile(desk, name);
            return tile && tile->isVisible() && tile->width() > 0 && tile->height() > 0;
        }, 1800));
    }
    for (const auto &asset : {"wallpapers/aura.jpg", "icons/seven-games.svg", "wallpapers/laguna.jpg", "wallpapers/horizonte.jpg",
                              "wallpapers/aurora.svg", "icons/seven.svg", "icons/seven-settings.svg", "icons/seven-setup.svg",
                              "icons/seven-mail.svg", "icons/seven-android.svg"}) {
        CHECK(!QImage(QString(":/seven/") + asset).isNull());
    }

    auto *scan = window->findChild<QQuickItem *>("apkScanNotice");
    auto *ring = window->findChild<QQuickItem *>("apkScanRing");
    auto *scanTitle = window->findChild<QQuickItem *>("apkScanTitle");
    auto *stale = window->findChild<QObject *>("apkScanTimeout");
    CHECK(scan && ring && scanTitle && stale && !scan->isVisible());
    auto *focusBefore = window->activeFocusItem();
    emit system.androidScanProgress(0);
    emit system.androidScanProgress(22);
    CHECK(scan->isVisible() && !scan->isEnabled() && scan->property("stage").toInt() == 22);
    emit system.androidScanProgress(35);
    CHECK(scanTitle->property("text").toString() == QStringLiteral("Verificando APK…"));
    CHECK(QTest::qWaitFor([&] { return ring->rotation() > 10; }));
    CHECK(window->activeFocusItem() == focusBefore);
    if (!live && qEnvironmentVariableIsSet("SEVEN_APK_NOTICE_CAPTURE")) {
        window->resize(1280, 720);
        CHECK(QTest::qWaitFor([&] { return desk->size() == QSize(1280, 720); }));
        QTest::qWait(380);
        CHECK(window->grabWindow().save(qEnvironmentVariable("SEVEN_APK_NOTICE_CAPTURE")));
    }
    emit system.androidScanProgress(85);
    CHECK(!scan->property("scanning").toBool() && !scan->property("detail").toString().contains("%"));
    emit system.androidScanProgress(-1);
    CHECK(!scan->isVisible());
    for (const int value : {0, 35, 85, 100}) emit system.androidScanProgress(value);
    CHECK(scan->isVisible() && scan->property("stage").toInt() == 100);
    CHECK(QTest::qWaitFor([&] { return !scan->isVisible(); }, 3000));
    CHECK(stale->property("interval").toInt() == 150000);
    CHECK(stale->setProperty("interval", 80));
    emit system.androidScanProgress(0);
    emit system.androidScanProgress(35);
    CHECK(QTest::qWaitFor([&] { return !scan->isVisible(); }, 1500));
    CHECK(stale->setProperty("interval", 150000));

    for (const auto &size : {QSize(1536, 864), QSize(800, 600)}) {
        window->resize(size);
        CHECK(QTest::qWaitFor([&] { return desk->size() == size; }));
        checkDesktopMenus(window, desk, system, !live && size.width() == 1536);
        QTest::keyClick(window, Qt::Key_Escape, Qt::ControlModifier);
        CHECK(QTest::qWaitFor([&] { return search->hasActiveFocus() && start->opacity() == 1; }));
        CHECK(actions->property("count").toInt() == 2);
        QStringList shortcuts;
        for (auto *tile : actions->parentItem()->childItems()) {
            if (tile != actions) shortcuts << tile->property("modelData").toString();
        }
        CHECK(shortcuts == QStringList({"private", "background"}));
        emit system.androidScanProgress(0);
        emit system.androidScanProgress(35);
        emit system.operationFailed("Outra notificação");
        CHECK(QTest::qWaitFor([&] {
            return notice->isVisible() && scan->isVisible() && scan->y() > notice->y() + notice->height();
        }));
        CHECK(search->hasActiveFocus());
        const QString text = "<b>Preparando o aplicativo</b>";
        emit system.androidMessage(text);
        CHECK(!scan->isVisible());
        CHECK(QTest::qWaitFor([&] { return notice->isVisible() && feedback->property("text") == text; }));
        CHECK(feedback->property("textFormat").toInt() == Qt::PlainText);
        CHECK(!notice->isEnabled() && search->hasActiveFocus());
        for (const auto &removed : {"seven-android", "android", "apk"}) {
            search->setProperty("text", removed);
            CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 0; }));
        }
        CHECK(start->x() >= 0 && start->y() >= 0 && start->x() + start->width() <= desk->width());
        CHECK(start->y() + start->height() < bar->y());
        CHECK(install->isVisible() == live);
        if (live) {
            CHECK(install->isEnabled() && install->property("text") == "Instalar Seven OS");
            CHECK(start->boundingRect().contains(install->mapRectToItem(start, install->boundingRect())));
            CHECK(install->mapRectToScene(install->boundingRect()).right() < theme->mapToScene({}).x());
        }
        search->setProperty("text", "firewall");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 1; }));
        CHECK(start->property("shown").value<QJSValue>().property(0).toString() == "seven-guard");
        search->setProperty("text", "steam");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 1; }));
        CHECK(start->property("shown").value<QJSValue>().property(0).toString() == "seven-games");
        search->setProperty("text", "correio");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 1; }));
        CHECK(start->property("shown").value<QJSValue>().property(0).toString() == "seven-mail");
        search->setProperty("text", "instalar");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == int(live); }));
        search->setProperty("text", "");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 6; }));
        for (const auto key : {Qt::Key_M, Qt::Key_O, Qt::Key_N})
            QTest::keyClick(window, key);
        CHECK(start->property("query").toString() == "mon");
        const bool before = system.lightTheme();
        QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier,
                          theme->mapToScene(theme->boundingRect().center()).toPoint());
        CHECK(system.lightTheme() != before);
        QTest::keyClick(window, Qt::Key_Escape);
        CHECK(QTest::qWaitFor([&] { return !start->isVisible(); }));
        CHECK(!window->grabWindow().isNull());
    }
    QSettings catalog(config.filePath("seven/android-apps.ini"), QSettings::IniFormat);
    catalog.setValue("apps/com.google.android.gms", "Google Play Services");
    for (int i = 0; i < 45; ++i)
        catalog.setValue(QString("apps/org.example.app%1").arg(i), QString("Câmera %1").arg(i));
    catalog.sync();
    window->resize(800, 600);
    for (const int count : {45, 0}) {
        QTest::keyClick(window, Qt::Key_Escape, Qt::ControlModifier);
        CHECK(QTest::qWaitFor([&] { return search->hasActiveFocus() && start->opacity() == 1; }));
        CHECK(start->setProperty("all", true));
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 9 + count; }));
        search->setProperty("text", "android");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == count; }));
        if (count)
            CHECK(start->property("shown").value<QJSValue>().property(0).toString().startsWith("android:org.example.app"));
        search->setProperty("text", "camera");
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == count; }));
        if (count) {
            for (int i = 0; i < 12; ++i) QTest::keyClick(window, Qt::Key_Down);
            CHECK(QTest::qWaitFor([&] { return apps->property("contentY").toDouble() > 0; }));
            CHECK(apps->clip() && apps->height() >= 4 * apps->property("cellHeight").toDouble());
        }
        QTest::keyClick(window, Qt::Key_Escape);
        CHECK(QTest::qWaitFor([&] { return !start->isVisible(); }));
        catalog.clear();
        catalog.sync();
    }
    qInfo("Seven desktop menu, Android catalog, keyboard, theme, artwork and window sizes passed.");
}
