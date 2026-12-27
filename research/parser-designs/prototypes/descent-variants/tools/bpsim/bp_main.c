/* bpsim: a Valgrind tool that feeds every machine branch of the program to software models of two
   branch predictors and counts mispredictions per site.

   Model 0 "glc": like Golden/Redwood Cove as reverse engineered in "Half&Half" and "Indirector": a path history
     of the last 194 taken branches, a base table and three tagged tables that see 34, 66 and 194 of them; indirect
     jumps from three tagged tables with the same histories; 24 return addresses. Plus one table that sees 8 taken
     branches: with it the model reproduces six micro-benchmarks on the real machine within 8% (tools/bpfit).
   Model 1 "big": an idealised TAGE with 12 tagged tables of 8K entries over direction and path history up to
     640 bits and an ITTAGE with 9 tables of 4K entries; 32 return addresses. More than real cores have.

   The client switches simulation with a client request: 0 off, 1 simulate without counting, 2 simulate and count.
*/
#include "pub_tool_basics.h"
#include "pub_tool_tooliface.h"
#include "pub_tool_libcassert.h"
#include "pub_tool_libcprint.h"
#include "pub_tool_libcbase.h"
#include "pub_tool_libcfile.h"
#include "pub_tool_libcproc.h"
#include "pub_tool_debuginfo.h"
#include "pub_tool_options.h"
#include "pub_tool_machine.h"
#include "pub_tool_mallocfree.h"
#include "pub_tool_hashtable.h"
#include "pub_tool_vki.h"
#include "valgrind.h"

enum { K_COND, K_JMP, K_IND, K_CALL, K_ICALL, K_RET, K_N };
static const HChar* kname[K_N] = { "cond", "jmp", "ind", "call", "icall", "ret" };

#define NM 2

typedef struct _Site {
   struct _Site* next;   /* hash chain (VgHashNode) */
   UWord key;            /* pc */
   UInt kind;
   ULong exec, taken, misp[NM];
   ULong under;          /* returns that found the stack empty, model 0 */
} Site;

typedef struct _Block {
   struct _Block* next;
   UWord key;
   UInt instrs;
   ULong exec;
} Block;

static VgHashTable* sites;
static VgHashTable* blocks;
static Int mode = 0;
static ULong tokens = 0;
static ULong n_instr = 0;
static const HChar* clo_out = "bpsim.out";
static Bool clo_noise = True;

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
   VG_(memset)(p, 0, sizeof *p);
   p->nt = nt; p->logsets = logsets; p->ways = ways; p->tagbits = tagbits; p->logbase = logbase;
   for (UInt i = 0; i < nt; i++) {
      p->len[i] = len[i];
      p->t[i] = VG_(calloc)("t", ways << logsets, sizeof(TEnt));
   }
   p->words = (len[nt-1] + 63) / 64 + 1;
   tl_assert(p->words <= HW);
   p->base = VG_(calloc)("b", 1 << logbase, 1);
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
   VG_(memset)(p, 0, sizeof *p);
   p->nt = nt; p->logsets = logsets; p->ways = ways; p->logbase = logbase; p->tagbits = 13;
   for (UInt i = 0; i < nt; i++) { p->len[i] = len[i]; p->t[i] = VG_(calloc)("i", ways << logsets, sizeof(IEnt)); }
   p->base = VG_(calloc)("ib", 1 << logbase, sizeof(IEnt));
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

/* ------------------------------------------------------------------ cores */

typedef struct { Tage d; Ittage i; Addr ras[64]; UInt ras_n, top, live; } Core;
static Core core[NM];

static void cores_init ( void )
{
   static const UInt glc[4] = { 16, 68, 132, 388 };
   tage_init(&core[0].d, 4, glc, 10, 4, 12, 13);
   ittage_init(&core[0].i, 4, glc, 8, 2, 12);
   core[0].ras_n = 24;
   static const UInt big[12] = { 4, 7, 12, 19, 30, 46, 72, 111, 172, 267, 413, 640 };
   tage_init(&core[1].d, 12, big, 12, 2, 13, 14);
   static const UInt bigi[9] = { 6, 12, 22, 40, 72, 128, 230, 400, 640 };
   ittage_init(&core[1].i, 9, bigi, 11, 2, 13);
   core[1].ras_n = 32;
}

static inline void ras_push ( Core* c, Addr a )
{
   c->top = (c->top + 1) % c->ras_n;
   c->ras[c->top] = a;
   if (c->live < c->ras_n) c->live++;
}

static inline void hist_taken ( UInt kind, Addr pc, Addr tgt )
{
   ULong fp = (pc ^ (pc >> 3) ^ (pc >> 7)) & 0xFFFF;
   push(&core[0].d.h, 2, (fp & 0x3FF) ^ ((tgt ^ (tgt >> 4)) & 0x3F), core[0].d.words);
}

static VG_REGPARM(2) void ev_block ( Block* b )
{
   if (mode != 2) return;
   b->exec++;
   n_instr += b->instrs;
}

