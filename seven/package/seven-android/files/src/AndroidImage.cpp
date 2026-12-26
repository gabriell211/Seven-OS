#include "AndroidImage.hpp"

#include <QCryptographicHash>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QLockFile>
#include <QProcess>
#include <QSaveFile>
#include <QTemporaryFile>
#include <QThread>
#include <QtEndian>
#include <archive.h>
#include <archive_entry.h>
#include <cerrno>
#include <cstdio>
#include <fcntl.h>
#include <memory>
#include <sys/stat.h>
#include <unistd.h>

namespace {
// Bliss-v16.9.7-x86_64-OFFICIAL-foss-20241011.iso
struct Part {
    const char *name;
    qint64 size;
    const char *sha256;
};
constexpr Part iso{"system.iso", 2342518784LL,
    "735cb962ec6bd92b62eb82a812831a38d79a0dfdf12b7973d2d0f7ab001ba68e"};
constexpr Part kernel{"kernel", 16278528,
    "ea95ba0f54fd67754fd4402b1aef14282fd21b9773267bbb6629824d3c656f98"};
constexpr Part initrd{"initrd.img", 8492807,
    "f350030b9056d550daa9ea3a96ab0d91c7115c1052699fdfe0a500f0fc27ba23"};
constexpr qint64 dataSize = 8LL * 1024 * 1024 * 1024;
constexpr auto receipt = ".image-verified";

bool interrupted()
{
    return QThread::currentThread()->isInterruptionRequested();
}

bool safeDirectory(const QDir &dir)
{
    struct stat st{};
    return ::lstat(QFile::encodeName(dir.absolutePath()), &st) == 0 && S_ISDIR(st.st_mode)
        && st.st_uid == ::geteuid() && !(st.st_mode & 0022);
}

bool ownedFile(const QString &path, bool allowMissing = false)
{
    struct stat st{};
    if (::lstat(QFile::encodeName(path), &st) != 0) return allowMissing && errno == ENOENT;
    return S_ISREG(st.st_mode) && st.st_uid == ::geteuid() && st.st_nlink == 1;
}

// The UI checks this receipt instead of hashing 2.34 GB. Replacing a verified
// file or changing its contents or permissions changes the inode or ctime.
QByteArray fingerprint(const QDir &dir)
{
    QByteArray stamp(iso.sha256);
    for (const auto &part : {iso, kernel, initrd}) {
        struct stat st{};
        if (::lstat(QFile::encodeName(dir.filePath(part.name)), &st) != 0 || !S_ISREG(st.st_mode)
            || st.st_uid != ::geteuid() || st.st_nlink != 1 || (st.st_mode & 0777) != 0400
            || st.st_size != part.size) return {};
        for (quint64 n : {quint64(st.st_dev), quint64(st.st_ino), quint64(st.st_ctim.tv_sec),
                          quint64(st.st_ctim.tv_nsec)})
            stamp += ':' + QByteArray::number(n);
    }
    return stamp;
}

bool validData(const QString &path)
{
    QFile data(path);
    if (!ownedFile(path) || !data.open(QIODevice::ReadWrite | QIODevice::ExistingOnly) || data.size() != dataSize
        || !data.seek(1024)) return false;
    const auto sb = data.read(1024);
    if (sb.size() != 1024) return false;
    const auto field = [&sb](int offset) { return qFromLittleEndian<quint32>(sb.constData() + offset); };
    const auto blockShift = field(0x18);
    return qFromLittleEndian<quint16>(sb.constData() + 0x38) == 0xef53
        && (field(0x60) & 0x40) && sb.mid(0x78, 8) == QByteArray("Android\0", 8)
        && blockShift <= 6 && field(0x04) == (dataSize >> (10 + blockShift)) && !field(0x150);
}

bool ensureData(const QDir &dir)
{
    const auto path = dir.filePath("data.img");
    if (QFileInfo::exists(path) || QFileInfo(path).isSymLink()) return validData(path);
    QTemporaryFile fresh(dir.filePath(".data-XXXXXX"));
    if (!fresh.open() || !fresh.resize(dataSize)) return false;

    // Only the newly allocated sparse inode is exposed to mke2fs. Never pass
    // the user's data.img path to a formatter, even on a retry.
    const int fd = fresh.handle();
    QProcess mkfs;
    mkfs.setChildProcessModifier([fd] {
        if (::fcntl(fd, F_SETFD, 0) == -1) ::_exit(127);
    });
    mkfs.start("/sbin/mke2fs", {"-t", "ext4", "-F", "-q", "-L", "Android", "-O",
                               "^orphan_file,^metadata_csum_seed", QString("/proc/self/fd/%1").arg(fd)});
    QElapsedTimer elapsed;
    elapsed.start();
    while (!mkfs.waitForFinished(200)) {
        if (mkfs.state() == QProcess::NotRunning) return false;
        if (interrupted() || elapsed.elapsed() > 120000) {
            mkfs.kill();
            mkfs.waitForFinished();
            return false;
        }
    }
    if (mkfs.exitStatus() != QProcess::NormalExit || mkfs.exitCode() != 0 || interrupted()
        || !validData(fresh.fileName()) || ::fsync(fd) != 0) return false;
    // QTemporaryFile::rename refuses to overwrite a file created in the meantime.
    if (!fresh.rename(path)) return false;
    fresh.setAutoRemove(false);
    return true;
}

bool verifyIso(QFile &input, QFile *copy, const std::function<void(int)> &progress)
{
    QCryptographicHash sha(QCryptographicHash::Sha256);
    QByteArray block(1024 * 1024, Qt::Uninitialized);
    int reported = -1;
    for (qint64 done = 0; done < iso.size;) {
        if (interrupted()) return false;
        const auto bytes = input.read(block.data(), block.size());
        if (bytes <= 0 || (copy && copy->write(block.constData(), bytes) != bytes)) return false;
        sha.addData(QByteArrayView(block).first(bytes));
        done += bytes;
        const int percent = int(75 * done / iso.size);
        if (progress && percent != reported) progress(percent);
        reported = percent;
    }
    return input.atEnd() && sha.result().toHex() == iso.sha256;
}

bool savePart(archive *reader, const Part &part, const QDir &dir)
{
    QTemporaryFile output(dir.filePath(".boot-XXXXXX"));
    if (!output.open()) return false;
    QCryptographicHash sha(QCryptographicHash::Sha256);
    QByteArray block(256 * 1024, Qt::Uninitialized);
    qint64 total = 0;
    while (!interrupted()) {
        const auto n = archive_read_data(reader, block.data(), block.size());
        if (!n) {
            // Replace a previous read-only boot file without making it writable.
            if (total != part.size || sha.result().toHex() != part.sha256 || !output.flush()
                || !output.setPermissions(QFile::ReadOwner) || ::fsync(output.handle()) != 0
                || ::rename(QFile::encodeName(output.fileName()), QFile::encodeName(dir.filePath(part.name))) != 0)
                return false;
            output.setAutoRemove(false);
            return true;
        }
        if (n < 0 || total + n > part.size || output.write(block.constData(), n) != n) return false;
        sha.addData(QByteArrayView(block).first(n));
        total += n;
    }
    return false;
}

bool extractBoot(QFile &file, const QDir &dir, const std::function<void(int)> &progress)
{
    using Reader = std::unique_ptr<archive, decltype(&archive_read_free)>;
    Reader reader(archive_read_new(), archive_read_free);
    if (!reader || !file.seek(0) || archive_read_support_format_iso9660(reader.get()) != ARCHIVE_OK
        || archive_read_open_fd(reader.get(), file.handle(), 65536) != ARCHIVE_OK) return false;
    archive_entry *entry = nullptr;
    bool haveKernel = false, haveInitrd = false;
    while (!interrupted() && archive_read_next_header(reader.get(), &entry) == ARCHIVE_OK) {
        auto name = QByteArrayView(archive_entry_pathname(entry));
        if (name.startsWith("./")) name = name.sliced(2);
        if (name != kernel.name && name != initrd.name) continue;
        const auto &part = name == kernel.name ? kernel : initrd;
        bool &seen = name == kernel.name ? haveKernel : haveInitrd;
        if (seen || archive_entry_filetype(entry) != AE_IFREG || archive_entry_size(entry) != part.size
            || !savePart(reader.get(), part, dir)) return false;
        seen = true;
        if (progress) progress(haveKernel && haveInitrd ? 90 : 82);
        if (haveKernel && haveInitrd) return true;
    }
    return false;
}
} // namespace

