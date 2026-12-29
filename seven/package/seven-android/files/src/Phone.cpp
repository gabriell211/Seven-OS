#include "Phone.hpp"
#include "ApkInfo.hpp"

#include <QCryptographicHash>
#include <QFile>
#include <QFileInfo>
#include <QProcess>
#include <QRegularExpression>
#include <QSettings>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

namespace {
constexpr qint64 maxPackage = 2LL * 1024 * 1024 * 1024;
const QString servicesId = QStringLiteral("com.google.android.gms");
const QString reopen = QStringLiteral("Abra o APK pelo Arquivos para verificar o aplicativo novamente.");

bool launcherId(const QString &id)
{
    return id != servicesId && Device::validId(id);
}

// The digest identifies the exact APK approved by Guard. The Android token
// identifies the installed revision accepted by PackageManager. Neither a
// name in an old catalog nor a digest on its own authorizes a shortcut.
bool approved(const QSettings &catalog, const QString &id)
{
    static const QRegularExpression hash(R"(\A[0-9a-f]{64}\z)");
    const auto digest = catalog.value("installed/" + id).toString();
    const auto token = catalog.value("tokens/" + id).toString();
    return launcherId(id) && catalog.contains("apps/" + id)
        && hash.match(digest).hasMatch() && Device::validToken(token)
        && catalog.value("checked/" + id).toString() == digest + ":" + token;
}

QString scan(const QString &path)
{
    QProcess guard;
    guard.setStandardInputFile(QProcess::nullDevice());
    guard.setStandardOutputFile(QProcess::nullDevice());
    guard.setStandardErrorFile(QProcess::nullDevice());
    guard.start("/usr/bin/seven-scan", {"--check", path});
    if (guard.waitForStarted(5000) && guard.waitForFinished(120000)
        && guard.exitStatus() == QProcess::NormalExit) {
        if (guard.exitCode() == 0) return {};
        if (guard.exitCode() == 1) return "O Seven Guard bloqueou o APK.";
    }
    if (guard.state() != QProcess::NotRunning) {
        guard.kill();
        guard.waitForFinished();
    }
    return "O Seven Guard não conseguiu verificar o APK. Tente novamente.";
}

QString snapshot(const QString &path, const QString &destination, QString &digest,
                 const Phone::ScanProgress &progress)
{
    const QFileInfo input(path);
    if (!input.isAbsolute() || !path.endsWith(".apk", Qt::CaseInsensitive)
        || !input.isFile() || input.canonicalFilePath() != path)
        return "Escolha um arquivo APK local e legível.";
    const int fd = ::open(QFile::encodeName(path), O_RDONLY | O_NONBLOCK | O_CLOEXEC | O_NOFOLLOW);
    QFile source;
    if (fd < 0 || !source.open(fd, QIODevice::ReadOnly, QFileDevice::AutoCloseHandle)) {
        if (fd >= 0) ::close(fd);
        return "Não foi possível ler o APK.";
    }
    struct stat info{};
    if (::fstat(fd, &info) != 0 || !S_ISREG(info.st_mode) || info.st_size < 1)
        return "O APK está vazio ou não é um arquivo comum.";
    if (info.st_size > maxPackage) return "O APK ultrapassa o limite de 2 GiB por arquivo.";
    if ((info.st_uid != geteuid() && info.st_uid != 0) || (info.st_mode & (S_IWGRP | S_IWOTH)))
        return "Não foi possível confirmar a origem do arquivo. Confira o proprietário e as permissões do APK.";
    QFile target(destination);
    if (!target.open(QIODevice::WriteOnly | QIODevice::NewOnly))
        return "Não foi possível preparar uma cópia privada do APK.";
    QCryptographicHash hash(QCryptographicHash::Sha256);
    qint64 count = 0;
    int last = 0;
    while (!source.atEnd()) {
        const auto chunk = source.read(1024 * 1024);
        count += chunk.size();
        if (chunk.isEmpty() || count > info.st_size || target.write(chunk) != chunk.size())
            return "Não foi possível copiar o APK. Confira o arquivo e tente novamente.";
        hash.addData(chunk);
        const int copied = int(30 * count / info.st_size);
        if (copied < 30 && copied >= last + 5) {
            progress(copied);
            last = copied;
        }
    }
    struct stat after{};
    if (!target.flush() || count != info.st_size || ::fstat(fd, &after) != 0
        || info.st_ctim.tv_sec != after.st_ctim.tv_sec || info.st_ctim.tv_nsec != after.st_ctim.tv_nsec)
        return "O APK mudou durante a leitura.";
    target.close();
    digest = QString::fromLatin1(hash.result().toHex());
    progress(30);
    return {};
}
} // namespace

