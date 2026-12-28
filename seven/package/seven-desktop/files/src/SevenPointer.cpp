// SPDX-License-Identifier: MIT
#include "SevenPointer.hpp"

#include <QCursor>
#include <QGuiApplication>
#include <QKeyEvent>
#include <QLoggingCategory>
#include <QMouseEvent>
#include <QPointer>
#include <QQuickWindow>
#include <QRegion>
#include <QSet>
#include <QTimer>
#include <QtWaylandCompositor/QWaylandCompositor>
#include <QtWaylandCompositor/QWaylandPointer>
#include <QtWaylandCompositor/QWaylandQuickItem>
#include <QtWaylandCompositor/QWaylandSeat>
#include <QtWaylandCompositor/QWaylandView>
#include <wayland-server-core.h>
#include "pointer-constraints-server-protocol.h"
#include "relative-pointer-server-protocol.h"

#include <climits>
#include <utility>
#include <map>
#include <optional>

namespace {
Q_LOGGING_CATEGORY(pointerLog, "seven.pointer", QtWarningMsg)
using Region = std::optional<QRegion>; // null means the entire input region

// Qt owns wl_region and has no public region accessor. Mirror just the public
// add/subtract requests. Constraint requests take a copy, so clients can free
// or reuse the wl_region immediately (as Wine does).
struct RegionRecord : wl_listener {
    std::map<wl_resource *, RegionRecord> &records;
    QRegion value;
    RegionRecord(decltype(records) all, wl_resource *resource) : records(all) {
        notify = [](wl_listener *listener, void *resource) {
            static_cast<RegionRecord *>(listener)->records.erase(static_cast<wl_resource *>(resource));
        };
        wl_resource_add_destroy_listener(resource, this);
    }
    ~RegionRecord() { wl_list_remove(&link); }
};

struct Constraint : QObject {
    wl_resource *resource = nullptr;
    QPointer<QWaylandSurface> surface;
    bool lock = false;
    bool persistent = false;
    bool finished = false;
    Region region;
    Region pending;
    bool regionChanged = false;
    std::optional<QPointF> hint, pendingHint;
};

class Pointer final : public QObject {
    QWaylandSeat *seat;
    QQuickWindow *window;
    wl_global *constraints = nullptr;
    wl_global *relative = nullptr;
    wl_protocol_logger *logger = nullptr;
    std::map<wl_resource *, RegionRecord> regions;
    QSet<wl_resource *> resources, motions;
    QHash<wl_resource *, Constraint *> requests;
    Constraint *active = nullptr;
    QPointer<QWaylandQuickItem> focus;
    std::optional<QPointF> position;
    std::optional<QPoint> warp;
    bool suspended = false;
    QTimer focusUpdate;

    static Pointer *owner(wl_resource *resource) {
        return static_cast<Pointer *>(wl_resource_get_user_data(resource));
    }

    static void destroy(wl_client *, wl_resource *resource) { wl_resource_destroy(resource); }

    wl_resource *make(wl_client *client, uint32_t id, const wl_interface *interface, const void *ops) {
        auto *resource = wl_resource_create(client, interface, 1, id);
        if (!resource) {
            wl_client_post_no_memory(client);
            return nullptr;
        }
        resources.insert(resource);
        wl_resource_set_implementation(resource, ops, this, [](wl_resource *r) {
            auto *p = owner(r);
            p->resources.remove(r);
            p->motions.remove(r);
            if (auto *c = p->requests.take(r)) {
                if (p->active == c) p->release(false);
                delete c;
            }
        });
        return resource;
    }

