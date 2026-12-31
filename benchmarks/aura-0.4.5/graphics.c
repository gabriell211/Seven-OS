// SPDX-License-Identifier: MIT
// gcc -O2 graphics.c -o graphics -lm -ldl
// Cena própria, sem arquivos externos. EGL e GLES 2 carregados em execução.
#define _POSIX_C_SOURCE 200809L
#include <dlfcn.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

enum { WIDTH = 320, HEIGHT = 180, FRAMES = 20, TRIALS = 3, CUBES = 5 };

static void fail(const char *where, const char *reason)
{
    fprintf(stderr, "GRAPH erro=%s detalhe=%s\n", where, reason);
    exit(1);
}

// Apenas o subconjunto da ABI Khronos usado neste teste.
typedef unsigned int U;
typedef unsigned char Byte;
typedef void *Handle;
#define EGL_CALLS(X) \
    X(Handle, eglGetDisplay, Handle) \
    X(U, eglInitialize, Handle, int *, int *) \
    X(U, eglBindAPI, U) \
    X(U, eglChooseConfig, Handle, const int *, Handle *, int, int *) \
    X(Handle, eglCreateContext, Handle, Handle, Handle, const int *) \
    X(Handle, eglCreatePbufferSurface, Handle, Handle, const int *) \
    X(U, eglMakeCurrent, Handle, Handle, Handle, Handle) \
    X(U, eglGetError, void) \
    X(U, eglDestroySurface, Handle, Handle) \
    X(U, eglDestroyContext, Handle, Handle) \
    X(U, eglTerminate, Handle)
#define GL_CALLS(X) \
    X(const Byte *, glGetString, U) \
    X(void, glGetIntegerv, U, int *) \
    X(U, glGetError, void) \
    X(U, glCreateShader, U) \
    X(void, glShaderSource, U, int, const char *const *, const int *) \
    X(void, glCompileShader, U) \
    X(void, glGetShaderiv, U, U, int *) \
    X(void, glDeleteShader, U) \
    X(U, glCreateProgram, void) \
    X(void, glAttachShader, U, U) \
    X(void, glBindAttribLocation, U, U, const char *) \
    X(void, glLinkProgram, U) \
    X(void, glGetProgramiv, U, U, int *) \
    X(void, glUseProgram, U) \
    X(void, glDeleteProgram, U) \
    X(int, glGetUniformLocation, U, const char *) \
    X(void, glUniform3f, int, float, float, float) \
    X(void, glUniformMatrix3fv, int, int, Byte, const float *) \
    X(void, glVertexAttribPointer, U, int, U, Byte, int, const void *) \
    X(void, glEnableVertexAttribArray, U) \
    X(void, glEnable, U) \
    X(void, glViewport, int, int, int, int) \
    X(void, glClearColor, float, float, float, float) \
    X(void, glClear, U) \
    X(void, glDrawArrays, U, int, int) \
    X(void, glFinish, void) \
    X(void, glReadPixels, int, int, int, int, U, U, void *)

#define DECLARE(ret, name, ...) static ret (*name)(__VA_ARGS__);
EGL_CALLS(DECLARE)
GL_CALLS(DECLARE)

