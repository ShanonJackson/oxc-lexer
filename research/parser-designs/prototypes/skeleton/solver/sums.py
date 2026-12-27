# Finds additive codes: role = class + plane bits + frame code + code of the next token (+ code of the token before, for `=`).
import random, sys
line = [l for l in open(sys.argv[1]) if 'RP=1' in l][0]
C = {k: int(v) for k, v in (x.split('=') for x in line.split())}
random.seed(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
STATES = {'VALUE','KEYEND','BINDEND','ARROWEND','BODYD','BODYE','BODYM','SWBODY','TGTHEAD','ID_A','SN_A','PRIV_A','ID_B','SN_B','PRIV_B','ID_D','ID_DE','KCOLON','MSTAR'}
OPEN = {'LP','LB','LC','TH','CASE','QUES'}
norm0 = {'RP':'CLOSE','RB':'CLOSE','RC':'CLOSE','TT':'TPL_TAIL','EOF':'NONE','SEMI':'SEMI','TM':'TPL_MID','COMMA':'SEQ','EQ':'ASSIGN','ASOP':'ASSIGN',
 'ID':'REF','SN':'LIT','PRIV':'NAME','TPL':'LIT','SIGN':'UNARY','UNOP':'UNARY','PRE':'PREFIX','POST':'POSTFIX','FN':'FN_EXPR','FND':'FN_DECL','COLON':'LABEL_COLON','DCOLON':'CASE_COLON'}
for k in ['OROR','NULLISH','ANDAND','BOR','XOR','BAND','EQL','REL','IN','SHIFT','ADD','STAR','MUL','POW']: norm0[k] = 'BIN'
base = {}
for k, v in C.items():
    if k in STATES or k in OPEN or k == 'ID_E': continue
    base[v] = norm0.get(k, k)
CTX = ['LIST','OBJ','OBJB','PAR','CLS','COND','CASE']
def situations(V, B, DOT, S, FRESH, F, ar):
    DECL = 64
    I, N, P = C['ID'], C['SN'], C['PRIV']
    out = [(C['ID_E'] + V, 'BIND'), (I + V, 'BIND'), (I + DOT, 'NAME'), (P + DOT, 'NAME'), (C['RP'] + ar, 'CLOSE'), (I + ar, 'BIND'), (I + ar + B, 'BIND')]
    for n, r in ((I, 'REF'), (N, 'LIT'), (P, 'NAME')):
        for x in (0, S, B):
            out.append((n + x, r)); out.append((n + F['LIST'] + x, r))
        out.append((n + F['OBJ'] + B, r))
        for x in (0, S): out.append((n + F['CLS'] + x, 'KEY'))
    out += [(I + F['LIST'] + ar, 'BIND'), (I + F['LIST'] + B + ar, 'BIND'), (I + F['OBJ'] + B + ar, 'BIND')]
    out += [(I + F['OBJ'], 'KEY'), (N + F['OBJ'], 'KEY'), (I + F['OBJ'] + S, 'SHORT')]
    out += [(I + F['OBJB'], 'KEY'), (N + F['OBJB'], 'KEY'), (I + F['OBJB'] + S, 'SHORT_BIND'), (I + F['OBJB'] + B, 'BIND')]
    out += [(I + F['PAR'] + x, 'BIND') for x in (0, S, B)]
    K = C['COMMA']
    out += [(K + F[c], 'SEP') for c in ('LIST','OBJ','OBJB','PAR','CLS')] + [(K + F['CASE'], 'SEQ')]
    K = C['COLON']
    out += [(K + F['OBJ'], 'PROP_COLON'), (K + F['OBJB'], 'PROP_COLON'), (K + F['COND'], 'COND_C'), (K + F['CASE'], 'CASE_COLON')]
    K = C['SPREAD']
    out += [(K + F['LIST'], 'SPREAD'), (K + F['OBJ'], 'SPREAD'), (K + F['PAR'], 'REST'), (K + F['OBJB'], 'REST')]
    out += [(C['SEMI'] + FRESH, 'EMPTY'), (C['ADD'] + FRESH, 'UNARY')]
    K = C['EQ']
    out += [(K + V, 'INIT'), (K + DOT, 'ASSIGN'), (K + S, 'ASSIGN'), (K + B, 'ASSIGN'), (K + F['OBJ'] + B, 'ASSIGN')]
    out += [(K + F['LIST'] + x, 'ASSIGN') for x in (0, S, B)]
    out += [(K + F['OBJB'] + S, 'DEFAULT'), (K + F['OBJB'] + B, 'DEFAULT'), (K + F['PAR'], 'DEFAULT'), (K + F['PAR'] + S, 'DEFAULT'), (K + F['CLS'], 'FIELD'), (K + F['CLS'] + S, 'FIELD')]
    out += [(K + DECL, 'INIT'), (K + DECL + F['PAR'], 'DEFAULT'), (K + DECL + F['OBJB'], 'DEFAULT'), (K + DECL + F['CLS'], 'FIELD')]
    return [(s & 255, r) for s, r in out]
def cost(sit):
    seen = dict(base); bad = 0
    for s, r in sit:
        if seen.setdefault(s, r) != r: bad += 1
    high = sum(1 for s in seen if s >= 128)
    return bad, high
best = None
for attempt in range(4000):
    bits = [1, 2, 4, 8, 16, 32]; random.shuffle(bits)
    V, B, DOT, S, FRESH, DONE = bits
    F = {c: random.randrange(1, 256) for c in CTX}
    ar = random.choice([x for x in range(1, 256) if not x & S])
    cur = cost(situations(V, B, DOT, S, FRESH, F, ar))
    for step in range(600):
        G, a2 = dict(F), ar
        x = random.randrange(len(CTX) + 1)
        if x == len(CTX): a2 = random.choice([y for y in range(1, 256) if not y & S])
        else: G[CTX[x]] = random.randrange(1, 256)
        c2 = cost(situations(V, B, DOT, S, FRESH, G, a2))
        if c2 <= cur: F, ar, cur = G, a2, c2
    if best is None or cur < best[0]:
        best = (cur, dict(V=V, B=B, DOT=DOT, S=S, FRESH=FRESH, DONE=DONE), F, ar)
        print(cur, best[1:], flush=True)
    if best[0][0] == 0 and attempt > 12: break
