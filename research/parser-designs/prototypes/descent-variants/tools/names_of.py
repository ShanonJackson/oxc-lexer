"""names_of.py <binary> <module>: `address relative to main` and name of every step, for kseq/kseq2."""
import sys, subprocess, re
binary, mod = sys.argv[1:3]
syms, base = [], None
for l in subprocess.run(['nm', '-C', '-n', binary], capture_output=True, text=True).stdout.split('\n'):
    m = re.match(r'^([0-9a-f]+) [tT] (.*)$', l)
    if m:
        a, n = int(m.group(1), 16), m.group(2)
        if n == binary.split('/')[-1] + '::main': base = a
        if n.startswith(f'lab::{mod}::'): syms.append((a, n[len(f'lab::{mod}::'):]))
for a, n in syms:
    if a >= base: print(f'{a-base:x} {n}')
    else: print(f'-{base-a:x} {n}')
