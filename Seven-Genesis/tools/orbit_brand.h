// Arte original única para o Dock, as abas e a página inicial.
// A mesma superfície pré-multiplicada alimenta os dois atlas.
#ifndef GENESIS_HEADERS
typedef struct _cairo_pattern cairo_pattern_t;
enum { CAIRO_FILTER_BEST = 2 };
extern cairo_surface_t *cairo_image_surface_create_from_png(const char *);
extern int cairo_image_surface_get_width(cairo_surface_t *);
extern int cairo_image_surface_get_height(cairo_surface_t *);
extern void cairo_scale(cairo_t *, double, double);
extern void cairo_set_source_surface(cairo_t *, cairo_surface_t *, double, double);
extern cairo_pattern_t *cairo_get_source(cairo_t *);
extern void cairo_pattern_set_filter(cairo_pattern_t *, int);
extern void cairo_paint(cairo_t *);
#endif

// O miolo da fita tem alfa 253–254 após a redução. Quantizar o extremo
// superior para opaco nos atlas evita a variação de um canal sobre o Dock.
// O recorte transparente e a cobertura das bordas continuam graduais.
static unsigned orbit_alpha(unsigned a) { return a >= 253 ? 255 : a; }
static cairo_surface_t *orbit_art;
static void orbit_load(void) {
    const char *path = "assets/orbit/Seven-Orbit.png";
    orbit_art = cairo_image_surface_create_from_png(path);
    if (cairo_surface_status(orbit_art) ||
        cairo_image_surface_get_width(orbit_art) < 140 ||
        cairo_image_surface_get_width(orbit_art) != cairo_image_surface_get_height(orbit_art)) {
        fprintf(stderr, "%s: o ícone precisa ser um PNG quadrado válido\n", path);
        exit(EXIT_FAILURE);
    }
}

static int orbit_paint(cairo_t *ctx, int side) {
    double scale = (double)side / cairo_image_surface_get_width(orbit_art);
    cairo_scale(ctx, scale, scale);
    cairo_set_source_surface(ctx, orbit_art, 0, 0);
    cairo_pattern_set_filter(cairo_get_source(ctx), CAIRO_FILTER_BEST);
    cairo_paint(ctx);
    return !cairo_status(ctx);
}
