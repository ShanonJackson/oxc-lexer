/* bpfit: fits a branch predictor model to what the bpcal loops cost on the real machine. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <assert.h>
#include <stdint.h>
typedef unsigned int UInt; typedef uint64_t ULong; typedef unsigned short UShort; typedef signed char Char; typedef unsigned char UChar;
typedef int Bool; typedef int Int; typedef uint64_t Addr; typedef uint64_t UWord;
#define True 1
#define False 0
/* ------------------------------------------------------------------ history */

#define HW 16
typedef struct { ULong w[HW]; } Hist;

static inline void push ( Hist* h, UInt bits, ULong v, UInt words )
{
   for (Int i = words - 1; i > 0; i--)
      h->w[i] = (h->w[i] << bits) | (h->w[i-1] >> (64 - bits));
   h->w[0] = (h->w[0] << bits) ^ v;
}

static inline ULong mix ( ULong h, ULong v )
{
   h ^= v;
   h *= 0x9E3779B97F4A7C15ULL;
   h ^= h >> 29;
   return h;
}

/* Hashes of nested history prefixes, lengths ascending in bits. */
static inline void prefixes ( const Hist* h, const UInt* len, UInt n, ULong seed, ULong* out )
{
   ULong acc = seed;
   UInt w = 0;
   for (UInt i = 0; i < n; i++) {
      while (len[i] >= (w + 1) * 64) { acc = mix(acc, h->w[w]); w++; }
      UInt rest = len[i] - w * 64;
      ULong part = rest ? h->w[w] & ((1ULL << rest) - 1) : 0;
      ULong x = mix(acc, part + 0x1234567 * (i + 1));
      out[i] = x ^ (x >> 31);
   }
}

static UInt rnd_state = 0x12345;
static inline UInt rnd ( void ) { rnd_state = rnd_state * 1664525 + 1013904223; return rnd_state >> 16; }

/* ------------------------------------------------------------------ direction predictors */

typedef struct { UShort tag; Char ctr; UChar u; } TEnt;

typedef struct {
   UInt nt;             /* tagged tables */
   UInt len[16];        /* history bits per table */
   UInt logsets, ways;
   UInt tagbits;
   TEnt* t[16];
   Char* base;
   UInt logbase;
   Int use_alt;
   UInt tick;
   Hist h;
   UInt words;
} Tage;

static void tage_init ( Tage* p, UInt nt, const UInt* len, UInt logsets, UInt ways, UInt tagbits, UInt logbase )
{
   memset(p, 0, sizeof *p);
   p->nt = nt; p->logsets = logsets; p->ways = ways; p->tagbits = tagbits; p->logbase = logbase;
   for (UInt i = 0; i < nt; i++) {
      p->len[i] = len[i];
      p->t[i] = calloc(ways << logsets, sizeof(TEnt));
   }
   p->words = (len[nt-1] + 63) / 64 + 1;
   assert(p->words <= HW);
   p->base = calloc(1 << logbase, 1);
}

static inline void ctr_up ( Char* c, Bool t, Int lim )
{
   if (t) { if (*c < lim) (*c)++; } else { if (*c > -lim - 1) (*c)--; }
}

