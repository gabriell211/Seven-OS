#include "Setup.hpp"
#include <QDBusUnixFileDescriptor>
#include <QDir>
#include <QFile>
#include <QFont>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QSettings>
#include <QTemporaryDir>
#include <QtTest>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

namespace {
int attempts = 0, reboots = 0;
QString status, encryption, advertisedLayout, requested;
bool delivered = false;
QVariantList submitted;
const QByteArray sample = QByteArray(11, '7') + 'A';
const QString example = QString::fromLatin1(sample);
const QRegularExpression technicalNames("LUKS|APFS|ext4|EROFS|Btrfs", QRegularExpression::CaseInsensitiveOption);
const QByteArray inventory = R"({
 "size":5680000000,"layout":"apfs","disks":[
 {"model":"Samsung SSD 980","path":"/dev/nvme0n1","size":500100000000,"reason":"","serial":"S64A-0129","transport":"NVMe","seq":"12"},
 {"model":"Kingston A400","path":"/dev/sda","size":240000000000,"reason":"","serial":"K91A-8642","transport":"SATA","seq":"3"},
 {"model":"Seven OS Live","path":"/dev/sdb","size":32000000000,"reason":"Mídia de instalação em uso","transport":"USB","seq":"4"},
 {"path":"invalido","seq":"2","reason":"","size":64000000000}
 ]})";

// A comparação só retorna o resultado. Nem o descritor nem os bytes vão para o log.
bool receivedPassphrase(const QVariantList &arguments)
{
    if (arguments.size() != 4) return false;
    const auto descriptor = arguments.at(3).value<QDBusUnixFileDescriptor>();
    if (!descriptor.isValid()) return false;
    const int fd = descriptor.fileDescriptor();
    struct stat info {};
    if (fstat(fd, &info) || !S_ISFIFO(info.st_mode) || !(fcntl(fd, F_GETFD) & FD_CLOEXEC)
        || fcntl(fd, F_SETFL, O_NONBLOCK) < 0) return false;
    char contents[129];
    const auto count = ::read(fd, contents, sizeof(contents));
    char extra;
    return count == sample.size() && QByteArrayView(contents, count) == sample
        && ::read(fd, &extra, 1) == 0;
}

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
    for (auto *ancestor = target->parentItem(); ancestor; ancestor = ancestor->parentItem()) {
        if (ancestor->clip() && !ancestor->contains(target->mapToItem(ancestor, target->boundingRect().center()))) {
            target->forceActiveFocus(Qt::TabFocusReason);
            QTest::qWait(35);
            break;
        }
    }
    QTest::mouseClick(window, Qt::LeftButton, {}, target->mapToScene(target->boundingRect().center()).toPoint());
    QTest::qWait(35);
    return true;
}

