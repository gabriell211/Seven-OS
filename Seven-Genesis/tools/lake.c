// Conversor do host. Exporta as linhas RGB888 na ordem do PNG, sem reamostragem.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef GENESIS_HEADERS
#include <cairo.h>
#else
// ABI pública de Cairo 1 para Linux com apenas a biblioteca de execução.
typedef struct _cairo_surface cairo_surface_t;
enum { CAIRO_FORMAT_ARGB32 = 0, CAIRO_FORMAT_RGB24 = 1 };
extern cairo_surface_t *cairo_image_surface_create_from_png(const char *);
extern int cairo_surface_status(cairo_surface_t *);
extern int cairo_image_surface_get_width(cairo_surface_t *);
extern int cairo_image_surface_get_height(cairo_surface_t *);
extern int cairo_image_surface_get_format(cairo_surface_t *);
extern int cairo_image_surface_get_stride(cairo_surface_t *);
extern unsigned char *cairo_image_surface_get_data(cairo_surface_t *);
extern void cairo_surface_destroy(cairo_surface_t *);
#endif

enum { WIDTH = 1672, HEIGHT = 941 };

static int export_rgb(cairo_surface_t *image) {
    if (cairo_surface_status(image) || cairo_image_surface_get_width(image) != WIDTH ||
        cairo_image_surface_get_height(image) != HEIGHT) {
        fputs("Esperado um PNG válido de 1672 por 941 pixels.\n", stderr);
        return EXIT_FAILURE;
    }
    const int format = cairo_image_surface_get_format(image);
    const int stride = cairo_image_surface_get_stride(image);
    const unsigned char *src = cairo_image_surface_get_data(image);
    if (!src || stride < WIDTH*4 || (format != CAIRO_FORMAT_RGB24 && format != CAIRO_FORMAT_ARGB32)) {
        fputs("Formato de cor incompatível.\n", stderr);
        return EXIT_FAILURE;
    }
    for (int y = 0; y < HEIGHT; y++) {
        unsigned char row[3 * WIDTH];
        for (int x = 0; x < WIDTH; x++) {
            uint32_t pixel;
            memcpy(&pixel, src + y * stride + 4 * x, sizeof pixel);
            if (format == CAIRO_FORMAT_ARGB32 && (pixel >> 24) != 255) {
                fputs("O fundo precisa ser opaco.\n", stderr);
                return EXIT_FAILURE;
            }
            row[3*x] = (unsigned char)(pixel >> 16);
            row[3*x + 1] = (unsigned char)(pixel >> 8);
            row[3*x + 2] = (unsigned char)pixel;
        }
        if (fwrite(row, 1, sizeof row, stdout) != sizeof row) {
            perror("RGB888");
            return EXIT_FAILURE;
        }
    }
    return fflush(stdout) ? EXIT_FAILURE : EXIT_SUCCESS;
}

int main(int argc, char **argv) {
    if (argc != 2) {
        fputs("Uso: lake imagem.png > imagem.rgb\n", stderr);
        return EXIT_FAILURE;
    }
    cairo_surface_t *image = cairo_image_surface_create_from_png(argv[1]);
    int result = export_rgb(image);
    cairo_surface_destroy(image);
    return result;
}