static void load(void)
{
    if (setenv("EGL_PLATFORM", "surfaceless", 1) ||
        setenv("LIBGL_ALWAYS_SOFTWARE", "1", 1) ||
        setenv("MESA_SHADER_CACHE_DISABLE", "true", 1) ||
        setenv("LP_NUM_THREADS", "1", 1))
        fail("ambiente", "não foi possível configurar o teste");

#define LOAD(ret, name, ...) \
    name = dlsym(lib, #name); \
    if (!name) fail(#name, dlerror());
    void *lib = dlopen("libEGL.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) fail("libEGL.so.1", dlerror());
    EGL_CALLS(LOAD)
    lib = dlopen("libGLESv2.so.2", RTLD_NOW | RTLD_LOCAL);
    if (!lib) lib = dlopen("libGL.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) fail("libGLESv2.so.2", dlerror());
    GL_CALLS(LOAD)
#undef LOAD
}

static void check_egl(int success, const char *step)
{
    if (!success) {
        fprintf(stderr, "GRAPH erro=%s EGL=0x%04x\n", step, eglGetError());
        exit(1);
    }
}

static void check_gl(const char *step)
{
    U error = glGetError();
    if (error) {
        fprintf(stderr, "GRAPH erro=%s GLES=0x%04x\n", step, error);
        exit(1);
    }
}

static U shader(U kind, const char *source)
{
    U handle = glCreateShader(kind);
    glShaderSource(handle, 1, &source, NULL);
    glCompileShader(handle);
    int ok = 0;
    glGetShaderiv(handle, 0x8B81 /* COMPILE_STATUS */, &ok);
    if (!ok) fail("shader", kind == 0x8B31 ? "vértices" : "fragmentos");
    return handle;
}

static int rotation, center, tint;
static float vertices[36][6];

static U scene(void)
{
    U vs = shader(0x8B31,
        "#version 100\n"
        "attribute vec3 pos, normal; uniform mat3 rotation; uniform vec3 center, tint;"
        "varying lowp vec3 rgb; void main() {"
        "vec3 p = rotation * (0.46 * pos) + center;"
        "float d = -p.z;"
        "gl_Position = vec4(p.x * 1.125, p.y * 2.0, d * 1.125 - 2.125, d);"
        "float light = max(dot(rotation * normal, normalize(vec3(-0.4,0.65,1.0))),0.0);"
        "rgb = tint * (0.25 + 0.75 * light); }");
    U fs = shader(0x8B30,
        "#version 100\n"
        "precision mediump float; varying lowp vec3 rgb;"
        "void main() { gl_FragColor = vec4(rgb,1.0); }");
    U program = glCreateProgram();
    glAttachShader(program, vs);
    glAttachShader(program, fs);
    glBindAttribLocation(program, 0, "pos");
    glBindAttribLocation(program, 1, "normal");
    glLinkProgram(program);
    int ok = 0;
    glGetProgramiv(program, 0x8B82 /* LINK_STATUS */, &ok);
    if (!ok) fail("programa", "falha ao vincular shaders");
    glDeleteShader(vs);
    glDeleteShader(fs);
    glUseProgram(program);
    rotation = glGetUniformLocation(program, "rotation");
    center = glGetUniformLocation(program, "center");
    tint = glGetUniformLocation(program, "tint");
    if (rotation < 0 || center < 0 || tint < 0)
        fail("programa", "parâmetros da cena ausentes");

    // Duas faces por eixo, dois triângulos por face, normais por face.
    const int corners[6][2] = {{-1,-1},{1,-1},{1,1},{-1,-1},{1,1},{-1,1}};
    for (int face = 0; face < 6; face++) {
        int axis = face / 2, side = (face & 1) ? 1 : -1;
        for (int i = 0; i < 6; i++) {
            float *v = vertices[6 * face + i];
            v[axis] = v[axis + 3] = side;
            v[(axis + 1) % 3] = side * corners[i][0];
            v[(axis + 2) % 3] = corners[i][1];
        }
    }
    for (U i = 0; i < 2; i++) {
        glVertexAttribPointer(i, 3, 0x1406 /* FLOAT */, 0, sizeof vertices[0], &vertices[0][3*i]);
        glEnableVertexAttribArray(i);
    }
    glViewport(0, 0, WIDTH, HEIGHT);
    glEnable(0x0B71 /* DEPTH_TEST */);
    glClearColor(0, 0, 0, 1);
    check_gl("cena");
    return program;
}

static void draw(int frame)
{
    static const float color[CUBES][3] = {
        {0.11f,0.84f,0.93f}, {1,0.62f,0.21f}, {0.62f,0.38f,1},
        {1,0.28f,0.55f}, {0.20f,0.95f,0.61f}
    };
    glClear(0x4000 | 0x0100 /* COLOR | DEPTH */);
    for (int i = 0; i < CUBES; i++) {
        float t = frame * 0.093f + i * 1.37f;
        float x = sinf(t), a = cosf(t), y = sinf(t * 0.71f), b = cosf(t * 0.71f);
        const float matrix[9] = {a,0,-x, x*y,b,a*y, x*b,-y,a*b};
        glUniformMatrix3fv(rotation, 1, 0, matrix);
        glUniform3f(center, (i - 2) * 1.03f + 0.16f * x, 0.39f * y, -3.75f + 0.33f * a);
        glUniform3f(tint, color[i][0], color[i][1], color[i][2]);
        glDrawArrays(0x0004 /* TRIANGLES */, 0, 36);
    }
    glFinish();
}

static uint32_t pixels(void)
{
    static Byte image[WIDTH * HEIGHT][4];
    glReadPixels(0, 0, WIDTH, HEIGHT, 0x1908 /* RGBA */, 0x1401 /* UNSIGNED_BYTE */, image);
    check_gl("leitura");
    U count = 0;
    uint32_t sum = 0;
    for (U i = 0; i < WIDTH * HEIGHT; i++) {
        uint32_t rgb = image[i][0] | image[i][1] << 8 | image[i][2] << 16;
        count += rgb != 0;
        sum += (i + 1) * rgb;
    }
    if (count < 1000 || count >= WIDTH * HEIGHT * 4 / 5)
        fail("pixels", "cobertura da cena inválida");
    return sum;
}

static int64_t now_ns(void)
{
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) fail("relógio", "falha na medição");
    return (int64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}

int main(void)
{
    setvbuf(stdout, NULL, _IOLBF, 0);
    load();
    enum { END = 0x3038 };
    const int config[] = {
        0x3033, 1, 0x3040, 4,                 // PBUFFER_BIT, OPENGL_ES2_BIT
        0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, // RGBA8
        0x3025, 16, END                       // DEPTH_SIZE
    };
    const int surface[] = {0x3057, WIDTH, 0x3056, HEIGHT, END};
    const int context[] = {0x3098, 2, END};
    int major, minor, count = 0, depth = 0, samples = 0;
    Handle display = eglGetDisplay(NULL), cfg;
    check_egl(display != NULL, "eglGetDisplay");
    check_egl(eglInitialize(display, &major, &minor), "eglInitialize");
    check_egl(eglBindAPI(0x30A0 /* OPENGL_ES_API */), "eglBindAPI");
    check_egl(eglChooseConfig(display, config, &cfg, 1, &count), "eglChooseConfig");
    if (!count) fail("EGL", "nenhuma configuração com profundidade");
    Handle buffer = eglCreatePbufferSurface(display, cfg, surface);
    check_egl(buffer != NULL, "eglCreatePbufferSurface");
    Handle ctx = eglCreateContext(display, cfg, NULL, context);
    check_egl(ctx != NULL, "eglCreateContext");
    check_egl(eglMakeCurrent(display, buffer, buffer, ctx), "eglMakeCurrent");
    glGetIntegerv(0x0D56 /* DEPTH_BITS */, &depth);
    glGetIntegerv(0x80A9 /* SAMPLES */, &samples);
    check_gl("configuração");
    if (depth < 16 || samples > 1) fail("EGL", "precisão ou amostragem incompatível");
    const Byte *renderer = glGetString(0x1F01), *version = glGetString(0x1F02);
    if (!renderer || !version) fail("GLES", "renderizador não identificado");
    printf("GRAPH renderer=%s\nGRAPH EGL=%d.%d GLES=%s\n", renderer, major, minor, version);
    printf("GRAPH tamanho=%dx%d profundidade=%d amostras=%d cubos=%d aquecimento=1\n",
           WIDTH, HEIGHT, depth, samples, CUBES);
    U program = scene();
    draw(-1);
    uint32_t previous = pixels();
    for (int trial = 1; trial <= TRIALS; trial++) {
        int64_t duration = 0;
        for (int f = 0; f < FRAMES; f++) {
            int64_t start = now_ns();
            draw(f);
            duration += now_ns() - start;
            uint32_t current = pixels();
            if (current == previous) fail("pixels", "quadros consecutivos idênticos");
            previous = current;
        }
        if (duration <= 0) fail("relógio", "duração inválida");
        printf("GRAPH rodada=%d quadros=%d total_ms=%.3f ms_quadro=%.3f fps=%.3f soma_final=%08x\n",
               trial, FRAMES, duration / 1e6, duration / (1e6 * FRAMES), FRAMES * 1e9 / duration, previous);
    }
    glDeleteProgram(program);
    check_egl(eglMakeCurrent(display, NULL, NULL, NULL), "desvincular");
    check_egl(eglDestroySurface(display, buffer), "remover_superfície");
    check_egl(eglDestroyContext(display, ctx), "remover_contexto");
    check_egl(eglTerminate(display), "eglTerminate");
    printf("GRAPH OK quadros_validados=%d\n", 1 + TRIALS * FRAMES);
    return 0;
}
