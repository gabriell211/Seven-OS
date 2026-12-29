#include "Setup.hpp"
#include <QDBusUnixFileDescriptor>
#include <QDir>
#include <QJsonArray>
#include <QLocale>
#include <QRegularExpression>
#include <QSaveFile>
#include <QSettings>
#include <QStandardPaths>
#include <cerrno>
#include <fcntl.h>
#include <string.h>
#include <unistd.h>
#include <utility>

namespace {
const QStringList running{"verify", "write", "partition", "resize", "sync"};

// A senha já foi limitada a 128 bytes. O serviço lê até EOF, sem terminador.
QDBusUnixFileDescriptor passphrasePipe(const QString &value)
{
    int ends[2];
    if (::pipe2(ends, O_CLOEXEC) != 0) return {};
    QDBusUnixFileDescriptor reader;
    reader.giveFileDescriptor(ends[0]);
    auto bytes = value.toLatin1();
    ssize_t written;
    do {
        written = ::write(ends[1], bytes.constData(), bytes.size());
    } while (written < 0 && errno == EINTR);
    ::explicit_bzero(bytes.data(), bytes.size());
    ::close(ends[1]);
    if (written != bytes.size()) return {};
    return reader;
}

bool saveText(const QString &path, const QString &value)
{
    QSaveFile file(path);
    const auto data = value.toUtf8() + '\n';
    return file.open(QIODevice::WriteOnly) && file.write(data) == data.size() && file.commit();
}
}

Setup::Setup(bool welcome, QDBusConnection bus)
    : m_bus(std::move(bus)), m_welcome(welcome), m_stage(welcome ? "welcome" : "loading")
{
    m_timer.setSingleShot(true);
    connect(&m_timer, &QTimer::timeout, this, [this] { request("Status"); });
}

bool Setup::active() const
{
    return running.contains(m_stage) || m_stage == "starting" || m_stage == "unknown";
}

QString Setup::capacity(qint64 bytes) const
{
    return QLocale("pt_BR").formattedDataSize(qMax<qint64>(0, bytes), 1, QLocale::DataSizeSIFormat);
}

void Setup::connectInstaller()
{
    if (m_welcome || m_busy || (active() && m_stage != "unknown") || m_stage == "done") return;
    m_timer.stop();
    if (m_stage != "unknown") {
        m_disks.clear();
        m_selection.clear();
        m_stage = "loading";
        m_error.clear();
    }
    request("Status");
}

void Setup::choose(int row)
{
    if (m_stage != "select" || m_busy || row < 0 || row >= m_disks.size()) return;
    const auto disk = m_disks.at(row).toMap();
    if (!disk.value("reason").toString().isEmpty()) return;
    m_selection = disk;
    emit changed();
}

void Setup::review()
{
    if (m_stage != "select" || m_busy || m_selection.isEmpty()) return;
    m_stage = "review";
    emit changed();
}

void Setup::back()
{
    if (m_stage != "review" || m_busy) return;
    emit discardPassphrases();
    m_stage = "select";
    emit changed();
}

bool Setup::validPassphrase(const QString &value) const
{
    if (value.size() < 12 || value.size() > 128) return false;
    bool letter = false, digit = false;
    for (const auto c : value) {
        if (c.unicode() < 0x21 || c.unicode() > 0x7e) return false;
        letter |= c.isLetter();
        digit |= c.isDigit();
    }
    return letter && digit;
}

void Setup::start(const QString &word, bool agreed, const QString &passphrase,
                  const QString &confirmation)
{
    if (m_welcome || m_busy || m_stage != "review" || !agreed || word != "APAGAR"
        || m_selection.isEmpty() || !m_selection.value("reason").toString().isEmpty()) return;
    const auto path = m_selection.value("path").toString();
    QVariantList arguments{path, m_selection.value("seq").toString(), "INSTALL SEVEN TO " + path};
    if (m_encrypted) {
        if (!validPassphrase(passphrase) || passphrase != confirmation) return;
        const auto descriptor = passphrasePipe(passphrase);
        emit discardPassphrases();
        if (!descriptor.isValid()) {
            issue("Não foi possível preparar o envio seguro da senha.");
            return;
        }
        arguments.append(QVariant::fromValue(descriptor));
    } else if (!passphrase.isEmpty() || !confirmation.isEmpty()) {
        return;
    }
    m_stage = "starting";
    m_written = 0;
    request(m_encrypted ? "StartEncrypted" : "Start", arguments);
}

void Setup::reboot()
{
    if (!m_welcome && m_stage == "done" && !m_busy) request("Reboot");
}

