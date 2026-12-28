// SPDX-License-Identifier: MIT
// A real Wayland client. The Python test drives the nested compositor via XTest.
#define _GNU_SOURCE
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include "xdg-shell.h"
#include "xdg-toplevel-icon.h"
#include "pointer-constraints.h"
#include "relative-pointer.h"

static struct wl_compositor *compositor;
static struct wl_shm *shm;
static struct wl_seat *seat;
static struct wl_pointer *pointer;
static struct xdg_wm_base *wm;
static struct zwp_relative_pointer_manager_v1 *relative;
static struct zwp_pointer_constraints_v1 *constraints;
static int text_input, icon_manager;
static struct xdg_toplevel_icon_manager_v1 *icons;
static int x, y, motion, dx, dy, presses, releases, locks, unlocks, confines, escapes;
static bool entered, configured;

static void global(void *d, struct wl_registry *registry, uint32_t id, const char *name, uint32_t version)
{
#define BIND(dest, type) if (strcmp(name, #type) == 0) dest = wl_registry_bind(registry, id, &type##_interface, 1)
    BIND(compositor, wl_compositor);
    BIND(shm, wl_shm);
    BIND(seat, wl_seat);
    BIND(wm, xdg_wm_base);
    BIND(icons, xdg_toplevel_icon_manager_v1);
    BIND(relative, zwp_relative_pointer_manager_v1);
    BIND(constraints, zwp_pointer_constraints_v1);
#undef BIND
    if (strcmp(name, "zwp_text_input_manager_v3") == 0) ++text_input;
    if (strcmp(name, "xdg_toplevel_icon_manager_v1") == 0) ++icon_manager;
}
static void removed(void *d, struct wl_registry *r, uint32_t id) {}
static const struct wl_registry_listener globals = { global, removed };
static void enter(void *d, struct wl_pointer *p, uint32_t serial,
                  struct wl_surface *s, wl_fixed_t sx, wl_fixed_t sy)
{
    entered = true;
    x = wl_fixed_to_int(sx);
    y = wl_fixed_to_int(sy);
}
static void leave(void *d, struct wl_pointer *p, uint32_t serial, struct wl_surface *s) { entered = false; }
static void move(void *d, struct wl_pointer *p, uint32_t time, wl_fixed_t sx, wl_fixed_t sy)
{
    ++motion;
    x = wl_fixed_to_int(sx);
    y = wl_fixed_to_int(sy);
}
static void button(void *d, struct wl_pointer *p, uint32_t serial,
                   uint32_t time, uint32_t code, uint32_t state)
{
    if (state) ++presses;
    else ++releases;
}
static void axis(void *d, struct wl_pointer *p, uint32_t time, uint32_t index, wl_fixed_t value) {}
static const struct wl_pointer_listener pointer_events = {
    .enter = enter, .leave = leave, .motion = move, .button = button, .axis = axis
};
static void relative_move(void *d, struct zwp_relative_pointer_v1 *p, uint32_t hi,
                          uint32_t lo, wl_fixed_t mx, wl_fixed_t my, wl_fixed_t rawx, wl_fixed_t rawy)
{
    dx += wl_fixed_to_int(mx);
    dy += wl_fixed_to_int(my);
}
static const struct zwp_relative_pointer_v1_listener rel_events = { relative_move };
static void locked(void *d, struct zwp_locked_pointer_v1 *p) { ++locks; }
static void unlocked(void *d, struct zwp_locked_pointer_v1 *p) { ++unlocks; }
static const struct zwp_locked_pointer_v1_listener lock_events = { locked, unlocked };
static void confined(void *d, struct zwp_confined_pointer_v1 *p) { ++confines; }
static void unconfined(void *d, struct zwp_confined_pointer_v1 *p) { ++escapes; }
static const struct zwp_confined_pointer_v1_listener confine_events = { confined, unconfined };
static void ping(void *d, struct xdg_wm_base *s, uint32_t serial) { xdg_wm_base_pong(s, serial); }
static const struct xdg_wm_base_listener wm_events = { ping };
static void configure(void *d, struct xdg_surface *s, uint32_t serial)
{
    xdg_surface_ack_configure(s, serial);
    configured = true;
}
static const struct xdg_surface_listener shell_events = { configure };
static void resized(void *d, struct xdg_toplevel *t, int32_t w, int32_t h, struct wl_array *states) {}
static void close_window(void *d, struct xdg_toplevel *t) {}
static const struct xdg_toplevel_listener window_events = { .configure = resized, .close = close_window };

