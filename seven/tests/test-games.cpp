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
    auto *lookup = window->findChild<QQuickItem *>("protonLookup");
    auto *compat = window->findChild<QObject *>("compatibility");
    auto *query = window->findChild<QQuickItem *>("gameQuery");
    auto *search = window->findChild<QQuickItem *>("protonSearch");
    CHECK(lookup && compat && query && search);
    click(lookup);
    CHECK(QTest::qWaitFor([&] { return query->isVisible(); }));
    query->setProperty("text", "  ");
    CHECK(!search->isEnabled() && compat->property("address").toString().isEmpty());
    query->setProperty("text", " 620 ");
    CHECK(search->isEnabled() && compat->property("address").toString() == "https://www.protondb.com/app/620");
    query->setProperty("text", "Portal 2&x=1#test");
    CHECK(compat->property("address").toString() == "https://www.protondb.com/search?q=Portal%202%26x%3D1%23test");
    CHECK(QMetaObject::invokeMethod(compat, "close"));
    CHECK(QTest::qWaitFor([&] { return !query->isVisible() && query->property("text").toString().isEmpty(); }));
    auto wait = [&](const QString &state, int timeout = 5000) {
        CHECK(QTest::qWaitFor([&] { return steam.state() == state; }, timeout));
        for (auto *item : window->findChildren<QQuickItem *>()) {
            if (item->property("down").isValid())
                CHECK(!item->property("text").toString().startsWith("Verificar"));
        }
    };
    auto commands = [] {
        QFile log(QDir::home().filePath("commands"));
        CHECK(log.open(QIODevice::ReadOnly));
        return log.readAll();
    };
    auto openDialog = [&] {
        CHECK(action->property("text").toString() == "Instalar Steam");
        click(action);
        CHECK(QTest::qWaitFor([&] { return dialog->property("opened").toBool(); }));
    };
    auto prepare = [&] {
        click(confirm);
        wait("prepare");
        CHECK(!action->isEnabled());
        steam.prepare();
        steam.launch();
    };
    auto launch = [&] {
        CHECK(action->property("text").toString() == "Abrir Steam");
        click(action);
        wait("launch");
        CHECK(!action->isEnabled());
        steam.launch();
        steam.prepare();
    };
    auto flag = [](const QString &name) { CHECK(QFile(QDir::home().filePath(name)).open(QIODevice::WriteOnly)); };
    wait("install");
    steam.launch(); // No launch before preparation.
    CHECK(steam.state() == "install");
    for (auto size : {QSize(920,590), QSize(560,360)}) {
        window->resize(size);
        QTest::qWait(100);
        openDialog();
        QTest::keyClick(window, Qt::Key_Escape);
        CHECK(QTest::qWaitFor([&] { return !dialog->property("visible").toBool(); }));
        CHECK(steam.state() == "install");
        bridge.setLightTheme(!bridge.lightTheme());
    }
    CHECK(commands() == "status\n");
    flag("offline");
    openDialog();
    prepare();
    wait("error");
    CHECK(steam.message() == "Verifique a rede.");
    openDialog();
    CHECK(!confirm->isEnabled());
    CHECK(QFile::remove(QDir::home().filePath("offline")));
    wait("install"); // Only the automatic status probe can re-enable confirmation.
    CHECK(dialog->property("opened").toBool() && confirm->isEnabled());
    CHECK(commands() == "status\nprepare\nstatus\n");
    prepare();
    wait("ready");
    CHECK(!dialog->property("visible").toBool());
    QByteArray expected = "status\nprepare\nstatus\nprepare\n";
    CHECK(commands() == expected);
    qInfo("Preparation retries only after confirmation. Automatic status recovery passed.");

    launch();
    wait("ready");
    expected += "launch\nstatus\n";
    CHECK(commands() == expected);

    flag("launch-error");
    launch();
    wait("error");
    CHECK(steam.message() == "Falha ao abrir.");
    openDialog();
    CHECK(!confirm->isEnabled());
    CHECK(QFile::remove(QDir::home().filePath("launch-error")));
    wait("ready");
    CHECK(QTest::qWaitFor([&] { return !dialog->property("visible").toBool(); }));
    expected += "launch\nstatus\n";
    CHECK(commands() == expected);
    qInfo("Successful and failed Steam sessions checked once each. No automatic relaunch.");

    // Simulate a failed status check when the client exits. Keep the real
    // 30-second timer so that this exercises the production backoff path.
    flag("blocked");
    launch();
    wait("error");
    CHECK(steam.message() == "Sessão Live");
    openDialog();
    CHECK(!confirm->isEnabled());
    steam.prepare();
    steam.launch();
    expected += "launch\nstatus\n";
    QTest::qWait(2000);
    CHECK(commands() == expected && steam.state() == "error");
    CHECK(QFile::remove(QDir::home().filePath("blocked")));
    wait("ready", 34000);
    CHECK(QTest::qWaitFor([&] { return !dialog->property("visible").toBool(); }));
    CHECK(commands() == expected + "status\n");
    qInfo("Seven Games passed: keyboard, compact/large layouts, Live guard and automatic status retry.");
}
