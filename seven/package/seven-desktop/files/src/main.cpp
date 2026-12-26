#include "SystemBridge.hpp"

#include <QDebug>
#include <QGuiApplication>
#include <QtWaylandCompositor/QWaylandCompositor>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>

int main(int argc, char *argv[])
{
    QCoreApplication::setOrganizationName(QStringLiteral("Seven OS"));
    QCoreApplication::setApplicationName(QStringLiteral("Seven Desktop"));

    QGuiApplication app(argc, argv);

    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);

    SystemBridge system;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("SevenSystem"), &system);

    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(EXIT_FAILURE); },
        Qt::QueuedConnection
    );

    engine.loadFromModule(QStringLiteral("Seven.Desktop"), QStringLiteral("Main"));

    if (engine.rootObjects().isEmpty()) {
        return EXIT_FAILURE;
    }
    auto *compositor = qobject_cast<QWaylandCompositor *>(engine.rootObjects().constFirst());
    if (!compositor) {
        qCritical() << "Seven Desktop could not create the Wayland compositor";
        return EXIT_FAILURE;
    }

    const auto windows = QGuiApplication::allWindows();
    for (auto *window : windows) {
        auto *output = qobject_cast<QQuickWindow *>(window);
        if (!output || output->objectName() != QStringLiteral("sevenCompositorWindow")) {
            continue;
        }
        QObject::connect(output, &QQuickWindow::frameSwapped, &app, [compositor, output]() {
            if (!compositor->isCreated() || !output->isVisible() || !output->isExposed()) {
                qCritical() << "Seven Desktop failed to expose a Wayland output";
                QCoreApplication::exit(EXIT_FAILURE);
                return;
            }
            qInfo() << "SEVEN_DESKTOP_FRAME_READY";
        }, Qt::SingleShotConnection);
        return app.exec();
    }
    qCritical() << "Seven Desktop has no graphical output";
    return EXIT_FAILURE;
}
