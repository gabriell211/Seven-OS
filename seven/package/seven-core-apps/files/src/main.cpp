#include "FileModel.hpp"
#include "SystemInfo.hpp"

#include <QDebug>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QUrl>

#ifndef SEVEN_APP_NAME
#define SEVEN_APP_NAME "seven-app"
#endif

#ifndef SEVEN_QML_URL
#define SEVEN_QML_URL "qrc:/seven/Settings.qml"
#endif

int main(int argc, char *argv[])
{
    QCoreApplication::setOrganizationName(QStringLiteral("Seven OS"));
    QCoreApplication::setApplicationName(QStringLiteral(SEVEN_APP_NAME));

    QGuiApplication app(argc, argv);
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);

    SystemInfo system;
    FileModel files;

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("SevenSystem"), &system);
    engine.rootContext()->setContextProperty(QStringLiteral("SevenFiles"), &files);

    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(EXIT_FAILURE); },
        Qt::QueuedConnection
    );

    engine.load(QUrl(QStringLiteral(SEVEN_QML_URL)));
    const auto roots = engine.rootObjects();
    auto *window = roots.isEmpty() ? nullptr : qobject_cast<QQuickWindow *>(roots.constFirst());
    if (!window) {
        qCritical() << "Could not load Seven application window";
        return EXIT_FAILURE;
    }
    QObject::connect(window, &QQuickWindow::frameSwapped, &app, [window]() {
        if (window->isVisible() && window->isExposed()) {
            qInfo().noquote() << "SEVEN_APP_FRAME_READY" << QCoreApplication::applicationName();
        }
    }, Qt::SingleShotConnection);
    return app.exec();
}
