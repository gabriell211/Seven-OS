#include "Phone.hpp"
#include "ApkInfo.hpp"

#include <QCryptographicHash>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QLocale>
#include <QSettings>
#include <QProcess>
#include <QStandardPaths>
#include <fcntl.h>
#include <sys/stat.h>
#include <linux/magic.h>
#include <sys/vfs.h>
#include <unistd.h>

namespace {
constexpr qint64 maxPackage = 2LL * 1024 * 1024 * 1024;
const QString servicesId = QStringLiteral("com.google.android.gms");

// The service can be installed from an APK, but legacy catalog entries
// must never turn it into a launcher or bypass the package review.
bool launcherId(const QString &id)
{
    return id != servicesId && Device::validId(id);
}

// This runs on the APK reader thread, before parsing the private copy that
// will be submitted to Android. Keep Cancel responsive during a database load.
int checkApk(const QString &path)
{
    QProcess scan;
    scan.setStandardOutputFile(QProcess::nullDevice());
    scan.setStandardErrorFile(QProcess::nullDevice());
    scan.start("/usr/bin/seven-scan", {"--check", path});
    if (!scan.waitForStarted(5000)) return 2;
    scan.closeWriteChannel();
    QElapsedTimer elapsed;
    elapsed.start();
    while (!scan.waitForFinished(200)) {
        if (scan.state() == QProcess::NotRunning) break;
        if (elapsed.hasExpired(180000) || QThread::currentThread()->isInterruptionRequested()) {
            scan.kill();
            scan.waitForFinished();
            return 2;
        }
    }
    return scan.exitStatus() == QProcess::NormalExit ? scan.exitCode() : 2;
}

QString snapshot(const QString &path, const QString &destination, QVariantMap &details)
{
    const QFileInfo input(path);
    const auto canonical = input.canonicalFilePath();
    if (!input.isAbsolute() || !input.isFile() || !input.isReadable()
        || !path.endsWith(".apk", Qt::CaseInsensitive) || !canonical.endsWith(".apk", Qt::CaseInsensitive))
        return "Escolha um arquivo APK local e legível.";
    const int fd = ::open(QFile::encodeName(canonical), O_RDONLY | O_NONBLOCK | O_CLOEXEC | O_NOFOLLOW);
    QFile source;
    if (fd < 0 || !source.open(fd, QIODevice::ReadOnly, QFileDevice::AutoCloseHandle)) {
        if (fd >= 0) ::close(fd);
        return "Não foi possível ler o APK.";
    }
    struct stat stat{};
    if (::fstat(fd, &stat) != 0 || !S_ISREG(stat.st_mode) || stat.st_size < 1 || stat.st_size > maxPackage)
        return "O APK está vazio, não é um arquivo comum ou ultrapassa 2 GiB.";
    QFile target(destination);
    if (!target.open(QIODevice::WriteOnly | QIODevice::NewOnly))
        return "Não foi possível preparar uma cópia privada do APK.";
    QCryptographicHash hash(QCryptographicHash::Sha256);
    qint64 count = 0;
    while (!source.atEnd()) {
        if (QThread::currentThread()->isInterruptionRequested()) return "Leitura cancelada.";
        auto chunk = source.read(1024 * 1024);
        count += chunk.size();
        if (chunk.isEmpty() || count > maxPackage || target.write(chunk) != chunk.size())
            return "Falha ao copiar o APK. Confira o arquivo e o espaço em disco.";
        hash.addData(chunk);
    }
    if (!target.flush() || count != stat.st_size) return "O APK mudou durante a leitura.";
    target.close();

    const QFileInfo scanner("/usr/bin/seven-scan");
    const int verdict = scanner.exists() || scanner.isSymLink() ? checkApk(destination) : 0;
    if (verdict == 1)
        return "O Seven Guard bloqueou o APK. O aplicativo não foi instalado.";
    if (QThread::currentThread()->isInterruptionRequested()) return "Verificação cancelada.";
    ApkInfo info;
    QString error;
    if (!inspectApk(destination, info, error)) return error;
    const QString digest = QString::fromLatin1(hash.result().toHex());
    const auto version = info.versionName.isEmpty() ? info.versionCode : info.versionName;
    details = {{"name", input.fileName()}, {"id", info.packageName}, {"version", version}, {"versionCode", info.versionCode},
               {"minSdk", info.minSdk}, {"newerAndroid", info.minSdk > 33}, {"unverified", verdict != 0},
               {"size", QLocale(QLocale::Portuguese, QLocale::Brazil).formattedDataSize(info.size)},
               {"digest", digest}, {"architecture", info.abis.isEmpty() ? "Sem bibliotecas nativas" : info.abis.join(", ")},
               {"abis", info.abis}, {"armOnly", Device::armOnly(info.abis)},
               {"foreign", !Device::nativeAbi(info.abis)}};
    return {};
}
} // namespace

