"""step_names.py <names file> <binary>: id, count, name of the steps recorded by `steps`."""
import sys, subprocess, re
f, binary = sys.argv[1:3]
syms = {}
base = None
for l in subprocess.run(['nm', '-C', '-n', binary], capture_output=True, text=True).stdout.split('\n'):
    m = re.match(r'^([0-9a-f]+) [tT] (.*)$', l)
    if m:
        syms.setdefault(int(m.group(1), 16), m.group(2))
        if m.group(2) == 'steps::main': base = int(m.group(1), 16)
lines = open(f).read().split('\n')
tot = int(lines[0].split()[3])
def names():
    r = []
    for i, l in enumerate(lines[1:]):
        if not l: continue
        a, n = l.split()
        r.append((i, int(n), syms.get(base + int(a, 16), '?').replace('lab::rz::', '')))
    return r
if __name__ == '__main__':
    for i, n, s in sorted(names(), key=lambda x: -x[1]):
        print(f'{i:3} {n:9} {100*n/tot:6.2f}% {s}')