static VG_REGPARM(3) void ev_cond ( Site* s, UWord taken, Addr tgt )
{
   if (!mode) return;
   Addr pc = s->key;
   Bool m0 = tage_cond(&core[0].d, pc, taken);
   Bool m1 = tage_cond(&core[1].d, pc, taken);
   if (taken) hist_taken(K_COND, pc, tgt);
   push(&core[1].d.h, 1, taken, core[1].d.words);
   if (mode == 2) { s->exec++; s->taken += taken; s->misp[0] += m0; s->misp[1] += m1; }
}

static VG_REGPARM(3) void ev_jump ( Site* s, Addr tgt, Addr ret )
{
   if (!mode) return;
   Addr pc = s->key;
   Bool m[NM] = { False, False };
   Bool under = False;
   if (s->kind == K_IND || s->kind == K_ICALL) {
      for (UInt j = 0; j < NM; j++) m[j] = ittage_ind(&core[j].i, &core[j].d.h, pc, tgt);
   }
   if (s->kind == K_RET) {
      for (UInt j = 0; j < NM; j++) {
         Core* c = &core[j];
         if (c->live) {
            m[j] = c->ras[c->top] != tgt;
            c->top = (c->top + c->ras_n - 1) % c->ras_n;
            c->live--;
         } else {
            m[j] = ittage_ind(&c->i, &c->d.h, pc, tgt);
            if (j == 0) under = True;
         }
      }
   }
   if (s->kind == K_CALL || s->kind == K_ICALL) for (UInt j = 0; j < NM; j++) ras_push(&core[j], ret);
   hist_taken(s->kind, pc, tgt);
   if (s->kind == K_IND || s->kind == K_ICALL || s->kind == K_RET) {
      ULong x = tgt * 0x9E3779B97F4A7C15ULL;
      push(&core[1].d.h, 4, x >> 60, core[1].d.words);
   }
   if (mode == 2) { s->exec++; s->taken++; s->misp[0] += m[0]; s->misp[1] += m[1]; s->under += under; }
}

/* ------------------------------------------------------------------ instrumentation */

static Site* site ( Addr pc, UInt kind )
{
   Site* s = VG_(HT_lookup)(sites, pc);
   if (!s) {
      s = VG_(calloc)("s", 1, sizeof(Site));
      s->key = pc; s->kind = kind;
      VG_(HT_add_node)(sites, s);
   }
   return s;
}

static IRSB* instrument ( VgCallbackClosure* closure, IRSB* in, const VexGuestLayout* layout,
                          const VexGuestExtents* vge, const VexArchInfo* arch, IRType gWordTy, IRType hWordTy )
{
   IRSB* out = deepCopyIRSBExceptStmts(in);
   Int i = 0;
   Addr cia = 0; UInt isize = 0, n = 0;
   while (i < in->stmts_used && in->stmts[i]->tag != Ist_IMark) addStmtToIRSB(out, in->stmts[i++]);
   for (Int j = i; j < in->stmts_used; j++) if (in->stmts[j] && in->stmts[j]->tag == Ist_IMark) n++;
   Addr first = i < in->stmts_used ? in->stmts[i]->Ist.IMark.addr : 0;
   Block* b = VG_(HT_lookup)(blocks, first);
   if (!b) { b = VG_(calloc)("bl", 1, sizeof(Block)); b->key = first; VG_(HT_add_node)(blocks, b); }
   b->instrs = n;
   addStmtToIRSB(out, IRStmt_Dirty(unsafeIRDirty_0_N(1, "ev_block", VG_(fnptr_to_fnentry)(&ev_block),
                                                     mkIRExprVec_1(mkIRExpr_HWord((HWord)b)))));
   Bool cond = False;
   for (; i < in->stmts_used; i++) {
      IRStmt* st = in->stmts[i];
      if (!st || st->tag == Ist_NoOp) continue;
      if (st->tag == Ist_IMark) { cia = st->Ist.IMark.addr; isize = st->Ist.IMark.len; }
      if (st->tag == Ist_Exit && st->Ist.Exit.jk == Ijk_Boring) {
         Addr nia = cia + isize, sea = st->Ist.Exit.dst->Ico.U64;
         Bool inv = nia == sea;
         Addr tgt = sea;
         if (inv && in->next->tag == Iex_Const) tgt = in->next->Iex.Const.con->Ico.U64;
         if (sea != cia) {   /* not the loop of a rep instruction */
            IRTemp g1 = newIRTemp(out->tyenv, Ity_I1), gw = newIRTemp(out->tyenv, Ity_I64), g = newIRTemp(out->tyenv, Ity_I64);
            addStmtToIRSB(out, IRStmt_WrTmp(g1, st->Ist.Exit.guard));
            addStmtToIRSB(out, IRStmt_WrTmp(gw, IRExpr_Unop(Iop_1Uto64, IRExpr_RdTmp(g1))));
            addStmtToIRSB(out, IRStmt_WrTmp(g, IRExpr_Binop(Iop_Xor64, IRExpr_RdTmp(gw), IRExpr_Const(IRConst_U64(inv ? 1 : 0)))));
            Site* s = site(cia, K_COND);
            addStmtToIRSB(out, IRStmt_Dirty(unsafeIRDirty_0_N(3, "ev_cond", VG_(fnptr_to_fnentry)(&ev_cond),
                        mkIRExprVec_3(mkIRExpr_HWord((HWord)s), IRExpr_RdTmp(g), mkIRExpr_HWord((HWord)tgt)))));
            cond = True;
         }
      }
      addStmtToIRSB(out, st);
   }
   Addr nia = cia + isize;
   Int kind = -1;
   IRExpr* tgt = in->next;
   if (in->jumpkind == Ijk_Boring && !cond) {
      if (tgt->tag == Iex_Const) { if (tgt->Iex.Const.con->Ico.U64 != nia) kind = K_JMP; }
      else kind = K_IND;
   } else if (in->jumpkind == Ijk_Call) kind = tgt->tag == Iex_Const ? K_CALL : K_ICALL;
   else if (in->jumpkind == Ijk_Ret) kind = K_RET;
   if (kind >= 0) {
      Site* s = site(cia, kind);
      addStmtToIRSB(out, IRStmt_Dirty(unsafeIRDirty_0_N(3, "ev_jump", VG_(fnptr_to_fnentry)(&ev_jump),
                  mkIRExprVec_3(mkIRExpr_HWord((HWord)s), tgt, mkIRExpr_HWord((HWord)nia)))));
   }
   return out;
}

