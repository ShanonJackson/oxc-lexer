#!/usr/bin/env -S python3 -I
"""blocks.py <bpsim output> <binary> <function substring> [n] [asm]: the basic blocks of a function by executed instructions per 100 tokens,
with the source lines they come from."""
import sys, re, subprocess, collections, signal
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
f, binary, name = sys.argv[1:4]
top = int(sys.argv[4]) if len(sys.argv) > 4 else 40
blocks, sites, tok, bias = [], {}, 0, 0
for l in open(f):
    p = l.split()
    if p[0] == 'tokens': tok = int(p[1])
    elif p[0] == 'block': blocks.append((int(p[1], 16), int(p[2]), int(p[3])))
    elif p[0] == 'site': sites[int(p[1], 16)] = (int(p[3]), int(p[4]), int(p[5]), int(p[6]))
    elif p[0] == 'obj' and binary.split('/')[-1] in p[1]: bias = int(p[3], 16)
dis = subprocess.run(['objdump', '-d', '--no-show-raw-insn', '-M', 'intel', '-l', binary], capture_output=True, text=True).stdout
fns, cur, src = {}, None, ''
for l in dis.split('\n'):
    m = re.match(r'^([0-9a-f]+) <(.*)>:$', l)
    if m: cur = m.group(2); fns[cur] = []; continue
    m = re.match(r'^ +([0-9a-f]+):\t(.*)$', l)
    if m and cur: fns[cur].append((int(m.group(1), 16), re.sub(r'<_R\S*>', '', m.group(2)), src)); continue
    m = re.match(r'^(/\S+):(\d+)', l)
    if m: src = m.group(1).split('/')[-1] + ':' + m.group(2)
fn = max((x for x in fns if name in x), key=lambda x: len(fns[x]))
ins = fns[fn]
at = {a: i for i, (a, _, _) in enumerate(ins)}
n = [0] * len(ins)
for pc, c, ex in blocks:
    i = at.get(pc - bias)
    if i is not None:
        for j in range(i, min(i + c, len(ins))): n[j] += ex
# split into runs of equal count that end at branches
runs, i = [], 0
while i < len(ins):
    j = i
    while j + 1 < len(ins) and n[j + 1] == n[i] and not re.match(r'j|ret|call', ins[j][1]): j += 1
    runs.append((i, j)); i = j + 1
tot = sum(n)
print(f'{fn}: {tot/tok:.2f} instr/token')
runs.sort(key=lambda r: -n[r[0]] * (r[1] - r[0] + 1))
acc = 0
for i, j in runs[:top]:
    w = n[i] * (j - i + 1); acc += w
    ls = collections.Counter(s for _, _, s in ins[i:j + 1] if s.split('.')[0] in ('ri','rj','ry','rz','rx','rk'))
    b = sites.get(ins[j][0] + bias)
    print(f'{100*w/tok:7.1f} {100*acc/tot:5.1f}%  {100*n[i]/tok:6.2f} x {j-i+1:3}  {ins[i][0]:x}  {ins[j][1][:40]:40}' + (f' misp {100*b[2]/tok:.2f}' if b else '          ') + '  ' + ' '.join(f'{k.split(":")[1]}' for k, _ in sorted(ls.items())[:14]))
    if 'asm' in sys.argv:
        for a, t, s in ins[i:j + 1]: print('                 ', t)
