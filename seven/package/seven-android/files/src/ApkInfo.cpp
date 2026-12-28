#include "ApkInfo.hpp"

#include <QByteArrayView>
#include <QFile>
#include <QFileInfo>
#include <QRegularExpression>
#include <QStringDecoder>
#include <QtEndian>
#include <archive.h>
#include <archive_entry.h>
#include <memory>

namespace {
constexpr qint64 maxApkBytes = 2LL * 1024 * 1024 * 1024;
constexpr qsizetype maxManifestBytes = 4 * 1024 * 1024;
constexpr quint32 noIndex = 0xffffffff;

// Each field is read only after checking the size of its enclosing record.
quint16 u16(QByteArrayView data, qsizetype at)
{
    return qFromLittleEndian<quint16>(data.data() + at);
}

quint32 u32(QByteArrayView data, qsizetype at)
{
    return qFromLittleEndian<quint32>(data.data() + at);
}

class StringPool {
public:
    bool load(QByteArrayView chunk, qsizetype header)
    {
        if (header < 28 || !offsets.isEmpty()) return false;
        count = u32(chunk, 8);
        const quint32 styles = u32(chunk, 12);
        utf8 = u32(chunk, 16) & 0x100;
        const qsizetype start = u32(chunk, 20);
        const qsizetype end = styles ? u32(chunk, 24) : chunk.size();
        if (!count || header + 4LL * (quint64(count) + styles) > quint64(start)
            || start >= end || end > chunk.size()) return false;
        offsets = chunk.sliced(header, 4 * count);
        bytes = chunk.sliced(start, end - start);
        return true;
    }

    bool contains(quint32 index) const { return index < count; }

