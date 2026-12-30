#include "SystemBridge.hpp"

#include <QClipboard>
#include <QCollator>
#include <QDateTime>
#include <QGuiApplication>
#include <QMimeData>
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
#include <QPoint>
#include <QHash>
#include <QProcessEnvironment>
#include <QProcess>
#include <QRegularExpression>
#include <QSettings>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QSysInfo>
#include <QTemporaryFile>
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
        connect(&m_desktopWatcher, &QFileSystemWatcher::directoryChanged,
                this, &SystemBridge::desktopItemsChanged);
        refreshDesktop();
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
    const int size = settings.value("desktopIconSize", 48).toInt();
    update(m_iconSize, (size == 32 || size == 64) ? size : 48, &SystemBridge::desktopLayoutChanged);
    update(m_autoArrange, flag("desktopAutoArrange", false), &SystemBridge::desktopLayoutChanged);
    update(m_snapToGrid, flag("desktopSnapToGrid", true), &SystemBridge::desktopLayoutChanged);
    update(m_desktopSort, choice("desktopSort", {"name", "size", "type", "modified"}),
           &SystemBridge::desktopLayoutChanged);
    update(m_showClock, flag("showClock", true), &SystemBridge::showClockChanged);
    update(m_showShortcuts, flag("showShortcuts", true), &SystemBridge::showShortcutsChanged);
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
        && executableFile(QStringLiteral("/usr/bin/seven-winexec"));
}

bool SystemBridge::isInstalled(const QString &program) const
{
    return programs.contains(program)
        && executableFile(QStringLiteral("/usr/bin/") + program)
        && (program != QStringLiteral("seven-terminal") || executableFile(QStringLiteral("/usr/bin/foot")));
}

static QProcessEnvironment clientEnvironment()
{
    // The compositor owns EGLFS. Its clients must connect to the Wayland socket.
    QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
    env.insert(QStringLiteral("QT_QPA_PLATFORM"), QStringLiteral("wayland"));
    env.insert(QStringLiteral("WAYLAND_DISPLAY"), QStringLiteral("wayland-0"));
    env.remove(QStringLiteral("QT_QPA_EGLFS_ALWAYS_SET_MODE"));
    env.remove(QStringLiteral("QT_QPA_EGLFS_KMS_CONFIG"));
    // Let Qt clients use hardware-backed Wayland buffers on virtio-gpu-gl
    // when the compositor negotiated the EGL integration. Explicit choices win.
    if (QCoreApplication::instance()->property("sevenWaylandGpu").toBool()
        && !env.contains("QT_QUICK_BACKEND") && !env.contains("QSG_RHI_BACKEND"))
        env.insert(QStringLiteral("QSG_RHI_BACKEND"), QStringLiteral("opengl"));
    return env;
}