void Setup::issue(const QString &message)
{
    m_error = message;
    // A perda da resposta não interrompe a gravação. Nunca reenviar o pedido.
    if (active()) {
        m_stage = "unknown";
        m_timer.start(3000);
    } else if (m_stage != "done") {
        m_stage = "failed";
    }
    emit changed();
}

void Setup::reply(const QString &method, const QJsonObject &result)
{
    const auto error = result.value("error").toString().left(320);
    if (method == "Reboot") {
        m_error = error;
        emit changed();
        return;
    }
    if (method == "Inspect") {
        const auto layout = result.value("layout").toString();
        const auto size = result.value("size").toInteger();
        // Só serviços antigos omitem o campo. Uma nova inspeção não pode
        // remover a proteção anunciada antes, inclusive depois de uma falha.
        if (layout == "erofs" || result.contains("encryption")) m_encrypted = true;
        if (error.isEmpty() && m_encrypted &&
            ((layout != "apfs" && layout != "erofs") || result.value("encryption").toString() != "luks2")) {
            issue("Não foi possível confirmar a proteção do volume pessoal. Verifique a mídia de instalação.");
            return;
        }
        if (!error.isEmpty() || (layout != "apfs" && layout != "ext4" && layout != "erofs") ||
            size <= 0 || !result.value("disks").isArray()) {
            issue(error.isEmpty() ? "A imagem de instalação está indisponível." : error);
            return;
        }
        m_size = size;
        m_layout = layout;
        m_written = 0;
        m_disks.clear();
        m_selection.clear();
        const auto disks = result.value("disks").toArray();
        for (const auto &item : disks) {
            auto d = item.toObject();
            if (!d.value("path").toString().startsWith("/dev/") || d.value("seq").toString().isEmpty()
                || !d.value("reason").isString() || d.value("size").toInteger() < 1) continue;
            if (d.value("size").toInteger() < size && d.value("reason").toString().isEmpty())
                d.insert("reason", "Espaço insuficiente");
            m_disks.append(d.toVariantMap());
        }
        m_stage = "select";
        m_error.clear();
        emit changed();
        return;
    }
    const auto stage = result.value("stage").toString();
    if ((method == "Start" || method == "StartEncrypted") && !error.isEmpty() &&
        (stage.isEmpty() || stage == "idle")) {
        m_stage = "failed";
        issue(error);
        return;
    }
    if (method == "Status" && (stage == "idle" || stage == "failed") && m_stage == "loading") {
        request("Inspect");
        return;
    }
    if (stage == "idle" && active()) {
        m_stage = "failed";
        issue("A operação não foi confirmada. Confira o disco antes de tentar de novo.");
        return;
    }
    if (stage != "done" && stage != "failed" && !running.contains(stage)) {
        issue(error.isEmpty() ? "Aguardando o estado da instalação." : error);
        return;
    }
    m_stage = stage;
    const auto path = result.value("path").toString();
    if (!path.isEmpty() && m_selection.value("path").toString() != path)
        m_selection = {{"path", path}};
    m_size = result.value("size").toInteger(m_size);
    m_written = qBound<qint64>(0, result.value("written").toInteger(), qMax<qint64>(m_size, 0));
    m_error = error;
    if (stage == "failed" && m_error.isEmpty()) m_error = "A instalação não foi concluída.";
    if (active()) m_timer.start(850);
    emit changed();
}

bool Setup::validName(const QString &name) const
{
    static const QRegularExpression allowed(
        QStringLiteral(R"(\A(?=.*[\p{L}\p{N}])[\p{L}\p{M}\p{N} ._’'-]{1,40}\z)"));
    return name.size() <= 40 && allowed.match(name.simplified()).hasMatch();
}

bool Setup::saveProfile(const QString &name, const QString &locale, const QString &keyboard,
                        const QString &wallpaper, bool light)
{
    if (!m_welcome || !validName(name) || (locale != "pt_BR.UTF-8" && locale != "en_US.UTF-8")
        || (keyboard != "br" && keyboard != "us")
        || !QStringList{"aura", "laguna", "horizonte", "aurora"}.contains(wallpaper)) return false;
    const auto base = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
    if (base.isEmpty()) return false;
    const auto dir = QDir(base).filePath("seven/");
    if (!QDir().mkpath(dir)) return false;
    QSettings desktop(dir + "desktop.ini", QSettings::IniFormat);
    desktop.setValue("displayName", name.simplified());
    desktop.setValue("wallpaper", wallpaper);
    desktop.setValue("lightTheme", light);
    desktop.sync();
    return desktop.status() == QSettings::NoError && saveText(dir + "locale", locale)
           && saveText(dir + "keymap", keyboard) && saveText(dir + "welcome-complete", "1");
}