    QString get(quint32 index) const
    {
        if (!contains(index)) return {};
        const qsizetype start = u32(offsets, 4 * index);
        if (start >= bytes.size()) return {};
        auto data = bytes.sliced(start);

        // AXML prefixes UTF-8 strings with both character and byte lengths.
        // UTF-16 strings have one length. A high bit extends either length.
        const int unit = utf8 ? 1 : 2;
        const auto length = [&]() -> qint64 {
            if (data.size() < unit) return -1;
            const quint32 first = utf8 ? quint8(data[0]) : u16(data, 0);
            data = data.sliced(unit);
            const quint32 flag = utf8 ? 0x80 : 0x8000;
            if (!(first & flag)) return first;
            if (data.size() < unit) return -1;
            const quint32 second = utf8 ? quint8(data[0]) : u16(data, 0);
            data = data.sliced(unit);
            return (qint64(first ^ flag) << (8 * unit)) | second;
        };
        const auto chars = length();
        const auto size = utf8 ? length() : 2 * chars;
        if (chars < 0 || chars > 1024 || size < 0 || size + unit > data.size()
            || data[size] != 0 || (!utf8 && data[size + 1] != 0)) return {};
        QStringDecoder decode(utf8 ? QStringDecoder::Utf8 : QStringDecoder::Utf16LE,
                              QStringConverter::Flag::Stateless);
        const QString result = decode(data.first(size));
        if (decode.hasError() || result.size() != chars || result.contains(QChar::Null)) return {};
        return result;
    }

private:
    QByteArrayView offsets, bytes;
    quint32 count = 0;
    bool utf8 = false;
};

bool readAttributes(QByteArrayView attributes, int stride, int count,
                    const StringPool &pool, ApkInfo &info)
{
    static const QRegularExpression packagePattern(
        QStringLiteral(R"(\A[A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+\z)"));
    static const QRegularExpression controls(QStringLiteral(R"([\p{Cc}\p{Cf}\p{Zl}\p{Zp}])"));
    constexpr auto android = "http://schemas.android.com/apk/res/android";
    bool haveVersion = false, haveCode = false, haveMajor = false;
    quint32 code = 0, major = 0;
    if (count > 256) return false;
    for (int i = 0; i < count; ++i) {
        const auto attr = attributes.sliced(i * stride, stride);
        const auto ns = u32(attr, 0);
        const auto name = pool.get(u32(attr, 4));
        const auto type = quint8(attr[15]);
        const auto value = u32(attr, 16);
        if (name.isNull() || u16(attr, 12) != 8 || attr[14] != 0) return false;
        if (name == "package" && ns == noIndex) {
            if (!info.packageName.isEmpty() || type != 0x03) return false;
            info.packageName = pool.get(value);
            if (info.packageName.size() > 255 || !packagePattern.match(info.packageName).hasMatch())
                return false;
            const auto raw = u32(attr, 8);
            if (raw != noIndex && pool.get(raw) != info.packageName) return false;
        } else if (pool.get(ns) == android) {
            if (name == "versionName") {
                if (haveVersion) return false;
                haveVersion = true;
                // Resource references (TYPE_REFERENCE) have no text in the manifest.
                if (type == 0x03) {
                    info.versionName = pool.get(value);
                    if (info.versionName.isNull() || controls.match(info.versionName).hasMatch())
                        return false;
                } else if (type != 0x01) return false;
            } else if (name == "versionCode" || name == "versionCodeMajor") {
                if (type != 0x10 && type != 0x11) return false;
                const bool high = name == "versionCodeMajor";
                bool &seen = high ? haveMajor : haveCode;
                if (seen) return false;
                seen = true;
                (high ? major : code) = value;
            }
        }
    }
    if (haveCode) info.versionCode = QString::number((quint64(major) << 32) | code);
    return !info.packageName.isEmpty() && (!haveMajor || haveCode);
}

bool readMinimumSdk(QByteArrayView attributes, int stride, int count,
                    const StringPool &pool, ApkInfo &info)
{
    bool seen = false;
    if (count > 256) return false;
    for (int i = 0; i < count; ++i) {
        const auto attr = attributes.sliced(i * stride, stride);
        if (pool.get(u32(attr, 0)) != "http://schemas.android.com/apk/res/android"
            || pool.get(u32(attr, 4)) != "minSdkVersion") continue;
        if (seen || u16(attr, 12) != 8 || attr[14] != 0) return false;
        seen = true;
        const auto type = quint8(attr[15]);
        const auto value = u32(attr, 16);
        if (type == 0x10 || type == 0x11) {
            info.minSdk = value;
        } else if (type == 0x03) {
            // A development codename has no numeric comparison. Android's
            // package manager still enforces all manifest requirements.
            const auto text = pool.get(value);
            if (text.isEmpty()) return false;
            info.minSdk = text.toUInt();
        }
    }
    return true;
}

bool readManifest(QByteArrayView data, ApkInfo &info)
{
    if (data.size() < 8 || u16(data, 0) != 3 || u16(data, 2) != 8 || u32(data, 4) != data.size())
        return false;
    data = data.sliced(8);
    StringPool pool;
    QList<quint64> elements, namespaces;
    bool haveSdk = false;
    while (!data.isEmpty()) {
        if (data.size() < 8) return false;
        const auto type = u16(data, 0);
        const auto header = u16(data, 2);
        const qsizetype size = u32(data, 4);
        if (header < 8 || size < header || size > data.size() || size % 4) return false;
        const auto chunk = data.first(size);
        data = data.sliced(size);
        if (type == 0x0001) {
            if (!pool.load(chunk, header)) return false;
            continue;
        }
        if (type == 0x0180 && info.packageName.isEmpty()) continue; // Resource IDs
        const auto node = chunk.sliced(header);
        if (header < 16 || node.size() < 8) return false;
        const auto key = qFromLittleEndian<quint64>(node.data());
        const auto name = u32(node, 4);
        switch (type) {
        case 0x0100: // Start namespace
            if (!pool.contains(name) || namespaces.size() >= 128) return false;
            namespaces.append(key);
            break;
        case 0x0101:
            if (namespaces.isEmpty() || namespaces.takeLast() != key) return false;
            break;
        case 0x0102: { // Start element
            if (node.size() < 20 || !pool.contains(name) || elements.size() >= 128) return false;
            const auto start = u16(node, 8);
            const auto stride = u16(node, 10);
            const auto count = u16(node, 12);
            if (start < 20 || stride < 20 || start + qint64(stride) * count > node.size()) return false;
            if (elements.isEmpty()) {
                if (!info.packageName.isEmpty() || u32(node, 0) != noIndex || pool.get(name) != "manifest"
                    || !readAttributes(node.sliced(start), stride, count, pool, info)) return false;
            } else if (elements.size() == 1 && u32(node, 0) == noIndex && pool.get(name) == "uses-sdk") {
                if (haveSdk || !readMinimumSdk(node.sliced(start), stride, count, pool, info)) return false;
                haveSdk = true;
            }
            elements.append(key);
            break;
        }
        case 0x0103:
            if (elements.isEmpty() || elements.takeLast() != key) return false;
            break;
        case 0x0104: // CDATA
            if (elements.isEmpty() || node.size() < 12) return false;
            break;
        default:
            return false;
        }
    }
    return !info.packageName.isEmpty() && elements.isEmpty() && namespaces.isEmpty();
}

// Bound the ZIP directory before libarchive allocates its seekable index.
bool checkDirectory(QFile &file)
{
    constexpr int footer = 22;
    if (!file.seek(qMax<qint64>(0, file.size() - footer - 65535))) return false;
    const auto tail = file.read(footer + 65535);
    for (qsizetype i = tail.size() - footer; i >= 0; --i) {
        if (u32(tail, i) != 0x06054b50 || i + footer + u16(tail, i + 20) != tail.size()) continue;
        const auto count = u16(tail, i + 10);
        const auto bytes = u32(tail, i + 12);
        const auto offset = u32(tail, i + 16);
        return u32(tail, i + 4) == 0 && count > 0 && count < 65535 && u16(tail, i + 8) == count
            && bytes <= 16 * 1024 * 1024 && qint64(offset) + bytes == file.size() - tail.size() + i
            && file.seek(0);
    }
    return false;
}
} // namespace

