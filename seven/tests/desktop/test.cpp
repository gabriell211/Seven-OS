#include "SystemBridge.hpp"

#include <QGuiApplication>
#include <QImage>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtTest/QTest>

#define CHECK(condition) do { if (!(condition)) qFatal("Desktop test failed at line %d: %s", __LINE__, #condition); } while (false)

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    SystemBridge system;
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
    CHECK(desk && bar && start && theme && search);
    for (const auto &asset : {"wallpapers/laguna.jpg", "wallpapers/horizonte.jpg",
                              "wallpapers/aurora.svg", "icons/seven.svg", "icons/seven-settings.svg"}) {
        CHECK(!QImage(QString(":/seven/") + asset).isNull());
    }

    for (const auto &size : {QSize(800, 600), QSize(1536, 864)}) {
        window->resize(size);
        CHECK(QTest::qWaitFor([&] { return desk->size() == size; }));
        QTest::keyClick(window, Qt::Key_Escape, Qt::ControlModifier);
        CHECK(QTest::qWaitFor([&] { return search->hasActiveFocus() && start->opacity() == 1; }));
        CHECK(start->x() >= 0 && start->y() >= 0 && start->x() + start->width() <= desk->width());
        CHECK(start->y() + start->height() < bar->y());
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
    qInfo("Seven desktop menu, keyboard, theme, artwork and window sizes passed.");
}
