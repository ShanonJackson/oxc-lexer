// predict <trace> <branch table>: simulates a 64 KB-class TAGE predictor (and an indirect one) on a trace.
// Branch table lines: offset(hex) next(hex) kind(c = conditional, i = indirect jump or call)
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#define T 12
#define LOG 11
#define N (1 << LOG)
static const int hist[T] = {4, 7, 11, 17, 26, 40, 60, 90, 135, 200, 300, 450};
typedef struct { int8_t ctr; uint8_t u; uint16_t tag; } E;
static E tab[T][N];
static int8_t bim[1 << 14];
typedef struct { uint32_t target; uint16_t tag; uint8_t u; int8_t c; } I;
static I itab[6][1024];
static const int ihist[6] = {0, 4, 10, 24, 60, 140};
static uint8_t gh[4096];
static int gp;
// folded history registers, updated incrementally
typedef struct { uint32_t v; int len, bits; } F;
static F fi[T], ft1[T], ft2[T];
static void fup(F *f, int nw, int old) {
    f->v = (f->v << 1) | nw;
    f->v ^= (uint32_t)old << (f->len % f->bits);
    f->v ^= f->v >> f->bits;
    f->v &= (1u << f->bits) - 1;
}
static void push(int b) {
    for (int t = 0; t < T; t++) {
        int old = gh[(gp - hist[t]) & 4095];
        fup(&fi[t], b, old); fup(&ft1[t], b, old); fup(&ft2[t], b, old);
    }
    gh[gp & 4095] = b;
    gp++;
}
static uint32_t rnd = 12345;
static uint32_t rng(void) { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; return rnd; }
typedef struct { uint32_t off; uint64_t n, miss, taken; } Site;
int main(int argc, char **argv) {
    uint32_t cap = 1u << 24;
    uint8_t *kind = calloc(cap, 1);
    uint32_t *next = calloc(cap, 4), *site = calloc(cap, 4);
    FILE *f = fopen(argv[2], "r");
    unsigned o, nx; char k;
    while (fscanf(f, "%x %x %c", &o, &nx, &k) == 3) if (o < cap) { kind[o] = k; next[o] = nx; }
    fclose(f);
    f = fopen(argv[1], "rb");
    fseek(f, 0, SEEK_END); long n = ftell(f) / 4; rewind(f);
    uint32_t *tr = malloc(n * 4 + 4);
    if (fread(tr, 4, n, f) != (size_t)n) return 1;
    for (int t = 0; t < T; t++) { fi[t] = (F){0, hist[t], LOG}; ft1[t] = (F){0, hist[t], 11}; ft2[t] = (F){0, hist[t], 10}; }
    Site *sites = calloc(65536, sizeof(Site)); int ns = 1;
    uint64_t steps = 0, conds = 0, miss = 0, inds = 0, imiss = 0, w_steps = 0, w_miss = 0, w_imiss = 0;
    long warm = argc > 3 ? atol(argv[3]) : 0; // steps before counting starts
    for (long i = 0; i + 1 < n; i++) {
        uint32_t o = tr[i], q = tr[i + 1];
        if (o == 0xFFFFFFFFu) continue;
        steps++;
        int count = i >= warm;
        w_steps += count;
        if (o >= cap || !kind[o] || q == 0xFFFFFFFFu) continue;
        if (!site[o]) { site[o] = ns; sites[ns++].off = o; }
        Site *s = &sites[site[o]];
        if (kind[o] == 'c') {
            int taken = q != next[o];
            conds++;
            uint32_t idx[T], tag[T];
            int prov = -1, alt = -1;
            for (int t = 0; t < T; t++) {
                idx[t] = (o ^ (o >> LOG) ^ fi[t].v ^ (t * 0x9E5)) & (N - 1);
                tag[t] = (o ^ ft1[t].v ^ (ft2[t].v << 1) ^ (o >> 7)) & 0x7FF;
            }
            for (int t = T - 1; t >= 0; t--) if (tab[t][idx[t]].tag == tag[t] + 1) { if (prov < 0) prov = t; else { alt = t; break; } }
            int8_t *bm = &bim[(o ^ (o >> 14)) & 16383];
            int bp = *bm >= 0;
            int altp = alt >= 0 ? tab[alt][idx[alt]].ctr >= 0 : bp;
            int pred = bp;
            if (prov >= 0) {
                E *e = &tab[prov][idx[prov]];
                int weak = e->ctr == 0 || e->ctr == -1;
                pred = weak && e->u == 0 ? altp : e->ctr >= 0;
            }
            int m = pred != taken;
            miss += m; w_miss += m && count;
            s->n += count; s->miss += m && count; s->taken += taken && count;
            // update
            if (prov >= 0) {
                E *e = &tab[prov][idx[prov]];
                int pp = e->ctr >= 0;
                if (pp != altp) { if (pp == taken) { if (e->u < 3) e->u++; } else if (e->u) e->u--; }
                if (taken) { if (e->ctr < 3) e->ctr++; } else if (e->ctr > -4) e->ctr--;
            } else { if (taken) { if (*bm < 1) (*bm)++; } else if (*bm > -2) (*bm)--; }
            if (m && prov < T - 1) {
                int start = prov + 1 + (rng() & 1);
                int done = 0;
                for (int t = start; t < T && done < 2; t++) {
                    E *e = &tab[t][idx[t]];
                    if (e->u == 0) { e->tag = tag[t] + 1; e->ctr = taken ? 0 : -1; done++; t++; }
                    else if ((rng() & 3) == 0) e->u--;
                }
            }
            push(taken);
        } else {
            inds++;
            uint32_t idx[6], tag[6];
            int prov = -1;
            for (int t = 0; t < 6; t++) {
                uint32_t h = 0;
                for (int j = 1; j <= ihist[t]; j++) h = (h << 1 | h >> 21) ^ gh[(gp - j) & 4095] * 0x9E3779u;
                h ^= h >> 11;
                idx[t] = (o ^ h ^ (o >> 9)) & 1023;
                tag[t] = ((o >> 2) ^ (h >> 10) ^ t) & 0x3FF;
                if (itab[t][idx[t]].target && itab[t][idx[t]].tag == tag[t]) prov = t;
            }
            uint32_t pred = prov >= 0 ? itab[prov][idx[prov]].target : 0;
            int m = pred != q;
            imiss += m; w_imiss += m && count;
            s->n += count; s->miss += m && count;
            if (prov >= 0) {
                I *e = &itab[prov][idx[prov]];
                if (!m) { if (e->c < 3) e->c++; } else if (e->c > 0) e->c--; else e->target = q;
            }
            if (m) for (int t = prov + 1; t < 6; t++) { I *e = &itab[t][idx[t]]; if (e->u == 0 || !e->target) { *e = (I){q, tag[t], 0, 0}; break; } else e->u--; }
            for (int j = 0; j < 3; j++) push((q >> (j + 2)) & 1);
        }
    }
    printf("steps %lu cond %lu miss %lu indirect %lu imiss %lu\n", steps, conds, miss, inds, imiss);
    printf("after warm-up: steps %lu miss %lu imiss %lu\n", w_steps, w_miss, w_imiss);
    for (int r = 0; r < 25; r++) {
        int best = 0;
        for (int j = 1; j < ns; j++) if (sites[j].miss > sites[best].miss) best = j;
        if (!sites[best].miss) break;
        printf("site %x n %lu miss %lu taken %lu\n", sites[best].off, sites[best].n, sites[best].miss, sites[best].taken);
        sites[best].miss = 0;
    }
    return 0;
}
