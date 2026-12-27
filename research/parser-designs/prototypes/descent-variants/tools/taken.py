#!/usr/bin/env -S python3 -I
"""taken.py <bpsim output> [n]: taken branches per 100 tokens that are not indirect jumps, by site."""
import sys, collections
f = sys.argv[1]; top = int(sys.argv[2]) if len(sys.argv) > 2 else 40
tok = 0; S = []; K = collections.Counter(); T = collections.Counter()
for l in open(f):
    p = l.split(None, 8)
    if p[0] == 'tokens': tok = int(p[1])
    elif p[0] == 'site':
        k, ex, tk, m0, m1 = p[2], int(p[3]), int(p[4]), int(p[5]), int(p[6])
        K[k] += ex; T[k] += tk
        if k != 'ind': S.append((tk, ex, k, m0, m1, l.split('|', 1)[1].strip()))
q = lambda x: 100 * x / tok
print('per 100 tokens:', ', '.join(f'{k}: {q(K[k]):.2f} executed {q(T[k]):.2f} taken' for k in K))
S.sort(reverse=True)
acc = 0
for tk, ex, k, m0, m1, n in S[:top]:
    acc += tk
    print(f'{q(tk):6.2f} of {q(ex):6.2f} {k:5} {q(acc):6.1f}  misp {q(m0):.2f} {q(m1):.2f}  {n[:150]}')
