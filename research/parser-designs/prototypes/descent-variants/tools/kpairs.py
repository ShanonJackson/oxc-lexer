import sys, subprocess, re, collections
f, binary = sys.argv[1:3]
top = int(sys.argv[3]) if len(sys.argv) > 3 else 60
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
src=open(R+'src/rk.rs').read()
i=src.index('pub mod c {'); j=src.index('pub static RC')
cn={}
for m in re.finditer(r'(\w+) = (\d+)', src[i:j]):
    cn.setdefault(int(m.group(2)), m.group(1))
def ev(x):
    return ("'" if x & 128 else '') + cn.get(x & 127, str(x & 127))
syms, base = {}, None
for l in subprocess.run(['nm', '-C', '-n', binary], capture_output=True, text=True).stdout.split('\n'):
    m = re.match(r'^([0-9a-f]+) [tT] (.*)$', l)
    if m:
        syms.setdefault(int(m.group(1), 16), m.group(2))
        if m.group(2) == 'ksteps::main': base = int(m.group(1), 16)
rows = []
lines = open(f).read().split('\n')
tokens = int(lines[0].split()[1])
for l in lines[1:]:
    if not l: continue
    s, place, a, b, d, n = l.split()
    rows.append((syms.get(base + int(s, 16), '?').replace('lab::rk::', ''), place, int(a), int(b), int(d), int(n)))
tot = sum(r[5] for r in rows)
if __name__ == '__main__':
    print(tokens, 'tokens', tot, 'steps')
    c = collections.Counter()
    for s, pl, a, b, d, n in rows: c[ev(a)] += n
    print('events:', ', '.join(f'{k} {100*v/tot:.2f}' for k, v in c.most_common(60)))
    c = collections.Counter()
    for s, pl, a, b, d, n in rows:
        if d == 1: c[ev(b)] += n
    print('next events:', ', '.join(f'{k} {100*v/tot:.2f}' for k, v in c.most_common(60)))
    c = collections.Counter()
    for s, pl, a, b, d, n in rows:
        c[(s, ev(a), ev(b), d)] += n
    acc = 0
    for k, v in c.most_common(top):
        acc += v
        print(f'{100*v/tot:6.2f} {100*acc/tot:6.1f}  {k[0]:24} {k[1]:8} {k[2]:8} {k[3]}')
