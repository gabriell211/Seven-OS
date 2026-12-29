#include "SystemBridge.hpp"

#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QLocale>
#include <QLockFile>
#include <QProcessEnvironment>
#include <QProcess>
#include <QRegularExpression>
#include <QSettings>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QSysInfo>
#include <QTextStream>

#include <algorithm>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

namespace {
const QStringList defaultPins = {"seven-browser", "seven-files", "seven-terminal",
                                 "seven-store", "seven-games", "seven-settings"};
// Used for launching, pins and history, including preferences from older desktops.
const QStringList programs = defaultPins + QStringList{"seven-monitor", "seven-mail"};
const QString androidPrefix = QStringLiteral("android:");
const QString androidLauncher = QStringLiteral("/usr/bin/seven-android");
const QString setupProgram = QStringLiteral("/usr/bin/seven-setup");
const QString guardDirectory = QStringLiteral("/run/seven-antivirus");
const QStringList wallpapers = {"aura", "laguna", "horizonte", "aurora"};
const QStringList accents = {"#58d6c7", "#73aaff", "#ac94ff", "#ffad7c"};

bool historyEnabled(const QSettings &settings)
{
    const auto value = settings.value("rememberApps", true).toString().toLower();
    return value == "true" || value == "1";
}

QStringList knownPrograms(const QStringList &items)
{
    QStringList result;
    for (const QString &item : items) {
        if (programs.contains(item) && !result.contains(item)) {
            result.append(item);
        }
    }
    return result;
}

QByteArray readValue(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly)) return {};
    return file.readAll().trimmed();
}

QByteArray regionalSetting(const QString &key)
{
    const QFileInfo info(QDir::home().filePath(".config/seven/" + key));
    if (!info.isFile() || info.isSymLink() || info.size() > 16) return {};
    QFile file(info.filePath());
    if (!file.open(QIODevice::ReadOnly)) return {};
    auto value = file.read(17);
    if (value.endsWith('\n')) value.chop(1);
    return value;
}

QPair<QString, QString> guardPulse()
{
    // Only accept the short, root-owned event record. No path, command or
    // descriptive text from the service is passed through to the desktop.
    const auto path = QFile::encodeName(guardDirectory + "/pulse");
    const int fd = ::open(path.constData(), O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
    if (fd < 0) return {};
    struct stat info{};
    char data[96];
    ssize_t count = -1;
    if (::fstat(fd, &info) == 0 && S_ISREG(info.st_mode) && info.st_uid == 0
        && !(info.st_mode & 0022) && info.st_size > 0 && info.st_size < sizeof(data)) {
        count = ::read(fd, data, sizeof(data));
    }
    ::close(fd);
    if (count <= 0 || count != info.st_size) return {};
    static const QRegularExpression record(QRegularExpression::anchoredPattern(
        QStringLiteral(R"(([a-fA-F0-9]{1,64}) (quarantine|blocked|behavior|warning)\n)")));
    const auto match = record.match(QString::fromLatin1(data, count));
    return {match.captured(1), match.captured(2)};
}
} // namespace

QByteArray SystemBridge::configureRegion()
{
    const auto locale = regionalSetting("locale");
    if (locale == "pt_BR.UTF-8" || locale == "en_US.UTF-8") {
        qputenv("LANG", locale);
        qputenv("LC_ALL", locale);
    }
    const auto layout = regionalSetting("keymap");
    if (layout != "br" && layout != "us") return {};
    qputenv("XKB_DEFAULT_LAYOUT", layout);
    return layout;
}

QString SystemBridge::regionalLocale() const
{
    return qgetenv("LANG") == "en_US.UTF-8" ? "en_US" : "pt_BR";
}

