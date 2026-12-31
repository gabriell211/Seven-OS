// SPDX-License-Identifier: MIT
// Farol Duplo. Partida automática, RGB24 em memória, sem janela ou áudio.
#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

enum { W = 320, H = 180, QUADROS = 180, RODADAS = 3 };
static uint8_t tela[H][W][3];
static const unsigned cores[] = {0x30e5cf, 0xff8967};

typedef struct {
    int x, y, vx, vy, raquete[2], pontos[2], valor, defesas, bonus;
} Jogo;

static int limite(int v, int a, int b) { return v < a ? a : v > b ? b : v; }
static int farol(int t) { return 40 + abs(t % 172 - 86); }

static void saque(Jogo *j, int lado, int t)
{
    j->x = W / 2;
    j->y = 90;
    j->vx = lado * 6;
    j->vy = (t & 1 ? -1 : 1) * (3 + t % 4);
    j->valor = 1;
}

static void passo(Jogo *j, int t)
{
    // Reações em ritmos diferentes, sem depender do relógio da máquina.
    for (int k = 0; k < 2; k++) {
        int alvo = ((j->vx > 0) == k) ? j->y : 92;
        int velocidade = k ? 4 : 5;
        if ((t + k) % 4)
            j->raquete[k] = limite(j->raquete[k] +
                limite(alvo - j->raquete[k], -velocidade, velocidade), 34, 155);
    }
    int antes = j->x;
    j->x += j->vx;
    j->y += j->vy;
    if (j->y < 22 || j->y > 167) {
        j->y = 2 * (j->y < 22 ? 22 : 167) - j->y;
        j->vy = -j->vy;
    }
    if (((antes < 160 && j->x >= 160) || (antes > 160 && j->x <= 160)) &&
        abs(j->y - farol(t)) <= 21) {
        j->valor = 2;
        j->bonus++;
    }
    if (j->x > 18 && j->x < 302) return;
    int lado = j->vx > 0;
    int erro = j->y - j->raquete[lado];
    if (abs(erro) <= 17) {
        j->x = lado ? 302 : 18;
        j->vx = -j->vx;
        j->vy = limite(j->vy + erro / 4, -7, 7);
        if (!j->vy) j->vy = lado ? 3 : -3;
        j->defesas++;
        j->valor = 1;
    } else {
        j->pontos[1 - lado] += j->valor;
        saque(j, lado ? -1 : 1, t);
    }
}

static void ret(int x, int y, int w, int h, unsigned cor)
{
    for (int i = y; i < y + h; i++)
        for (int k = x; k < x + w; k++) {
            tela[i][k][0] = cor >> 16;
            tela[i][k][1] = cor >> 8;
            tela[i][k][2] = cor;
        }
}

static void digito(int x, int d, unsigned cor)
{
    static const unsigned mapa[] = {
        075557, 026227, 071747, 071717, 055711, 074717, 074757, 071111, 075757, 075717
    };
    for (int i = 0; i < 15; i++)
        if ((mapa[d] >> (14 - i)) & 1)
            ret(x + 2 * (i % 3), 4 + 2 * (i / 3), 2, 2, cor);
}

static void desenhar(const Jogo *j, int t)
{
    for (int y = 0; y < H; y++)
        ret(0, y, W, 1, 0x091124 + (unsigned)(y / 12) * 0x010202);
    for (int y = 20; y < 168; y += 9) ret(159, y, 2, 4, 0x6881a0);
    ret(4, 17, 312, 2, 0x426487);
    ret(4, 171, 312, 2, 0x426487);
    ret(5, 175, (t + 1) * 310 / (QUADROS * 2), 2, 0x92b7e8);
    int f = farol(t);
    ret(155, f - 22, 10, 3, 0xffdc68);
    ret(155, f + 20, 10, 3, 0xffdc68);
    for (int k = 0; k < 2; k++) {
        int x = k ? 175 : 131;
        digito(x, j->pontos[k] / 10, cores[k]);
        digito(x + 8, j->pontos[k] % 10, cores[k]);
        ret(k ? 305 : 10, j->raquete[k] - 14, 5, 29, cores[k]);
    }
    unsigned bola = j->valor == 2 ? 0xffdc68 : 0xfcfdff;
    ret(j->x - 3, j->y - 2, 7, 5, bola);
    ret(j->x - 2, j->y - 3, 5, 7, bola);
}

static int64_t agora(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) {
        fprintf(stderr, "PARTIDA erro=relógio\n");
        exit(1);
    }
    return (int64_t)ts.tv_sec * 1000000000 + ts.tv_nsec;
}

int main(void)
{
    const uint32_t referencia = UINT32_C(0xccdd575b);
    for (int r = 1; r <= RODADAS; r++) {
        Jogo j = {.raquete = {80, 109}};
        saque(&j, 1, 0);
        int64_t ns = 0;
        uint32_t soma = 2166136261u;
        for (int q = 0; q < QUADROS; q++) {
            int64_t inicio = agora();
            passo(&j, q * 2);
            passo(&j, q * 2 + 1);
            desenhar(&j, q * 2 + 1);
            ns += agora() - inicio;
            // FNV-1a em todos os bytes RGB, fora da medição.
            const unsigned char *p = (const unsigned char *)&tela;
            for (size_t i = 0; i < sizeof tela; i++) soma = (soma ^ p[i]) * 16777619u;
        }
        if (soma != referencia || ns <= 0 || j.pontos[0] != 6 || j.pontos[1] != 5 ||
            j.defesas != 2 || j.bonus != 1) {
            fprintf(stderr, "PARTIDA erro=validação rodada=%d soma=%08" PRIx32 "\n", r, soma);
            return 1;
        }
        const char *resultado = j.pontos[0] == j.pontos[1] ? "empate" :
                                j.pontos[0] > j.pontos[1] ? "turquesa" : "coral";
        printf("PARTIDA rodada=%d quadros=%d placar=%dx%d resultado=%s defesas=%d "
               "bonus=%d total_ms=%.3f ms_quadro=%.6f soma=%08" PRIx32 "\n",
               r, QUADROS, j.pontos[0], j.pontos[1], resultado, j.defesas,
               j.bonus, ns / 1e6, ns / (1e6 * QUADROS), soma);
        fflush(stdout);
    }
    printf("PARTIDA OK quadros_validados=%d\n", RODADAS * QUADROS);
    return 0;
}
