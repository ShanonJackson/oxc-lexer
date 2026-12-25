"""trainlist.py <out dir>: links to TypeScript files that are in none of the timed corpora, by kind."""
import os, sys, random
S = '/tmp/claude-0/s/869047970030/scratchpad'
out = sys.argv[1]
used = set()
for kind in ('src', 'tsx', 'dts'):
    for d, _, fs in os.walk(f'{S}/swarm/tsx/corpus/{kind}'):
        for f in fs:
            used.add((os.path.basename(d), f))
random.seed(5)
got = {'src': [], 'tsx': [], 'dts': []}
root = f'{S}/swarm/tsx/npm/x'
for pack in sorted(os.listdir(root)):
    for d, _, fs in os.walk(f'{root}/{pack}'):
        for f in sorted(fs):
            if not f.endswith(('.ts', '.tsx', '.mts', '.cts')):
                continue
            p = f'{d}/{f}'
            rel = os.path.relpath(p, f'{root}/{pack}').replace('/', '__')
            flat = rel.split('package__', 1)[-1]
            if (pack, rel) in used or (pack, flat) in used:
                continue
            kind = 'dts' if f.endswith(('.d.ts', '.d.mts', '.d.cts')) else 'tsx' if f.endswith('.tsx') else 'src'
            got[kind].append((p, pack, rel))
for kind, v in got.items():
    random.shuffle(v)
    os.makedirs(f'{out}/{kind}', exist_ok=True)
    n = 0
    for p, pack, rel in v[:4000]:
        t = f'{out}/{kind}/{pack}__{rel}'
        if len(os.path.basename(t)) > 250 or os.path.lexists(t):
            continue
        os.symlink(p, t)
        n += 1
    print(kind, 'free', len(v), 'linked', n)
