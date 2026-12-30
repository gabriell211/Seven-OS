#include <QLibraryInfo>
#include <QLocale>
#include <QTranslator>
#ifdef SEVEN_STEAM
#include "Steam.hpp"
#endif
#ifdef SEVEN_STORE
#include "Catalog.hpp"
#include "Transfer.hpp"
#endif
#include "FileModel.hpp"
#include "SystemInfo.hpp"

#include <QDebug>
#include <QDir>
#include <QFileInfo>
#include <QGuiApplication>
#include <QFont>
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

static bool useSharedMemory()
{
    // Without a working EGL Wayland bridge a virtual display can show the
    // compositor while clients wait forever for their first frame.
    if (!QGuiApplication::platformName().startsWith(QStringLiteral("wayland"))
        || qEnvironmentVariableIsSet("QT_QUICK_BACKEND")
        || qEnvironmentVariableIsSet("QSG_RHI_BACKEND")) {
        return false;
    }

    const QStringList softwareDrivers{
        QStringLiteral("virtio-pci"), QStringLiteral("virtio_gpu"),
        QStringLiteral("vboxvideo"), QStringLiteral("vmwgfx"),
        QStringLiteral("bochs-drm"), QStringLiteral("efi-framebuffer"),
        QStringLiteral("vesa-framebuffer")
    };
    const QDir drm(QStringLiteral("/sys/class/drm"));
    const auto cards = drm.entryList({QStringLiteral("card[0-9]*")}, QDir::Dirs);
    for (const QString &card : cards) {
        if (card.contains(QLatin1Char('-'))) continue; // connector
        const QFileInfo link(drm.filePath(card + QStringLiteral("/device/driver")));
        const QString driver = QFileInfo(link.symLinkTarget()).fileName();
        // DRM can expose the parent PCI transport or the GPU itself.
        if (softwareDrivers.contains(driver)) {
            return true;
        }
    }
    return false;
}

int main(int argc, char *argv[])
{
    QCoreApplication::setOrganizationName(QStringLiteral("Seven OS"));
    QCoreApplication::setApplicationName(QStringLiteral(SEVEN_APP_NAME));

    QGuiApplication app(argc, argv);
    // Load the system dictionaries for the native controls inside file dialogs.
    const auto translations = QLibraryInfo::path(QLibraryInfo::TranslationsPath);
    QTranslator controls, dialogs;
    if (controls.load(QLocale(), QStringLiteral("qtbase"), QStringLiteral("_"), translations))
        app.installTranslator(&controls);
    if (dialogs.load(QLocale(), QStringLiteral("qtdeclarative"), QStringLiteral("_"), translations))
        app.installTranslator(&dialogs);
    app.setFont(QFont(QStringLiteral("Cantarell")));
    if (useSharedMemory()) {
        QQuickWindow::setSceneGraphBackend(QStringLiteral("software"));
    } else {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    }

    SystemInfo system;
    FileModel files;
    if (app.applicationName() == QStringLiteral("seven-files")) {
        const QStringList arguments = app.arguments();
        if (arguments.contains(QStringLiteral("--folder"))
            && (arguments.size() != 3 || arguments.at(1) != QStringLiteral("--folder")
                || !files.openHomeFolder(arguments.at(2)))) {
            qWarning().noquote() << "Escolha uma pasta acessível dentro da sua pasta pessoal.";
            return EXIT_FAILURE;
        }
    }

#ifdef SEVEN_STEAM
    Steam steam;
#endif
#ifdef SEVEN_STORE
    Catalog catalog;
    Transfer transfer(catalog, steam);
    QObject::connect(&transfer, &Transfer::installed, &system, &SystemBridge::createStoreShortcut);
#endif
    QQmlApplicationEngine engine;
#ifdef SEVEN_STORE
    engine.rootContext()->setContextProperty(QStringLiteral("Catalog"), &catalog);
    engine.rootContext()->setContextProperty(QStringLiteral("Transfer"), &transfer);
#endif
#ifdef SEVEN_STEAM
    engine.rootContext()->setContextProperty(QStringLiteral("Steam"), &steam);
#endif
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