SystemBridge::Session SystemBridge::desktopSession()
{
    // SystemBridge is also used by standalone apps. Only the installed
    // compositor in Seven's own session can start setup.
    if (QCoreApplication::applicationFilePath() != "/usr/bin/seven-desktop"
        || qgetenv("XDG_CURRENT_DESKTOP") != "Seven" || qgetenv("XDG_SESSION_TYPE") != "wayland")
        return Session::Normal;
    const auto args = readValue("/proc/cmdline").simplified().split(' ');
    if (args.contains("seven.recovery=1") || args.contains("systemd.unit=rescue.target"))
        return Session::Normal;
    const bool validation = readValue("/sys/class/dmi/id/product_name") == "SevenOS-Validation";
    if (args.contains("seven.live=1"))
        return !validation && args.contains("seven.setup=1") ? Session::Install : Session::Live;
    if (!validation && args.contains("root=PARTUUID=4e34a8f4-7ef0-48c8-b16a-860bd251e70a")
        && QFileInfo("/var/lib/seven/first-boot").isFile()
        && !QFileInfo::exists(QDir::home().filePath(".config/seven/welcome-complete")))
        return Session::Welcome;
    return Session::Normal;
}

void SystemBridge::startSetup()
{
    if (m_session == Session::Install) launch("seven-setup");
    else if (m_session == Session::Welcome && !startClient(setupProgram, {"--welcome"}))
        emit operationFailed(tr("Não foi possível abrir as boas-vindas do Seven OS."));
}

SystemBridge::SystemBridge(QObject *parent, Session session)
    : QObject(parent), m_session(session)
{
    QDesktopServices::setUrlHandler(QStringLiteral("http"), this, "handleWebAddress");
    QDesktopServices::setUrlHandler(QStringLiteral("https"), this, "handleWebAddress");
    refreshMetrics();

    // All clients use one user-scoped file regardless of their application name.
    m_settingsPath = QDir(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation))
                         .filePath(QStringLiteral("seven/desktop.ini"));
    connect(&m_settingsWatcher, &QFileSystemWatcher::fileChanged,
            this, &SystemBridge::reloadPreferences);
    connect(&m_settingsWatcher, &QFileSystemWatcher::directoryChanged,
            this, &SystemBridge::reloadPreferences);
    auto *fallback = new QTimer(this);
    connect(fallback, &QTimer::timeout, this, &SystemBridge::reloadPreferences);
    fallback->start(2500);
    reloadPreferences();

    m_volumeDelay.setSingleShot(true);
    connect(&m_volumeDelay, &QTimer::timeout, this, [this] { processControl(Control::Audio); });
    const auto appName = QCoreApplication::applicationName();
    if (appName == "Seven Desktop") {
        QDBusConnection::sessionBus().connect({}, "/org/seven/Desktop", "org.seven.Desktop",
                                             "AndroidMessage", this, SLOT(handleAndroidMessage(QString)));
        QDBusConnection::sessionBus().connect({}, "/org/seven/Desktop", "org.seven.Desktop",
                                             "AndroidScanProgress", this, SLOT(handleAndroidScanProgress(int)));
        // An atomic pulse replaces the inode. Watch only its directory, and
        // reattach after a service restart without subscribing to all of /run.
        auto *guard = new QFileSystemWatcher(this);
        auto *pending = new QTimer(guard);
        pending->setSingleShot(true);
        pending->setInterval(120);
        connect(guard, &QFileSystemWatcher::directoryChanged, pending, [pending] {
            if (!pending->isActive()) pending->start();
        });
        connect(pending, &QTimer::timeout, this, [this, guard, previous = guardPulse().first]() mutable {
            if (guard->directories().isEmpty() && QFileInfo(guardDirectory).isDir())
                guard->addPath(guardDirectory);
            const auto [nonce, kind] = guardPulse();
            if (nonce.isEmpty() || nonce == previous) return;
            previous = nonce;
            emit guardAlert(kind);
        });
        connect(fallback, &QTimer::timeout, pending, [guard, pending] {
            if (guard->directories().isEmpty() && !pending->isActive()) pending->start();
        });
        pending->start();
    }
    if (appName == "Seven Desktop" || appName == "seven-settings") {
        auto *poll = new QTimer(this);
        connect(poll, &QTimer::timeout, this, &SystemBridge::refreshDevices);
        poll->start(5000);
        QTimer::singleShot(0, this, &SystemBridge::refreshDevices);
    }
}

