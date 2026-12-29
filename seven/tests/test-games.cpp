#include "Steam.hpp"
#include "SystemBridge.hpp"
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QFont>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtTest/QSignalSpy>
#include <QtTest/QTest>

#define CHECK(x) do { if (!(x)) qFatal("Games test failed on line %d: %s", __LINE__, #x); } while (false)

static void put(const QString &path, const QByteArray &data)
{
    QFile f(QDir::home().filePath(path));
    CHECK(f.open(QIODevice::WriteOnly | QIODevice::Truncate));
    CHECK(f.write(data) == data.size());
}

static QByteArray commands()
{
    QFile log(QDir::home().filePath("commands"));
    CHECK(log.open(QIODevice::ReadOnly));
    return log.readAll();
}

static QQuickItem *visual(QQuickItem *item, const QString &name)
{
    if (item->objectName() == name) return item;
    for (auto child : item->childItems())
        if (auto found = visual(child, name)) return found;
    return nullptr;
}

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    app.setFont(QFont("Cantarell"));
    SystemBridge bridge;
    Steam steam;
    QSignalSpy changed(&steam, &Steam::gamesChanged);
    QSignalSpy failed(&steam, &Steam::gamesFailed);
    QSignalSpy playError(&steam, &Steam::playFailed);
    put("library", "[]");
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("SevenSystem", &bridge);
    engine.rootContext()->setContextProperty("Steam", &steam);
    engine.load(QUrl::fromLocalFile(argv[1]));
    CHECK(!engine.rootObjects().isEmpty());
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    CHECK(window && QTest::qWaitForWindowExposed(window));
    auto *list = window->findChild<QQuickItem *>("installedGames");
    auto *search = window->findChild<QQuickItem *>("gameSearch");
    auto *empty = window->findChild<QQuickItem *>("emptyLibrary");
    CHECK(list && search && empty);
    auto count = [list]() { return list->property("count").toInt(); };
    auto click = [window](QQuickItem *item) {
        CHECK(item && item->isVisible() && item->isEnabled());
        const auto center = item->mapToScene(item->boundingRect().center()).toPoint();
        CHECK(QRect(QPoint(0, 0), window->size()).contains(center));
        QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, center);
    };
    CHECK(QTest::qWaitFor([&] { return !changed.isEmpty() && empty->isVisible(); }));
    CHECK(!count() && !search->isVisible());
    for (const char *name : {"steamConfirm", "steamAction", "steamPrepare", "protonLookup"})
        CHECK(!window->findChild<QObject *>(name));
    CHECK(steam.state() == "idle");
    CHECK(!commands().contains("status") && !commands().contains("prepare"));
    qInfo("Empty library OK. No Steam preparation, launch or status request.");
    if (qEnvironmentVariableIsSet("SEVEN_GAME_TEST_CAPTURE")) {
        const QDir out(qEnvironmentVariable("SEVEN_GAME_TEST_CAPTURE"));
        CHECK(out.isAbsolute() && out.exists());
        QTest::qWait(250);
        CHECK(window->grabWindow().save(out.filePath("empty.png")));
        put("library", R"([{"id":"101","name":"Circuito Lunar"},
            {"id":"102","name":"Expedição Boreal"},
            {"id":"100","name":"Horizonte Azul"},
            {"id":"104","name":"Maré Alta"},
            {"id":"103","name":"Skate Central"}])");
        steam.refreshGames();
        CHECK(QTest::qWaitFor([&] { return count() == 5; }));
        QTest::qWait(250);
        CHECK(window->grabWindow().save(out.filePath("games.png")));
        window->resize(460, 322);
        bridge.setLightTheme(!bridge.lightTheme());
        QTest::qWait(250);
        CHECK(window->grabWindow().save(out.filePath("compact.png")));
        bridge.setLightTheme(!bridge.lightTheme());
    }
    const QByteArray fixture = R"([{"id":"1024","name":"Órbita azul","icon":""},
        {"id":"2048","name":"Aventura no mar <b>2</b> & Companhia","icon":"https://example.invalid/icon.jpg"},
        {"id":"1024","name":"Duplicado"}, {"id":"42x","name":"ID inválido"},
        {"id":"0","name":"Sem ID"}, {"id":"4096","name":"   "}])";
    put("library", fixture);
    steam.refreshGames();
    CHECK(QTest::qWaitFor([&] { return count() == 2 && search->isVisible(); }));
    CHECK(steam.games().at(1).toMap().value("icon").toString().isEmpty());
    for (const auto size : {QSize(780,554), QSize(460,322)}) {
        window->resize(size);
        bridge.setLightTheme(!bridge.lightTheme());
        QTest::qWait(120);
        QTest::keyClick(window, Qt::Key_F, Qt::ControlModifier);
        CHECK(QTest::qWaitFor([&] { return search->hasActiveFocus(); }));
        for (char key : QByteArray("orbita")) QTest::keyClick(window, key);
        CHECK(count() == 1);
        QTest::keyClick(window, Qt::Key_X);
        CHECK(!count() && empty->isVisible());
        QTest::keyClick(window, Qt::Key_Escape);
        CHECK(count() == 2 && search->property("text").toString().isEmpty());
    }
    qInfo("Light and dark, compact and default layouts, accent-insensitive search and keyboard OK.");
    put("broken", "1");
    steam.refreshGames();
    CHECK(QTest::qWaitFor([&] { return !failed.isEmpty(); }));
    CHECK(count() == 2 && !window->property("libraryError").toString().isEmpty());
    CHECK(QFile::remove(QDir::home().filePath("broken")));
    steam.refreshGames();
    CHECK(QTest::qWaitFor([&] { return window->property("libraryError").toString().isEmpty(); }));
    steam.play("9999");
    steam.play("1024 --invalid");
    QTest::qWait(100);
    CHECK(!commands().contains("play"));
    playError.clear();
    auto *row = visual(list, "game-1024");
    click(row);
    steam.play("1024");
    CHECK(QTest::qWaitFor([&] { return commands().contains("play 1024\n"); }));
    QTest::qWait(2300);
    CHECK(commands().count("play 1024") == 1);
    playError.clear();
    search->setProperty("text", "Aventura");
    search->forceActiveFocus();
    QTest::keyClick(window, Qt::Key_Return);
    CHECK(QTest::qWaitFor([&] { return !playError.isEmpty(); }));
    CHECK(commands().contains("play 2048\n"));
    CHECK(!window->property("errorText").toString().isEmpty());
    search->setProperty("text", "orbita");
    QTest::keyClick(window, Qt::Key_Return);
    CHECK(QTest::qWaitFor([&] { return commands().count("play 1024\n") == 2; }, 1000));
    qInfo("Click, Enter, failed launch, duplicate and invalid IDs, invalid response recovery OK.");
    put("library", "[]");
    // Leave the real automatic refresh running to catch uninstallations.
    CHECK(QTest::qWaitFor([&] { return !count() && !search->isVisible(); }, 14500));
    CHECK(search->property("text").toString().isEmpty());
    CHECK(steam.state() == "idle" && !commands().contains("launch"));
    // The store still owns installation and launching the client.
    auto until = [&](const QString &state) {
        CHECK(QTest::qWaitFor([&] { return steam.state() == state; }, 5500));
    };
    steam.refresh();
    until("install");
    steam.launch();
    CHECK(steam.state() == "install");
    put("offline", "1");
    steam.prepare();
    until("error");
    CHECK(steam.message() == "Verifique a rede.");
    CHECK(QFile::remove(QDir::home().filePath("offline")));
    until("install");
    steam.prepare();
    steam.prepare();
    until("ready");
    steam.launch();
    steam.launch();
    until("ready");
    CHECK(commands().count("prepare\n") == 2 && commands().count("launch\n") == 1);
    put("launch-error", "1");
    steam.launch();
    until("error");
    CHECK(steam.message() == "Falha ao abrir.");
    until("ready");
    CHECK(commands().count("launch\n") == 2);
    qInfo("Store controller retries and single launch OK.");
    qInfo("Seven Games passed: installed games only, automatic removal, offline helper.");
}
