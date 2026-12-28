#include "SevenIconBridge.hpp"
#include <QBuffer>
#include <QImage>
#include <QIcon>
#include <QRegularExpression>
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

void setName(wl_client *, wl_resource *res, const char *name) {
    if (auto *icon = writable(res)) {
        static const QRegularExpression valid(QStringLiteral("\\A[A-Za-z0-9_][A-Za-z0-9._-]{0,126}\\z"));
        const QString input = QString::fromUtf8(name);
        icon->name = valid.match(input).hasMatch() ? input : QString();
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
        QBuffer stream;
        if (!image.isNull() && stream.open(QIODevice::WriteOnly) && image.save(&stream, "PNG"))
            data = QStringLiteral("data:image/png;base64,") + QString::fromLatin1(stream.data().toBase64());
    }
    static_cast<SevenIconBridge *>(wl_resource_get_user_data(manager))->stage(window, data);
}
const struct xdg_toplevel_icon_manager_v1_interface operations = {destroy, createIcon, setIcon};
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