QString SystemBridge::desktopUser() const
{
    if (!m_displayName.isEmpty()) return m_displayName;
    const QString user = qEnvironmentVariable("USER").trimmed();
    return user.isEmpty() ? QDir::home().dirName() : user;
}

void SystemBridge::reloadPreferences()
{
    // An atomic QSettings save replaces the file, dropping its inotify watch.
    const QFileInfo file(m_settingsPath);
    const auto directory = file.absolutePath();
    if (!m_settingsWatcher.directories().contains(directory) && QDir().mkpath(directory)) {
        m_settingsWatcher.addPath(directory);
    }
    if (file.exists() && !m_settingsWatcher.files().contains(m_settingsPath)) {
        m_settingsWatcher.addPath(m_settingsPath);
    }

    // Setup commits the marker last. Ignore intermediate writes of desktop.ini,
    // locale and keymap until the complete profile is available.
    if (m_session == Session::Welcome && !m_profileApplied
        && QFileInfo(QDir::home().filePath(".config/seven/welcome-complete")).isFile()) {
        m_profileApplied = true;
        const auto previous = regionalLocale();
        const auto layout = configureRegion();
        QLocale::setDefault(QLocale(regionalLocale()));
        if (previous != regionalLocale()) emit regionalLocaleChanged();
        if (!layout.isEmpty()) emit keyboardLayoutChanged(QString::fromLatin1(layout));
    }

    QSettings settings(m_settingsPath, QSettings::IniFormat);
    settings.sync();
    if (settings.status() == QSettings::AccessError) {
        return;
    }
    const auto flag = [&settings](const QString &key, bool fallback) {
        const auto value = settings.value(key).toString().toLower();
        if (value == "true" || value == "1") return true;
        if (value == "false" || value == "0") return false;
        return fallback;
    };
    const auto choice = [&settings](const QString &key, const QStringList &options) {
        const auto value = settings.value(key).toString().toLower();
        return options.contains(value) ? value : options.first();
    };
    const auto update = [this](auto &field, const auto &value, auto notify) {
        if (field != value) {
            field = value;
            (this->*notify)();
        }
    };
    static const QRegularExpression validName(
        QStringLiteral(R"(\A(?=.*[\p{L}\p{N}])[\p{L}\p{M}\p{N} .’'_-]{1,40}\z)"));
    const auto storedName = settings.value("displayName").toString();
    const auto name = storedName.size() <= 40 ? storedName.simplified() : QString{};
    update(m_displayName, validName.match(name).hasMatch() ? name : QString{}, &SystemBridge::desktopUserChanged);
    update(m_lightTheme, flag("lightTheme", false), &SystemBridge::lightThemeChanged);
    update(m_showClock, flag("showClock", true), &SystemBridge::showClockChanged);
    update(m_showShortcuts, flag("showShortcuts", false), &SystemBridge::showShortcutsChanged);
    update(m_wallpaper, choice("wallpaper", wallpapers), &SystemBridge::wallpaperChanged);
    update(m_accent, choice("accent", accents), &SystemBridge::accentChanged);
    update(m_pinnedApps, knownPrograms(settings.value("pinnedApps", defaultPins).toStringList()),
           &SystemBridge::pinnedAppsChanged);
    update(m_rememberApps, historyEnabled(settings), &SystemBridge::rememberAppsChanged);
    update(m_recentApps, m_rememberApps ? knownPrograms(settings.value("recentApps").toStringList()) : QStringList{},
           &SystemBridge::recentAppsChanged);
}

void SystemBridge::savePreference(const QString &key, const QVariant &value)
{
    QSettings settings(m_settingsPath, QSettings::IniFormat);
    settings.setValue(key, value);
    settings.sync();
    if (settings.status() != QSettings::NoError) {
        emit operationFailed(tr("Não foi possível salvar as preferências do desktop."));
        return;
    }
    reloadPreferences();
}

