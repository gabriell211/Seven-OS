#include "Phone.hpp"
#include "AndroidImage.hpp"
#include "ApkInfo.hpp"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QNetworkReply>
#include <QNetworkAccessManager>
#include <QEventLoop>
#include <QScopeGuard>
#include <QRegularExpression>
#include <QSettings>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QTcpServer>
#include <QTimer>
#include <fcntl.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <linux/kvm.h>
#include <linux/magic.h>
#include <sys/vfs.h>
#include <unistd.h>

namespace {
constexpr qint64 imageBytes = 2342518784LL;
constexpr qint64 maxPackage = 2LL * 1024 * 1024 * 1024;
constexpr auto imageUrl = "https://downloads.sourceforge.net/project/blissos-x86/Official/"
                          "BlissOS16/FOSS/Generic/Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso";

constexpr qint64 GiB = 1024LL * 1024 * 1024;

qint64 availableRam()
{
    QFile file("/proc/meminfo");
    if (file.open(QIODevice::ReadOnly)) {
        for (const auto &line : file.readAll().split('\n'))
            if (line.startsWith("MemAvailable:")) return line.simplified().split(' ').value(1).toLongLong() * 1024;
    }
    return -1;
}

bool privateVolume(const QString &path)
{
    struct stat info{};
    return ::lstat(QFile::encodeName(path), &info) == 0 && S_ISDIR(info.st_mode)
        && info.st_uid == geteuid() && !(info.st_mode & 0077) && QFileInfo(path).isWritable();
}

bool kvmAvailable()
{
    const int fd = ::open("/dev/kvm", O_RDWR | O_CLOEXEC);
    if (fd < 0) return false;
    const auto version = ioctl(fd, KVM_GET_API_VERSION, 0);
    ::close(fd);
    return version == KVM_API_VERSION;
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

    ApkInfo info;
    QString error;
    if (!inspectApk(destination, info, error)) return error;
    const QString digest = QString::fromLatin1(hash.result().toHex());
    const auto version = info.versionName.isEmpty() ? info.versionCode : info.versionName;
    details = {{"name", input.fileName()}, {"id", info.packageName}, {"version", version},
               {"size", QLocale(QLocale::Portuguese, QLocale::Brazil).formattedDataSize(info.size)},
               {"digest", digest}, {"architecture", info.abis.isEmpty() ? "Sem bibliotecas nativas" : info.abis.join(", ")},
               {"foreign", !info.abis.isEmpty() && !info.abis.contains("x86_64") && !info.abis.contains("x86")}};
    return {};
}
} // namespace

Phone::Phone(QString directory, QString runtime)
    : m_directory(std::move(directory)), m_socket(runtime + "/display.sock")
{
    const auto saved = QSettings().value("android/storage").toString();
    if (saved.endsWith("/.seven-android") && privateVolume(saved)) m_directory = saved;
    m_device.accelerated = kvmAvailable();
    m_ready = AndroidImage::ready(m_directory);
    refreshApps();
    connect(&m_vm, &QProcess::finished, this, [this](int, QProcess::ExitStatus) {
        const bool expected = m_closing;
        m_closing = false;
        if (m_worker) {
            m_cancelled = true;
            m_worker->requestInterruption();
        }
        cleanupAdb();
        QFile::remove(m_socket);
        qWarning().noquote() << "Android finalizado" << m_vm.readAllStandardError().right(1500);
        if (!m_worker) forget();
        if (expected) show("home");
        else show("error", "O Android foi encerrado. Verifique se há memória disponível e tente iniciar de novo.");
    });
}

Phone::~Phone()
{
    if (m_worker) {
        m_worker->requestInterruption();
        m_worker->wait();
    }
    if (running()) {
        m_closing = true;
        m_vm.terminate();
        if (!m_vm.waitForFinished(4000)) m_vm.kill();
    }
    cleanupAdb();
}

void Phone::cleanupAdb()
{
    if (!m_adbUsed) return;
    m_adbUsed = false;
    QProcess::startDetached("/usr/bin/adb", {"-P", QString::number(m_device.server), "kill-server"});
}