bool inspectApk(const QString &path, ApkInfo &info, QString &error)
{
    info = {};
    error.clear();
    const auto fail = [&error](const QString &message) {
        error = message;
        return false;
    };
    QFile file(path);
    if (!QFileInfo(path).isFile() || !file.open(QIODevice::ReadOnly | QIODevice::Unbuffered))
        return fail(QStringLiteral("Não foi possível abrir o APK local."));
    ApkInfo result;
    result.size = file.size();
    if (result.size > maxApkBytes) return fail(QStringLiteral("O APK excede o limite de 2 GiB."));
    using Reader = std::unique_ptr<archive, decltype(&archive_read_free)>;
    Reader reader(archive_read_new(), archive_read_free);
    if (!checkDirectory(file) || !reader || archive_read_support_format_zip_seekable(reader.get()) != ARCHIVE_OK
        || archive_read_open_fd(reader.get(), file.handle(), 65536) != ARCHIVE_OK)
        return fail(QStringLiteral("O APK não é um arquivo ZIP compatível."));

    static const QRegularExpression library(
        QStringLiteral(R"(\Alib/([a-z0-9][a-z0-9_-]{0,31})/[^/\\]+\.so\z)"));
    int entries = 0;
    archive_entry *entry = nullptr;
    for (;;) {
        const int status = archive_read_next_header(reader.get(), &entry);
        if (status == ARCHIVE_EOF) break;
        if (status != ARCHIVE_OK || ++entries > 65534 || archive_entry_is_encrypted(entry))
            return fail(QStringLiteral("O APK está danificado ou protegido por senha."));
        const auto name = QByteArrayView(archive_entry_pathname(entry));
        if (name == "AndroidManifest.xml") {
            const auto bytes = archive_entry_size(entry);
            if (!result.packageName.isEmpty() || archive_entry_filetype(entry) != AE_IFREG
                || bytes <= 0 || bytes > maxManifestBytes)
                return fail(QStringLiteral("O manifesto do APK é inválido ou excede 4 MiB."));
            // Request one extra byte so libarchive reaches EOF and checks the CRC.
            QByteArray manifest(bytes + 1, Qt::Uninitialized);
            if (archive_read_data(reader.get(), manifest.data(), manifest.size()) != bytes
                || !readManifest(QByteArrayView(manifest).first(bytes), result))
                return fail(QStringLiteral("Não foi possível ler o AndroidManifest.xml binário."));
        } else if (archive_entry_filetype(entry) == AE_IFREG && name.startsWith("lib/")) {
            const auto match = library.match(QString::fromLatin1(name));
            if (match.hasMatch() && !result.abis.contains(match.captured(1))) {
                if (result.abis.size() >= 32) return fail(QStringLiteral("O APK declara muitas arquiteturas."));
                result.abis.append(match.captured(1));
            }
        }
    }
    if (result.packageName.isEmpty()) return fail(QStringLiteral("O APK não contém AndroidManifest.xml."));
    result.abis.sort();
    info = std::move(result);
    return true;
}
