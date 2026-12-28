#include "Setup.hpp"
#include <QDir>
#include <QFile>
#include <QFont>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSettings>
#include <QTemporaryDir>
#include <QtTest>

namespace {
int attempts = 0, reboots = 0;
QString status = "idle";
QVariantList submitted;
const QByteArray inventory = R"({
 "size":5680000000,"layout":"apfs","disks":[
 {"model":"Samsung SSD 980","path":"/dev/nvme0n1","size":500100000000,"reason":"","serial":"S64A-0129","transport":"NVMe","seq":"12"},
 {"model":"Kingston A400","path":"/dev/sda","size":240000000000,"reason":"","serial":"K91A-8642","transport":"SATA","seq":"3"},
 {"model":"Seven OS Live","path":"/dev/sdb","size":32000000000,"reason":"Mídia de instalação em uso","transport":"USB","seq":"4"},
 {"path":"invalido","seq":"2","reason":"","size":64000000000}
 ]})";
QQuickItem *item(QQuickItem *root, const QString &name)
{
    if (root->objectName() == name) return root;
    for (auto *child : root->childItems())
        if (auto *found = item(child, name)) return found;
    return nullptr;
}

bool click(QQuickWindow *window, const QString &name)
{
    QTest::qWait(35);
    auto *target = item(window->contentItem(), name);
    if (!target || !target->isVisible() || !target->isEnabled()) {
        qWarning() << "Unavailable control" << name;
        return false;
    }
    QTest::mouseClick(window, Qt::LeftButton, {}, target->mapToScene(target->boundingRect().center()).toPoint());
    QTest::qWait(35);
    return true;
}

bool capture(QQuickWindow *window, const QString &name)
{
    const auto output = qEnvironmentVariable("SEVEN_SHOTS");
    if (output.isEmpty()) return true;
    QTest::qWait(200);
    return window->grabWindow().save(QDir(output).filePath(name + ".png"));
}

QQuickWindow *show(QQmlApplicationEngine &engine, Setup *setup)
{
    engine.rootContext()->setContextProperty("Setup", setup);
    engine.load(QUrl("qrc:/setup/Main.qml"));
    if (engine.rootObjects().isEmpty()) return nullptr;
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    QTest::qWait(150);
    return window;
}
}

// Only the test target links this transport. No call can reach the system bus.
void Setup::request(const QString &method, const QVariantList &arguments)
{
    if (m_busy || m_welcome) return;
    m_busy = true;
    emit changed();
    m_busy = false;
    if (method == "Inspect") {
        reply(method, QJsonDocument::fromJson(inventory).object());
        return;
    }
    if (method == "Start") {
        ++attempts;
        submitted = arguments;
        status = "verify";
    } else if (method == "Reboot") {
        ++reboots;
    }
    if (status == "lost") {
        issue("Desconectado");
        return;
    }
    reply(method, {{"stage", status}, {"size", 5680000000LL},
                   {"written", status == "write" ? 3635200000LL : 0LL}});
}

class Checks : public QObject
{
    Q_OBJECT
private slots:
    void install()
    {
        Setup setup(false, QDBusConnection("unused"));
        QQmlApplicationEngine engine;
        auto *window = show(engine, &setup);
        QVERIFY(window);
        setup.connectInstaller();
        QCOMPARE(setup.stage(), "select");
        QCOMPARE(setup.disks().size(), 3);
        setup.choose(2);
        setup.choose(-1);
        setup.choose(99);
        setup.review();
        QCOMPARE(setup.stage(), "select");
        QVERIFY(setup.selection().isEmpty());
        QVERIFY(click(window, "disk-0"));
        QCOMPARE(setup.selection().value("path").toString(), "/dev/nvme0n1");
        QVERIFY(capture(window, "Seven-Instalacao"));
        QVERIFY(click(window, "toggleAppearance"));
        QVERIFY(window->property("lightMode").toBool());
        QCOMPARE(setup.selection().value("path").toString(), "/dev/nvme0n1");
        QVERIFY(capture(window, "Seven-Instalacao-Clara"));
        QVERIFY(click(window, "toggleAppearance"));
        QVERIFY(!window->property("lightMode").toBool());
        QVERIFY(click(window, "continue"));
        QCOMPARE(setup.stage(), "review");
        setup.start("APAGAR ", true);
        setup.start("APAGAR", false);
        setup.reboot();
        QCOMPARE(reboots, 0);
        QCOMPARE(attempts, 0);
        QVERIFY(click(window, "agree"));
        QVERIFY(click(window, "confirmation"));
        for (const auto key : QByteArray("APAGAR")) QTest::keyClick(window, key);
        QCOMPARE(window->property("word").toString(), "APAGAR");
        QVERIFY(capture(window, "Seven-Confirmacao"));
        QVERIFY(click(window, "back"));
        QVERIFY(click(window, "continue"));
        QVERIFY(window->property("word").toString().isEmpty());
        QVERIFY(!window->property("acknowledged").toBool());
        QVERIFY(click(window, "agree"));
        QVERIFY(click(window, "confirmation"));
        for (const auto key : QByteArray("APAGAR")) QTest::keyClick(window, key);
        QVERIFY(click(window, "continue"));
        QCOMPARE(setup.stage(), "verify");
        QCOMPARE(submitted, QVariantList({"/dev/nvme0n1", "12", "INSTALL SEVEN TO /dev/nvme0n1"}));
        setup.start("APAGAR", true);
        QCOMPARE(attempts, 1);
        status = "write";
        QTRY_COMPARE(setup.written(), 3635200000LL);
        QVERIFY(capture(window, "Seven-Progresso"));
        status = "lost";
        QTRY_COMPARE(setup.stage(), "unknown");
        status = "partition";
        setup.connectInstaller();
        QCOMPARE(attempts, 1);
        QCOMPARE(setup.stage(), "partition");
        for (const QString phase : {"resize", "sync", "done"}) {
            status = phase;
            QTRY_COMPARE(setup.stage(), phase);
        }
        QVERIFY(click(window, "continue"));
        QCOMPARE(reboots, 1);
        QVERIFY(capture(window, "Seven-Conclusao"));
    }

