#include "SystemBridge.hpp"

#include <QGuiApplication>
#include <QImage>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSettings>
#include <QTemporaryDir>
#include <QtTest/QTest>

#define CHECK(condition) do { if (!(condition)) qFatal("Desktop test failed at line %d: %s", __LINE__, #condition); } while (false)

int main(int argc, char **argv)
{
    QTemporaryDir config;
    CHECK(config.isValid());
    qputenv("XDG_CONFIG_HOME", config.path().toUtf8());
    QGuiApplication app(argc, argv);
    CHECK(SystemBridge::desktopSession() == SystemBridge::Session::Normal);
    const bool live = app.arguments().contains("--live");
    SystemBridge system(nullptr, live ? SystemBridge::Session::Live : SystemBridge::Session::Normal);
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
    auto *install = window->findChild<QQuickItem *>("startInstaller");
    CHECK(desk && bar && start && theme && search && apps && install);
    for (const auto &asset : {"wallpapers/aura.jpg", "icons/seven-games.svg", "wallpapers/laguna.jpg", "wallpapers/horizonte.jpg",
                              "wallpapers/aurora.svg", "icons/seven.svg", "icons/seven-settings.svg", "icons/seven-setup.svg",
                              "icons/seven-mail.svg"}) {
        CHECK(!QImage(QString(":/seven/") + asset).isNull());
    }

    for (const auto &size : {QSize(800, 600), QSize(1536, 864)}) {
        window->resize(size);
        CHECK(QTest::qWaitFor([&] { return desk->size() == size; }));
        QTest::keyClick(window, Qt::Key_Escape, Qt::ControlModifier);
        CHECK(QTest::qWaitFor([&] { return search->hasActiveFocus() && start->opacity() == 1; }));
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
    for (int i = 0; i < 45; ++i)
        catalog.setValue(QString("apps/org.example.app%1").arg(i), QString("Câmera %1").arg(i));
    catalog.sync();
    window->resize(800, 600);
    for (const int count : {45, 0}) {
        QTest::keyClick(window, Qt::Key_Escape, Qt::ControlModifier);
        CHECK(QTest::qWaitFor([&] { return search->hasActiveFocus() && start->opacity() == 1; }));
        CHECK(start->setProperty("all", true));
        CHECK(QTest::qWaitFor([&] { return apps->property("count").toInt() == 10 + count; }));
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
