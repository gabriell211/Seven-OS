#include "SevenIconBridge.hpp"
#include <QBuffer>
#include <QDir>
#include <QFile>
#include <QImage>
#include <QIcon>
#include <QRegularExpression>
#include <QtWaylandCompositor/QWaylandClient>
#include <QtWaylandCompositor/QWaylandCompositor>
#include <QtWaylandCompositor/QWaylandSurface>
#include <QtWaylandCompositor/QWaylandXdgToplevel>
#include <wayland-server-core.h>
#include "xdg-toplevel-icon-server-protocol.h"
#include <algorithm>
#include <list>

namespace {
struct Watch {
    wl_listener listener{};
    wl_resource *icon;
    Watch(wl_resource *buffer, wl_resource *owner) : icon(owner) {
        listener.notify = [](wl_listener *ls, void *) {
            auto *watch = reinterpret_cast<Watch *>(ls);
            wl_list_remove(&ls->link);
            wl_list_init(&ls->link);
            wl_resource_post_error(watch->icon, XDG_TOPLEVEL_ICON_V1_ERROR_NO_BUFFER,
                                   "icon buffer destroyed too early");
        };
        wl_resource_add_destroy_listener(buffer, &listener);
    }
    ~Watch() { wl_list_remove(&listener.link); }
};
struct Icon {
    bool immutable = false;
    int quality = 0;
    QString name;
    QImage image;
    std::list<Watch> buffers;
};

void destroy(wl_client *, wl_resource *res) { wl_resource_destroy(res); }
Icon *writable(wl_resource *res) {
    auto *icon = static_cast<Icon *>(wl_resource_get_user_data(res));
    if (!icon->immutable) return icon;
    wl_resource_post_error(res, XDG_TOPLEVEL_ICON_V1_ERROR_IMMUTABLE, "icon already assigned");
    return nullptr;
}

bool validIconName(const QString &name) {
    static const QRegularExpression valid(QStringLiteral("\\A[A-Za-z0-9_][A-Za-z0-9._-]{0,126}\\z"));
    return valid.match(name).hasMatch();
}

QString iconData(const QImage &image) {
    QBuffer stream;
    if (image.isNull() || !stream.open(QIODevice::WriteOnly) || !image.save(&stream, "PNG")) return {};
    return QStringLiteral("data:image/png;base64,") + QString::fromLatin1(stream.data().toBase64());
}

void setName(wl_client *, wl_resource *res, const char *name) {
    if (auto *icon = writable(res)) {
        const QString input = QString::fromUtf8(name);
        icon->name = validIconName(input) ? input : QString();
    }
}
void addBuffer(wl_client *, wl_resource *res, wl_resource *buffer, int scale) {
    auto *icon = writable(res);
    if (!icon) return;
    auto *shm = wl_shm_buffer_get(buffer);
    const int size = shm ? wl_shm_buffer_get_width(shm) : 0;
    if (scale < 1 || size < 1 || size != wl_shm_buffer_get_height(shm)) {
        wl_resource_post_error(res, XDG_TOPLEVEL_ICON_V1_ERROR_INVALID_BUFFER,
                               "a square shared-memory buffer and positive scale are required");
        return;
    }
    if (icon->buffers.size() >= 64) {
        wl_resource_post_no_memory(res);
        return;
    }
    icon->buffers.emplace_back(buffer, res);
    // The dock needs at most 64 physical pixels. Don't decode large images,
    // unknown pixel layouts or rows that can't contain even a single scanline.
    const int stride = wl_shm_buffer_get_stride(shm);
    if (size > 512 || stride < size*4 || stride > 16384 || stride % 4) return;
    const auto format = wl_shm_buffer_get_format(shm);
    if (format != WL_SHM_FORMAT_ARGB8888 && format != WL_SHM_FORMAT_XRGB8888) return;
    const int score = std::min(size, 64);
    if (score < icon->quality) return;
    wl_shm_buffer_begin_access(shm);
    const QImage view(static_cast<const uchar *>(wl_shm_buffer_get_data(shm)), size, size, stride,
                      format == WL_SHM_FORMAT_ARGB8888 ? QImage::Format_ARGB32_Premultiplied
                                                       : QImage::Format_RGB32);
    auto owned = view.copy();
    wl_shm_buffer_end_access(shm);
    if (!owned.isNull()) {
        icon->quality = score;
        icon->image = size > 64 ? owned.scaled(64,64,Qt::IgnoreAspectRatio,Qt::SmoothTransformation) : owned;
    }
}
const struct xdg_toplevel_icon_v1_interface iconOps = {destroy, setName, addBuffer};
void createIcon(wl_client *client, wl_resource *, uint32_t id) {
    wl_resource *res = wl_resource_create(client,&xdg_toplevel_icon_v1_interface,1,id);
    if (!res) { wl_client_post_no_memory(client); return; }
    wl_resource_set_implementation(res,&iconOps,new Icon,[](wl_resource *resource) {
        delete static_cast<Icon *>(wl_resource_get_user_data(resource));
    });
}
void setIcon(wl_client *, wl_resource *manager, wl_resource *toplevel, wl_resource *resource) {
    auto *window = QWaylandXdgToplevel::fromResource(toplevel);
    if (!window) return;
    QString data;
    if (resource) {
        auto *icon = static_cast<Icon *>(wl_resource_get_user_data(resource));
        icon->immutable = true;
        QImage image = icon->image;
        if (image.isNull() && !icon->name.isEmpty())
            image = QIcon::fromTheme(icon->name).pixmap(48,48).toImage();
        data = iconData(image);
    }
    static_cast<SevenIconBridge *>(wl_resource_get_user_data(manager))->stage(window, data);
}
const struct xdg_toplevel_icon_manager_v1_interface operations = {destroy, createIcon, setIcon};
}