    void failureAndRetry()
    {
        attempts = 0;
        status = "idle";
        Setup setup(false, QDBusConnection("unused"));
        QQmlApplicationEngine engine;
        auto *window = show(engine, &setup);
        QVERIFY(window);
        window->resize(760, 450);
        setup.connectInstaller();
        setup.choose(1);
        setup.review();
        setup.start("APAGAR", true);
        status = "failed";
        QTRY_COMPARE(setup.stage(), "failed");
        QVERIFY(!setup.error().isEmpty());
        QVERIFY(click(window, "continue"));
        QCOMPARE(setup.stage(), "select");
        QVERIFY(setup.selection().isEmpty());
        QCOMPARE(attempts, 1);
    }

    void compactProfile()
    {
        Setup setup(true, QDBusConnection("unused"));
        QQmlApplicationEngine engine;
        auto *window = show(engine, &setup);
        QVERIFY(window);
        window->resize(window->minimumSize());
        QCOMPARE(window->property("wallpaper").toString(), "aura");
        QVERIFY(!window->property("lightMode").toBool());
        QVERIFY(QFile::exists(":/art/wallpapers/aura.jpg"));
        QVERIFY(!setup.saveProfile("Gabriel", "pt_BR.UTF-8", "br", "../aura", false));
        QVERIFY(click(window, "continue"));
        QVERIFY(click(window, "continue"));
        QVERIFY(click(window, "displayName"));
        for (const auto key : QByteArray("Gabriel")) QTest::keyClick(window, key);
        QVERIFY(click(window, "laguna"));
        QCOMPARE(window->property("wallpaper").toString(), "laguna");
        auto *aura = item(window->contentItem(), "aura");
        QVERIFY(aura);
        aura->forceActiveFocus(Qt::TabFocusReason);
        QTest::keyClick(window, Qt::Key_Space);
        QCOMPARE(window->property("wallpaper").toString(), "aura");
        QVERIFY(capture(window, "Seven-Perfil-Compacto"));
        QVERIFY(click(window, "continue"));
        QCOMPARE(window->property("intro").toInt(), 3);
        QSettings config(qEnvironmentVariable("XDG_CONFIG_HOME") + "/seven/desktop.ini", QSettings::IniFormat);
        QCOMPARE(config.value("wallpaper").toString(), "aura");
        QCOMPARE(config.value("lightTheme").toBool(), false);
    }

    void welcome()
    {
        Setup setup(true, QDBusConnection("unused"));
        QQmlApplicationEngine engine;
        auto *window = show(engine, &setup);
        QVERIFY(window);
        QVERIFY(!setup.validName("   "));
        QVERIFY(!setup.validName("../nome"));
        QVERIFY(!setup.validName(QString(41, 'a')));
        QVERIFY(setup.validName("João D’Ávila"));
        QVERIFY(!setup.saveProfile("João", "en_US.UTF-8", "bad", "laguna", false));
        QVERIFY(capture(window, "Seven-Idioma"));
        QVERIFY(click(window, "en"));
        QCOMPARE(window->property("localeCode").toString(), "en_US.UTF-8");
        QVERIFY(click(window, "continue"));
        QVERIFY(click(window, "back"));
        QVERIFY(click(window, "pt"));
        QVERIFY(click(window, "continue"));
        QVERIFY(click(window, "us"));
        QVERIFY(click(window, "continue"));
        QCOMPARE(window->property("intro").toInt(), 2);
        QVERIFY(click(window, "displayName"));
        for (const auto key : QByteArray("Gabriel")) QTest::keyClick(window, key);
        QVERIFY(capture(window, "Seven-Perfil"));
        QVERIFY(click(window, "light"));
        QVERIFY(click(window, "horizonte"));
        QVERIFY(capture(window, "Seven-Primeiro-Acesso"));
        QVERIFY(click(window, "continue"));
        QCOMPARE(window->property("intro").toInt(), 3);
        const auto dir = qEnvironmentVariable("XDG_CONFIG_HOME") + "/seven/";
        QSettings config(dir + "desktop.ini", QSettings::IniFormat);
        QCOMPARE(config.value("displayName").toString(), "Gabriel");
        QCOMPARE(config.value("wallpaper").toString(), "horizonte");
        QVERIFY(config.value("lightTheme").toBool());
        for (const QString key : {"keymap", "locale", "welcome-complete"}) {
            QFile file(dir + key);
            QVERIFY(file.open(QIODevice::ReadOnly));
            QCOMPARE(file.readAll().trimmed(), key == "keymap" ? "us" : key == "locale" ? "pt_BR.UTF-8" : "1");
        }
        window->resize(800, 500);
        QVERIFY(capture(window, "Seven-Compacto"));
        QVERIFY(click(window, "continue"));
    }
};

int main(int argc, char **argv)
{
    QTemporaryDir home;
    if (!home.isValid()) return 1;
    qputenv("HOME", home.path().toUtf8());
    qputenv("XDG_CONFIG_HOME", home.path().toUtf8());
    QGuiApplication app(argc, argv);
    app.setFont(QFont("Cantarell"));
    Checks tests;
    return QTest::qExec(&tests, argc, argv);
}
#include "check.moc"
