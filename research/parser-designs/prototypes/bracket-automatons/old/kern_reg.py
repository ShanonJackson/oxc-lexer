#!/usr/bin/env python3
"""Writes src/vpa/kern.s (the automaton's step loops in exact assembly) and src/vpa/kern.rs (offsets they rely on).

    python3 -I gen/kern.py <vpa source directory>

One register points into the arena; class, depth and raw role lanes, the table and the stacks lie at fixed distances
from it. A stream needs two more: its position and its state (an offset into the table, in entries).
Table entry, 8 bytes:  role u8, 0 u8, state behind the closer u16, next state u16, 0 u16
Stack slot, 8 bytes:   the first half of the opener's entry, the opener's position u32
"""
import sys
MAX = 1 << 23
STRIDE = MAX + 64 * 37
FRONT = 64
C, D, R = FRONT, STRIDE + FRONT, 2 * STRIDE + FRONT
T = 3 * STRIDE + 64 * 11
STACK = (260 + 12) * 8
STK = [T + 65536 * 8 + 64 * 5 + k * STACK for k in range(5)]
SIZE = STK[-1] + STACK + 64
CLOSERS = 6
S32 = {'rax': 'eax', 'rcx': 'ecx', 'rdx': 'edx', 'rbx': 'ebx', 'rsi': 'esi', 'rdi': 'edi', 'rbp': 'ebp', **{f'r{n}': f'r{n}d' for n in range(8, 16)}}
S8 = {'rax': 'al', 'rcx': 'cl', 'rdx': 'dl', 'rbx': 'bl'}
B, L, COUNT = 'rdi', 'rsi', 'rbp'
STREAM = [('r8', 'r9'), ('r10', 'r11'), ('r12', 'r13'), ('r14', 'r15')]
out = []
o = lambda s: out.append('    ' + s)

def step(links, k, stack):
    """The next token of stream `k`. `stack` is an address with room for `+ d*8 + displacement`."""
    i, s = STREAM[k]
    t, d, e, p = 'rax', 'rcx', 'rdx', 'rbx'
    o(f'movzx {S32[t]}, byte ptr [{B}+{i}+{C}]')
    o(f'movzx {S32[d]}, byte ptr [{B}+{i}+{D-1}]')
    o(f'cmp {S32[t]}, {CLOSERS}')
    o(f'lea {t}, [{B}+{t}*8+{T}]')
    o(f'mov {S32[e]}, dword ptr [{t}+{s}*8]')
    o(f'movzx {S32[s]}, word ptr [{t}+{s}*8+4]')
    o(f'mov byte ptr [{B}+{i}+{R}], {S8[e]}')
    o(f'movzx {S32[t]}, word ptr [{stack(d)}+2]')
    o(f'cmovb {S32[s]}, {S32[t]}')
    if links:
        o(f'mov {S32[p]}, dword ptr [{stack(d)}+4]')
    o(f'mov dword ptr [{stack(d)}+8], {S32[e]}')
    if links:
        o(f'mov dword ptr [{stack(d)}+12], {S32[i]}')
        o(f'mov dword ptr [{L}+{i}*4], {S32[p]}')
        o(f'mov dword ptr [{L}+{p}*4], {S32[i]}')
    o(f'inc {i}')

def kernel(name, links, n):
    """extern "sysv64" fn(run: *mut Run): `count` tokens on each of `n` streams.
    Run = { arena, link, count, i: [u64; 4], s: [u64; 4], stack: *mut u8 (one stream only) }"""
    out.append(f'.globl {name}\n.p2align 6\n{name}:')
    saved = ['rbx', 'rbp', 'r12', 'r13', 'r14', 'r15']
    for r in saved: o(f'push {r}')
    o('push rdi')
    o('mov rax, rdi')
    for k in range(n):
        o(f'mov {STREAM[k][0]}, [rax+{24+8*k}]')
        o(f'mov {STREAM[k][1]}, [rax+{56+8*k}]')
    if n == 1: o('mov r15, [rax+88]')
    o('mov rsi, [rax+8]')
    o('mov rbp, [rax+16]')
    o('mov rdi, [rax]')
    out.append('.p2align 6\n2:')
    for k in range(n):
        step(links, k, (lambda d: f'r15+{d}*8') if n == 1 else (lambda d, k=k: f'{B}+{d}*8+{STK[k]}'))
    o('dec rbp')
    o('jnz 2b')
    o('pop rax')
    for k in range(n):
        o(f'mov [rax+{24+8*k}], {STREAM[k][0]}')
        o(f'mov [rax+{56+8*k}], {STREAM[k][1]}')
    for r in reversed(saved): o(f'pop {r}')
    o('ret')

names = []
for links in (True, False):
    for n in (1, 2, 3, 4):
        name = f'vpa_{"link" if links else "bare"}_{n}'
        names.append(name)
        kernel(name, links, n)
dir_ = sys.argv[1]
open(dir_ + '/kern.s', 'w').write('\n'.join(out) + '\n')
fns = '\n'.join(f'    pub fn {n}(run: *mut Run);' for n in names)
open(dir_ + '/kern.rs', 'w').write(f'''//! Written by gen/kern.py: the arena's layout and the step loops in kern.s.
pub const MAX_TOKENS: usize = {MAX};
pub const STRIDE: usize = {STRIDE};
pub const FRONT: usize = {FRONT};
/// Offsets of token 0 in the arena: class (and level), depth behind the token, raw role.
pub const C: usize = {C};
pub const D: usize = {D};
pub const R: usize = {R};
/// The automaton's table, and one stack per stream and one more.
pub const T: usize = {T};
pub const STK: [usize; {len(STK)}] = {STK};
pub const SIZE: usize = {SIZE};

#[repr(C)]
pub struct Run {{
    pub arena: *mut u8,
    pub link: *mut u32,
    /// Tokens on each stream, at least 1.
    pub count: usize,
    pub i: [usize; 4],
    pub s: [usize; 4],
    /// The stack of a single stream.
    pub stack: *mut u8,
}}

unsafe extern "sysv64" {{
{fns}
}}
core::arch::global_asm!(include_str!("kern.s"), options(raw));
''')