int main(int argc, char **argv)
{
    struct wl_display *display = wl_display_connect(NULL);
    assert(display);
    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &globals, NULL);
    assert(wl_display_roundtrip(display) >= 0);
    assert(wm && compositor && seat && shm && relative && constraints && icon_manager == 1 && text_input == 1);
    xdg_wm_base_add_listener(wm, &wm_events, NULL);
    pointer = wl_seat_get_pointer(seat);
    wl_pointer_add_listener(pointer, &pointer_events, NULL);
    struct zwp_relative_pointer_v1 *rel = zwp_relative_pointer_manager_v1_get_relative_pointer(relative, pointer);
    zwp_relative_pointer_v1_add_listener(rel, &rel_events, NULL);
    struct wl_surface *surface = wl_compositor_create_surface(compositor);
    struct xdg_surface *xdg = xdg_wm_base_get_xdg_surface(wm, surface);
    xdg_surface_add_listener(xdg, &shell_events, NULL);
    struct xdg_toplevel *top = xdg_surface_get_toplevel(xdg);
    xdg_toplevel_add_listener(top, &window_events, NULL);
    // Frame regression probes use the portrait size of the Waydroid test APK.
    const bool portrait = argc == 2;
    xdg_toplevel_set_app_id(top, portrait ? argv[1] : "probe.exe");
    xdg_toplevel_set_title(top, portrait ? "Seven Prova" : "Seven pointer test");
    wl_surface_commit(surface);
    while (!configured) assert(wl_display_dispatch(display) >= 0);
    const int width = portrait ? 405 : 400, height = portrait ? 540 : 300;
    const int bytes = width * height * 4;
    int fd = memfd_create("seven-pointer-test", MFD_CLOEXEC);
    assert(fd >= 0 && ftruncate(fd, bytes) == 0);
    uint32_t *pixels = mmap(NULL, bytes, PROT_WRITE, MAP_SHARED, fd, 0);
    assert(pixels != MAP_FAILED);
    for (int i = 0; i < width * height; ++i)
        pixels[i] = i < width * 30 ? 0xff137d84 : 0xff182239;
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, bytes);
    struct wl_buffer *buffer = wl_shm_pool_create_buffer(pool, 0, width, height, width * 4, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
    // An unmistakable 32px ARGB icon supplied by a real Wayland client.
    enum { side = 32, icon_bytes = side * side * 4 };
    int icon_fd = memfd_create("seven-icon-test", MFD_CLOEXEC);
    assert(icon_fd >= 0 && ftruncate(icon_fd, icon_bytes) == 0);
    uint32_t *bitmap = mmap(NULL, icon_bytes, PROT_WRITE, MAP_SHARED, icon_fd, 0);
    assert(bitmap != MAP_FAILED);
    for (int iy = 0; iy < side; ++iy) {
        for (int ix = 0; ix < side; ++ix) {
            const bool seven = (iy >= 6 && iy < 10 && ix >= 7 && ix <= 24)
                               || (iy >= 10 && iy <= 26 && ix + iy / 2 >= 24 && ix + iy / 2 <= 28);
            bitmap[iy * side + ix] = seven ? 0xffffffff : 0xffe11672;
        }
    }
    struct wl_shm_pool *icon_pool = wl_shm_create_pool(shm, icon_fd, icon_bytes);
    struct wl_buffer *icon_buffer = wl_shm_pool_create_buffer(icon_pool, 0, side, side, side * 4, WL_SHM_FORMAT_ARGB8888);
    wl_shm_pool_destroy(icon_pool);
    close(icon_fd);
    struct xdg_toplevel_icon_v1 *icon = xdg_toplevel_icon_manager_v1_create_icon(icons);
    xdg_toplevel_icon_v1_add_buffer(icon, icon_buffer, 1);
    xdg_toplevel_icon_manager_v1_set_icon(icons, top, icon);
    xdg_toplevel_icon_v1_destroy(icon);
    wl_buffer_destroy(icon_buffer);
    wl_surface_attach(surface, buffer, 0, 0);
    wl_surface_damage(surface, 0, 0, width, height);
    wl_surface_commit(surface);
    struct zwp_locked_pointer_v1 *lock = NULL;
    struct zwp_confined_pointer_v1 *confine = NULL;
    char cmd[40] = "ready";
    do {
        if (strncmp(cmd, "lock", 4) == 0) {
            lock = zwp_pointer_constraints_v1_lock_pointer(constraints, surface, pointer, NULL,
                    ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT);
            zwp_locked_pointer_v1_add_listener(lock, &lock_events, NULL);
        } else if (strncmp(cmd, "unlock", 6) == 0) {
            zwp_locked_pointer_v1_destroy(lock);
            lock = NULL;
        } else if (strncmp(cmd, "confine", 7) == 0) {
            struct wl_region *r = wl_compositor_create_region(compositor);
            wl_region_add(r, x - 16, y - 16, 33, 33);
            wl_region_subtract(r, x + 9, y - 16, 1, 33);
            confine = zwp_pointer_constraints_v1_confine_pointer(constraints, surface, pointer, r,
                    ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_ONESHOT);
            zwp_confined_pointer_v1_add_listener(confine, &confine_events, NULL);
            wl_region_destroy(r);
        } else if (strncmp(cmd, "empty", 5) == 0) {
            struct wl_region *r = wl_compositor_create_region(compositor);
            zwp_confined_pointer_v1_set_region(confine, r);
            wl_region_destroy(r);
        } else if (strncmp(cmd, "commit", 6) == 0) wl_surface_commit(surface);
        else if (strncmp(cmd, "release", 7) == 0) zwp_confined_pointer_v1_destroy(confine);
        else if (strncmp(cmd, "reset", 5) == 0) dx = dy = motion = 0;
        else if (strncmp(cmd, "destroy", 7) == 0) {
            xdg_toplevel_destroy(top);
            xdg_surface_destroy(xdg);
            wl_surface_destroy(surface);
        }
        assert(wl_display_roundtrip(display) >= 0);
        printf("%d %d %d %d %d %d %d %d %d %d %d %d\n",
               entered, x, y, motion, dx, dy, presses, releases, locks, unlocks, confines, escapes);
        fflush(stdout);
    } while (fgets(cmd, sizeof(cmd), stdin));
    wl_display_disconnect(display);
    return 0;
}
