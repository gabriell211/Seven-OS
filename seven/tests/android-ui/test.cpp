#include "Phone.hpp"
#include "PhoneScreen.hpp"

#include <QCryptographicHash>
#include <QDir>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QTemporaryFile>
#include <QTest>

#define CHECK(condition) do { if (!(condition)) qFatal("Android UI test failed at line %d: %s", __LINE__, #condition); } while (false)

namespace {
QQuickItem *visibleText(QQuickItem *item, const QString &text)
{
    if (!item->isVisible()) return nullptr;
    if (item->property("text").toString() == text) return item;
    for (auto *child : item->childItems()) {
        if (auto *found = visibleText(child, text)) return found;
    }
    return nullptr;
}

void press(QQuickWindow *window, const QString &label)
{
    auto *button = visibleText(window->contentItem(), label);
    CHECK(button && button->isEnabled() && button->metaObject()->indexOfSignal("clicked()") >= 0);
    button->forceActiveFocus(Qt::TabFocusReason);
    CHECK(button->hasActiveFocus());
    QTest::keyClick(window, Qt::Key_Space);
}

void frame(QQuickWindow *window, const QString &name)
{
    const auto image = window->grabWindow();
    CHECK(!image.isNull() && image.width() >= 490 && image.height() >= 370);
    const QString shots = qEnvironmentVariable("SEVEN_ANDROID_SHOTS");
    if (!shots.isEmpty()) {
        CHECK(QDir().mkpath(shots));
        CHECK(image.save(QDir(shots).filePath(name + ".png")));
    }
}

bool onScreen(QQuickItem *item)
{
    const QRectF bounds(QPointF(0, 0), item->window()->size());
    return bounds.contains(item->mapRectToScene(item->boundingRect()));
}
} // namespace

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    app.setOrganizationName("Seven OS");
    app.setApplicationName("seven-android-test");
    app.setFont(QFont("Cantarell"));
    CHECK(app.arguments().size() == 2);
    const auto apk = app.arguments().at(1);
    QTemporaryDir storage;
    CHECK(storage.isValid());
    const QDir dir(storage.path());
    Phone phone(storage.path(), qEnvironmentVariable("XDG_RUNTIME_DIR"));
    qmlRegisterType<PhoneScreen>("Seven.Android", 1, 0, "PhoneScreen");
    QQmlApplicationEngine engine;
    bool warning = false;
    QObject::connect(&engine, &QQmlEngine::warnings, &app, [&](const auto &) { warning = true; });
    engine.rootContext()->setContextProperty("Phone", &phone);
    engine.load(QUrl("qrc:/seven/Android.qml"));
    CHECK(engine.rootObjects().size() == 1);
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    CHECK(window && QTest::qWaitForWindowExposed(window));
    auto *screen = window->findChild<PhoneScreen *>();
    CHECK(screen && !screen->connected() && !phone.running() && !phone.ready());
    CHECK(!QImage(":/seven/icons/seven-android.svg").isNull());
    auto *root = window->contentItem();
    const auto home = [&] {
        return phone.state() == "home" && !phone.busy() && phone.package().isEmpty()
            && visibleText(root, "Escolher APK") && dir.isEmpty();
    };
    CHECK(home());
    frame(window, "home");

    // Cancel while the temporary APK snapshot is being inspected. A queued
    // worker completion must never reopen the review or leave a private copy.
    phone.review(QUrl::fromLocalFile(apk));
    CHECK(phone.busy());
    phone.dismiss();
    CHECK(QTest::qWaitFor(home));

    phone.review(QUrl::fromLocalFile(apk));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "review" && !phone.busy(); }));
    const auto details = phone.package();
    CHECK(details.value("id") == "org.exemplo.calculadora");
    CHECK(details.value("version") == "1.2.3" && details.value("architecture") == "x86_64");
    CHECK(!details.value("foreign").toBool() && !details.value("known").toBool());
    QFile file(apk);
    CHECK(file.open(QIODevice::ReadOnly));
    CHECK(details.value("digest").toByteArray() == QCryptographicHash::hash(file.readAll(), QCryptographicHash::Sha256).toHex());
    CHECK(visibleText(root, "Calculadora.apk") && visibleText(root, "org.exemplo.calculadora"));
    CHECK(visibleText(root, "Baixar e instalar") && visibleText(root, "Cancelar"));
    frame(window, "review");
    const auto original = window->size();
    window->resize(490, 370);
    CHECK(QTest::qWaitFor([&] { return root->size() == QSize(490, 370); }));
    frame(window, "compact");
    auto *cancel = visibleText(root, "Cancelar");
    CHECK(cancel);
    if (!onScreen(cancel)) {
        auto *scroll = cancel->parentItem();
        while (scroll && !scroll->property("contentY").isValid()) scroll = scroll->parentItem();
        CHECK(scroll);
        const auto bottom = scroll->property("contentHeight").toReal() - scroll->height();
        CHECK(bottom > 0 && scroll->setProperty("contentY", bottom));
        CHECK(QTest::qWaitFor([&] { return onScreen(cancel); }));
    }
    frame(window, "compact-actions");
    press(window, "Cancelar");
    CHECK(QTest::qWaitFor(home));
    window->resize(original);
    CHECK(QTest::qWaitFor([&] { return root->size() == original; }));

    QTemporaryFile broken(QDir::tempPath() + "/invalido-XXXXXX.apk");
    CHECK(broken.open());
    CHECK(broken.write("PK\x03\x04", 4) == 4);
    broken.close();
    phone.review(QUrl::fromLocalFile(broken.fileName()));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "error" && !phone.busy(); }));
    CHECK(!phone.message().isEmpty() && visibleText(root, phone.message()));
    CHECK(!visibleText(root, "Baixar e instalar") && phone.package().isEmpty());
    frame(window, "error");
    press(window, "Voltar");
    CHECK(QTest::qWaitFor(home));
    CHECK(Device::validId("com.example.notes"));
    CHECK(!Device::validId("com.example.notes\n") && !Device::validId("com.example notes")
          && !Device::validId("example") && !Device::validId("com.example&"));
    phone.openInstalled("com.example.notes");
    CHECK(phone.state() == "error" && !phone.running());
    phone.dismiss();
    CHECK(home());
    QTemporaryDir volume;
    CHECK(volume.isValid());
    const QString originalLocation = phone.storage();
    phone.selectStorage(QUrl("https://example.org/path"));
    CHECK(phone.storage() == originalLocation);
    phone.selectStorage(QUrl::fromLocalFile(volume.path()));
    CHECK(phone.storage() == volume.filePath(".seven-android"));
    CHECK(QFileInfo(phone.storage()).isDir() && !phone.ready());
    Phone reopened(storage.path(), qEnvironmentVariable("XDG_RUNTIME_DIR"));
    CHECK(reopened.storage() == phone.storage());
    CHECK(!warning && !phone.running() && !phone.ready() && !screen->connected());
    qInfo("Seven Android opening, APK review, cancellation, cleanup and invalid file handling passed.");
}
