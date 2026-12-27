"""loops.py <asm file>: cycles per token of the step kernels on Zen 3 and Sapphire Rapids, from llvm-mca."""
import re, subprocess, sys
src = open(sys.argv[1]).read()
print(f"{'kernel':14}{'znver3':>8}{'spr':>8}   cycles/token, L1 hits")
for f in re.split(r'\.globl ', src)[1:]:
    name = f.split('\n')[0].strip()
    n = int(name[-1])
    m = re.search(r'\n2:\n(.*?)\n\s*jnz 2b', f, re.S)
    if not m: continue
    body = '.intel_syntax noprefix\n' + m.group(1) + '\n'
    r = []
    for cpu in ('znver3', 'sapphirerapids'):
        p = subprocess.run(['llvm-mca-18', '-mcpu=' + cpu, '-iterations=200', '-noalias=true'], input=body, capture_output=True, text=True)
        c = re.search(r'Total Cycles:\s+(\d+)', p.stdout)
        if not c: print(p.stderr[:300])
        r.append(int(c.group(1)) / 200 / (4 * n) if c else float('nan'))
    print(f'{name:14}{r[0]:8.2f}{r[1]:8.2f}')
