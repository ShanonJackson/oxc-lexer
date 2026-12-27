#!/usr/bin/env -S python3 -I
"""mca2.py <disassembly> <from> <to> <cpu>: bottleneck analysis"""
import subprocess, sys, re
f, a, z, cpu = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
body = []
for l in open(f):
    p = l.rstrip('\n').split(None, 2)
    if a <= int(p[0]) <= z:
        t = re.sub(r'#.*', '', p[2]).strip()
        if re.match(r'j\w+ ', t): t = t.split()[0] + ' .Lx' if not t.startswith('jmp') else 'nop'
        t = re.sub(r'\[rip\+0x[0-9a-f]+\]', '[rip+64]', t)
        body.append(t)
asm = '.intel_syntax noprefix\n.Lx:\n' + '\n'.join(body) + '\n'
r = subprocess.run(['llvm-mca-18', '-mtriple=x86_64', '-mcpu=' + cpu, '-iterations=200', '-bottleneck-analysis'], input=asm, capture_output=True, text=True)
print(r.stdout[:7000])