void SystemBridge::setLightTheme(bool value)
{
    if (value != m_lightTheme) savePreference("lightTheme", value);
}

void SystemBridge::setShowClock(bool value)
{
    if (value != m_showClock) savePreference("showClock", value);
}

void SystemBridge::setShowShortcuts(bool value)
{
    if (value != m_showShortcuts) savePreference("showShortcuts", value);
}

void SystemBridge::setWallpaper(const QString &value)
{
    if (value != m_wallpaper && wallpapers.contains(value)) savePreference("wallpaper", value);
}

void SystemBridge::setAccent(const QString &value)
{
    const auto color = value.toLower();
    if (color != m_accent && accents.contains(color)) savePreference("accent", color);
}

void SystemBridge::setPinnedApps(const QStringList &items)
{
    const auto filtered = knownPrograms(items);
    if (filtered != m_pinnedApps) savePreference("pinnedApps", filtered);
}

void SystemBridge::setRememberApps(bool remember)
{
    changeHistory(remember ? HistoryChange::Resume : HistoryChange::Pause);
}

void SystemBridge::clearRecentApps()
{
    changeHistory(HistoryChange::Clear);
}

void SystemBridge::changeHistory(HistoryChange change, const QString &program, int retries)
{
    // Read the policy under the same lock as launches, even before a different
    // process's preference change reaches our file watcher.
    QLockFile lock(m_settingsPath + ".recents");
    if (!lock.tryLock()) {
        if (retries < 20) {
            QTimer::singleShot(30, this, [this, change, program, retries] {
                changeHistory(change, program, retries + 1);
            });
        } else {
            emit operationFailed(tr("Não foi possível atualizar os aplicativos recentes."));
        }
        return;
    }
    QSettings settings(m_settingsPath, QSettings::IniFormat);
    settings.sync();
    if (settings.status() != QSettings::NoError) {
        emit operationFailed(tr("Não foi possível ler as preferências de privacidade."));
        return;
    }
    if (change == HistoryChange::Launch) {
        if (!historyEnabled(settings) || !programs.contains(program)) return;
        auto recent = knownPrograms(settings.value("recentApps").toStringList());
        if (!recent.isEmpty() && recent.first() == program) return;
        recent.removeAll(program);
        recent.prepend(program);
        settings.setValue("recentApps", recent);
    } else {
        if (change != HistoryChange::Clear) {
            settings.setValue("rememberApps", change == HistoryChange::Resume);
        }
        if (change != HistoryChange::Resume) settings.remove("recentApps");
    }
    settings.sync();
    if (settings.status() != QSettings::NoError) {
        emit operationFailed(tr("Não foi possível atualizar os aplicativos recentes."));
        return;
    }
    lock.unlock();
    reloadPreferences();
}

QString SystemBridge::hostname() const
{
    return QSysInfo::machineHostName().isEmpty()
        ? QStringLiteral("seven")
        : QSysInfo::machineHostName();
}

QString SystemBridge::osName() const
{
    const QString pretty = QSysInfo::prettyProductName();
    return pretty.isEmpty() ? QStringLiteral("Seven OS") : pretty;
}

QString SystemBridge::kernel() const
{
    return QSysInfo::kernelType() + QStringLiteral(" ") + QSysInfo::kernelVersion();
}

double SystemBridge::cpuPercent() const
{
    return m_cpuPercent;
}

double SystemBridge::memoryPercent() const
{
    return m_memoryPercent;
}

double SystemBridge::diskPercent() const
{
    return m_diskPercent;
}

static bool executableFile(const QString &path)
{
    const QFileInfo file(path);
    return file.isFile() && file.isExecutable();
}

bool SystemBridge::wineInstalled() const
{
    return executableFile(QStringLiteral("/usr/bin/wine"))
        && executableFile(QStringLiteral("/usr/bin/seven-winexec"))
        && executableFile(QStringLiteral("/usr/bin/seven-wininstall"));
}