Phone::Phone(QString directory)
    : m_directory(std::move(directory)), m_ready(Device::ready())
{
    refreshApps();
}

Phone::~Phone()
{
    if (m_worker) {
        m_worker->requestInterruption();
        m_worker->wait();
    }
}

void Phone::show(QString state, QString message, int percent)
{
    m_state = std::move(state);
    m_message = std::move(message);
    m_percent = percent;
    emit changed();
}

void Phone::progress(const QString &message, int percent)
{
    QMetaObject::invokeMethod(this, [this, message, percent] {
        if (m_worker && !m_cancelled) show(m_state, message, percent);
    }, Qt::QueuedConnection);
}

void Phone::run(std::function<QString()> job, std::function<void()> done)
{
    auto error = std::make_shared<QString>();
    m_cancelled = false;
    m_worker = QThread::create([job = std::move(job), error] { *error = job(); });
    m_worker->setParent(this);
    connect(m_worker, &QThread::finished, this, [this, done = std::move(done), error] {
        m_worker->deleteLater();
        m_worker = nullptr;
        if (m_cancelled) {
            forget();
            show("home");
            return;
        }
        if (!error->isEmpty()) { forget(); show("error", *error); }
        else done();
    });
    m_worker->start();
}

void Phone::forget()
{
    m_staging.reset();
    m_package.clear();
}

void Phone::refreshApps()
{
    const auto config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    QSettings menu(config + "/seven/android-apps.ini", QSettings::IniFormat);
    menu.remove("apps");
    if (!m_ready) return;
    QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
    catalog.beginGroup("apps");
    for (const QString &id : catalog.childKeys()) {
        if (launcherId(id)) menu.setValue("apps/" + id, catalog.value(id).toString().left(80));
    }
}

void Phone::openInstalled(const QString &id)
{
    if (busy() || m_state == "review") {
        emit notify("Conclua a operação atual antes de abrir outro aplicativo.");
        return;
    }
    forget();
    QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
    if (!m_ready || !launcherId(id) || !catalog.contains("apps/" + id)) {
        show("error", "O aplicativo não está disponível. Abra o APK para reinstalá-lo.");
        return;
    }
    m_package = {{"id", id}, {"name", catalog.value("apps/" + id)}, {"known", true}};
    launch();
}

void Phone::servicesPage(bool pc)
{
    if (busy() || m_state != "home") return;
    const QString url = pc
        ? "https://www.apkmirror.com/apk/google-inc/google-play-services/google-play-services-26-50-32-release/"
          "google-play-services-26-50-32-190800-1050155859-android-apk-download/"
        : "https://google-play-services.br.uptodown.com/android/download";
    if (!QProcess::startDetached("/usr/bin/xdg-open", {url}))
        emit notify("Não foi possível abrir o navegador.");
}

void Phone::reviewServices(const QUrl &url)
{
    reviewLocal(url, true);
}

void Phone::review(const QUrl &url)
{
    reviewLocal(url, false);
}

void Phone::reviewLocal(const QUrl &url, bool services)
{
    if (busy() || m_state == "review") {
        emit notify("Conclua a operação atual antes de abrir outro APK.");
        return;
    }
    forget();
    if (!url.isLocalFile() || !url.host().isEmpty()) {
        show("error", "Escolha um APK local.");
        return;
    }
    m_staging = std::make_unique<QTemporaryDir>(m_directory + "/install-XXXXXX");
    if (!m_staging->isValid()) {
        show("error", "Não foi possível criar uma pasta privada para o APK.");
        return;
    }
    const auto path = m_staging->filePath("package.apk");
    auto details = std::make_shared<QVariantMap>();
    show("busy", QFileInfo::exists("/usr/bin/seven-scan") ? "Lendo o APK e verificando com o Seven Guard…"
                                                          : "Lendo o pacote Android…");
    run([url, path, details] { return snapshot(url.toLocalFile(), path, *details); },
        [this, details, services] {
        const auto id = details->value("id").toString();
        if (services && id != servicesId) {
            forget();
            show("error", "Este arquivo não contém o pacote com.google.android.gms.");
            return;
        }
        m_package = *details;
        const auto key = "installed/" + id;
        QSettings catalog(m_directory + "/native-apps.ini", QSettings::IniFormat);
        const bool known = m_ready && launcherId(id) && catalog.value(key) == m_package.value("digest");
        m_package["known"] = known;
        if (known && !m_package.value("unverified").toBool()
            && !m_package.value("newerAndroid").toBool() && !m_package.value("foreign").toBool()) launch();
        else show("review");
    });
}