bool SystemBridge::startClient(const QString &program, const QStringList &arguments)
{
    QProcess process;
    process.setProcessEnvironment(clientEnvironment());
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

// Desktop entries contain data or allow-listed application identifiers only.
// Never interpret an arbitrary Exec field or a path as a shell command.
namespace {
const QStringList desktopApps{"seven-files", "seven-browser", "seven-settings"};
const QString linkSuffix = QStringLiteral(".seven-link");
const QString storePrefix = QStringLiteral("store:");
bool storeId(const QString &id)
{
    static const QRegularExpression valid(QRegularExpression::anchoredPattern(
        QStringLiteral("[a-z0-9][a-z0-9+._-]{0,63}")));
    return valid.match(id).hasMatch();
}

QString desktopDirectory(bool create = false)
{
    const auto home = QDir::home().canonicalPath();
    if (home.isEmpty()) return {};
    const auto configured = QStandardPaths::writableLocation(QStandardPaths::DesktopLocation);
    QString folder = QDir(home).filePath(QStringLiteral("Área de Trabalho"));
    if (QFileInfo(configured).absolutePath() == home &&
        (QFileInfo::exists(configured) || QFileInfo(configured).fileName() != "Desktop"))
        folder = configured;
    if (create && !QFileInfo::exists(folder) && !QDir().mkdir(folder)) return {};
    const QFileInfo info(folder);
    if (info.isSymLink() || !info.isDir() || info.ownerId() != getuid()
        || info.canonicalFilePath() != folder || info.absolutePath() != home) return {};
    return folder;
}

bool desktopFile(const QFileInfo &f)
{
    const auto dir = desktopDirectory();
    return !dir.isEmpty() && f.isAbsolute() && f.absolutePath() == dir && !f.isHidden()
        && f.canonicalFilePath() == f.filePath() && !f.isSymLink()
        && f.ownerId() == getuid() && (f.isDir() || f.isFile());
}

QString shortcutTarget(const QFileInfo &f)
{
    if (!f.isFile() || !f.fileName().endsWith(linkSuffix) || f.size() > 100) return {};
    const auto id = QString::fromUtf8(readValue(f.filePath()));
    if (id.startsWith(storePrefix) && storeId(id.mid(storePrefix.size()))) return id;
    return programs.contains(id) ? id : QString{};
}

QString positionKey(const QString &id)
{
    return "desktopPositions/" + QString::fromLatin1(QFileInfo(id).fileName().toUtf8().toHex());
}

QByteArray desktopIdentity(const QString &path)
{
    struct stat st{};
    if (path.isEmpty() || ::lstat(QFile::encodeName(path).constData(), &st)
        || !(S_ISREG(st.st_mode) || S_ISDIR(st.st_mode))) return {};
    return QByteArray::number(qulonglong(st.st_dev)) + '/' + QByteArray::number(qulonglong(st.st_ino))
        + '/' + QByteArray::number(qlonglong(st.st_size)) + '/' + QByteArray::number(qlonglong(st.st_mtim.tv_sec))
        + '/' + QByteArray::number(qlonglong(st.st_mtim.tv_nsec));
}

QString clipboardFile()
{
    if (!qobject_cast<QGuiApplication *>(QCoreApplication::instance())) return {};
    const auto *mime = QGuiApplication::clipboard()->mimeData();
    if (!mime || !mime->hasUrls()) return {};
    const auto urls = mime->urls();
    if (urls.size() != 1 || !urls.first().isLocalFile()) return {};
    const QFileInfo file(urls.first().toLocalFile());
    const auto path = file.canonicalFilePath();
    if (!file.isFile() || file.isSymLink() || file.isHidden() || file.ownerId() != getuid()
        || !path.startsWith(QDir::home().canonicalPath() + '/') || file.size() > 64LL * 1024 * 1024)
        return {};
    return path;
}

QString uniqueDesktopName(const QString &dir, const QString &base, const QString &extension)
{
    for (int i = 1; i < 10000; ++i) {
        const auto name = base + (i == 1 ? QString{} : QStringLiteral(" (%1)").arg(i)) + extension;
        const QFileInfo f(QDir(dir), name);
        if (!f.exists() && !f.isSymLink()) return f.filePath();
    }
    return {};
}
}

void SystemBridge::setDesktopIconSize(int size)
{
    if (size == 32 || size == 48 || size == 64) savePreference("desktopIconSize", size);
}

void SystemBridge::setDesktopAutoArrange(bool enabled)
{
    savePreference("desktopAutoArrange", enabled);
    emit desktopItemsChanged();
}

void SystemBridge::setDesktopSnapToGrid(bool enabled)
{
    savePreference("desktopSnapToGrid", enabled);
    emit desktopItemsChanged();
}

void SystemBridge::setDesktopSort(const QString &order)
{
    if (!QStringList{"name", "size", "type", "modified"}.contains(order)) return;
    QSettings settings(m_settingsPath, QSettings::IniFormat);
    settings.remove("desktopPositions");
    settings.sync();
    savePreference("desktopSort", order);
    emit desktopItemsChanged();
}

void SystemBridge::refreshDesktop()
{
    const auto dir = desktopDirectory(true);
    if (!dir.isEmpty() && !m_desktopWatcher.directories().contains(dir))
        m_desktopWatcher.addPath(dir);
    emit desktopItemsChanged();
}

QVariantList SystemBridge::desktopItems() const
{
    const QHash<QString, QString> names{{"seven-files", "Arquivos"}, {"seven-browser", "Seven Browser"},
                                         {"seven-settings", "Configurações"}};
    QSettings prefs(m_settingsPath, QSettings::IniFormat);
    QVariantList items;
    auto add = [&](const QString &name, const QString &kind, const QString &path,
                   const QString &app, qint64 size, qint64 modified) {
        const auto key = positionKey(path.isEmpty() ? app : path);
        const auto pos = prefs.value(key, QPoint(-1, -1)).toPoint();
        items.append(QVariantMap{{"name", name}, {"kind", kind}, {"path", path}, {"app", app},
                                 {"size", size}, {"modified", modified},
                                 {"x", m_autoArrange ? -1 : pos.x()}, {"y", m_autoArrange ? -1 : pos.y()}});
    };
    for (const auto &app : desktopApps) add(names.value(app), "app", {}, app, 0, 0);
    const auto dir = desktopDirectory();
    if (!dir.isEmpty()) {
        const auto files = QDir(dir).entryInfoList(QDir::Dirs | QDir::Files | QDir::NoDotAndDotDot | QDir::NoSymLinks);
        for (const auto &file : files) {
            if (!desktopFile(file)) continue;
            const auto app = shortcutTarget(file);
            const QString kind = !app.isEmpty() ? "shortcut" : file.isDir() ? "folder"
                : file.suffix().toLower() == "txt" ? "text" : "file";
            add(app.isEmpty() ? file.fileName() : file.completeBaseName(), kind, file.filePath(), app,
                file.isDir() ? 0 : file.size(), file.lastModified().toMSecsSinceEpoch());
        }
    }
    QCollator collator(QLocale("pt_BR"));
    collator.setCaseSensitivity(Qt::CaseInsensitive);
    collator.setNumericMode(true);
    std::stable_sort(items.begin(), items.end(), [&](const QVariant &a, const QVariant &b) {
        const auto left = a.toMap(), right = b.toMap();
        if (m_desktopSort == "size" || m_desktopSort == "modified") {
            const auto x = left.value(m_desktopSort).toLongLong(), y = right.value(m_desktopSort).toLongLong();
            if (x != y) return x > y;
        } else if (m_desktopSort == "type") {
            auto type = [](const QVariantMap &item) {
                return item.value("kind").toString() + QFileInfo(item.value("path").toString()).suffix().toLower();
            };
            if (type(left) != type(right)) return type(left) < type(right);
        }
        return collator.compare(left.value("name").toString(), right.value("name").toString()) < 0;
    });
    return items;
}

bool SystemBridge::moveDesktopItem(const QString &id, int x, int y)
{
    if (m_autoArrange || x < 0 || y < 0 || x > 65535 || y > 65535
        || (!desktopApps.contains(id) && !desktopFile(QFileInfo(id)))) return false;
    QSettings settings(m_settingsPath, QSettings::IniFormat);
    settings.setValue(positionKey(id), QPoint(x, y));
    settings.sync();
    return settings.status() == QSettings::NoError;
}

bool SystemBridge::desktopResult(bool ok, const QString &error)
{
    if (!ok) emit desktopError(error);
    return ok;
}

bool SystemBridge::openWindowsFile(const QString &path)
{
    const QFileInfo source(path);
    const auto suffix = source.suffix().toLower();
    const QFileInfo target(source.canonicalFilePath());
    if ((suffix != "exe" && suffix != "msi") || target.suffix().toLower() != suffix
        || !target.isFile() || !target.isReadable() || !executableFile("/usr/bin/wine"))
        return false;
    // One launcher owns scanning, per-program prefixes and WoW64 for both formats.
    return startClient(QStringLiteral("/usr/bin/seven-winexec"), {target.absoluteFilePath()});
}

bool SystemBridge::openDesktopItem(const QString &path)
{
    const QFileInfo file(path);
    if (!desktopFile(file)) return desktopResult(false, "O item não está disponível.");
    const auto app = shortcutTarget(file);
    if (app.startsWith(storePrefix)) {
        const auto id = app.mid(storePrefix.size());
        const QString error = tr("Não foi possível abrir o aplicativo. Confira a instalação na Seven Store.");
        if (id == "steam")
            return desktopResult(startClient("/usr/bin/seven-steam", {"launch"}), error);
        // The catalog verifies membership and installed state. Never use the
        // contents of a desktop file as an executable or a command line.
        auto *process = new QProcess(this);
        process->setProcessEnvironment(clientEnvironment());
        process->setStandardOutputFile(QProcess::nullDevice());
        process->setStandardErrorFile(QProcess::nullDevice());
        connect(process, &QProcess::errorOccurred, this, [this, process, error](QProcess::ProcessError e) {
            if (e == QProcess::FailedToStart) {
                process->deleteLater();
                emit desktopError(error);
            }
        });
        connect(process, &QProcess::finished, this, [this, process, error](int code, QProcess::ExitStatus status) {
            process->deleteLater();
            if (status != QProcess::NormalExit || code != 0) emit desktopError(error);
        });
        process->start("/usr/bin/seven-catalog", {"launch", id}, QIODevice::ReadOnly);
        return true;
    }
    if (!app.isEmpty()) return launch(app);
    if (file.isDir()) return desktopResult(startClient("/usr/bin/seven-files", {"--folder", path}),
                                           "Não foi possível abrir a pasta.");
    const auto suffix = file.suffix().toLower();
    if (suffix == "exe" || suffix == "msi")
        return desktopResult(openWindowsFile(path), "Não foi possível iniciar o aplicativo Windows.");
    if (suffix == "apk")
        return desktopResult(startClient(androidLauncher, {path}), "Não foi possível verificar o APK.");
    if (suffix == "txt" && !file.isExecutable())
        return desktopResult(startClient("/usr/libexec/seven-text", {path}), "Não foi possível abrir o documento.");
    if (file.isExecutable() || suffix == "desktop" || suffix == "seven-link")
        return desktopResult(false, "Abra o item em Arquivos para conferir seu conteúdo.");
    return desktopResult(startClient("/usr/bin/gio", {"open", path}), "Não foi possível abrir o arquivo.");
}

bool SystemBridge::createStoreShortcut(const QString &id, const QString &title)
{
    const QString error = tr("Aplicativo instalado, mas não foi possível criar o atalho na área de trabalho.");
    if (!storeId(id)) return desktopResult(false, error);
    const auto folder = desktopDirectory(true);
    if (folder.isEmpty()) return desktopResult(false, error);
    const QDir dir(folder);
    const auto target = storePrefix + id;
    // Compare the payload, not the display name. Keep renamed and moved links.
    for (const auto &file : dir.entryInfoList({"*" + linkSuffix}, QDir::Files | QDir::NoSymLinks)) {
        if (desktopFile(file) && shortcutTarget(file) == target) return true;
    }
    auto name = title.simplified().replace('/', '-');
    if (name.isEmpty() || name.startsWith('.') || name.toUtf8().size() > 230
        || name.contains(QRegularExpression("[\\x00-\\x1f]"))) name = id;
    const auto path = uniqueDesktopName(folder, name, linkSuffix);
    const auto data = target.toUtf8();
    // Publish only a complete link. The shell watches the folder for changes.
    QTemporaryFile file(dir.filePath(".seven-store-XXXXXX"));
    if (path.isEmpty() || !file.open() || file.write(data) != data.size() || !file.flush()
        || !file.rename(path)) return desktopResult(false, error);
    file.setAutoRemove(false);
    emit desktopItemsChanged();
    return true;
}

bool SystemBridge::createDesktopItem(const QString &kind, const QString &target)
{
    const auto dir = desktopDirectory(true);
    if (dir.isEmpty()) return desktopResult(false, "A pasta da área de trabalho não está disponível.");
    QString name, suffix;
    QByteArray content;
    if (kind == "folder") name = "Nova pasta";
    else if (kind == "text") { name = "Novo documento de texto"; suffix = ".txt"; }
    else if (kind == "shortcut" && programs.contains(target) && isInstalled(target)) {
        const QHash<QString, QString> labels{{"seven-browser", "Seven Browser"}, {"seven-files", "Arquivos"},
            {"seven-terminal", "Terminal"}, {"seven-store", "Seven Store"}, {"seven-games", "Jogos"},
            {"seven-settings", "Configurações"}, {"seven-monitor", "Monitor do Sistema"}, {"seven-mail", "Seven Mail"}};
        name = labels.value(target) + " - Atalho";
        content = target.toUtf8();
        suffix = linkSuffix;
    } else return desktopResult(false, "Escolha um aplicativo instalado.");
    const auto path = uniqueDesktopName(dir, name, suffix);
    bool ok = false;
    if (!path.isEmpty() && kind == "folder") ok = QDir().mkdir(path);
    else if (!path.isEmpty()) {
        QFile out(path);
        ok = out.open(QIODevice::WriteOnly | QIODevice::NewOnly)
            && out.write(content) == content.size() && out.flush();
    }
    if (!ok) return desktopResult(false, "Não foi possível criar o item.");
    m_undoPath = path;
    m_undoIdentity = desktopIdentity(path);
    setShowShortcuts(true);
    refreshDesktop();
    return true;
}

bool SystemBridge::desktopItemAction(const QString &path, const QString &action, const QString &value)
{
    const QFileInfo file(path);
    if (!desktopFile(file)) return desktopResult(false, "O item não está mais disponível.");
    if (action == "files") return desktopAction("files");
    if (action == "copy" && file.isFile()) {
        auto *mime = new QMimeData;
        mime->setUrls({QUrl::fromLocalFile(path)});
        QGuiApplication::clipboard()->setMimeData(mime);
        return true;
    }
    if (action == "trash") {
        const auto data = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation);
        if (data.isEmpty() || !QDir().mkpath(data) || !QFile::moveToTrash(path))
            return desktopResult(false, "Não foi possível mover o item para a lixeira.");
    } else if (action == "rename") {
        auto name = value.trimmed();
        if (name.isEmpty() || name.startsWith('.') || name.contains('/') || name.contains(QChar::Null)
            || name.toUtf8().size() > 230 || name.contains(QRegularExpression("[\\x00-\\x1f]")))
            return desktopResult(false, "Escolha um nome válido.");
        if (!shortcutTarget(file).isEmpty() && !name.endsWith(linkSuffix)) name += linkSuffix;
        const auto dest = file.dir().filePath(name);
        if (path == dest) return true;
        if (QFileInfo::exists(dest) || QFileInfo(dest).isSymLink() || !QDir().rename(path, dest))
            return desktopResult(false, "Não foi possível renomear. Confira se o nome já está em uso.");
    } else return false;
    if (m_undoPath == path) m_undoPath.clear();
    refreshDesktop();
    return true;
}