bool Phone::busy() const
{
    return m_worker || m_closing || m_state == "starting";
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
            emit changed();
            return;
        }
        if (!error->isEmpty()) show("error", *error);
        else done();
    });
    m_worker->start();
}

void Phone::forget()
{
    m_staging.reset();
    m_package.clear();
}

// Keep a catalog on each volume. The desktop only sees labels and IDs for
// the selected device. Launch requests are checked against that device again.
void Phone::refreshApps()
{
    const auto config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    QSettings menu(config + "/seven/android-apps.ini", QSettings::IniFormat);
    menu.remove("apps");
    if (!m_ready) return;
    QSettings catalog(m_directory + "/apps.ini", QSettings::IniFormat);
    catalog.beginGroup("apps");
    for (const QString &id : catalog.childKeys()) {
        if (Device::validId(id)) menu.setValue("apps/" + id, catalog.value(id).toString().left(80));
    }
}

void Phone::openInstalled(const QString &id)
{
    if (busy() || m_state == "review") {
        emit notify("Conclua a operação atual antes de abrir outro aplicativo.");
        return;
    }
    forget();
    QSettings catalog(m_directory + "/apps.ini", QSettings::IniFormat);
    if (!m_ready || !Device::validId(id) || !catalog.contains("apps/" + id)) {
        show("error", "O aplicativo não está disponível. Confira o armazenamento selecionado ou abra o APK.");
        return;
    }
    m_package = {{"id", id}, {"name", catalog.value("apps/" + id)}, {"known", true}};
    launch();
}

void Phone::review(const QUrl &url)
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
    show("busy", "Lendo o pacote Android…");
    run([url, path, details] { return snapshot(url.toLocalFile(), path, *details); },
        [this, details] {
        m_package = *details;
        const auto key = "installed/" + m_package.value("id").toString();
        QSettings catalog(m_directory + "/apps.ini", QSettings::IniFormat);
        const bool known = m_ready && catalog.value(key) == m_package.value("digest");
        m_package["known"] = known;
        if (known) launch();
        else show("review");
    });
}

void Phone::dismiss()
{
    if (m_closing) return;
    if (m_worker) {
        if (m_state == "installing") return;
        m_cancelled = true;
        m_worker->requestInterruption();
    } else {
        forget();
    }
    show(running() ? "active" : "home");
}

void Phone::accept()
{
    if (busy() || (m_state != "home" && m_state != "review")) return;
    if (!m_ready) download();
    else launch();
}

void Phone::importImage(const QUrl &url)
{
    if (busy() || m_ready) return;
    if (!url.isLocalFile() || !url.host().isEmpty() || !QFileInfo(url.toLocalFile()).isFile()) {
        show("error", "Selecione a ISO local do Bliss OS 16.9.7 FOSS.");
        return;
    }
    provision(url.toLocalFile());
}

bool Phone::volatileStorage() const
{
    struct statfs info{};
    return ::statfs(QFile::encodeName(m_directory), &info) == 0
        && (info.f_type == RAMFS_MAGIC || info.f_type == TMPFS_MAGIC);
}

void Phone::selectStorage(const QUrl &url)
{
    if (busy() || running() || (m_state != "home" && m_state != "review")) return;
    const QFileInfo folder(url.toLocalFile());
    if (!url.isLocalFile() || !url.host().isEmpty() || !folder.isDir() || !folder.isWritable()) {
        emit notify("Escolha uma pasta local com permissão de escrita.");
        return;
    }
    const auto location = QDir(folder.canonicalFilePath()).filePath(".seven-android");
    if (::mkdir(QFile::encodeName(location), 0700) != 0 && errno != EEXIST) {
        emit notify("Não foi possível criar a pasta do Android.");
        return;
    }
    if (!privateVolume(location)) {
        emit notify("Use uma pasta privada em um volume Linux, como ext4.");
        return;
    }
    m_directory = location;
    QSettings().setValue("android/storage", location);
    m_ready = AndroidImage::ready(location);
    refreshApps();
    emit changed();
    emit notify("Armazenamento selecionado em " + location);
}

