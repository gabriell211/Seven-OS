#include <QLibraryInfo>
#include <QLocale>
#include <QTranslator>
#include "Phone.hpp"

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDir>
#include <QFont>
#include <QGuiApplication>
#include <QLocalServer>
#include <QLocalSocket>
#include <QLockFile>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QTimer>
#include <sys/stat.h>
#include <unistd.h>

namespace {
bool privateDirectory(const QString &path)
{
    struct stat info{};
    return !path.isEmpty() && QDir().mkpath(path)
        && ::lstat(QFile::encodeName(path), &info) == 0 && S_ISDIR(info.st_mode)
        && info.st_uid == geteuid() && ::chmod(QFile::encodeName(path), 0700) == 0;
}
}

int main(int argc, char **argv)
{
    ::umask(0077);
    QGuiApplication::setOrganizationName("Seven OS");
    QGuiApplication::setApplicationName("seven-android");
    QGuiApplication app(argc, argv);
    // Load the system dictionaries for the native controls inside file dialogs.
    const auto translations = QLibraryInfo::path(QLibraryInfo::TranslationsPath);
    QTranslator controls, dialogs;
    if (controls.load(QLocale(), QStringLiteral("qtbase"), QStringLiteral("_"), translations))
        app.installTranslator(&controls);
    if (dialogs.load(QLocale(), QStringLiteral("qtdeclarative"), QStringLiteral("_"), translations))
        app.installTranslator(&dialogs);
    const auto args = app.arguments();
    const bool launch = args.size() == 3 && args.at(1) == "--launch" && Device::validId(args.last());
    if ((!launch && args.size() > 2) || geteuid() == 0) return EXIT_FAILURE;
    app.setFont(QFont("Cantarell"));
    app.setApplicationDisplayName("Seven Android");
    app.setDesktopFileName("seven-android");
    const auto base = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    const auto runtime = base + "/seven-android";
    const auto dir = QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation);
    if (base.isEmpty() || !privateDirectory(runtime) || !privateDirectory(dir)) {
        qCritical("Não foi possível criar a sessão privada do Android.");
        return EXIT_FAILURE;
    }
    const QString request = launch ? "android:" + args.last()
        : args.size() == 2 ? QFileInfo(args.at(1)).absoluteFilePath() : QString();
    QLockFile lock(dir + "/device.lock");
    lock.setStaleLockTime(0);
    const auto endpoint = runtime + "/open.sock";
    if (!lock.tryLock()) {
        // Route all open requests through the same installer.
        for (int i = 0; i < 20; ++i) {
            QLocalSocket client;
            client.connectToServer(endpoint);
            if (client.waitForConnected(100)) {
                client.write(request.toUtf8().toBase64() + '\n');
                return client.waitForBytesWritten(2000) ? EXIT_SUCCESS : EXIT_FAILURE;
            }
            QThread::msleep(60);
        }
        return EXIT_FAILURE;
    }
    QLocalServer server;
    server.setSocketOptions(QLocalServer::UserAccessOption);
    QLocalServer::removeServer(endpoint);
    if (!server.listen(endpoint)) {
        qCritical() << server.errorString();
        return EXIT_FAILURE;
    }
    Phone controller(dir);
    const auto open = [&controller](const QString &value) {
        if (value.startsWith("android:")) controller.openInstalled(value.mid(8));
        else if (!value.isEmpty()) controller.review(QUrl::fromLocalFile(value));
    };
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("Phone", &controller);
    engine.load(QUrl("qrc:/seven/Android.qml"));
    if (engine.rootObjects().isEmpty()) return EXIT_FAILURE;
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    if (!window) return EXIT_FAILURE;
    QObject::connect(&server, &QLocalServer::newConnection, window, [&] {
        while (auto *client = server.nextPendingConnection()) {
            client->setReadBufferSize(16384);
            QTimer::singleShot(4000, client, &QObject::deleteLater);
            const auto read = [client, &open, window] {
                if (!client->canReadLine()) return;
                const auto bytes = client->readLine().trimmed();
                client->disconnectFromServer();
                const auto path = QString::fromUtf8(QByteArray::fromBase64(bytes, QByteArray::AbortOnBase64DecodingErrors));
                open(path);
                if (window->visibility() == QWindow::Minimized) window->showNormal();
                QDBusConnection::sessionBus().send(QDBusMessage::createSignal(
                    "/org/seven/Desktop", "org.seven.Desktop", "AndroidRequested"));
                window->requestActivate();
            };
            QObject::connect(client, &QLocalSocket::readyRead, window, read);
            read();
        }
    });
    open(request);
    return app.exec();
}