bool enterSample(QQuickWindow *window, const QString &name)
{
    if (!click(window, name)) return false;
    auto *field = item(window->contentItem(), name);
    if (!field || !field->hasActiveFocus() || field->property("length").toInt() != 0) return false;
    const auto *meta = field->metaObject();
    const auto mode = meta->property(meta->indexOfProperty("echoMode")).enumerator();
    if (field->property("echoMode").toInt() != mode.keyToValue("Password")
        || field->property("passwordMaskDelay").toInt() != 0) return false;
    for (const auto key : sample) QTest::keyClick(window, key);
    return field->property("length").toInt() == sample.size();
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
        auto result = QJsonDocument::fromJson(inventory).object();
        result["layout"] = advertisedLayout;
        if (!encryption.isNull()) result["encryption"] = encryption;
        reply(method, result);
        return;
    }
    if (method == "Start" || method == "StartEncrypted") {
        ++attempts;
        requested = method;
        submitted = arguments.mid(0, 3);
        delivered = receivedPassphrase(arguments);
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
    void init()
    {
        attempts = reboots = 0;
        delivered = false;
        submitted.clear();
        requested.clear();
        status = "idle";
        encryption = "luks2";
        advertisedLayout = "apfs";
    }

    void passwordPolicy()
    {
        Setup setup(false, QDBusConnection("unused"));
        QVERIFY(setup.validPassphrase(example));
        QVERIFY(setup.validPassphrase(example + QString(116, '~')));
        QVERIFY(setup.validPassphrase(example + "!"));
        QVERIFY(!setup.validPassphrase(example.mid(1)));
        QVERIFY(!setup.validPassphrase(example + QString(117, 'x')));
        QVERIFY(!setup.validPassphrase(QString(12, 'x')));
        QVERIFY(!setup.validPassphrase(QString(12, '1')));
        for (const auto c : {0, 10, 13, 32, 127, 231})
            QVERIFY(!setup.validPassphrase(example + QChar(c)));
    }

    void noDowngrade()
    {
        Setup setup(false, QDBusConnection("unused"));
        setup.connectInstaller();
        QVERIFY(setup.encrypted());
        for (const auto &value : {QString(), QString(""), QString("luks1")}) {
            encryption = value;
            setup.connectInstaller();
            QCOMPARE(setup.stage(), "failed");
            QVERIFY(setup.encrypted());
            QVERIFY(setup.error().contains("volume pessoal"));
            QVERIFY(!setup.error().contains(technicalNames));
            setup.choose(0);
            setup.review();
            setup.start("APAGAR", true, {}, {});
            QCOMPARE(attempts, 0);
        }
        encryption = "luks2";
        advertisedLayout = "ext4";
        setup.connectInstaller();
        QCOMPARE(setup.stage(), "failed");
        advertisedLayout = "apfs";
        setup.connectInstaller();
        QCOMPARE(setup.stage(), "select");
        QVERIFY(setup.encrypted());
    }

    void legacy()
    {
        encryption = QString();
        Setup setup(false, QDBusConnection("unused"));
        setup.connectInstaller();
        QVERIFY(!setup.encrypted());
        setup.choose(0);
        setup.review();
        setup.start("APAGAR", true, example, example);
        QCOMPARE(attempts, 0);
        setup.start("APAGAR", true, {}, {});
        QCOMPARE(attempts, 1);
        QCOMPARE(requested, "Start");
        QVERIFY(!delivered);
    }

    void protectedImageOnly()
    {
        advertisedLayout = "erofs";
        encryption = QString();
        Setup setup(false, QDBusConnection("unused"));
        setup.connectInstaller();
        QCOMPARE(setup.stage(), "failed");
        QVERIFY(setup.disks().isEmpty());
        QCOMPARE(attempts, 0);
    }

    void install()
    {
        advertisedLayout = "erofs";
        Setup setup(false, QDBusConnection("unused"));
        QQmlApplicationEngine engine;
        auto *window = show(engine, &setup);
        QVERIFY(window);
        setup.connectInstaller();
        QCOMPARE(setup.stage(), "select");
        QCOMPARE(setup.disks().size(), 3);
        auto *volume = item(window->contentItem(), "volumeLabel");
        QVERIFY(volume && volume->isVisible());
        QVERIFY(volume->property("text").toString().contains("Volume pessoal protegido"));
        QVERIFY(!volume->property("text").toString().contains(technicalNames));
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
        auto *notice = item(window->contentItem(), "bootRequirements");
        auto *title = item(window->contentItem(), "passphraseTitle");
        QVERIFY(notice && notice->isVisible() && title && title->isVisible());
        const QString requirements = notice->property("text").toString();
        QVERIFY(requirements.contains("UEFI"));
        QVERIFY(requirements.contains("Secure Boot ativo"));
        QVERIFY(requirements.contains("certificado Seven OS registrado"));
        QVERIFY(!requirements.contains(technicalNames));
        QCOMPARE(title->property("text").toString(), "Senha do volume pessoal");
        auto *hint = item(window->contentItem(), "passphraseHint");
        QVERIFY(hint && hint->isVisible());
        const QString help = hint->property("text").toString();
        QVERIFY(help.contains("teclado brasileiro ABNT2"));
        QVERIFY(help.contains("12 a 128") && help.contains("sem espaços nem acentos"));
        QVERIFY(!help.contains("americano") && !help.contains(technicalNames));
        setup.start("APAGAR ", true, example, example);
        setup.start("APAGAR", false, example, example);
        setup.start("APAGAR", true, {}, {});
        setup.start("APAGAR", true, example, example + "!");
        setup.start("APAGAR", true, example.mid(1), example.mid(1));
        setup.reboot();
        QCOMPARE(reboots, 0);
        QCOMPARE(attempts, 0);
        QVERIFY(click(window, "agree"));
        QVERIFY(click(window, "confirmation"));
        for (const auto key : QByteArray("APAGAR")) QTest::keyClick(window, key);
        QCOMPARE(window->property("word").toString(), "APAGAR");
        auto *button = item(window->contentItem(), "continue");
        QVERIFY(button && !button->isEnabled());
        QVERIFY(enterSample(window, "passphrase"));
        QVERIFY(!button->isEnabled());
        QVERIFY(enterSample(window, "repeated"));
        QVERIFY(button->isEnabled());
        QTest::keyClick(window, Qt::Key_Backspace);
        QVERIFY(!button->isEnabled());
        QTest::keyClick(window, sample.back());
        QVERIFY(button->isEnabled());
        QVERIFY(capture(window, "Seven-Confirmacao"));
        QVERIFY(click(window, "back"));
        QVERIFY(click(window, "continue"));
        QVERIFY(window->property("word").toString().isEmpty());
        QVERIFY(!window->property("acknowledged").toBool());
        QVERIFY(enterSample(window, "passphrase"));
        QVERIFY(enterSample(window, "repeated"));
        QVERIFY(click(window, "agree"));
        QVERIFY(click(window, "confirmation"));
        for (const auto key : QByteArray("APAGAR")) QTest::keyClick(window, key);
        QVERIFY(click(window, "continue"));
        QCOMPARE(setup.stage(), "verify");
        QCOMPARE(requested, "StartEncrypted");
        QVERIFY(delivered);
        QCOMPARE(submitted, QVariantList({"/dev/nvme0n1", "12", "INSTALL SEVEN TO /dev/nvme0n1"}));
        setup.start("APAGAR", true, example, example);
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
        auto *unlock = item(window->contentItem(), "unlockHint");
        QVERIFY(unlock && unlock->isVisible());
        const QString message = unlock->property("text").toString();
        QVERIFY(message.contains("teclado brasileiro ABNT2"));
        QVERIFY(!message.contains("americano") && !message.contains(technicalNames));
        QVERIFY(click(window, "continue"));
        QCOMPARE(reboots, 1);
        QVERIFY(capture(window, "Seven-Conclusao"));
    }

    void failureAndRetry()
    {
        Setup setup(false, QDBusConnection("unused"));
        QQmlApplicationEngine engine;
        auto *window = show(engine, &setup);
        QVERIFY(window);
        window->resize(760, 450);
        setup.connectInstaller();
        setup.choose(1);
        setup.review();
        QVERIFY(enterSample(window, "passphrase"));
        QVERIFY(enterSample(window, "repeated"));
        QVERIFY(click(window, "agree"));
        QVERIFY(click(window, "confirmation"));
        for (const auto key : QByteArray("APAGAR")) QTest::keyClick(window, key);
        QVERIFY(click(window, "continue"));
        QVERIFY(delivered);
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