bool AndroidImage::ready(const QString &dir)
{
    const QDir root(dir);
    QFile record(root.filePath(receipt));
    if (dir.isEmpty() || !safeDirectory(root) || !ownedFile(record.fileName())
        || !record.open(QIODevice::ReadOnly)) return false;
    const auto stamp = fingerprint(root);
    return !stamp.isEmpty() && record.read(stamp.size() + 1) == stamp && validData(root.filePath("data.img"));
}

bool AndroidImage::prepare(const QString &dir, const QString &source,
                           std::function<void(int)> progress, QString &error)
{
    error.clear();
    const auto fail = [&error](const QString &message) {
        error = interrupted() ? QStringLiteral("Preparação do Android cancelada.") : message;
        return false;
    };
    if (interrupted()) return fail({});
    if (ready(dir)) {
        if (progress) progress(100);
        return true;
    }
    const QDir root(QDir(dir).absolutePath());
    if (dir.isEmpty() || !QDir().mkpath(root.path()) || !safeDirectory(root))
        return fail(QStringLiteral("Escolha uma pasta segura para a imagem do Android."));
    QLockFile lock(root.filePath(".prepare.lock"));
    lock.setStaleLockTime(0);
    if (!lock.tryLock()) return fail(QStringLiteral("A preparação do Android já está em andamento."));
    for (const auto *name : {iso.name, kernel.name, initrd.name, receipt, "data.img"}) {
        if (!ownedFile(root.filePath(name), true))
            return fail(QStringLiteral("A pasta do Android contém um arquivo inseguro."));
    }
    const QString data = root.filePath("data.img");
    if (QFileInfo::exists(data) && !validData(data))
        return fail(QStringLiteral("O disco de dados existente é inválido. Ele foi preservado."));

    const auto destination = root.filePath(iso.name);
    const auto path = source.isEmpty() ? destination : QFileInfo(source).absoluteFilePath();
    const bool downloaded = path == root.filePath("android.download");
    const bool copy = !downloaded && path != destination;
    QFile input;
    const int fd = ::open(QFile::encodeName(path), O_RDONLY | O_NONBLOCK | O_CLOEXEC | (copy ? 0 : O_NOFOLLOW));
    if (fd < 0 || !input.open(fd, QIODevice::ReadOnly | QIODevice::Unbuffered, QFile::AutoCloseHandle)) {
        if (fd >= 0) ::close(fd);
        return fail(QStringLiteral("Não foi possível abrir a ISO do Android."));
    }
    struct stat original{};
    if (::fstat(fd, &original) != 0 || !S_ISREG(original.st_mode) || original.st_size != iso.size
        || (!copy && (original.st_uid != ::geteuid() || original.st_nlink != 1)))
        return fail(QStringLiteral("Selecione a ISO original do Bliss OS 16.9.7 FOSS para x86_64."));
    QTemporaryFile staged(root.filePath(".system-XXXXXX"));
    if (copy && !staged.open()) return fail(QStringLiteral("Não foi possível copiar a ISO do Android."));
    if (!verifyIso(input, copy ? &staged : nullptr, progress))
        return fail(QStringLiteral("Falha ao ler ou gravar a ISO ou o SHA-256 não confere."));
    QFile &image = copy ? static_cast<QFile &>(staged) : input;
    if (interrupted() || !extractBoot(image, root, progress))
        return fail(QStringLiteral("Não foi possível extrair o kernel e o initrd da ISO verificada."));
    if (interrupted() || !ensureData(root))
        return fail(QStringLiteral("Não foi possível preparar o disco ext4. Os dados existentes foram preservados."));
    if (progress) progress(98);
    // A downloaded ISO is renamed in place. Detect replacement or modification
    // between opening the source and publishing the verified bytes.
    struct stat current{};
    if (!copy && (::lstat(QFile::encodeName(path), &current) != 0 || original.st_dev != current.st_dev
                  || original.st_ino != current.st_ino || original.st_ctim.tv_sec != current.st_ctim.tv_sec
                  || original.st_ctim.tv_nsec != current.st_ctim.tv_nsec))
        return fail(QStringLiteral("A ISO foi modificada durante a verificação."));
    if (interrupted() || ::fchmod(image.handle(), 0400) != 0 || ::fsync(image.handle()) != 0)
        return fail(QStringLiteral("Não foi possível proteger a imagem do Android."));
    if (path != destination) {
        if (::rename(QFile::encodeName(copy ? staged.fileName() : path), QFile::encodeName(destination)) != 0)
            return fail(QStringLiteral("Não foi possível salvar a imagem do Android."));
        if (copy) staged.setAutoRemove(false);
    }
    const auto stamp = fingerprint(root);
    QSaveFile record(root.filePath(receipt));
    if (stamp.isEmpty() || !record.open(QIODevice::WriteOnly) || record.write(stamp) != stamp.size()
        || !record.commit() || !ready(dir))
        return fail(QStringLiteral("Não foi possível confirmar a instalação da imagem do Android."));
    if (progress) progress(100);
    return true;
}
