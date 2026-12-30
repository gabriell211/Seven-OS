#pragma once

#include <QFileSystemWatcher>
#include <QObject>
#include <QTimer>
#include <QVariant>
#include <QString>
#include <QStringList>
#include <QUrl>

class SystemBridge : public QObject
{
    Q_OBJECT
    Q_PROPERTY(int desktopIconSize READ desktopIconSize WRITE setDesktopIconSize NOTIFY desktopLayoutChanged)
    Q_PROPERTY(bool desktopAutoArrange READ desktopAutoArrange WRITE setDesktopAutoArrange NOTIFY desktopLayoutChanged)
    Q_PROPERTY(bool desktopSnapToGrid READ desktopSnapToGrid WRITE setDesktopSnapToGrid NOTIFY desktopLayoutChanged)
    Q_PROPERTY(QString desktopSort READ desktopSort WRITE setDesktopSort NOTIFY desktopLayoutChanged)
    Q_PROPERTY(QString hostname READ hostname CONSTANT)
    Q_PROPERTY(QString osName READ osName CONSTANT)
    Q_PROPERTY(QString kernel READ kernel CONSTANT)
    Q_PROPERTY(double cpuPercent READ cpuPercent NOTIFY metricsChanged)
    Q_PROPERTY(double memoryPercent READ memoryPercent NOTIFY metricsChanged)
    Q_PROPERTY(double diskPercent READ diskPercent NOTIFY metricsChanged)
    Q_PROPERTY(bool wineInstalled READ wineInstalled NOTIFY metricsChanged)
    Q_PROPERTY(bool powerPending READ powerPending NOTIFY powerPendingChanged)
    Q_PROPERTY(bool lightTheme READ lightTheme WRITE setLightTheme NOTIFY lightThemeChanged)
    Q_PROPERTY(bool showClock READ showClock WRITE setShowClock NOTIFY showClockChanged)
    Q_PROPERTY(bool showShortcuts READ showShortcuts WRITE setShowShortcuts NOTIFY showShortcutsChanged)
    Q_PROPERTY(QString wallpaper READ wallpaper WRITE setWallpaper NOTIFY wallpaperChanged)
    Q_PROPERTY(QString accent READ accent WRITE setAccent NOTIFY accentChanged)
    Q_PROPERTY(QStringList pinnedApps READ pinnedApps WRITE setPinnedApps NOTIFY pinnedAppsChanged)
    Q_PROPERTY(bool rememberApps READ rememberApps WRITE setRememberApps NOTIFY rememberAppsChanged)
    Q_PROPERTY(QStringList recentApps READ recentApps NOTIFY recentAppsChanged)
    Q_PROPERTY(QString desktopUser READ desktopUser NOTIFY desktopUserChanged)
    Q_PROPERTY(bool liveSession READ liveSession CONSTANT)
    Q_PROPERTY(QString regionalLocale READ regionalLocale NOTIFY regionalLocaleChanged)
    Q_PROPERTY(int desktopWifi READ desktopWifi NOTIFY desktopDevicesChanged)
    Q_PROPERTY(int desktopVolume READ desktopVolume NOTIFY desktopDevicesChanged)
    Q_PROPERTY(bool desktopMuted READ desktopMuted NOTIFY desktopDevicesChanged)

public:
    enum class Session { Normal, Live, Install, Welcome };
    explicit SystemBridge(QObject *parent = nullptr, Session session = Session::Normal);
    static Session desktopSession();
    static QByteArray configureRegion();
    void startSetup();

    [[nodiscard]] QString hostname() const;
    [[nodiscard]] QString osName() const;
    [[nodiscard]] QString kernel() const;
    [[nodiscard]] double cpuPercent() const;
    [[nodiscard]] double memoryPercent() const;
    [[nodiscard]] double diskPercent() const;
    [[nodiscard]] bool wineInstalled() const;
    [[nodiscard]] bool powerPending() const { return m_powerPending; }

    [[nodiscard]] bool lightTheme() const { return m_lightTheme; }
    [[nodiscard]] bool showClock() const { return m_showClock; }
    [[nodiscard]] bool showShortcuts() const { return m_showShortcuts; }
    [[nodiscard]] QString wallpaper() const { return m_wallpaper; }
    [[nodiscard]] QString accent() const { return m_accent; }
    [[nodiscard]] QStringList pinnedApps() const { return m_pinnedApps; }
    [[nodiscard]] bool rememberApps() const { return m_rememberApps; }
    [[nodiscard]] QStringList recentApps() const { return m_recentApps; }
    [[nodiscard]] QString desktopUser() const;
    [[nodiscard]] bool liveSession() const { return m_session == Session::Live || m_session == Session::Install; }
    [[nodiscard]] QString regionalLocale() const;
    [[nodiscard]] int desktopWifi() const { return m_desktopWifi; }
    [[nodiscard]] int desktopVolume() const { return m_desktopVolume; }
    [[nodiscard]] bool desktopMuted() const { return m_desktopMuted; }