QString SevenIconBridge::applicationIcon(const QString &appId) const {
    if (!validIconName(appId)) return {};
    auto name = appId.endsWith(".desktop") ? appId.chopped(8) : appId;
    if (name.compare("steamwebhelper", Qt::CaseInsensitive) == 0 ||
        name.compare("steamwebhelper.exe", Qt::CaseInsensitive) == 0)
        name = QStringLiteral("steam");
    // A bare theme name or one of the bundled Store icons. Never accept an
    // external file path, a URL, or instructions from a desktop entry.
    const auto resource = QStringLiteral(":/seven/store-icons/") + name.toLower() + ".svg";
    if (QFile::exists(resource)) return "qrc" + resource;
    auto icon = QIcon::fromTheme(name);
    if (icon.isNull() && name != name.toLower()) icon = QIcon::fromTheme(name.toLower());
    return iconData(icon.pixmap(64, 64).toImage());
}

QString SevenIconBridge::windowProduct(QObject *object, const QString &appId) const {
    // Presentation only. App IDs and process arguments never authorize actions,
    // name a file to load or decide which program to launch.
    auto *window = qobject_cast<QWaylandXdgToplevel *>(object);
    auto *surface = window && window->xdgSurface() ? window->xdgSurface()->surface() : nullptr;
    const auto *client = surface ? surface->client() : nullptr;
    if (!client) return {};
    const auto proc = QStringLiteral("/proc/%1/").arg(client->processId());
    const auto executable = QFile::symLinkTarget(proc + "exe");
    if (executable == "/usr/libexec/seven-x11/xwayland-satellite") {
        QFile cmdline(proc + "cmdline");
        if (!cmdline.open(QIODevice::ReadOnly)) return {};
        const auto label = cmdline.read(128).split('\0').value(0);
        if (label == "seven-x11-python3-full") return "python3-full";
        if (label == "seven-x11-anydesk") return "anydesk";
        if (label == "seven-x11-teamviewer") return "teamviewer";
        if (label == "seven-x11-seven-desk") return "seven-desk";
        return {};
    }
    if (executable.endsWith("/Xwayland")) {
        // Only the private displays created by seven-win-x11 --native.
        // Read the option value, never the authority file or its contents.
        QFile cmdline(proc + "cmdline");
        if (!cmdline.open(QIODevice::ReadOnly)) return "xwayland";
        const auto args = cmdline.read(8192).split('\0');
        const auto auth = args.indexOf("-auth");
        if (auth < 0 || auth + 1 >= args.size()) return "xwayland";
        static const QRegularExpression path(QStringLiteral(
            R"(/seven-x11-(anydesk|teamviewer|seven-desk|python3-full)-[a-zA-Z0-9_-]{6,32}/\.Xauthority\z)"));
        const auto match = path.match(QString::fromUtf8(args.at(auth + 1)));
        return match.hasMatch() ? QStringLiteral("xwayland:") + match.captured(1) : QStringLiteral("xwayland");
    }
    if (executable.startsWith(QDir::homePath() + "/.local/share/seven/seven-desk/")
            && (executable.endsWith("/rustdesk") || executable.endsWith("/AppRun")))
        return "seven-desk";
    if (executable == "/opt/google/chrome/chrome") return "google-chrome-stable";
    if (executable == "/opt/brave.com/brave/brave") return "brave-browser";
    if (executable == "/usr/share/code/code") return "code";
    const auto id = appId.toLower();
    if (id == "google-chrome" || id == "google-chrome-stable" || id == "com.google.chrome")
        return "google-chrome-stable";
    if (id == "brave-browser" || id == "brave-browser-stable" || id == "com.brave.browser")
        return "brave-browser";
    if (id == "code" || id == "com.microsoft.vscode" || id == "com.visualstudio.code") return "code";
    return {};
}

void SevenIconBridge::attach(QWaylandCompositor *compositor) {
    // wl_display owns this global, and the bridge outlives the QML engine.
    auto *global = wl_global_create(compositor->display(), &xdg_toplevel_icon_manager_v1_interface,
                                    1, this, [](wl_client *client, void *ctx, uint32_t, uint32_t id) {
        auto *res = wl_resource_create(client,&xdg_toplevel_icon_manager_v1_interface,1,id);
        if (!res) { wl_client_post_no_memory(client); return; }
        wl_resource_set_implementation(res,&operations,ctx,nullptr);
        xdg_toplevel_icon_manager_v1_send_icon_size(res,32);
        xdg_toplevel_icon_manager_v1_send_icon_size(res,64);
        xdg_toplevel_icon_manager_v1_send_done(res);
    });
    if (!global) qWarning("Could not register xdg-toplevel-icon-v1");
}

void SevenIconBridge::stage(QWaylandXdgToplevel *window, const QString &data) {
    auto *surface = window->xdgSurface()->surface();
    if (!surface) return;
    if (!active.contains(window)) {
        active.insert(window, QString());
        connect(window, &QObject::destroyed, this, [this, window] {
            active.remove(window);
            pending.remove(window);
        });
        connect(surface, &QWaylandSurface::redraw, window, [this, window] {
            if (!pending.contains(window)) return;
            const auto value = pending.take(window);
            if (active.value(window) == value) return;
            active[window] = value;
            generation = generation == 0x7fffffff ? 0 : generation + 1;
            emit changed();
        });
    }
    pending.insert(window,data);
}
