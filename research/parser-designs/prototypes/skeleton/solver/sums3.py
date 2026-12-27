# Additive role codes, found frame by frame with pruning.
import random, sys, time
line = [l for l in open(sys.argv[1]) if 'RP=1' in l or 'RP=2' in l][0]
C = {k: int(v) for k, v in (x.split('=') for x in line.split())}
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
limit = float(sys.argv[3]) if len(sys.argv) > 3 else 40
STATES = {'VALUE','KEYEND','BINDEND','ARROWEND','BODYD','BODYE','BODYM','SWBODY','TGTHEAD','ID_A','SN_A','PRIV_A','ID_B','SN_B','PRIV_B','ID_D','ID_DE','KCOLON','MSTAR'}
OPEN = {'LP','LB','LC','TH','CASE','QUES'}
norm0 = {'RP':'CLOSE','RB':'CLOSE','RC':'CLOSE','TT':'TPL_TAIL','EOF':'NONE','SEMI':'SEMI','TM':'TPL_MID','COMMA':'SEQ','EQ':'ASSIGN','ASOP':'ASSIGN',
 'ID':'REF','SN':'LIT','PRIV':'NAME','TPL':'LIT','SIGN':'UNARY','UNOP':'UNARY','PRE':'PREFIX','POST':'POSTFIX','FN':'FN_EXPR','FND':'FN_DECL','COLON':'LABEL_COLON','DCOLON':'CASE_COLON'}
for k in ['OROR','NULLISH','ANDAND','BOR','XOR','BAND','EQL','REL','IN','SHIFT','ADD','STAR','MUL','POW']: norm0[k] = 'BIN'
base = {}
for k, v in C.items():
    if k in STATES or k in OPEN or k == 'ID_E' or k == 'EQ': continue
    base[v] = norm0.get(k, k)
I, N, P, K, COL, SPR = C['ID'], C['SN'], C['PRIV'], C['COMMA'], C['COLON'], C['SPREAD']
def fixed(p, E, ar):
    V, B, DOT, S, FRESH, DECL = p['V'], p['B'], p['DOT'], p['S'], p['FRESH'], p['DECL']
    out = [(C['ID_E'] + V, 'BIND'), (I + V, 'BIND'), (I + DOT, 'NAME'), (P + DOT, 'NAME'), (C['RP'] + ar, 'CLOSE'), (I + ar, 'BIND'), (I + ar + B, 'BIND')]
    for n, r in ((I, 'REF'), (N, 'LIT'), (P, 'NAME')): out += [(n + x, r) for x in (0, S, B)]
    out += [(C['SEMI'] + FRESH, 'EMPTY'), (C['ADD'] + FRESH, 'UNARY')]
    out += [(E, 'ASSIGN'), (E + V, 'INIT'), (E + DOT, 'ASSIGN'), (E + S, 'ASSIGN'), (E + B, 'ASSIGN'), (E + DECL, 'INIT')]
    return out
def frame(c, f, p, E, ar):
    V, B, DOT, S, FRESH, DECL = p['V'], p['B'], p['DOT'], p['S'], p['FRESH'], p['DECL']
    if c == 'LIST':
        o = [(n + f + x, r) for n, r in ((I, 'REF'), (N, 'LIT'), (P, 'NAME')) for x in (0, S, B)]
        return o + [(I + f + ar, 'BIND'), (I + f + B + ar, 'BIND'), (K + f, 'SEP'), (SPR + f, 'SPREAD')] + [(E + f + x, 'ASSIGN') for x in (0, S, B)]
    if c == 'OBJ':
        return [(I + f, 'KEY'), (N + f, 'KEY'), (I + f + S, 'SHORT'), (I + f + B, 'REF'), (N + f + B, 'LIT'), (P + f + B, 'NAME'), (I + f + B + ar, 'BIND'), (K + f, 'SEP'), (COL + f, 'PROP_COLON'), (SPR + f, 'SPREAD'), (E + f + B, 'ASSIGN')]
    if c == 'OBJB':
        return [(I + f, 'KEY'), (N + f, 'KEY'), (I + f + S, 'SHORT_BIND'), (I + f + B, 'BIND'), (K + f, 'SEP'), (COL + f, 'PROP_COLON'), (SPR + f, 'REST'), (E + f + S, 'DEFAULT'), (E + f + B, 'DEFAULT'), (E + DECL + f, 'DEFAULT')]
    if c == 'PAR':
        return [(I + f + x, 'BIND') for x in (0, S, B)] + [(K + f, 'SEP'), (SPR + f, 'REST'), (E + f, 'DEFAULT'), (E + f + S, 'DEFAULT'), (E + DECL + f, 'DEFAULT')]
    if c == 'CLS':
        return [(n + f + x, 'KEY') for n in (I, N, P) for x in (0, S)] + [(K + f, 'SEP'), (E + f, 'FIELD'), (E + f + S, 'FIELD'), (E + DECL + f, 'FIELD')]
    if c == 'COND': return [(COL + f, 'COND_C')]
    if c == 'CASE':
        # `case a, b, 'c': `
        o = [(COL + f, 'CASE_COLON'), (K + f, 'SEQ')]
        o += [(n + f + x, r) for n, r in ((I, 'REF'), (N, 'LIT'), (P, 'NAME')) for x in (0, S, B)]
        return o + [(I + f + ar, 'BIND'), (I + f + B + ar, 'BIND')] + [(E + f + x, 'ASSIGN') for x in (0, S, B)]
def merge(seen, sit):
    out = dict(seen)
    for s, r in sit:
        if out.setdefault(s & 255, r) != r: return None
    return out
t0 = time.time(); best = None; tries = 0
order = ['LIST', 'CLS', 'OBJ', 'OBJB', 'PAR', 'CASE', 'COND']
while time.time() - t0 < limit:
    tries += 1
    bits = [1 << j for j in range(8)]; random.shuffle(bits)
    p = dict(zip(['V', 'B', 'DOT', 'S', 'FRESH', 'DECL', 'DONE', 'CTX'], bits))
    ar = random.choice([x for x in range(1, 256) if not x & p['S']]); E = random.randrange(256)
    seen = merge(base, fixed(p, E, ar))
    if seen is None: continue
    F = {}; ok = True
    for c in order:
        # The value that adds the fewest new numbers.
        cand = []
        for f in range(1, 256):
            m = merge(seen, frame(c, f, p, E, ar))
            if m is not None: cand.append((len(m), random.random(), f, m))
        if not cand: ok = False; break
        cand.sort(key=lambda x: x[:2]); pick = cand[random.randrange(min(4, len(cand)))]
        F[c] = pick[2]; seen = pick[3]
    if not ok:
        continue
    high = sum(1 for s in seen if s >= 128)
    key = (high, len(seen))
    if best is None or key < best[0]:
        best = (key, p, E, ar, F); print('used >=128:', high, 'used:', len(seen), 'planes', p, 'EQ base', E, 'K', (E - C['EQ']) & 255, 'arrow', ar, 'F', F, flush=True)
print('tries', tries)
