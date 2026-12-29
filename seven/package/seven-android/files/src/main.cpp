#include "Phone.hpp"

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDir>
#include <QFileInfo>
#include <QLockFile>
#include <QStandardPaths>
#include <cstdio>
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

// Only fixed, local messages. Do not relay package metadata, subprocess
// diagnostics or paths to other applications on the session bus.
void notify(const QString &message)
{
    std::fprintf(stderr, "%s\n", message.toUtf8().constData());
    auto signal = QDBusMessage::createSignal("/org/seven/Desktop", "org.seven.Desktop", "AndroidMessage");
    signal << message;
    QDBusConnection::sessionBus().send(signal);
}

void scanProgress(int percent)
{
    auto signal = QDBusMessage::createSignal("/org/seven/Desktop", "org.seven.Desktop", "AndroidScanProgress");
    signal << percent;
    QDBusConnection::sessionBus().send(signal);
}

int failed(const QString &message)
{
    notify(message);
    return EXIT_FAILURE;
}
}

int main(int argc, char **argv)
{
    ::umask(0077);
    if (argc == 1) return EXIT_SUCCESS;
    QCoreApplication app(argc, argv);
    app.setOrganizationName("Seven OS");
    app.setApplicationName("seven-android");
    const auto args = app.arguments();
    const bool launch = args.size() == 3 && args[1] == "--launch";
    if (geteuid() == 0 || geteuid() != getuid()) return failed("Abra o aplicativo na sua sessão do Seven OS.");
    if ((!launch && (args.size() != 2 || args.last().startsWith('-')))
        || (launch && !Device::validId(args.last())))
        return failed("Escolha um APK local ou um aplicativo instalado.");

    const auto dir = QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation);
    if (!privateDirectory(dir)) return failed("Não foi possível criar a pasta privada do Android.");
    QLockFile lock(dir + "/device.lock");
    lock.setStaleLockTime(0);
    if (!lock.tryLock()) return failed("O Android está ocupado. Aguarde e tente novamente.");

    Phone controller(dir, notify, scanProgress);
    const auto error = launch ? controller.openInstalled(args.last())
                              : controller.openApk(QFileInfo(args.last()).absoluteFilePath());
    if (!launch && !error.isEmpty()) scanProgress(-1);
    return error.isEmpty() ? EXIT_SUCCESS : failed(error);
}
