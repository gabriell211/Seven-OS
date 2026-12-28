#include "Setup.hpp"
#include <QDir>
#include <QJsonArray>
#include <QLocale>
#include <QRegularExpression>
#include <QSaveFile>
#include <QSettings>
#include <QStandardPaths>
#include <utility>

namespace {
const QStringList running{"verify", "write", "partition", "resize", "sync"};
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
    m_stage = "select";
    emit changed();
}

void Setup::start(const QString &word, bool agreed)
{
    if (m_welcome || m_busy || m_stage != "review" || !agreed || word != "APAGAR"
        || m_selection.isEmpty() || !m_selection.value("reason").toString().isEmpty()) return;
    const auto path = m_selection.value("path").toString();
    m_stage = "starting";
    m_written = 0;
    request("Start", {path, m_selection.value("seq").toString(), "INSTALL SEVEN TO " + path});
}

void Setup::reboot()
{
    if (!m_welcome && m_stage == "done" && !m_busy) request("Reboot");
}

void Setup::issue(const QString &message)
{
    m_error = message;
    // Losing a reply to Start does not mean the disk writer stopped. Never repeat Start.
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
        if (!error.isEmpty() || (layout != "apfs" && layout != "ext4") ||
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
    if (method == "Start" && !error.isEmpty() && (stage.isEmpty() || stage == "idle")) {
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