bool SystemBridge::isInstalled(const QString &program) const
{
    return programs.contains(program)
        && executableFile(QStringLiteral("/usr/bin/") + program)
        && (program != QStringLiteral("seven-terminal") || executableFile(QStringLiteral("/usr/bin/foot")));
}

bool SystemBridge::startClient(const QString &program, const QStringList &arguments)
{
    // The compositor owns EGLFS. Its clients must connect to the Wayland socket.
    QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
    env.insert(QStringLiteral("QT_QPA_PLATFORM"), QStringLiteral("wayland"));
    env.insert(QStringLiteral("WAYLAND_DISPLAY"), QStringLiteral("wayland-0"));
    env.remove(QStringLiteral("QT_QPA_EGLFS_ALWAYS_SET_MODE"));
    // Let Qt clients use hardware-backed Wayland buffers on virtio-gpu-gl
    // when the compositor negotiated the EGL integration. Explicit choices win.
    if (QCoreApplication::instance()->property("sevenWaylandGpu").toBool()
        && !env.contains("QT_QUICK_BACKEND") && !env.contains("QSG_RHI_BACKEND"))
        env.insert(QStringLiteral("QSG_RHI_BACKEND"), QStringLiteral("opengl"));
    QProcess process;
    process.setProcessEnvironment(env);
    process.setProgram(program);
    process.setArguments(arguments);
    return process.startDetached();
}

static bool isWebAddress(const QUrl &url)
{
    return url.isValid() && !url.host().isEmpty() && !url.authority().contains('@')
        && (url.scheme() == QStringLiteral("https") || url.scheme() == QStringLiteral("http"));
}

bool SystemBridge::openWebLink(const QUrl &url)
{
    // Let GIO resolve the user's preferred browser for links and .url files.
    return isWebAddress(url)
        && startClient(QStringLiteral("/usr/bin/xdg-open"), {url.toString(QUrl::FullyEncoded)});
}

void SystemBridge::handleWebAddress(const QUrl &url)
{
    if (!openWebLink(url)) {
        emit operationFailed(tr("Não foi possível abrir o link no navegador padrão."));
    }
}

bool SystemBridge::openBrowser(const QString &address, bool newWindow)
{
    QStringList arguments;
    if (newWindow) {
        arguments << QStringLiteral("--new-window");
    }
    if (!address.isEmpty()) {
        const QUrl url(address.trimmed(), QUrl::StrictMode);
        if (!isWebAddress(url)) {
            emit operationFailed(tr("Informe um endereço HTTP ou HTTPS válido, sem credenciais."));
            return false;
        }
        arguments << url.toString(QUrl::FullyEncoded);
    }

    if (isInstalled(QStringLiteral("seven-browser"))
        && startClient(QStringLiteral("/usr/bin/seven-browser"), arguments)) {
        changeHistory(HistoryChange::Launch, "seven-browser");
        return true;
    }
    emit operationFailed(tr("Não foi possível abrir o Seven Browser."));
    return false;
}

bool SystemBridge::openPrivateBrowser()
{
    if (isInstalled("seven-browser") && startClient("/usr/bin/seven-browser", {"--private"})) {
        return true;
    }
    emit operationFailed(tr("Não foi possível abrir a janela privada."));
    return false;
}

void SystemBridge::handleAndroidScanProgress(int stage)
{
    // Only the copy phase measures bytes. Later values are milestones.
    if ((stage >= -1 && stage <= 30) || stage == 35 || stage == 85 || stage == 100)
        emit androidScanProgress(stage);
}

void SystemBridge::handleAndroidMessage(const QString &message)
{
    // Session signals can come from any local client. Accept only a short,
    // plain-text notice, without control characters or directional overrides.
    static const QRegularExpression controls(QStringLiteral(R"([\p{Cc}\p{Cf}\p{Zl}\p{Zp}]+)"));
    auto text = message.left(180);
    if (!text.isEmpty() && text.back().isHighSurrogate()) text.chop(1);
    text = text.replace(controls, QStringLiteral(" ")).simplified();
    if (!text.isEmpty()) emit androidMessage(text);
}