    static void observe(void *data, wl_protocol_logger_type direction, const wl_protocol_logger_message *message) {
        if (direction != WL_PROTOCOL_LOGGER_REQUEST || message->arguments_count != 4
            || qstrcmp(wl_resource_get_class(message->resource), "wl_region") != 0)
            return;
        auto &all = static_cast<Pointer *>(data)->regions;
        auto *res = message->resource;
        auto &region = all.try_emplace(res, all, res).first->second.value;
        const auto *args = message->arguments;
        const int x = args[0].i, y = args[1].i, w = args[2].i, h = args[3].i;
        if (w <= 0 || h <= 0 || x > INT_MAX - w || y > INT_MAX - h) return;
        if (region.rectCount() > 4096) {
            wl_resource_post_no_memory(res);
            return;
        }
        const QRect rect(x, y, w, h);
        if (qstrcmp(message->message->name, "add") == 0) region += rect;
        else region -= rect;
    }

    Region copy(wl_resource *region) const {
        if (!region) return std::nullopt;
        auto it = regions.find(region);
        return it == regions.end() ? QRegion() : it->second.value;
    }

    static void setRegion(wl_client *, wl_resource *res, wl_resource *region) {
        auto *p = owner(res);
        auto *c = p->requests.value(res);
        c->pending = p->copy(region);
        c->regionChanged = true;
    }

    static void setHint(wl_client *, wl_resource *res, wl_fixed_t x, wl_fixed_t y) {
        owner(res)->requests.value(res)->pendingHint = QPointF(wl_fixed_to_double(x), wl_fixed_to_double(y));
    }

    template<bool lock>
    static void constrain(wl_client *client, wl_resource *manager, uint32_t id, wl_resource *target,
                          wl_resource *, wl_resource *region, uint32_t lifetime) {
        auto *p = owner(manager);
        auto *surface = QWaylandSurface::fromResource(target);
        if (!surface || surface->waylandClient() != client
            || (lifetime != ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_ONESHOT
                && lifetime != ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT)) {
            wl_resource_post_error(manager, WL_DISPLAY_ERROR_INVALID_OBJECT, "invalid pointer constraint");
            return;
        }
        // Seven exposes a single wl_seat, even if a client binds multiple pointers.
        for (auto *other : std::as_const(p->requests)) {
            if (!other->finished && other->surface == surface) {
                wl_resource_post_error(manager, ZWP_POINTER_CONSTRAINTS_V1_ERROR_ALREADY_CONSTRAINED,
                                       "surface already has a constraint on this seat");
                return;
            }
        }
        static const struct zwp_locked_pointer_v1_interface locked = { destroy, setHint, setRegion };
        static const struct zwp_confined_pointer_v1_interface confined = { destroy, setRegion };
        auto *res = lock ? p->make(client, id, &zwp_locked_pointer_v1_interface, &locked)
                         : p->make(client, id, &zwp_confined_pointer_v1_interface, &confined);
        if (!res) return;
        auto *c = new Constraint;
        c->resource = res;
        c->surface = surface;
        c->lock = lock;
        c->persistent = lifetime == ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT;
        c->region = p->copy(region);
        p->requests.insert(res, c);
        QObject::connect(surface, &QWaylandSurface::surfaceDestroyed, c, [p, c] {
            c->surface.clear();
            c->finished = true;
            if (p->active == c) p->release(true);
        });
        // redraw is emitted by Qt on wl_surface.commit. Hints and changed
        // regions become effective together, never on the set_region request.
        QObject::connect(surface, &QWaylandSurface::redraw, c, [p, c] {
            if (c->regionChanged) {
                c->region = c->pending;
                c->regionChanged = false;
            }
            if (c->pendingHint) {
                c->hint = c->pendingHint;
                c->pendingHint.reset();
            }
            p->syncFocus();
        });
        p->syncFocus();
    }

    static void getRelative(wl_client *client, wl_resource *manager, uint32_t id, wl_resource *) {
        static const struct zwp_relative_pointer_v1_interface ops = { destroy };
        auto *p = owner(manager);
        if (auto *res = p->make(client, id, &zwp_relative_pointer_v1_interface, &ops))
            p->motions.insert(res);
    }

