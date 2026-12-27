#!/usr/bin/env -S python3 -I
"""fit.py <fit.txt>: cycles = a * instructions + b * taken + c * mispredictions, least squares over files and parsers."""
import sys, collections
def solve(A, y):
    n = len(A[0]); M = [[sum(r[i]*r[j] for r in A) for j in range(n)] + [sum(r[i]*v for r, v in zip(A, y))] for i in range(n)]
    for i in range(n):
        p = max(range(i, n), key=lambda r: abs(M[r][i])); M[i], M[p] = M[p], M[i]
        for r in range(n):
            if r != i:
                f = M[r][i] / M[i][i]; M[r] = [a - f*b for a, b in zip(M[r], M[i])]
    return [M[i][n] / M[i][i] for i in range(n)]
t, s = {}, {}
for l in open(sys.argv[1]):
    p = l.split()
    if p[0] == 'time': t[p[1], p[2]] = (float(p[3]), float(p[4]))
    else: s[p[1], p[2]] = list(map(float, p[3:]))
keys = [k for k in s if k in t]
only = sys.argv[2].split(',') if len(sys.argv) > 2 else None
if only: keys = [k for k in keys if k[1] in only]
y = [t[k][0] for k in keys]
for name, f in [('instr, misp glc', lambda v: [v[0], v[3]]), ('instr, misp big', lambda v: [v[0], v[4]]), ('instr, taken, misp glc', lambda v: [v[0], v[2], v[3]]), ('1, instr, misp glc', lambda v: [1, v[0], v[3]]), ('1, instr, misp big', lambda v: [1, v[0], v[4]])]:
    A = [f(s[k]) for k in keys]
    c = solve(A, y)
    e = [sum(a*b for a, b in zip(r, c)) - v for r, v in zip(A, y)]
    print(f"{name:<24}", ' '.join(f'{x:8.3f}' for x in c), f"  rms error {(sum(x*x for x in e)/len(e))**.5:.2f}")
for k in keys: print(f"{k[0]:<26}{k[1]:<5}{t[k][0]:7.2f}  instr {s[k][0]:6.2f} taken {s[k][2]:5.2f} misp glc {s[k][3]:.4f} big {s[k][4]:.4f}")