QVariantMap SystemBridge::androidApps() const
{
    const auto path = QDir(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation))
                          .filePath("seven/android-apps.ini");
    const QFileInfo file(path);
    if (!file.isFile() || file.isSymLink() || !file.isReadable()) return {};

    static const QRegularExpression packageId(QRegularExpression::anchoredPattern(
        QStringLiteral(R"([A-Za-z][A-Za-z0-9_]*(?:\.[A-Za-z][A-Za-z0-9_]*)+)")));
    QSettings catalog(path, QSettings::IniFormat);
    catalog.sync();
    catalog.beginGroup("apps");
    QVariantMap entries;
    const auto keys = catalog.childKeys();
    for (const auto &key : keys) {
        // A stale menu can outlive the Android process that exported it.
        if (key == "com.google.android.gms" || !packageId.match(key).hasMatch()) continue;
        const auto name = catalog.value(key).toString().simplified();
        if (!name.isEmpty()) entries.insert(androidPrefix + key, name);
    }
    return catalog.status() == QSettings::NoError ? entries : QVariantMap{};
}

bool SystemBridge::launch(const QString &program)
{
    if (program == "seven-guard" || program == "seven-guard-center") {
        if (executableFile(QStringLiteral("/usr/bin/seven-guard-center"))
            && startClient(QStringLiteral("/usr/bin/seven-guard-center")))
            return true;
        // Older installations can still reach the firewall from the menu.
        if (program == "seven-guard" && isInstalled("seven-settings")
            && startClient("/usr/bin/seven-settings", {"--guard"}))
            return true;
        emit operationFailed(tr("Não foi possível abrir a Central de Segurança do Seven Guard."));
        return false;
    }
    if (program == "seven-setup") {
        if (liveSession() && startClient(setupProgram, {"--install"})) return true;
        emit operationFailed(tr("Não foi possível abrir o instalador do Seven OS."));
        return false;
    }
    if (program.startsWith(androidPrefix)) {
        // The menu may still contain a shortcut removed in another process.
        if (androidApps().contains(program) && executableFile(androidLauncher)
            && startClient(androidLauncher, {"--launch", program.mid(androidPrefix.size())})) {
            return true;
        }
        emit operationFailed(tr("Não foi possível abrir o aplicativo Android."));
        return false;
    }
    if (isInstalled(program) && startClient(QStringLiteral("/usr/bin/") + program)) {
        changeHistory(HistoryChange::Launch, program);
        return true;
    }
    emit operationFailed(tr("Não foi possível abrir %1.").arg(program));
    return false;
}

void SystemBridge::refreshDevices()
{
    for (auto control : {Control::Wifi, Control::Audio}) {
        auto &queue = control == Control::Wifi ? m_wifi : m_audio;
        if (!queue.busy) {
            queue.read = true;
            processControl(control);
        }
    }
}

void SystemBridge::toggleDesktopWifi()
{
    if (m_desktopWifi < 0) {
        emit operationFailed(tr("O rádio Wi-Fi está indisponível."));
        refreshDevices();
        return;
    }
    m_wifi.toggle = !m_wifi.toggle;
    processControl(Control::Wifi);
}

void SystemBridge::setDesktopVolume(int percent)
{
    // Combine rapid slider movement into one final command.
    m_requestedVolume = std::clamp(percent, 0, 100);
    m_volumeDelay.start(75);
}

void SystemBridge::toggleMute()
{
    m_audio.toggle = !m_audio.toggle;
    processControl(Control::Audio);
}