Phone::Phone(const QString &directory, Notify notify, ScanProgress progress)
    : m_directory(directory), m_notify(std::move(notify)), m_progress(std::move(progress))
{
    refreshApps();
}

void Phone::refreshApps() const
{
    const auto config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    QSettings menu(config + "/seven/android-apps.ini", QSettings::IniFormat);
    menu.remove("apps");
    if (!Device::ready()) return;
    QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
    catalog.beginGroup("apps");
    const auto ids = catalog.childKeys();
    catalog.endGroup();
    for (const auto &id : ids) {
        if (approved(catalog, id))
            menu.setValue("apps/" + id, catalog.value("apps/" + id).toString().left(80));
    }
}

QString Phone::openInstalled(const QString &id)
{
    QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
    if (!Device::ready() || !approved(catalog, id)) return reopen;
    return submit({id, {}, {}, catalog.value("tokens/" + id).toString(),
                   catalog.value("abis/" + id).toStringList()}, catalog.value("installed/" + id).toString());
}

QString Phone::openApk(const QString &path)
{
    m_progress(0);
    QTemporaryDir staging(m_directory + "/install-XXXXXX");
    if (!staging.isValid()) return "Não foi possível preparar uma pasta privada para o APK.";
    const auto copy = staging.filePath("package.apk");
    QString digest;
    if (const auto error = snapshot(path, copy, digest, m_progress); !error.isEmpty()) return error;
    // These are checkpoints of the whole APK verification. Seven Guard gives
    // a verdict, not a byte count, so there are no intermediate scan values.
    m_progress(35);
    if (const auto error = scan(copy); !error.isEmpty()) return error;
    m_progress(85);
    ApkInfo info;
    QString error;
    if (!inspectApk(copy, info, error)) return error;
    if (info.versionCode.isEmpty()) return "Não foi possível verificar a versão do APK.";
    if (info.minSdk > 33) return "Este aplicativo exige uma versão mais recente do Android.";
    const bool ready = Device::ready();
    if (!Device::nativeAbi(info.abis) && (!ready || !Device::armOnly(info.abis)))
        return "Este APK exige outra arquitetura. Escolha um APK x86, x86-64 ou universal.";
    m_progress(100);
    if (!ready) {
        m_notify("Preparando o Android pela primeira vez. O download de 1,04 GB pode demorar.");
        error = Device::prepare([](const QString &, int) {});
        if (!error.isEmpty()) return error;
    }
    QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
    if (approved(catalog, info.packageName) && catalog.value("installed/" + info.packageName).toString() == digest)
        return openInstalled(info.packageName);
    return submit({info.packageName, copy, info.versionCode, {}, info.abis}, digest);
}

QString Phone::submit(const Device::App &request, const QString &digest)
{
    const auto silent = [](const QString &, int) {};
    if (const auto error = Device::start(silent); !error.isEmpty()) return error;
    // First boot may have taken minutes. The replacement must still be the
    // same private file that was inspected before starting Android.
    if (!request.path.isEmpty()) {
        QFile file(request.path);
        QCryptographicHash hash(QCryptographicHash::Sha256);
        if (!file.open(QIODevice::ReadOnly) || !hash.addData(&file)
            || QString::fromLatin1(hash.result().toHex()) != digest)
            return "O APK mudou depois da verificação. Abra o arquivo novamente.";
    }
    const auto result = Device::open(request, silent);
    const auto &id = request.id;
    if (id == servicesId) {
        if (result.error.isEmpty()) m_notify(result.notice);
        return result.error;
    }
    if (result.missing || result.error.isEmpty()) {
        QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
        if (result.missing) {
            for (const auto group : {"apps/", "installed/", "tokens/", "checked/", "abis/"})
                catalog.remove(group + id);
        } else {
            catalog.setValue("apps/" + id, result.label.isEmpty() ? id : result.label);
            catalog.setValue("tokens/" + id, result.token);
            catalog.setValue("installed/" + id, digest);
            catalog.setValue("checked/" + id, digest + ":" + result.token);
            catalog.setValue("abis/" + id, request.abis);
        }
        catalog.sync();
        refreshApps();
    }
    return result.error;
}
