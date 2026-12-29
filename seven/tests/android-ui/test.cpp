#include "Phone.hpp"

#include <QCryptographicHash>
#include <QDir>
#include <QFont>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickItem>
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
    CHECK(app.arguments().size() == 4);
    const auto apk = app.arguments().at(1);
    QTemporaryDir storage;
    CHECK(storage.isValid());
    const QDir dir(storage.path());
    Phone phone(storage.path());
    QQmlApplicationEngine engine;
    bool warning = false;
    QObject::connect(&engine, &QQmlEngine::warnings, &app, [&](const auto &) { warning = true; });
    engine.rootContext()->setContextProperty("Phone", &phone);
    engine.load(QUrl("qrc:/seven/Android.qml"));
    CHECK(engine.rootObjects().size() == 1);
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    CHECK(window && QTest::qWaitForWindowExposed(window));
    CHECK(!QImage(":/seven/icons/seven-android.svg").isNull());
    auto *root = window->contentItem();
    const auto home = [&] {
        return phone.state() == "home" && !phone.busy() && phone.package().isEmpty()
            && visibleText(root, "Escolher APK") && dir.entryList({"install-*"}, QDir::Dirs).isEmpty();
    };
    CHECK(home());
    CHECK(visibleText(root, "Primeiro uso") || visibleText(root, "Android pronto"));
    frame(window, "home");

    // The optional service has its own file chooser. Expanding the panel
    // must never initiate a download, prepare a ROM or submit an APK.
    CHECK(!visibleText(root, "Abrir Uptodown"));
    press(window, "Google Play Services    +");
    CHECK(QTest::qWaitFor([&] {
        auto *choice = visibleText(root, "Selecionar APK");
        return choice && choice->height() >= 40 && choice->width() > 100 && onScreen(choice)
               && choice->mapRectToScene(choice->boundingRect()).bottom() <= window->height() - 88;
    }));
    CHECK(visibleText(root, "Abrir Uptodown") && visibleText(root, "Versão para PC") && home());
    frame(window, "services");
    press(window, "Google Play Services    −");
    CHECK(!visibleText(root, "Selecionar APK") && home());
    phone.reviewServices(QUrl::fromLocalFile(apk));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "error" && !phone.busy(); }));
    CHECK(phone.message().contains("com.google.android.gms") && phone.package().isEmpty());
    press(window, "Voltar");
    CHECK(QTest::qWaitFor(home));

    // Cancel while the temporary APK snapshot is being inspected. A queued
    // worker completion must never reopen the review or leave a private copy.
    phone.review(QUrl::fromLocalFile(apk));
    CHECK(phone.busy());
    phone.dismiss();
    CHECK(QTest::qWaitFor(home));

    phone.review(QUrl::fromLocalFile(apk));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "review" && !phone.busy(); }));
    const auto details = phone.package();
    CHECK(details.value("minSdk").toInt() == 33 && !details.value("newerAndroid").toBool());
    CHECK(details.value("id") == "org.exemplo.calculadora");
    CHECK(details.value("version") == "1.2.3" && details.value("architecture") == "x86_64");
    CHECK(!details.value("foreign").toBool() && !details.value("known").toBool());
    QFile file(apk);
    CHECK(file.open(QIODevice::ReadOnly));
    CHECK(details.value("digest").toByteArray() == QCryptographicHash::hash(file.readAll(), QCryptographicHash::Sha256).toHex());
    CHECK(visibleText(root, "Calculadora.apk") && visibleText(root, "org.exemplo.calculadora"));
    const auto installLabel = phone.ready() ? "Instalar e abrir" : "Preparar e instalar";
    auto *install = visibleText(root, installLabel);
    CHECK(install && install->isEnabled() && visibleText(root, "Cancelar"));
    frame(window, "review");
    const auto original = window->size();
    window->resize(490, 370);
    CHECK(QTest::qWaitFor([&] { return root->size() == QSize(490, 370); }));
    frame(window, "compact");
    auto *cancel = visibleText(root, "Cancelar");
    CHECK(cancel && onScreen(cancel) && onScreen(install));
    press(window, "Cancelar");
    CHECK(QTest::qWaitFor(home));
    window->resize(original);
    CHECK(QTest::qWaitFor([&] { return root->size() == original; }));

    phone.review(QUrl::fromLocalFile(app.arguments().at(2)));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "review" && !phone.busy(); }));
    CHECK(phone.package().value("foreign").toBool());
    if (phone.ready()) {
        CHECK(visibleText(root, "Verificar suporte a ARM?"));
        CHECK(visibleText(root, "Verificar suporte") && install->isEnabled());
        frame(window, "check-arm");
    } else {
        CHECK(visibleText(root, "Aplicativo incompatível"));
        CHECK(!install->isEnabled());
        frame(window, "incompatible");
    }
    QTest::keyClick(window, Qt::Key_Escape);
    CHECK(QTest::qWaitFor(home));

    phone.review(QUrl::fromLocalFile(app.arguments().at(3)));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "review" && !phone.busy(); }));
    CHECK(phone.package().value("minSdk").toInt() == 34);
    CHECK(phone.package().value("newerAndroid").toBool() && !phone.package().value("foreign").toBool());
    CHECK(!install->isEnabled() && visibleText(root, "Aplicativo incompatível"));
    CHECK(visibleText(root, "Este aplicativo exige uma versão mais recente do Android."));
    phone.accept();
    CHECK(!phone.busy() && phone.state() == "review");
    frame(window, "newer");
    press(window, "Cancelar");
    CHECK(QTest::qWaitFor(home));

    QTemporaryFile broken(QDir::tempPath() + "/invalido-XXXXXX.apk");
    CHECK(broken.open());
    CHECK(broken.write("PK\x03\x04", 4) == 4);
    broken.close();
    phone.review(QUrl::fromLocalFile(broken.fileName()));
    CHECK(QTest::qWaitFor([&] { return phone.state() == "error" && !phone.busy(); }));
    CHECK(!phone.message().isEmpty() && visibleText(root, phone.message()));
    CHECK(!visibleText(root, installLabel) && phone.package().isEmpty());
    frame(window, "error");
    press(window, "Voltar");
    CHECK(QTest::qWaitFor(home));
    CHECK(Device::validId("com.example.notes"));
    CHECK(!Device::validId("com.example.notes\n") && !Device::validId("com.example notes")
          && !Device::validId("example") && !Device::validId("com.example&"));
    phone.openInstalled("com.example.notes");
    CHECK(phone.state() == "error" && !phone.busy());
    phone.dismiss();
    CHECK(home());
    CHECK(!warning);
    qInfo("Seven Android opening, review, architecture checks, cancellation and error handling passed.");
}