    bool inside(const Constraint *c, const QPointF &local) const {
        if (!c->surface) return false;
        const QPoint pixel(qFloor(local.x()), qFloor(local.y()));
        return QRect(QPoint(), c->surface->destinationSize()).contains(pixel)
            && c->surface->inputRegionContains(pixel) && (!c->region || c->region->contains(pixel));
    }

    QPointF localAt(const QPointF &point) const {
        return focus->mapToSurface(focus->mapFromScene(point));
    }

    void setPosition(const QPointF &point) {
        position = point;
        const QPoint global = window->mapToGlobal(point.toPoint());
        if (QCursor::pos() != global) {
            warp = point.toPoint();
            QCursor::setPos(global);
        }
    }

    void release(bool notify) {
        auto *c = std::exchange(active, nullptr);
        if (!c) return;
        if (!c->persistent) c->finished = true;
        if (c->lock) {
            QGuiApplication::restoreOverrideCursor();
            if (!notify && focus && c->hint && inside(c, *c->hint))
                setPosition(focus->mapToScene(focus->mapFromSurface(*c->hint)));
            if (notify) zwp_locked_pointer_v1_send_unlocked(c->resource);
        } else if (notify) {
            zwp_confined_pointer_v1_send_unconfined(c->resource);
        }
    }

    void syncFocus() {
        auto *view = seat->mouseFocus();
        auto *item = view ? qobject_cast<QWaylandQuickItem *>(view->renderObject()) : nullptr;
        auto *surface = view ? view->surface() : nullptr;
        const bool eligible = !suspended && item && surface && surface->hasContent()
            && item->isVisible() && item->hasActiveFocus() && seat->keyboardFocus() == surface;
        if (active && (!eligible || item != focus || surface != active->surface || !position
                       || !inside(active, localAt(*position))))
            release(true);
        focus = item;
        if (!eligible || active || !position) return;
        for (auto *c : std::as_const(requests)) {
            if (c->finished || c->surface != surface || !inside(c, localAt(*position))) continue;
            active = c;
            if (c->lock) {
                QGuiApplication::setOverrideCursor(Qt::BlankCursor);
                zwp_locked_pointer_v1_send_locked(c->resource);
            } else {
                zwp_confined_pointer_v1_send_confined(c->resource);
            }
            break;
        }
    }

    void sendDelta(QPointF delta, quint64 micros) {
        auto *view = seat->mouseFocus();
        if (motions.isEmpty() || !view || !view->surface() || delta.isNull()) return;
        auto *client = view->surface()->waylandClient();
        const auto dx = wl_fixed_from_double(delta.x());
        const auto dy = wl_fixed_from_double(delta.y());
        // QPA supplies logical coordinates. Without a second acceleration
        // curve the two deltas coincide, as allowed by relative-pointer-v1.
        for (auto *r : std::as_const(motions))
            if (wl_resource_get_client(r) == client)
                zwp_relative_pointer_v1_send_relative_motion(r, micros >> 32, micros, dx, dy, dx, dy);
    }

    bool move(QMouseEvent *mouse) {
        const QPointF next = mouse->position();
        if (warp && next.toPoint() == *warp) {
            warp.reset();
            return true;
        }
        warp.reset();
        const QPointF previous = position.value_or(next);
        sendDelta(next - previous, quint64(mouse->timestamp()) * 1000);
        if (active && focus) {
            if (active->lock) {
                // Do not let Qt send wl_pointer.motion. Recentre the backend
                // so a long turn does not stop at the edge of the output.
                setPosition(previous);
                return true;
            }
            // Check the whole segment, including holes in the input region.
            const QPointF delta = next - previous;
            const int steps = qBound(1, qCeil(qMax(qAbs(delta.x()), qAbs(delta.y()))), 32768);
            for (int i = 1; i <= steps; ++i) {
                if (inside(active, localAt(previous + delta * (double(i) / steps)))) continue;
                const QPointF stop = previous + delta * (double(i - 1) / steps);
                setPosition(stop);
                seat->sendMouseMoveEvent(focus->view(), localAt(stop), stop);
                return true;
            }
        }
        position = next;
        if (!requests.isEmpty() && !active) focusUpdate.start();
        return false;
    }

