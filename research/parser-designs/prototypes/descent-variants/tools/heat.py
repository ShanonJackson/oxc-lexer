#!/usr/bin/env -S python3 -I
"""heat.py <bpsim output> <binary> <function substring> [min]: disassembly of a function with executions and mispredictions
per 100 tokens in front of every instruction; blocks executed less than min times per 100 tokens are left out."""
import sys, re, subprocess, collections, signal
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
f, binary, name = sys.argv[1:4]
least = float(sys.argv[4]) if len(sys.argv) > 4 else 0.3
lines = 'lines' in sys.argv
blocks, sites, tok, bias = [], {}, 0, 0
for l in open(f):
    p = l.split()
    if p[0] == 'tokens': tok = int(p[1])
    elif p[0] == 'block': blocks.append((int(p[1], 16), int(p[2]), int(p[3])))
    elif p[0] == 'site': sites[int(p[1], 16)] = (int(p[3]), int(p[4]), int(p[5]), int(p[6]))
    elif p[0] == 'obj' and binary.split('/')[-1] in p[1]: bias = int(p[3], 16)
dis = subprocess.run(['objdump', '-d', '--no-show-raw-insn', '-M', 'intel'] + (['-l'] if lines else []) + [binary], capture_output=True, text=True).stdout
fns, cur, src = {}, None, ''
for l in dis.split('\n'):
    m = re.match(r'^([0-9a-f]+) <(.*)>:$', l)
    if m: cur = m.group(2); fns[cur] = []; continue
    m = re.match(r'^ +([0-9a-f]+):\t(.*)$', l)
    if m and cur: fns[cur].append((int(m.group(1), 16), m.group(2), src)); continue
    m = re.match(r'^(/\S+):(\d+)', l)
    if m: src = m.group(1).split('/')[-1] + ':' + m.group(2)
for fn, ins in fns.items():
    if name not in fn: continue
    at = {a: i for i, (a, _, _) in enumerate(ins)}
    n = [0] * len(ins)
    for pc, c, ex in blocks:
        i = at.get(pc - bias)
        if i is None: continue
        for j in range(i, min(i + c, len(ins))): n[j] += ex
    total = sum(n) / tok
    if total < 0.005: continue
    print(f'== {fn}  {total:.2f} instr/token, {len(ins)} instructions, {sum(1 for x in n if 100*x/tok >= least)} hot')
    if lines:
        by = collections.Counter()
        for (a, t, s), x in zip(ins, n): by[s] += x
        for s, x in by.most_common(60): print(f'   {100*x/tok:7.2f}  {s}')
        continue
    gap = False
    for (a, t, s), x in zip(ins, n):
        if 100 * x / tok < least:
            gap = True
            continue
        if gap: print('        ...')
        gap = False
        b = sites.get(a + bias)
        t = re.sub(r'<_RN.*?(\+0x[0-9a-f]+)?>', lambda m: '', t)
        t = re.sub(r'<_R\S*>', '', t)
        print(f'{100*x/tok:6.2f} {a:x}  {t}' + (f'      <<< taken {100*b[1]/b[0]:.0f}% misp {100*b[2]/tok:.2f}' if b else ''))
