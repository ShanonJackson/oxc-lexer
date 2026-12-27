#!/usr/bin/env -S python3 -I
"""bpsum.py <bpsim output> [n]: mispredictions, taken branches and instructions per token; the n worst sites.
Sites are grouped by the chain of inlined source lines."""
import sys, re, collections, signal
signal.signal(signal.SIGPIPE, signal.SIG_DFL)
f, n = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 25
by = sys.argv[3] if len(sys.argv) > 3 else 'line'
tok = ins = 0
tot = collections.Counter()
kind = collections.defaultdict(collections.Counter)
site = collections.defaultdict(collections.Counter)
nsites = 0
for line in open(f):
    if line.startswith('tokens'):
        p = line.split(); tok, ins = int(p[1]), int(p[3])
    elif line.startswith('site'):
        head, *chain = line.rstrip('\n').split('|')
        _, pc, k, ex, tk, m0, m1, un = head.split()
        ex, tk, m0, m1, un = map(int, (ex, tk, m0, m1, un))
        d = dict(ex=ex, tk=tk, m0=m0, m1=m1, un=un)
        nsites += 1
        for c in (tot, kind[k]):
            for a, b in d.items(): c[a] += b
        fr = []
        for c in chain:
            m = re.match(r'0x[0-9A-F]+: (.*) \((.*)\)$', c)
            if m:
                fn = re.sub(r'<lab::(\w+)::(\w+)(<.*?>)?>::', '', m.group(1)); fr.append((fn, m.group(2)))
        if by == 'line':
            key = k + ' ' + ' < '.join(f'{a} {b}' for a, b in fr[:3])
        elif by == 'pc':
            key = f'{pc} {k} ' + ' < '.join(f'{a} {b}' for a, b in fr[:3])
        else:
            key = k + ' ' + (fr[-1][0] if fr else '?')
        for a, b in d.items(): site[key][a] += b
print(f'{f}: {tok} tokens, {ins/tok:.2f} instr/token, {nsites} sites')
print(f"per token: branches {tot['ex']/tok:.3f} taken {tot['tk']/tok:.3f}  mispredicted glc {tot['m0']/tok:.4f} big {tot['m1']/tok:.4f}  empty return stack {tot['un']/tok:.4f}")
for k, c in sorted(kind.items()):
    print(f"   {k:<6} exec {c['ex']/tok:.4f}  misp glc {c['m0']/tok:.4f} big {c['m1']/tok:.4f}")
print('   exec/tok  taken%  misp/100tok glc  big   rate')
for key, c in sorted(site.items(), key=lambda x: -x[1]['m0'] - x[1]['m1'])[:n]:
    print(f"   {c['ex']/tok:7.4f}  {100*c['tk']/c['ex']:5.1f}  {100*c['m0']/tok:7.3f} {100*c['m1']/tok:7.3f}  {100*c['m0']/c['ex']:5.1f}%  {key}")
