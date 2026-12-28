#include "SystemBridge.hpp"
#include "SevenPointer.hpp"
#include "SevenIconBridge.hpp"

#include <QDebug>
#include <QGuiApplication>
#include <QFont>
#include <QKeyEvent>
#include <QLibrary>
#include <QOpenGLContext>
#include <QOpenGLFunctions>
#include <QtWaylandCompositor/QWaylandCompositor>
#include <QtWaylandCompositor/QWaylandKeymap>
#include <QtWaylandCompositor/QWaylandSeat>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#if QT_CONFIG(egl) && __has_include(<EGL/egl.h>)
#include <EGL/egl.h>
#endif

// Release Super by itself to open Start. A chord such as Super+E must
// never open both the application and the menu.
class StartKey final : public QObject
{
public:
    using QObject::QObject;

    bool eventFilter(QObject *window, QEvent *event) override
    {
        if (event->type() == QEvent::FocusOut || event->type() == QEvent::MouseButtonPress)
            pending = false;
        if (event->type() == QEvent::ShortcutOverride || event->type() == QEvent::KeyPress
            || event->type() == QEvent::KeyRelease) {
            const auto *key = static_cast<QKeyEvent *>(event);
            if (key->key() != Qt::Key_Meta && key->key() != Qt::Key_Super_L && key->key() != Qt::Key_Super_R)
                pending = false;
            else if (!key->isAutoRepeat() && event->type() == QEvent::KeyPress)
                pending = !(key->modifiers() & (Qt::ControlModifier | Qt::AltModifier | Qt::ShiftModifier));
            else if (!key->isAutoRepeat() && event->type() == QEvent::KeyRelease && pending) {
                pending = false;
                QMetaObject::invokeMethod(window, "toggleStart", Qt::QueuedConnection);
            }
        }
        return false;
    }

private:
    bool pending = false;
};

// Query the actual context on the render thread. A virtio DRM device may
// expose either a CPU renderer or virgl. DRM identification alone cannot
// establish whether the compositor can import the client's EGL buffers.
static void detectGraphics()
{
    auto *context = QOpenGLContext::currentContext();
    if (!context) return;
    const auto renderer = QByteArray(reinterpret_cast<const char *>(
        context->functions()->glGetString(GL_RENDERER)));
    bool sharing = false;
#if QT_CONFIG(egl) && __has_include(<EGL/egl.h>)
    if (auto *egl = context->nativeInterface<QNativeInterface::QEGLContext>()) {
        auto query = reinterpret_cast<decltype(&eglQueryString)>(QLibrary::resolve("EGL", 1, "eglQueryString"));
        if (query && egl->display() != EGL_NO_DISPLAY) {
            const QByteArray extensions(query(egl->display(), EGL_EXTENSIONS));
            sharing = extensions.split(' ').contains("EGL_WL_bind_wayland_display");
        }
    }
#endif
    qInfo().noquote() << "SEVEN_RENDERER" << renderer << "EGL_WAYLAND" << sharing;
    if (sharing && renderer.toLower().contains("virgl"))
        QMetaObject::invokeMethod(qApp, [] { qApp->setProperty("sevenWaylandGpu", true); }, Qt::QueuedConnection);
}

int main(int argc, char *argv[])
{
    QCoreApplication::setOrganizationName(QStringLiteral("Seven OS"));
    QCoreApplication::setApplicationName(QStringLiteral("Seven Desktop"));

    const auto layout = SystemBridge::configureRegion();
    QCoreApplication::setAttribute(Qt::AA_CompressHighFrequencyEvents, false);
    QCoreApplication::setAttribute(Qt::AA_SynthesizeMouseForUnhandledTabletEvents, true);
    QGuiApplication app(argc, argv);
    app.setFont(QFont(QStringLiteral("Cantarell")));

    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);

    SystemBridge system(nullptr, SystemBridge::desktopSession());
    SevenIconBridge icons;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("SevenIcons"), &icons);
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

    icons.attach(compositor);
    if (compositor->defaultSeat() && compositor->defaultSeat()->keymap()) {
        auto *keymap = compositor->defaultSeat()->keymap();
        if (!layout.isEmpty()) keymap->setLayout(QString::fromLatin1(layout));
        QObject::connect(&system, &SystemBridge::keyboardLayoutChanged, keymap, &QWaylandKeymap::setLayout);
    }

    const auto windows = QGuiApplication::allWindows();
    for (auto *window : windows) {
        auto *output = qobject_cast<QQuickWindow *>(window);
        if (!output || output->objectName() != QStringLiteral("sevenCompositorWindow")) {
            continue;
        }
        output->installEventFilter(new StartKey(output));
        QObject::connect(output, &QQuickWindow::beforeRendering, output, detectGraphics,
                         Qt::ConnectionType(Qt::DirectConnection | Qt::SingleShotConnection));
        auto pointer = createSevenPointer(compositor, output);
        if (!pointer) {
            qCritical() << "Seven Desktop could not initialize the Wayland pointer protocols";
            return EXIT_FAILURE;
        }
        QObject::connect(output, &QQuickWindow::frameSwapped, &app, [compositor, output, &system]() {
            if (!compositor->isCreated() || !output->isVisible() || !output->isExposed()) {
                qCritical() << "Seven Desktop failed to expose a Wayland output";
                QCoreApplication::exit(EXIT_FAILURE);
                return;
            }
            qInfo() << "SEVEN_DESKTOP_FRAME_READY";
            system.startSetup();
        }, Qt::SingleShotConnection);
        return app.exec();
    }
    qCritical() << "Seven Desktop has no graphical output";
    return EXIT_FAILURE;
}