bool Phone::volatileStorage() const
{
    struct statfs info{};
    return ::statfs(QFile::encodeName(m_directory), &info) == 0
        && (info.f_type == RAMFS_MAGIC || info.f_type == TMPFS_MAGIC);
}

void Phone::dismiss()
{
    if (m_state == "installing") return;
    if (m_worker) {
        m_cancelled = true;
        m_worker->requestInterruption();
        show("busy", "Cancelando…");
        return;
    }
    forget();
    show("home");
}

void Phone::accept()
{
    if (busy() || (m_state != "home" && m_state != "review")) return;
    if (m_package.value("newerAndroid").toBool()) return;
    if (m_package.value("foreign").toBool()) {
        if (!m_ready || !Device::ready() || !m_package.value("armOnly").toBool()) {
            forget();
            show("error", "Este APK exige outra arquitetura. Escolha um APK x86, x86-64 ou universal.");
            return;
        }
        if (!m_package.value("armChecked").toBool()) {
            const auto abis = m_package.value("abis").toStringList();
            show("starting", "Verificando o suporte a ARM…");
            run([this, abis] {
                const auto error = Device::start([this](const QString &text, int percent) { progress(text, percent); });
                return error.isEmpty() ? Device::checkArchitecture(abis) : error;
            }, [this] {
                m_package["armChecked"] = true;
                show("review"); // Installation still requires explicit confirmation.
            });
            return;
        }
    }
    if (Device::ready()) {
        m_ready = true;
        launch();
        return;
    }
    show("preparing", "Preparando o Android…");
    run([this] {
        return Device::prepare([this](const QString &text, int percent) { progress(text, percent); });
    }, [this] {
        m_ready = true;
        launch();
    });
}

void Phone::launch()
{
    // First boot can take a while. Cancelling here never submits an APK.
    show("starting", "Iniciando o Android…");
    run([this] {
        return Device::start([this](const QString &text, int percent) { progress(text, percent); });
    }, [this] { installOrOpen(); });
}

void Phone::installOrOpen()
{
    const bool settings = m_package.isEmpty();
    const auto id = settings ? QStringLiteral("com.android.settings") : m_package.value("id").toString();
    const bool known = m_package.value("known").toBool();
    const auto path = !known && m_staging ? m_staging->filePath("package.apk") : QString();
    const QString catalogPath = m_directory + "/native-apps.ini";
    const Device::App request{id, path, m_package.value("versionCode").toString(),
        known ? QSettings(catalogPath, QSettings::IniFormat).value("tokens/" + id).toString() : QString(),
        m_package.value("abis").toStringList()};
    auto result = std::make_shared<Device::Result>();
    show("installing", "Verificando o aplicativo…");
    run([this, request, result] {
        *result = Device::open(request, [this](const QString &text, int percent) { progress(text, percent); });
        return QString();
    }, [this, id, catalogPath, settings, result] {
        if (id == servicesId && result->error.isEmpty()) {
            forget();
            show("home");
            emit notify(result->notice);
            return;
        }
        if (!settings && (result->missing || result->error.isEmpty())) {
            QSettings catalog(catalogPath, QSettings::IniFormat);
            if (result->missing) {
                catalog.remove("apps/" + id);
                catalog.remove("installed/" + id);
                catalog.remove("tokens/" + id);
            } else {
                catalog.setValue("apps/" + id, result->label.isEmpty() ? id : result->label);
                catalog.setValue("tokens/" + id, result->token);
                if (m_package.contains("digest")) catalog.setValue("installed/" + id, m_package.value("digest"));
            }
            catalog.sync();
            refreshApps();
        }
        forget();
        if (result->error.isEmpty()) show("complete");
        else show("error", result->error);
    });
}
