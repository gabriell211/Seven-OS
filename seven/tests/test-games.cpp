#include "Steam.hpp"
#include "SystemBridge.hpp"
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtTest/QTest>

#define CHECK(x) do { if (!(x)) qFatal("Games test failed on line %d: %s", __LINE__, #x); } while (false)

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    SystemBridge bridge;
    Steam steam;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("SevenSystem", &bridge);
    engine.rootContext()->setContextProperty("Steam", &steam);
    engine.load(QUrl::fromLocalFile(argv[1]));
    CHECK(!engine.rootObjects().isEmpty());
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    CHECK(window && QTest::qWaitForWindowExposed(window));
    auto *dialog = window->findChild<QObject *>("steamConfirm");
    auto *action = window->findChild<QQuickItem *>("steamAction");
    auto *confirm = window->findChild<QQuickItem *>("steamPrepare");
    CHECK(dialog && action && confirm);
    auto click = [window](QQuickItem *item) {
        CHECK(item->isVisible() && item->isEnabled());
        const auto center = item->mapToScene(item->boundingRect().center()).toPoint();
        CHECK(QRect(QPoint(0, 0), window->size()).contains(center));
        QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, center);
    };
    auto wait = [&](const QString &state) {
        CHECK(QTest::qWaitFor([&] { return steam.state() == state; }));
    };
    auto flag = [](const QString &name) { CHECK(QFile(QDir::home().filePath(name)).open(QIODevice::WriteOnly)); };
    wait("install");
    steam.launch(); // No launch before preparation.
    CHECK(steam.state() == "install");
    for (auto size : {QSize(920,590), QSize(560,360)}) {
        window->resize(size);
        QTest::qWait(100);
        click(action);
        CHECK(QTest::qWaitFor([&] { return dialog->property("opened").toBool(); }));
        QTest::keyClick(window, Qt::Key_Escape);
        CHECK(QTest::qWaitFor([&] { return !dialog->property("visible").toBool(); }));
        CHECK(steam.state() == "install");
        bridge.setLightTheme(!bridge.lightTheme());
    }
    flag("offline");
    for (bool offline : {true, false}) {
        click(action);
        CHECK(QTest::qWaitFor([&] { return dialog->property("opened").toBool(); }));
        click(confirm);
        wait("prepare");
        CHECK(!action->isEnabled());
        steam.prepare();
        if (offline) {
            wait("error");
            CHECK(steam.message() == "Verifique a rede.");
            CHECK(QFile::remove(QDir::home().filePath("offline")));
            click(action);
            wait("install");
        }
    }
    wait("ready");
    click(action);
    wait("launch");
    wait("ready");
    flag("blocked");
    steam.refresh();
    wait("error");
    CHECK(steam.message() == "Sessão Live");
    steam.prepare();
    steam.launch();
    QFile log(QDir::home().filePath("commands"));
    CHECK(log.open(QIODevice::ReadOnly));
    CHECK(log.readAll() == "status\nprepare\nstatus\nprepare\nlaunch\nstatus\nstatus\n");
    qInfo("Seven Games confirmation, keyboard, offline retry, launch and Live guard passed.");
}