/* Returns True if mispredicted, and trains. */
static Bool tage_cond ( Tage* p, Addr pc, Bool taken )
{
   ULong hs[16];
   TEnt* hit[16];
   prefixes(&p->h, p->len, p->nt, pc * 0x2545F4914F6CDD1DULL, hs);
   Int prov = -1, alt = -1;
   for (Int i = p->nt - 1; i >= 0; i--) {
      UInt set = hs[i] & ((1u << p->logsets) - 1);
      UShort tag = (hs[i] >> 40) & ((1u << p->tagbits) - 1);
      TEnt* e = p->t[i] + set * p->ways;
      hit[i] = NULL;
      for (UInt w = 0; w < p->ways; w++)
         if (e[w].tag == tag && (e[w].u & 0x80)) { hit[i] = &e[w]; break; }
      if (hit[i]) { if (prov < 0) prov = i; else { alt = i; break; } }
   }
   Char* b = &p->base[(pc ^ (pc >> p->logbase)) & ((1u << p->logbase) - 1)];
   Bool bp = *b >= 0;
   Bool altp = alt >= 0 ? hit[alt]->ctr >= 0 : bp;
   Bool pp = prov >= 0 ? hit[prov]->ctr >= 0 : bp;
   Bool weak = prov >= 0 && (hit[prov]->ctr == 0 || hit[prov]->ctr == -1) && (hit[prov]->u & 3) == 0;
   Bool pred = weak && p->use_alt >= 0 ? altp : pp;
   Bool miss = pred != taken;

   if (weak && pp != altp) {
      if (altp == taken) { if (p->use_alt < 7) p->use_alt++; } else { if (p->use_alt > -8) p->use_alt--; }
   }
   /* allocate */
   if (miss && prov < (Int)p->nt - 1 && !(weak && pp == taken)) {
      UInt start = prov + 1;
      if (start + 1 < p->nt && (rnd() & 1)) start++;
      UInt left = 2, failed = 0;
      for (UInt i = start; i < p->nt && left; i++) {
         UInt set = hs[i] & ((1u << p->logsets) - 1);
         UShort tag = (hs[i] >> 40) & ((1u << p->tagbits) - 1);
         TEnt* e = p->t[i] + set * p->ways;
         TEnt* v = NULL;
         for (UInt w = 0; w < p->ways; w++)
            if ((e[w].u & 3) == 0) { v = &e[w]; if (!(v->u & 0x80)) break; }
         if (v) { v->tag = tag; v->ctr = taken ? 0 : -1; v->u = 0x80; left--; i++; }
         else {
            failed++;
            for (UInt w = 0; w < p->ways; w++) if (rnd() & 1) if (e[w].u & 3) e[w].u--;
         }
      }
      p->tick += failed;
      if (p->tick > 1u << (p->logsets + 1)) {
         p->tick = 0;
         for (UInt i = 0; i < p->nt; i++)
            for (UInt j = 0; j < p->ways << p->logsets; j++) if (p->t[i][j].u & 3) p->t[i][j].u--;
      }
   }
   if (prov >= 0) {
      ctr_up(&hit[prov]->ctr, taken, 3);
      if ((hit[prov]->u & 3) == 0) { if (alt >= 0) ctr_up(&hit[alt]->ctr, taken, 3); else ctr_up(b, taken, 1); }
      if (pp != altp) {
         if (pp == taken) { if ((hit[prov]->u & 3) < 3) hit[prov]->u++; }
         else if (hit[prov]->u & 3) hit[prov]->u--;
      }
   } else ctr_up(b, taken, 1);
   return miss;
}

/* ------------------------------------------------------------------ targets */

typedef struct { UInt tag; Addr tgt; UChar conf, u, valid; } IEnt;
typedef struct {
   UInt nt, len[16], logsets, ways, tagbits;
   IEnt* t[16];
   IEnt* base;
   UInt logbase;
   UInt tick;
} Ittage;

static void ittage_init ( Ittage* p, UInt nt, const UInt* len, UInt logsets, UInt ways, UInt logbase )
{
   memset(p, 0, sizeof *p);
   p->nt = nt; p->logsets = logsets; p->ways = ways; p->logbase = logbase; p->tagbits = 13;
   for (UInt i = 0; i < nt; i++) { p->len[i] = len[i]; p->t[i] = calloc(ways << logsets, sizeof(IEnt)); }
   p->base = calloc(1 << logbase, sizeof(IEnt));
}

static Bool ittage_ind ( Ittage* p, const Hist* h, Addr pc, Addr tgt )
{
   ULong hs[16];
   IEnt* hit[16];
   prefixes(h, p->len, p->nt, pc * 0xD6E8FEB86659FD93ULL, hs);
   Int prov = -1, alt = -1;
   for (Int i = p->nt - 1; i >= 0; i--) {
      UInt set = hs[i] & ((1u << p->logsets) - 1);
      UInt tag = (hs[i] >> 40) & ((1u << p->tagbits) - 1);
      IEnt* e = p->t[i] + set * p->ways;
      hit[i] = NULL;
      for (UInt w = 0; w < p->ways; w++) if (e[w].valid && e[w].tag == tag) { hit[i] = &e[w]; break; }
      if (hit[i]) { if (prov < 0) prov = i; else { alt = i; break; } }
   }
   IEnt* b = &p->base[(pc ^ (pc >> p->logbase)) & ((1u << p->logbase) - 1)];
   Addr altt = alt >= 0 ? hit[alt]->tgt : b->tgt;
   Addr pt = prov >= 0 ? hit[prov]->tgt : b->tgt;
   Addr pred = prov >= 0 && hit[prov]->conf == 0 ? altt : pt;
   Bool miss = pred != tgt;
   if (miss && prov < (Int)p->nt - 1 && pt != tgt) {
      UInt start = prov + 1;
      if (start + 1 < p->nt && (rnd() & 1)) start++;
      UInt left = 1, failed = 0;
      for (UInt i = start; i < p->nt && left; i++) {
         UInt set = hs[i] & ((1u << p->logsets) - 1);
         UInt tag = (hs[i] >> 40) & ((1u << p->tagbits) - 1);
         IEnt* e = p->t[i] + set * p->ways;
         IEnt* v = NULL;
         for (UInt w = 0; w < p->ways; w++) if (!e[w].valid || e[w].u == 0) { v = &e[w]; if (!v->valid) break; }
         if (v) { v->valid = 1; v->tag = tag; v->tgt = tgt; v->conf = 0; v->u = 0; left--; }
         else { failed++; for (UInt w = 0; w < p->ways; w++) if (rnd() & 1) e[w].u = 0; }
      }
      p->tick += failed;
   }
   if (prov >= 0) {
      IEnt* e = hit[prov];
      if (e->tgt == tgt) { if (e->conf < 3) e->conf++; if (altt != tgt) e->u = 1; }
      else if (e->conf) e->conf--;
      else { e->tgt = tgt; e->u = 0; }
      if (e->conf == 0 && alt >= 0) {
         IEnt* a = hit[alt];
         if (a->tgt == tgt) { if (a->conf < 3) a->conf++; } else if (a->conf) a->conf--; else a->tgt = tgt;
      }
   }
   if (b->tgt == tgt) { if (b->conf < 3) b->conf++; } else if (b->conf) b->conf--; else b->tgt = tgt;
   return miss;
}