void Phone::download()
{
    const QStorageInfo disk(m_directory);
    const auto ram = availableRam();
    if (volatileStorage() && ram >= 0 && ram < imageBytes + (accelerated() ? 4 : 5) * GiB) {
        emit notify("A sessão usa a RAM. Selecione uma pasta em disco ou libere mais memória.");
        return;
    }
    if (disk.isValid() && disk.bytesTotal() > 0 && disk.bytesAvailable() < imageBytes + GiB) {
        show("error", "Libere pelo menos 3,5 GB para baixar e iniciar o Android.");
        return;
    }
    const auto path = m_directory + "/android.download";
    show("busy", "Baixando o Android…", 0);
    run([this, path]() -> QString {
        QFile::remove(path);
        QFile output(path);
        if (!output.open(QIODevice::WriteOnly | QIODevice::NewOnly))
            return "Não foi possível criar o arquivo de download.";
        auto removePartial = qScopeGuard([&] { output.remove(); });
        QNetworkAccessManager network;
        QEventLoop loop;
        QTimer cancellation;
        cancellation.setInterval(200);
        const auto stopped = [] { return QThread::currentThread()->isInterruptionRequested(); };
        // Some mirrors drop long transfers. Retry just the current range.
        constexpr qint64 block = 8 * 1024 * 1024;
        int retries = 0;
        int percent = 0;
        while (output.pos() < imageBytes) {
            if (stopped()) return "Download cancelado.";
            const auto from = output.pos();
            const auto end = qMin(from + block, imageBytes) - 1;
            const auto range = QByteArray::number(from) + '-' + QByteArray::number(end);
            QNetworkRequest request{QUrl(imageUrl)};
            request.setRawHeader("Range", "bytes=" + range);
            request.setRawHeader("Accept-Encoding", "identity");
            request.setTransferTimeout(90000);
            std::unique_ptr<QNetworkReply> reply(network.get(request));
            reply->setReadBufferSize(2 * 1024 * 1024);
            bool ioFailed = false;
            const auto write = [&] {
                const auto chunk = reply->readAll();
                const auto limit = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt() == 206
                    ? end + 1 : imageBytes;
                if (output.pos() + chunk.size() > limit || output.write(chunk) != chunk.size()) {
                    ioFailed = true;
                    if (!reply->isFinished()) reply->abort();
                    return;
                }
                const auto done = int(100 * output.pos() / imageBytes);
                if (done != percent) progress("Baixando o Android…", percent = done);
            };
            connect(reply.get(), &QNetworkReply::readyRead, &loop, write);
            connect(reply.get(), &QNetworkReply::finished, &loop, &QEventLoop::quit);
            connect(&cancellation, &QTimer::timeout, reply.get(), [&] { if (stopped()) reply->abort(); });
            cancellation.start();
            if (!reply->isFinished()) loop.exec();
            cancellation.stop();
            if (stopped()) return "Download cancelado.";
            if (reply->bytesAvailable()) write();
            if (ioFailed) return "Falha ao salvar a imagem. Verifique o espaço livre.";
            const auto code = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
            const bool full = code == 200 && from == 0 && output.pos() == imageBytes;
            const bool partial = code == 206 && output.pos() == end + 1
                && reply->rawHeader("Content-Range") == "bytes " + range + '/' + QByteArray::number(imageBytes);
            if (reply->error() == QNetworkReply::NoError && (full || partial)) {
                retries = 0;
                continue;
            }
            if (++retries > 3 || !output.resize(from) || !output.seek(from))
                return "O download não terminou. Verifique sua conexão ou importe a ISO local.";
            for (int i = 0; i < retries * 5 && !stopped(); ++i) QThread::msleep(100);
        }
        if (!output.flush()) return "Falha ao salvar a imagem do Android.";
        output.close();
        removePartial.dismiss();
        return {};
    }, [this, path] { provision(path); });
}