    int desktopIconSize() const { return m_iconSize; }
    bool desktopAutoArrange() const { return m_autoArrange; }
    bool desktopSnapToGrid() const { return m_snapToGrid; }
    QString desktopSort() const { return m_desktopSort; }
    void setDesktopIconSize(int size);
    void setDesktopAutoArrange(bool enabled);
    void setDesktopSnapToGrid(bool enabled);
    void setDesktopSort(const QString &order);
    Q_INVOKABLE QVariantList desktopItems() const;
    Q_INVOKABLE void refreshDesktop();
    Q_INVOKABLE bool moveDesktopItem(const QString &id, int x, int y);
    Q_INVOKABLE bool openDesktopItem(const QString &path);
    Q_INVOKABLE bool desktopItemAction(const QString &path, const QString &action, const QString &value);
    Q_INVOKABLE bool createDesktopItem(const QString &kind, const QString &target);
    bool createStoreShortcut(const QString &id, const QString &title);
    Q_INVOKABLE bool desktopAction(const QString &action);

    void setLightTheme(bool value);
    void setShowClock(bool value);
    void setShowShortcuts(bool value);
    void setWallpaper(const QString &value);
    void setAccent(const QString &value);
    void setPinnedApps(const QStringList &programs);
    void setRememberApps(bool remember);
    Q_INVOKABLE void clearRecentApps();

    static bool startClient(const QString &program, const QStringList &arguments = {});

    static bool openWindowsFile(const QString &path);
    static bool openWebLink(const QUrl &url);

    Q_INVOKABLE bool openBrowser(const QString &address, bool newWindow);
    Q_INVOKABLE bool openPrivateBrowser();
    Q_INVOKABLE void refreshDevices();
    Q_INVOKABLE void toggleDesktopWifi();
    Q_INVOKABLE void setDesktopVolume(int percent);
    Q_INVOKABLE void toggleMute();
    Q_INVOKABLE QVariantMap androidApps() const;
    Q_INVOKABLE bool launch(const QString &program);
    Q_INVOKABLE bool isInstalled(const QString &program) const;
    Q_INVOKABLE void refreshMetrics();
    Q_INVOKABLE void powerOff();
    Q_INVOKABLE void reboot();

signals:
    void desktopItemsChanged();
    void desktopLayoutChanged();
    void desktopError(const QString &message);
    void androidScanProgress(int stage);
    void androidMessage(const QString &message);
    void guardAlert(const QString &kind);
    void metricsChanged();
    void operationFailed(const QString &message);
    void powerPendingChanged();
    void lightThemeChanged();
    void showClockChanged();
    void showShortcutsChanged();
    void wallpaperChanged();
    void accentChanged();
    void pinnedAppsChanged();
    void rememberAppsChanged();
    void recentAppsChanged();
    void desktopUserChanged();
    void regionalLocaleChanged();
    void keyboardLayoutChanged(const QString &layout);
    void desktopDevicesChanged();

private slots:
    void handleAndroidScanProgress(int stage);
    void handleAndroidMessage(const QString &message);
    void handleWebAddress(const QUrl &url);

private:
    void reloadPreferences();
    void savePreference(const QString &key, const QVariant &value);
    enum class HistoryChange { Launch, Clear, Pause, Resume };
    void changeHistory(HistoryChange change, const QString &program = {}, int retries = 0);

    int m_iconSize{48};
    bool m_autoArrange{false};
    bool m_snapToGrid{true};
    QString m_desktopSort{"name"};
    QFileSystemWatcher m_desktopWatcher;
    QString m_undoPath;
    QByteArray m_undoIdentity;
    bool desktopResult(bool ok, const QString &error);
    QString m_settingsPath;
    QString m_displayName;
    const Session m_session;
    bool m_profileApplied{false};
    QFileSystemWatcher m_settingsWatcher;
    bool m_lightTheme{false};
    bool m_showClock{true};
    bool m_showShortcuts{true};
    QString m_wallpaper;
    QString m_accent;
    QStringList m_pinnedApps;
    bool m_rememberApps{true};
    QStringList m_recentApps;

    enum class Control { Wifi, Audio };
    struct PendingControl {
        bool busy{false};
        bool read{false};
        bool toggle{false};
    };
    void processControl(Control control);
    void updateControl(Control control, const QString &output);
    PendingControl m_wifi;
    PendingControl m_audio;
    QTimer m_volumeDelay;
    int m_requestedVolume{-1};
    int m_desktopWifi{-1};
    int m_desktopVolume{-1};
    bool m_desktopMuted{false};

    quint64 m_previousCpuTotal{0};
    quint64 m_previousCpuIdle{0};
    double m_cpuPercent{0.0};
    double m_memoryPercent{0.0};
    double m_diskPercent{0.0};
    void requestPower(const QString &method);
    bool m_powerPending{false};
};