static unsigned char* cls; static long n;
/* streams as in bpcal: 1 bit lanes and the group lane */
typedef struct { const char* name; UInt nt, len[16], logsets, ways, tagbits, logbase; int dir; UInt fpbits, shift; UInt int_, ilen[16], ilogsets, iways, ilogbase; } Cfg;
static Tage d; static Ittage it; static Cfg* C;
static inline void taken_push(Addr pc, Addr tgt) {
  if (C->dir) return;
  ULong fp = (pc ^ (pc >> 3) ^ (pc >> 7)) & 0xFFFF;
  push(&d.h, C->shift, (fp & ((1u << C->fpbits) - 1)) ^ ((tgt ^ (tgt >> 4)) & 0x3F), d.words);
}
static inline int cond(Addr pc, Addr tgt, int t) {
  int m = tage_cond(&d, pc, t);
  if (C->dir) push(&d.h, 1, t, d.words); else if (t) taken_push(pc, tgt);
  return m;
}
static void fresh(void) { static int once; if (once) { for (UInt i = 0; i < 16; i++) { free(d.t[i]); free(it.t[i]); } free(d.base); free(it.base); } once = 1;
  tage_init(&d, C->nt, C->len, C->logsets, C->ways, C->tagbits, C->logbase); ittage_init(&it, C->int_, C->ilen, C->ilogsets, C->iways, C->ilogbase); }
static double two(unsigned char lo, unsigned char hi) { long m = 0; Addr b = 0x130d80;
  for (long i = 0; i < n; i++) { int v = cls[i] >= lo && cls[i] <= hi; m += cond(b + 6, b + 12, !v); m += cond(b + 0x12, b, i + 1 < n); } return (double)m / n; }
static int grp(int x) { if (x >= 35 && x <= 41) return 0; if (x == 80) return 1; if (x == 76 || x == 77) return 2; if (x <= 3) return 3; if (x >= 6 && x <= 9) return 4; if (x == 88) return 5; if (x >= 14 && x <= 30) return 6; return 7; }
static double tree(void) { long m = 0; Addr b = 0x132e80;
  for (long i = 0; i < n; i++) { int g = grp(cls[i]); m += cond(b + 7, b + 13, !(g & 1)); m += cond(b + 0x10, b + 0x16, !(g & 2)); m += cond(b + 0x19, b + 0x1f, !(g & 4)); m += cond(b + 0x25, b, i + 1 < n); } return (double)m / n; }
static double threaded(void) { long m = 0; Addr b = 0x132f10; Addr at = b + 0xe;
  for (long i = 0; i < n; i++) { int g = grp(cls[i]); Addr to = b + 0x10 + 0x20 * g; m += ittage_ind(&it, &d.h, at, to); 
    if (C->dir) push(&d.h, 3, g, d.words); else taken_push(at, to); at = to + 0x12; } return (double)m / n; }
int main(int argc, char** argv) {
  FILE* f = fopen(argv[1], "rb"); fseek(f, 0, SEEK_END); n = ftell(f); rewind(f); cls = malloc(n + 8); if (fread(cls, 1, n, f) != n) return 1; if (argc > 2 && atol(argv[2]) < n) n = atol(argv[2]);
  #include "cfgs.h"
  printf("%-34s %7s %7s %7s %7s %7s %7s\n", "", "leaf", "dot", "infix", "end", "tree", "thread");
  printf("%-34s %7.3f %7.3f %7.3f %7.3f %7.3f %7.3f\n", "real, fenced loops / 19.2 (/25)", .171, .0364, .0467, .1318, .304, .286);
  for (UInt k = 0; k < sizeof cfgs / sizeof *cfgs; k++) { C = &cfgs[k];
    double r[6]; fresh(); r[0] = two(35, 41); fresh(); r[1] = two(76, 77); fresh(); r[2] = two(18, 30); fresh(); r[3] = two(4, 12); fresh(); r[4] = tree(); fresh(); r[5] = threaded();
    printf("%-34s", C->name); for (int i = 0; i < 6; i++) printf(" %7.3f", r[i]); printf("\n"); fflush(stdout); }
}
