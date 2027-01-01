// Rasterizador do Genesis. Compilado no host, fora do kernel.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef GENESIS_HEADERS
#include <cairo.h>
#include <librsvg/rsvg.h>
#else
// ABI pública de librsvg >= 2.46, Cairo 1 e GLib 2 no Linux.
// Alternativa para sistemas que só possuem as bibliotecas de execução.
typedef struct _RsvgHandle RsvgHandle;
typedef struct _cairo cairo_t;
typedef struct _cairo_surface cairo_surface_t;
typedef struct { double x, y, width, height; } RsvgRectangle;
typedef struct { uint32_t domain; int code; char *message; } GError;
enum { CAIRO_FORMAT_ARGB32 = 0 };
extern RsvgHandle *rsvg_handle_new_from_data(const unsigned char *, size_t, GError **);
extern int rsvg_handle_render_document(RsvgHandle *, cairo_t *, const RsvgRectangle *, GError **);
extern void g_object_unref(void *);
extern void g_error_free(GError *);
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

enum { SCALE = 4, MAX_SVG = 1024 * 1024, WIDTHS = 10 };
typedef struct { const char *name; int widths[WIDTHS]; int tall; } Source;

// A ordem coincide com Icon em src/icons.rs.
static const Source icons[] = {
    {"search", {20,32,38},0}, {"files", {20,32,38},0},
    {"terminal",{20,32,38},0}, {"notes",{20,32,38},0},
    {"calc",{20,32,38},0}, {"settings",{20,32,38},0},
    {"elf",{24,36,72},1}, {"exe",{24,36,72},1}, {"apk",{24,36,72},1},
    {"cursor",{18},1}, {"brand",{20,24,32,96},0},
    {"light",{32},0}, {"contrast",{32},0}, {"keyboard",{32},0},
    {"clock",{32},0}, {"disk",{32},0},
    {"launcher",{38},0}, {"desktop",{38},0},
    {"development",{252},2}, {"racing",{252},2},
    {"home",{28},0},
    {"system",{28},0},
    {"network",{28},0},
    {"devices",{28},0},
    {"style",{28},0},
    {"spaces",{28},0},
    {"apps",{28},0},
    {"access",{28},0},
    {"security",{28},0},
    {"updates",{28},0},
    {"bluetooth",{28},0},
    {"gearwhite",{28},0},
    {"transparency",{28},0},
    {"dockposition",{28},0},
    {"browser",{18,20,22,24,26,28,32,38,64,80},0},
    {"trash",{18,20,22,24,26,28,32,38,64,80},0},
    {"trashfull",{18,20,22,24,26,28,32,38,64,80},0},
};
#define COUNT (sizeof icons / sizeof icons[0])

static void fail(const char *item, const char *what, GError *detail) {
    fprintf(stderr,"%s: %s%s%s\n",item,what,detail ? ": " : "",detail ? detail->message : "");
    if (detail) g_error_free(detail);
    exit(EXIT_FAILURE);
}
static RsvgHandle *load(const char *dir, const char *name) {
    char path[4096];
    int n = snprintf(path,sizeof path,"%s/%s.svg",dir,name);
    if (n < 0 || (size_t)n >= sizeof path) fail(name,"caminho longo",NULL);
    FILE *in = fopen(path,"rb");
    if (!in) { perror(path); exit(EXIT_FAILURE); }
    unsigned char *buf = malloc(MAX_SVG + 1);
    if (!buf) fail(name,"sem memória",NULL);
    size_t len = fread(buf,1,MAX_SVG+1,in);
    if (ferror(in) || !len || len>MAX_SVG) fail(path,"leitura inválida ou SVG maior que 1 MiB",NULL);
    fclose(in);
    // Sem URL base. Cada SVG é autossuficiente.
    GError *err = NULL;
    RsvgHandle *svg = rsvg_handle_new_from_data(buf,len,&err);
    free(buf);
    if (!svg) fail(path,"SVG inválido",err);
    return svg;
}

