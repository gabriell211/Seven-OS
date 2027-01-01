// Atlas compacto de ícones do navegador. O kernel recebe blocos RGBA
// com as margens transparentes removidas. Cada bloco registra a sua origem.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef GENESIS_HEADERS
#include <cairo.h>
#include <librsvg/rsvg.h>
#else
// ABI pública para máquinas com as bibliotecas de execução do Genesis.
typedef struct _RsvgHandle RsvgHandle;
typedef struct _cairo cairo_t;
typedef struct _cairo_surface cairo_surface_t;
typedef struct { double x, y, width, height; } RsvgRectangle;
typedef struct { uint32_t domain; int code; char *message; } GError;
enum { CAIRO_FORMAT_ARGB32 = 0 };
extern RsvgHandle *rsvg_handle_new_from_data(const unsigned char *, size_t, GError **);
extern int rsvg_handle_render_document(RsvgHandle *, cairo_t *, const RsvgRectangle *, GError **);
extern void g_object_unref(void *);
extern cairo_surface_t *cairo_image_surface_create(int, int, int);
extern int cairo_surface_status(cairo_surface_t *);
extern int cairo_status(cairo_t *);
extern cairo_t *cairo_create(cairo_surface_t *);
extern unsigned char *cairo_image_surface_get_data(cairo_surface_t *);
extern int cairo_image_surface_get_stride(cairo_surface_t *);
extern void cairo_destroy(cairo_t *);
extern void cairo_surface_flush(cairo_surface_t *);
extern void cairo_surface_destroy(cairo_surface_t *);
#endif
#include "orbit_brand.h"

enum { SAMPLES = 4, MAX_SIZE = 140, LIMIT = 220 * 1024 };
static const char *const files[] = {
    "orbit", "youtube", "github", "drive", "gmail", "figma", "docs", "music"
};
static const int sizes[] = {16, 20, 24, 32, 48, 96, MAX_SIZE};

static void fail(const char *name, const char *reason) {
    fprintf(stderr, "%s: %s\n", name, reason);
    exit(EXIT_FAILURE);
}

static RsvgHandle *load(const char *name) {
    char path[256];
    int n = snprintf(path, sizeof path, "assets/orbit/%s.svg", name);
    if (n < 0 || n >= (int)sizeof path) fail(name, "caminho longo");
    FILE *input = fopen(path, "rb");
    if (!input) { perror(path); exit(EXIT_FAILURE); }
    static unsigned char source[65536];
    size_t len = fread(source, 1, sizeof source, input);
    if (!len || len == sizeof source || ferror(input)) fail(path, "erro de leitura ou vetor muito grande");
    fclose(input);
    GError *error = NULL;
    RsvgHandle *svg = rsvg_handle_new_from_data(source, len, &error);
    if (!svg) fail(path, error ? error->message : "SVG inválido");
    return svg;
}

// Amostrar as cores pré-multiplicadas e só depois retirar o peso do alfa.
static unsigned char channel(unsigned value, unsigned weight) {
    unsigned c = (value * 255 + weight / 2) / weight;
    return c < 255 ? c : 255;
}

static unsigned render(RsvgHandle *svg, unsigned icon, int size) {
    int side = size * SAMPLES;
    cairo_surface_t *surface = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, side, side);
    cairo_t *ctx = cairo_create(surface);
    RsvgRectangle area = {0, 0, side, side};
    GError *error = NULL;
    if (!(svg ? rsvg_handle_render_document(svg, ctx, &area, &error) : orbit_paint(ctx, side)) || cairo_status(ctx))
        fail(files[icon], error ? error->message : "erro de renderização");
    cairo_destroy(ctx);
    cairo_surface_flush(surface);
    if (cairo_surface_status(surface)) fail(files[icon], "erro do Cairo");
    const unsigned char *data = cairo_image_surface_get_data(surface);
    int pitch = cairo_image_surface_get_stride(surface);

    static unsigned char rgba[MAX_SIZE][MAX_SIZE][4];
    int left = size, top = size, right = 0, bottom = 0;
    for (int y = 0; y < size; ++y) for (int x = 0; x < size; ++x) {
        unsigned a = 0, r = 0, g = 0, b = 0;
        for (int v = 0; v < SAMPLES; ++v) for (int u = 0; u < SAMPLES; ++u) {
            uint32_t pixel;
            memcpy(&pixel, data + pitch * (y * SAMPLES + v) + 4 * (x * SAMPLES + u), 4);
            a += pixel >> 24;
            r += (pixel >> 16) & 255;
            g += (pixel >> 8) & 255;
            b += pixel & 255;
        }
        unsigned char *p = rgba[y][x];
        p[3] = (a + SAMPLES * SAMPLES / 2) / (SAMPLES * SAMPLES);
        if (!svg) p[3] = orbit_alpha(p[3]);
        if (!p[3]) {
            p[0] = p[1] = p[2] = 0;
            continue;
        }
        p[0] = channel(r, a);
        p[1] = channel(g, a);
        p[2] = channel(b, a);
        if (x < left) left = x;
        if (y < top) top = y;
        if (x >= right) right = x + 1;
        if (y >= bottom) bottom = y + 1;
    }
    cairo_surface_destroy(surface);
    if (left >= right) fail(files[icon], "ícone vazio");
    unsigned char header[] = {icon, size, left, top, right - left, bottom - top};
    fwrite(header, 1, sizeof header, stdout);
    for (int y = top; y < bottom; ++y)
        fwrite(&rgba[y][left], 4, right - left, stdout);
    return sizeof header + (bottom - top) * (right - left) * 4;
}

int main(void) {
    orbit_load();
    fwrite("SGO1", 1, 4, stdout);
    unsigned bytes = 4;
    for (unsigned icon = 0; icon < sizeof files / sizeof *files; ++icon) {
        RsvgHandle *svg = icon == 0 ? NULL : load(files[icon]);
        for (unsigned i = 0; i < sizeof sizes / sizeof *sizes; ++i)
            if (icon == 0 || sizes[i] < 96) bytes += render(svg, icon, sizes[i]);
        if (svg) g_object_unref(svg);
    }
    cairo_surface_destroy(orbit_art);
    if (bytes > LIMIT) fail("orbit.bin", "limite de 220 KiB excedido");
    if (fflush(stdout) || ferror(stdout)) fail("orbit.bin", "falha de gravação");
    return 0;
}
