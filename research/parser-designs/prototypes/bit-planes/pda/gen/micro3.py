#!/usr/bin/env python3
"""Writes src/bin/micro3.s: step kernels in exact assembly, one function per (variant, streams)."""
import sys
# Offsets from the arena base; must match src/bin/micro3.rs.
STRIDE = (1 << 21) + 64 * 37
C, D, R = 64, STRIDE + 64, 2 * STRIDE + 64
T = 3 * STRIDE + 128
STK = [T + 64 * 64 * 8 + 64 * 5 + k * (300 * 8 + 64 * 3) // 64 * 64 for k in range(4)]
CLOSERS, OPENERS = 8, 16     # classes: 0..8 close, 8..16 open
A = ['rax', 'rcx', 'rdx', 'rbx']  # temporaries
E = {'rax': ('eax', 'al'), 'rcx': ('ecx', 'cl'), 'rdx': ('edx', 'dl'), 'rbx': ('ebx', 'bl'), 'rsi': ('esi', 'sil'), 'rdi': ('edi', 'dil'),
     'rbp': ('ebp', 'bpl'), **{f'r{n}': (f'r{n}d', f'r{n}b') for n in range(8, 16)}}
d32 = lambda r: E[r][0]
d8 = lambda r: E[r][1]
B, L = 'rdi', 'rsi'
STREAM = [('r8', 'r9'), ('r10', 'r11'), ('r12', 'r13'), ('r14', 'r15')]
out = []
def o(s): out.append('    ' + s)

def step(v, k, u):
    """Token `i + u` of stream `k`."""
    i, s = STREAM[k]
    t, d, e, p = A
    if v in ('full', 'nolinko', 'nolink', 'compose'):
        o(f'movzx {d32(t)}, byte ptr [{B}+{i}+{C+u}]')
        o(f'movzx {d32(d)}, byte ptr [{B}+{i}+{D+u-1}]')
        o(f'cmp {d32(t)}, {CLOSERS}')
        o(f'lea {t}, [{B}+{t}*8+{T}]')
        o(f'mov {d32(e)}, dword ptr [{t}+{s}*8]')
        o(f'movzx {d32(s)}, word ptr [{t}+{s}*8+4]')
        o(f'mov byte ptr [{B}+{i}+{R+u}], {d8(e)}')
        o(f'movzx {d32(t)}, word ptr [{B}+{d}*8+{STK[k]+2}]')
        o(f'cmovb {d32(s)}, {d32(t)}')
        if v != 'nolink':
            o(f'mov {d32(p)}, dword ptr [{B}+{d}*8+{STK[k]+4}]')
        o(f'mov dword ptr [{B}+{d}*8+{STK[k]+8}], {d32(e)}')
        if v != 'nolink':
            o(f'mov dword ptr [{B}+{d}*8+{STK[k]+12}], {d32(i)}')
            o(f'mov dword ptr [{L}+{i}*4+{4*u}], {d32(p)}')
            if v == 'full':
                o(f'mov dword ptr [{L}+{p}*4], {d32(i)}')
    else:
        raise SystemExit(v)

def threaded(k, u):
    """No depth lane and no stack: the record of the innermost opener holds what a stack slot would."""
    i, s, q = THREAD[k]
    t, e, p = 'rax', 'rcx', 'rdx'
    # record: role 8, x 8, cont 16, opener 32
    o(f'movzx {d32(t)}, byte ptr [{B}+{i}+{C+u}]')
    o(f'lea {p}, [{B}+{t}*8+{T}]')
    o(f'mov {d32(e)}, dword ptr [{p}+{s}*8]')
    o(f'movzx {d32(s)}, word ptr [{p}+{s}*8+4]')
    o(f'mov dword ptr [{L}+{i}*8+{8*u}], {d32(e)}')
    o(f'mov dword ptr [{L}+{i}*8+{8*u+4}], {d32(q)}')
    o(f'movzx {d32(e)}, word ptr [{L}+{q}*8+2]')
    o(f'mov {d32(p)}, dword ptr [{L}+{q}*8+4]')
    o(f'cmp {d32(t)}, {CLOSERS}')
    o(f'cmovb {d32(s)}, {d32(e)}')
    o(f'cmovb {d32(q)}, {d32(p)}')
    o(f'lea {d32(p)}, [{i}+{u}]')
    o(f'sub {d32(t)}, {CLOSERS}')
    o(f'cmp {d32(t)}, {OPENERS-CLOSERS}')
    o(f'cmovb {d32(q)}, {d32(p)}')
THREAD = [('r8', 'r9', 'rbx'), ('r10', 'r11', 'rbp'), ('r12', 'r13', 'r14')]

def kernel(v, n):
    name = f'm3_{v}_{n}'
    out.append(f'.globl {name}\n.p2align 6\n{name}:')
    for r in ('rbx', 'rbp', 'r12', 'r13', 'r14', 'r15'):
        o(f'push {r}')
    # rdi -> { base, link, count, i[4], s[4] }
    o('mov rax, rdi')
    o('push rdi')
    regs = [x[:2] for x in THREAD] if v == 'thread' else STREAM
    for k in range(n):
        o(f'mov {regs[k][0]}, [rax+{24+8*k}]')
        o(f'mov {regs[k][1]}, [rax+{56+8*k}]')
        if v == 'thread':
            o(f'mov {THREAD[k][2]}, {regs[k][0]}')
    o('mov rsi, [rax+8]')
    o('mov rdi, [rax]')
    cnt = 'r15' if v == 'thread' else 'rbp'
    o(f'mov {cnt}, [rax+16]')
    out.append('.p2align 6\n2:')
    for u in range(4):
        for k in range(n):
            threaded(k, u) if v == 'thread' else step(v, k, u)
    for k in range(n):
        o(f'add {regs[k][0]}, 4')
    o(f'dec {cnt}')
    o('jnz 2b')
    o('pop rax')
    o('xor eax, eax')
    for k in range(n):
        o(f'add rax, {regs[k][1]}')
    for r in ('r15', 'r14', 'r13', 'r12', 'rbp', 'rbx'):
        o(f'pop {r}')
    o('ret')

for v in ('full', 'nolinko', 'nolink'):
    for n in (1, 2, 3, 4):
        kernel(v, n)
for n in (1, 2, 3):
    kernel('thread', n)
open(sys.argv[1], 'w').write('\n'.join(out) + '\n')