static unsigned straight(unsigned sum, unsigned alpha) {
    unsigned result = (sum*255 + alpha/2)/alpha;
    return result > 255 ? 255 : result;
}

static void render(RsvgHandle *svg, const char *name, int w, int h) {
    cairo_surface_t *img = cairo_image_surface_create(CAIRO_FORMAT_ARGB32,w*SCALE,h*SCALE);
    if (cairo_surface_status(img)) fail(name,"falha ao criar a superfície",NULL);
    cairo_t *ctx = cairo_create(img);
    RsvgRectangle viewport = {0,0,w*SCALE,h*SCALE};
    GError *err = NULL;
    if (!(svg ? rsvg_handle_render_document(svg,ctx,&viewport,&err) : orbit_paint(ctx,w*SCALE)) || cairo_status(ctx))
        fail(name,"falha ao rasterizar",err);
    cairo_destroy(ctx);
    cairo_surface_flush(img);
    if (cairo_surface_status(img)) fail(name,"superfície inválida",NULL);
    const unsigned char *pixels = cairo_image_surface_get_data(img);
    const int stride = cairo_image_surface_get_stride(img);
    unsigned visible = 0;
    for (int y=0; y<h; y++) for (int x=0; x<w; x++) {
        unsigned a=0, r=0, g=0, b=0;
        for (int sy=0; sy<SCALE; sy++) for (int sx=0; sx<SCALE; sx++) {
            // ARGB32 é uma palavra nativa de cor pré-multiplicada.
            uint32_t p;
            memcpy(&p,pixels+(y*SCALE+sy)*stride+(x*SCALE+sx)*4,sizeof p);
            a += p >> 24;
            r += (p >> 16) & 255;
            g += (p >> 8) & 255;
            b += p & 255;
        }
        // Desfazer a pré-multiplicação depois de somar as 16 amostras.
        unsigned alpha = (a+SCALE*SCALE/2)/(SCALE*SCALE);
        putchar(alpha ? straight(r,a) : 0);
        putchar(alpha ? straight(g,a) : 0);
        putchar(alpha ? straight(b,a) : 0);
        putchar(svg ? alpha : orbit_alpha(alpha));
        visible += alpha;
    }
    cairo_surface_destroy(img);
    if (!visible) fail(name,"ícone totalmente transparente",NULL);
}

static void little32(uint32_t n) {
    for (int k=0; k<4; k++) putchar((n >> (k*8)) & 255);
}
static int height(unsigned i, int w) {
    return icons[i].tall == 2 ? 112 : icons[i].tall ? w*7/6 : w;
}

int main(int argc, char **argv) {
    if (argc!=2) fail(argv[0],"informe a pasta dos vetores",NULL);
    unsigned count=0;
    for (unsigned i=0; i<COUNT; i++)
        for (int j=0; j<WIDTHS; j++) count += icons[i].widths[j]!=0;
    orbit_load();
    fwrite("GSI1",1,4,stdout);
    little32(count);
    uint32_t offset = 8+count*8;
    for (unsigned i=0; i<COUNT; i++) for (int j=0; j<WIDTHS; j++) {
        const int w=icons[i].widths[j], h=height(i,w);
        if (!w) continue;
        putchar(i); putchar(w); putchar(h); putchar(0); little32(offset);
        offset += 4*w*h;
    }
    for (unsigned i=0; i<COUNT; i++) {
        RsvgHandle *svg = !strcmp(icons[i].name,"browser") ? NULL : load(argv[1],icons[i].name);
        for (int j=0; j<WIDTHS; j++) {
            const int w=icons[i].widths[j];
            if (w) render(svg,icons[i].name,w,height(i,w));
        }
        if (svg) g_object_unref(svg);
    }
    cairo_surface_destroy(orbit_art);
    if (fflush(stdout) || ferror(stdout)) fail(argv[0],"falha ao gravar",NULL);
    return 0;
}
