#include "Setup.hpp"
#include <QDebug>
#include <QDir>
#include <QFile>
#include <QFont>
#include <QGuiApplication>
#include <QLockFile>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QStandardPaths>

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    app.setDesktopFileName("os.seven.setup");
    app.setApplicationName("seven-setup");
    app.setFont(QFont("Cantarell"));
    const auto arguments = app.arguments();
    const bool welcome = arguments.size() == 2 && arguments.at(1) == "--welcome";
    const bool install = arguments.size() == 2 && arguments.at(1) == "--install";
    QFile cmdline("/proc/cmdline");
    if (!cmdline.open(QIODevice::ReadOnly)) return 1;
    const auto flags = cmdline.readAll().simplified().split(' ');
    if (flags.contains("seven.recovery=1") || (!welcome && !install)
        || install != flags.contains("seven.live=1")
        || (welcome && !QFile::exists("/var/lib/seven/first-boot"))) return 2;
    const auto runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (runtime.isEmpty()) return 1;
    QLockFile lock(QDir(runtime).filePath("seven-setup.lock"));
    if (!lock.tryLock(0)) return 0;
    if (!qEnvironmentVariableIsSet("QSG_RHI_BACKEND"))
        QQuickWindow::setSceneGraphBackend("software");
    Setup setup(welcome, QDBusConnection::systemBus());
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("Setup", &setup);
    engine.load(QUrl("qrc:/setup/Main.qml"));
    if (engine.rootObjects().isEmpty()) return 1;
    if (!welcome) setup.connectInstaller();
    return app.exec();
}