    bool eventFilter(QObject *, QEvent *event) override {
        switch (event->type()) {
        case QEvent::FocusOut:
        case QEvent::Hide:
            suspended = true;
            release(true);
            position.reset();
            break;
        case QEvent::FocusIn:
            suspended = false;
            break;
        case QEvent::KeyPress: {
            const auto *key = static_cast<QKeyEvent *>(event);
            if (active && key->key() == Qt::Key_Escape
                && key->modifiers().testFlags(Qt::ControlModifier | Qt::AltModifier)) {
                suspended = true;
                release(true);
                return true;
            }
            break;
        }
        case QEvent::MouseMove:
            return move(static_cast<QMouseEvent *>(event));
        case QEvent::MouseButtonPress:
        case QEvent::MouseButtonDblClick:
        case QEvent::MouseButtonRelease: {
            auto *mouse = static_cast<QMouseEvent *>(event);
            qCDebug(pointerLog) << event->type() << mouse->position() << mouse->button();
            if (active) {
                if (event->type() == QEvent::MouseButtonRelease) seat->sendMouseReleaseEvent(mouse->button());
                else seat->sendMousePressEvent(mouse->button());
                return true;
            }
            position = mouse->position();
            suspended = false;
            focusUpdate.start();
            break;
        }
        default: break;
        }
        return false;
    }

public:
    Pointer(QWaylandSeat *s, QQuickWindow *w) : seat(s), window(w) {}
    bool install(wl_display *display) {
        logger = wl_display_add_protocol_logger(display, observe, this);
        constraints = wl_global_create(display, &zwp_pointer_constraints_v1_interface, 1, this,
            [](wl_client *client, void *data, uint32_t, uint32_t id) {
                static const struct zwp_pointer_constraints_v1_interface ops = {
                    destroy, constrain<true>, constrain<false>
                };
                static_cast<Pointer *>(data)->make(client, id, &zwp_pointer_constraints_v1_interface, &ops);
            });
        relative = wl_global_create(display, &zwp_relative_pointer_manager_v1_interface, 1, this,
            [](wl_client *client, void *data, uint32_t, uint32_t id) {
                static const struct zwp_relative_pointer_manager_v1_interface ops = { destroy, getRelative };
                static_cast<Pointer *>(data)->make(client, id, &zwp_relative_pointer_manager_v1_interface, &ops);
            });
        if (!logger || !constraints || !relative) return false;
        focusUpdate.setSingleShot(true);
        connect(&focusUpdate, &QTimer::timeout, this, &Pointer::syncFocus);
        connect(seat, &QWaylandSeat::mouseFocusChanged, this, [this] {
            if (active) release(true);
            focusUpdate.start(); // wl_pointer.enter must precede locked or confined
        });
        connect(seat, &QWaylandSeat::keyboardFocusChanged, this, &Pointer::syncFocus);
        connect(window, &QQuickWindow::activeFocusItemChanged, this, &Pointer::syncFocus);
        window->installEventFilter(this);
        return true;
    }
    ~Pointer() override {
        window->removeEventFilter(this);
        if (logger) wl_protocol_logger_destroy(logger);
        if (constraints) wl_global_destroy(constraints);
        if (relative) wl_global_destroy(relative);
        while (!resources.isEmpty()) wl_resource_destroy(*resources.cbegin());
    }
};
}

std::unique_ptr<QObject> createSevenPointer(QWaylandCompositor *compositor, QQuickWindow *window)
{
    auto pointer = std::make_unique<Pointer>(compositor->defaultSeat(), window);
    if (!compositor->defaultSeat() || !pointer->install(compositor->display())) return {};
    return pointer;
}
