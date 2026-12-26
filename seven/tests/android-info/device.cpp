#include "Device.hpp"

#include <QCoreApplication>
#include <QDebug>
#include <QFile>

#define CHECK(test) do { if (!(test)) { qCritical() << #test << __LINE__; return 1; } } while (false)

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    Device device{14555, 15037, true};
    const QString id = "org.example.notes";
    const QString apk = "/tmp/An app/package.apk";
    const auto silent = [](const QString &) {};
    const auto run = [&](QByteArray scenario, bool known = false, bool shortcut = false) {
        qputenv("DEVICE_TEST", scenario);
        return device.install(id, shortcut ? QString() : apk, known, silent);
    };
    CHECK(device.arguments("/run/seven/test.sock", false).contains("unix:/run/seven/test.sock,connections=1"));
    CHECK(device.arguments("/run/seven/test.sock", false).contains(
        "user,id=net0,hostfwd=tcp:127.0.0.1:14555-:5555"));
    const auto soft = Device{14555, 15037, false}.arguments("/run/seven/test.sock", false);
    CHECK(soft.contains("virtio-vga,xres=480,yres=854") && soft.contains("4096")
        && soft.contains("tcg") && soft.last().endsWith("DPI=213"));
    CHECK(!device.install("org.example.bad name", apk, false, silent).isEmpty());
    CHECK(!device.install(id, "/tmp/bad.apk", false, silent).isEmpty());
    CHECK(device.install({}, {}, false, silent).isEmpty());
    CHECK(run("fresh").isEmpty());
    CHECK(run("known", true).isEmpty());
    CHECK(run("shortcut", true, true).isEmpty());
    CHECK(run("gone", true, true).contains("reinstalá-lo"));
    CHECK(!run("failed-push").isEmpty());
    CHECK(run("wrong-abi").contains("arquitetura"));
    CHECK(run("signature").contains("assinatura"));
    CHECK(!run("unconfirmed").isEmpty());
    CHECK(!run("no-launcher").isEmpty());
    CHECK(!run("other-package").isEmpty() && !run("invalid-component").isEmpty());
    CHECK(!run("denied").isEmpty() && run("slow").isEmpty());
    QFile journal(qEnvironmentVariable("DEVICE_LOG"));
    CHECK(journal.open(QIODevice::ReadOnly));
    const auto commands = journal.readAll();
    CHECK(!commands.split('\n').contains("invalid"));
    CHECK(!commands.contains("failed-push install") && commands.contains("failed-push cleanup"));
    CHECK(commands.contains("signature cleanup") && commands.contains("fresh cleanup"));
    CHECK(commands.count("fresh install") == 1 && commands.count("fresh launch") == 1);
    CHECK(!commands.contains("known install") && commands.count("known launch") == 1);
    CHECK(!commands.contains("shortcut install") && commands.count("shortcut launch") == 1);
    CHECK(!commands.contains("gone install") && !commands.contains("gone launch"));
    CHECK(!commands.contains("unconfirmed launch") && !commands.contains("signature launch"));
    qInfo("Android device command, install, update, shortcut and error paths passed.");
}