void SystemBridge::processControl(Control control)
{
    const bool wifi = control == Control::Wifi;
    auto &queue = wifi ? m_wifi : m_audio;
    if (queue.busy) return;

    const bool reading = queue.read;
    const QString sink = QStringLiteral("@DEFAULT_AUDIO_SINK@");
    QStringList args;
    if (reading) {
        queue.read = false;
        args = wifi ? QStringList{"--terse", "--colors", "no", "--fields", "WIFI-HW,WIFI", "general", "status"}
                    : QStringList{"get-volume", sink};
    } else if (queue.toggle) {
        queue.toggle = false;
        if (wifi && m_desktopWifi < 0) {
            emit operationFailed(tr("O rádio Wi-Fi está indisponível."));
            return;
        }
        args = wifi ? QStringList{"radio", "wifi", m_desktopWifi == 1 ? "off" : "on"}
                    : QStringList{"set-mute", sink, "toggle"};
    } else if (!wifi && m_requestedVolume >= 0 && !m_volumeDelay.isActive()) {
        args = {"set-volume", "--limit", "1.0", sink, QString::number(m_requestedVolume) + "%"};
        m_requestedVolume = -1;
    } else {
        return;
    }

    queue.busy = true;
    auto *process = new QProcess(this);
    auto env = QProcessEnvironment::systemEnvironment();
    env.insert("LC_ALL", "C");
    process->setProcessEnvironment(env);
    const auto complete = [this, control, process, reading](bool ok) {
        const bool isWifi = control == Control::Wifi;
        auto &pending = isWifi ? m_wifi : m_audio;
        process->deleteLater();
        if (reading) {
            updateControl(control, ok ? QString::fromUtf8(process->readAllStandardOutput()).trimmed()
                                      : QString{});
        } else {
            // Read back the actual state after each write, including denied operations.
            pending.read = true;
            if (!ok) {
                emit operationFailed(isWifi ? tr("Não foi possível alterar o Wi-Fi.")
                                            : tr("Não foi possível alterar o áudio."));
            }
        }
        pending.busy = false;
        processControl(control);
    };
    connect(process, &QProcess::errorOccurred, this, [complete](QProcess::ProcessError error) {
        if (error == QProcess::FailedToStart) complete(false);
    });
    connect(process, &QProcess::finished, this, [complete](int code, QProcess::ExitStatus status) {
        complete(status == QProcess::NormalExit && code == 0);
    });
    QTimer::singleShot(6000, process, &QProcess::kill);
    process->start(wifi ? "/usr/bin/nmcli" : "/usr/bin/wpctl", args);
}

void SystemBridge::updateControl(Control control, const QString &output)
{
    if (control == Control::Wifi) {
        int state = -1;
        if (output == "enabled:enabled") {
            state = 1;
        } else if (output == "enabled:disabled" || output.startsWith("disabled:")) {
            state = 0;
        }
        if (state == m_desktopWifi) return;
        m_desktopWifi = state;
    } else {
        static const QRegularExpression volumePattern(
            QStringLiteral(R"(^Volume:\s+([0-9]+(?:\.[0-9]+)?)(?:\s+(\[MUTED\]))?$)"));
        const auto match = volumePattern.match(output);
        bool valid = false;
        const double ratio = match.captured(1).toDouble(&valid);
        const int volume = valid ? qRound(std::clamp(ratio, 0.0, 1.0) * 100) : -1;
        const bool muted = valid && !match.captured(2).isEmpty();
        if (volume == m_desktopVolume && muted == m_desktopMuted) return;
        m_desktopVolume = volume;
        m_desktopMuted = muted;
    }
    emit desktopDevicesChanged();
}

