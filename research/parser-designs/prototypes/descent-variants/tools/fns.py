#!/usr/bin/env -S python3 -I
"""fns.py <bpsim output> <binary> [n] [filter]: instructions per 100 tokens by function, with entries and mispredictions at its branches."""
import sys, re, subprocess, collections, signal, bisect
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
f, binary = sys.argv[1:3]
top = int(sys.argv[3]) if len(sys.argv) > 3 else 40
flt = sys.argv[4] if len(sys.argv) > 4 else ''
tok, bias, blocks, sites = 0, 0, [], []
for l in open(f):
    p = l.split()
    if p[0] == 'tokens': tok = int(p[1])
    elif p[0] == 'block': blocks.append((int(p[1], 16), int(p[2]), int(p[3])))
    elif p[0] == 'site': sites.append((int(p[1], 16), p[2], int(p[3]), int(p[5]), int(p[6])))
    elif p[0] == 'obj' and binary.split('/')[-1] in p[1]: bias = int(p[3], 16)
syms = []
for l in subprocess.run(['nm', '-C', '-n', binary], capture_output=True, text=True).stdout.split('\n'):
    m = re.match(r'^([0-9a-f]+) [tT] (.*)$', l)
    if m: syms.append((int(m.group(1), 16), m.group(2)))
at = [a for a, _ in syms]
def name(pc):
    i = bisect.bisect_right(at, pc - bias) - 1
    return (syms[i][1], syms[i][0]) if i >= 0 else ('?', 0)
ins, ent, mis, jumps = collections.Counter(), collections.Counter(), collections.defaultdict(lambda: [0, 0, 0, 0]), collections.Counter()
for pc, c, ex in blocks:
    n, a = name(pc)
    ins[n] += c * ex
    if pc - bias == a: ent[n] += ex
for pc, k, ex, m0, m1 in sites:
    n, _ = name(pc)
    j = 0 if k == 'cond' else 2
    mis[n][j] += m0; mis[n][j + 1] += m1
q = lambda x: 100 * x / tok
tot = sum(ins.values())
print(f'{tok} tokens, {tot/tok:.2f} instr/token; per 100 tokens:')
print(f"{'instr':>8} {'share':>6} {'entries':>8} {'each':>6}   {'cond misp':>12} {'ind misp':>12}")
acc = 0
for n, c in ins.most_common():
    if flt and flt not in n: continue
    acc += c
    m = mis[n]
    print(f"{q(c):8.1f} {100*acc/tot:5.1f}% {q(ent[n]):8.2f} {c/max(ent[n],1):6.1f}   {q(m[0]):5.2f} {q(m[1]):5.2f}  {q(m[2]):5.2f} {q(m[3]):5.2f}   {re.sub(r'<lab::(\w+)::(\w+)>', r'\1::\2', n)[:70]}")
    top -= 1
    if top == 0: break