/* ------------------------------------------------------------------ requests and output */

static Bool handle ( ThreadId tid, UWord* arg, UWord* ret )
{
   if (arg[0] != 0x42500000) return False;
   if (arg[1] == 9) tokens += arg[2];
   else mode = arg[1] == 1 && !clo_noise ? 0 : arg[1];
   *ret = 1;
   return True;
}

static void fini ( Int code )
{
   SysRes r = VG_(open)(clo_out, VKI_O_CREAT | VKI_O_TRUNC | VKI_O_WRONLY, VKI_S_IRUSR | VKI_S_IWUSR);
   VgFile* f = VG_(fopen)(clo_out, VKI_O_CREAT | VKI_O_TRUNC | VKI_O_WRONLY, VKI_S_IRUSR | VKI_S_IWUSR);
   if (!sr_isError(r)) VG_(close)(sr_Res(r));
   tl_assert(f);
   DiEpoch ep = VG_(current_DiEpoch)();
   VG_(fprintf)(f, "tokens %llu instrs %llu\n", tokens, n_instr);
   VG_(HT_ResetIter)(sites);
   Site* s;
   while ((s = VG_(HT_Next)(sites))) {
      if (!s->exec) continue;
      VG_(fprintf)(f, "site %#lx %s %llu %llu %llu %llu %llu", s->key, kname[s->kind], s->exec, s->taken, s->misp[0], s->misp[1], s->under);
      InlIPCursor* c = VG_(new_IIPC)(ep, s->key);
      do { VG_(fprintf)(f, "|%s", VG_(describe_IP)(ep, s->key, c)); } while (VG_(next_IIPC)(c));
      VG_(delete_IIPC)(c);
      VG_(fprintf)(f, "\n");
   }
   VG_(HT_ResetIter)(blocks);
   Block* b;
   while ((b = VG_(HT_Next)(blocks))) if (b->exec) VG_(fprintf)(f, "block %#lx %u %llu\n", b->key, b->instrs, b->exec);
   PtrdiffT bias = 0;
   const DebugInfo* di = NULL;
   while ((di = VG_(next_DebugInfo)(di))) VG_(fprintf)(f, "obj %s bias %#lx\n", VG_(DebugInfo_get_filename)(di), (UWord)VG_(DebugInfo_get_text_bias)(di));
   (void)bias;
   VG_(fclose)(f);
}

static Bool option ( const HChar* arg )
{
   if VG_STR_CLO(arg, "--bp-out", clo_out) {}
   else if VG_BOOL_CLO(arg, "--bp-noise", clo_noise) {}
   else return False;
   return True;
}
static void usage ( void ) { VG_(printf)("    --bp-out=<file>\n    --bp-noise=no|yes  simulate the code between parses\n"); }
static void nothing ( void ) {}
static void post ( void ) { cores_init(); }

static void pre ( void )
{
   VG_(details_name)("bpsim");
   VG_(details_version)(NULL);
   VG_(details_description)("branch predictor models");
   VG_(details_copyright_author)("-");
   VG_(details_bug_reports_to)("-");
   VG_(basic_tool_funcs)(post, instrument, fini);
   VG_(needs_command_line_options)(option, usage, nothing);
   VG_(needs_client_requests)(handle);
   sites = VG_(HT_construct)("sites");
   blocks = VG_(HT_construct)("blocks");
}

VG_DETERMINE_INTERFACE_VERSION(pre)