void SystemBridge::refreshMetrics()
{
    QFile stat(QStringLiteral("/proc/stat"));
    if (stat.open(QIODevice::ReadOnly | QIODevice::Text)) {
        const QString line = QString::fromUtf8(stat.readLine()).trimmed();
        const QStringList fields = line.split(' ', Qt::SkipEmptyParts);

        if (fields.size() >= 5 && fields[0] == QStringLiteral("cpu")) {
            quint64 values[8]{}; // guest and guest_nice are already included in user and nice.
            const int valueCount = std::min(8, static_cast<int>(fields.size() - 1));

            for (int i = 0; i < valueCount; ++i) {
                bool ok = false;
                values[i] = fields[i + 1].toULongLong(&ok);
                if (!ok) {
                    values[i] = 0;
                }
            }

            const quint64 idle = values[3] + values[4];
            quint64 total = 0;
            for (int i = 0; i < valueCount; ++i) {
                total += values[i];
            }

            if (m_previousCpuTotal > 0 && total > m_previousCpuTotal) {
                const quint64 totalDelta = total - m_previousCpuTotal;
                const quint64 idleDelta = idle >= m_previousCpuIdle
                    ? idle - m_previousCpuIdle
                    : 0;

                if (totalDelta > 0) {
                    m_cpuPercent = std::clamp(
                        (1.0 - (static_cast<double>(idleDelta) / static_cast<double>(totalDelta))) * 100.0,
                        0.0,
                        100.0
                    );
                }
            }

            m_previousCpuTotal = total;
            m_previousCpuIdle = idle;
        }
    }

    QFile meminfo(QStringLiteral("/proc/meminfo"));
    if (meminfo.open(QIODevice::ReadOnly | QIODevice::Text)) {
        quint64 totalKb = 0;
        quint64 availableKb = 0;

        // procfs reports a zero file size, so atEnd() can be true before the first read.
        QTextStream stream(&meminfo);
        QString line;
        bool hasAvailable = false;
        while (stream.readLineInto(&line)) {
            const auto parts = line.split(':');
            if (parts.size() != 2) {
                continue;
            }

            bool ok = false;
            const quint64 value = parts[1].trimmed().section(' ', 0, 0).toULongLong(&ok);
            if (!ok) {
                continue;
            }

            if (parts[0] == QStringLiteral("MemTotal")) {
                totalKb = value;
            } else if (parts[0] == QStringLiteral("MemAvailable")) {
                availableKb = value;
                hasAvailable = true;
            }
        }

        if (totalKb > 0 && hasAvailable) {
            const double used = static_cast<double>(totalKb - std::min(totalKb, availableKb));
            m_memoryPercent = std::clamp(
                (used / static_cast<double>(totalKb)) * 100.0,
                0.0,
                100.0
            );
        }
    }

    const QStorageInfo root = QStorageInfo::root();
    if (root.isValid() && root.bytesTotal() > 0) {
        const auto used = root.bytesTotal() - root.bytesAvailable();
        m_diskPercent = std::clamp(
            (static_cast<double>(used) / static_cast<double>(root.bytesTotal())) * 100.0,
            0.0,
            100.0
        );
    }

    emit metricsChanged();
}

void SystemBridge::powerOff()
{
    requestPower(QStringLiteral("PowerOff"));
}

void SystemBridge::reboot()
{
    requestPower(QStringLiteral("Reboot"));
}

void SystemBridge::requestPower(const QString &method)
{
    if (m_powerPending) {
        return;
    }
    const auto bus = QDBusConnection::systemBus();
    if (!bus.isConnected()) {
        emit operationFailed(tr("A conexão com o D-Bus do sistema está indisponível."));
        return;
    }
    auto call = QDBusMessage::createMethodCall(
        QStringLiteral("org.freedesktop.login1"),
        QStringLiteral("/org/freedesktop/login1"),
        QStringLiteral("org.freedesktop.login1.Manager"), method);
    // Do not bypass inhibitors or request an interactive authorization prompt.
    call << false;
    m_powerPending = true;
    emit powerPendingChanged();
    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call, 10000), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this](QDBusPendingCallWatcher *pending) {
        const QDBusPendingReply<> reply = *pending;
        pending->deleteLater();
        m_powerPending = false;
        emit powerPendingChanged();
        if (reply.isError()) {
            emit operationFailed(tr("Falha no controle de energia. %1").arg(reply.error().message()));
        }
    });
}