void Phone::provision(const QString &path)
{
    const auto ram = availableRam();
    if (volatileStorage() && path != m_directory + "/android.download" && ram >= 0 && ram < imageBytes + (accelerated() ? 4 : 5) * GiB) {
        emit notify("Selecione um disco para importar a ISO. Falta memória livre na sessão Live.");
        return;
    }
    show("busy", "Verificando a imagem do Android…", 0);
    run([this, path] {
        QString error;
        if (!AndroidImage::prepare(m_directory, path, [this](int percent) {
            progress("Preparando o armazenamento do Android…", percent);
        }, error)) return error.isEmpty() ? QStringLiteral("Falha ao preparar o Android.") : error;
        return QString();
    }, [this] {
        m_ready = AndroidImage::ready(m_directory);
        if (m_ready) launch();
        else show("error", "A imagem do Android não está completa.");
    });
}

void Phone::launch()
{
    if (running()) { install(); return; }
    if (!QFileInfo("/usr/bin/qemu-system-x86_64").isExecutable() || !QFileInfo("/usr/bin/adb").isExecutable()) {
        show("error", "Esta imagem do Seven OS não contém o ambiente Android completo.");
        return;
    }
    const auto ram = availableRam();
    if (ram >= 0 && ram < (accelerated() ? 7 : 9) * GiB / 2) {
        show("error", accelerated() ? "Libere pelo menos 3,5 GiB de memória para iniciar o Android."
                                    : "Sem KVM, libere pelo menos 4,5 GiB de memória para iniciar o Android.");
        return;
    }
    QTcpServer transport, server;
    if (!transport.listen(QHostAddress::LocalHost) || !server.listen(QHostAddress::LocalHost)) {
        show("error", "Não foi possível reservar os canais locais do Android.");
        return;
    }
    m_device.transport = transport.serverPort();
    m_device.server = server.serverPort();
    transport.close();
    server.close();
    QFile::remove(m_socket);
    m_vm.setWorkingDirectory(m_directory);
    m_vm.setStandardOutputFile(QProcess::nullDevice());
    const auto runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    m_vm.start("/usr/bin/qemu-system-x86_64",
               m_device.arguments(m_socket, QFile::exists(runtime + "/pipewire-0")));
    if (!m_vm.waitForStarted(2000)) {
        show("error", "O virtualizador não pôde iniciar.");
        return;
    }
    show("starting", "Iniciando o celular virtual…");
    QTimer::singleShot(1800, this, [this] { if (running() && m_state == "starting") install(); });
}

void Phone::install()
{
    m_adbUsed = true;
    const auto id = m_package.value("id").toString();
    const bool known = m_package.value("known").toBool();
    const auto apk = m_staging ? m_staging->filePath("package.apk") : QString();
    show("installing", "Aguardando o Android. Conclua a configuração no celular se solicitado.");
    run([this, id, apk, known] {
        return m_device.install(id, apk, known, [this](const auto &text) { progress(text); });
    }, [this, id] {
        if (!id.isEmpty() && m_staging) {
            auto name = QFileInfo(m_package.value("name").toString()).completeBaseName();
            name.remove(QRegularExpression(R"([\p{Cc}\p{Cf}\p{Zl}\p{Zp}])"));
            name = name.simplified().left(80);
            QSettings catalog(m_directory + "/apps.ini", QSettings::IniFormat);
            catalog.setValue("installed/" + id, m_package.value("digest"));
            catalog.setValue("apps/" + id, name.isEmpty() ? id : name);
            catalog.sync();
            refreshApps();
        }
        forget();
        show("active");
    });
}

void Phone::key(int code)
{
    if (!running() || m_closing || !QList<int>{3, 4, 24, 25, 187, 224}.contains(code)) return;
    m_adbUsed = true;
    QProcess::startDetached("/usr/bin/adb", m_device.adbArguments({"shell", "input", "keyevent", QString::number(code)}));
}

void Phone::shutdown(bool force)
{
    if (!running()) return;
    if (m_worker) {
        m_cancelled = true;
        m_worker->requestInterruption();
    }
    m_closing = true;
    show("closing", "Desligando o Android…");
    if (force) {
        m_vm.kill();
        return;
    }
    m_adbUsed = true;
    QProcess::startDetached("/usr/bin/adb", m_device.adbArguments({"shell", "reboot", "-p"}));
    QTimer::singleShot(20000, this, [this] {
        if (m_closing && running()) {
            m_closing = false;
            show("active");
            emit notify("O Android ainda está ligado. Desligue pela tela do celular ou use o encerramento forçado.");
        }
    });
}