bool SystemBridge::desktopAction(const QString &action)
{
    if (action == "display" || action == "personalize")
        return desktopResult(startClient("/usr/bin/seven-settings", {"--" + action}),
                             "Não foi possível abrir as configurações.");
    if (action == "canUndo" || action == "undo") {
        const bool unchanged = !m_undoIdentity.isEmpty() && desktopIdentity(m_undoPath) == m_undoIdentity
            && (!QFileInfo(m_undoPath).isDir() || QDir(m_undoPath).isEmpty(QDir::AllEntries | QDir::Hidden |
                                                                         QDir::System | QDir::NoDotAndDotDot));
        if (action == "canUndo") return unchanged;
        return unchanged && desktopItemAction(m_undoPath, "trash", {});
    }
    if (action == "canPaste") return !clipboardFile().isEmpty();
    const auto dir = desktopDirectory(true);
    if (dir.isEmpty()) return desktopResult(false, "A pasta da área de trabalho não está disponível.");
    if (action == "files")
        return desktopResult(startClient("/usr/bin/seven-files", {"--folder", dir}), "Não foi possível abrir Arquivos.");
    if (action == "terminal")
        return desktopResult(startClient("/usr/libexec/seven-terminal-vte", {"--folder", dir}),
                             "Não foi possível iniciar o Terminal.");
    if (action == "paste") {
        const QFileInfo source(clipboardFile());
        if (!source.isFile()) return desktopResult(false, "Escolha um arquivo local de até 64 MiB para colar.");
        const auto suffix = source.suffix().isEmpty() ? QString{} : "." + source.suffix();
        const auto dest = uniqueDesktopName(dir, source.completeBaseName(), suffix);
        if (dest.isEmpty() || !QFile::copy(source.filePath(), dest))
            return desktopResult(false, "Não foi possível colar o arquivo.");
        QFile::setPermissions(dest, QFileDevice::ReadOwner | QFileDevice::WriteOwner);
        m_undoPath = dest;
        m_undoIdentity = desktopIdentity(dest);
        setShowShortcuts(true);
        refreshDesktop();
        return true;
    }
    return false;
}
