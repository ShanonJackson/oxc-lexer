#!/usr/bin/env python3
"""Writes src/vpa/kern.s (the automaton's step loops in exact assembly) and src/vpa/kern.rs (offsets they rely on).

    python3 -I gen/kern.py <vpa source directory>

The state lives in memory, by depth: slot[f] is the state of the open frame at depth f. A token with depth f in front of
it reads slot[f], looks up (state, class), and writes slot[f] (how its frame goes on) and slot[f + 1] (how the frame it
opens begins; dead if it opens none). For a closer slot[f] is dead and slot[f - 1], left by the opener, comes to life.
So every token does the same: no compare, no conditional move, no stack pointer. Two slots of 4 bytes are written with
one 8-byte store of the table's entry as it is, so there is no shift either.

Table entry, 8 bytes:  role u8, 0 u8, state for slot[f] u16, 0 u16, state for slot[f + 1] u16
A state is the index of its row's first entry. All lanes lie at fixed distances from one register.
"""
import sys
MAX = 1 << 23
STRIDE = MAX + 64 * 37
FRONT = 64
C, D, K = FRONT, STRIDE + FRONT, 2 * STRIDE + FRONT
T = 3 * STRIDE + 64 * 11
SLOTS = 1024 + 64                                   # bytes of slots per stream
STK = [T + 65536 * 8 + 64 * 5 + k * SLOTS for k in range(9)]
SIZE = STK[-1] + SLOTS + 64
S32 = {'rax': 'eax', 'rcx': 'ecx', 'rdx': 'edx', 'rbx': 'ebx', 'rsi': 'esi', 'rdi': 'edi', 'rbp': 'ebp', **{f'r{n}': f'r{n}d' for n in range(8, 16)}}
S8 = {'rax': 'al', 'rcx': 'cl', 'rdx': 'dl', 'rbx': 'bl', 'r15': 'r15b', 'r14': 'r14b'}
B, R = 'rdi', 'rsi'
POS = ['r8', 'r9', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15']
out = []
o = lambda s: out.append('    ' + s)

def step(k, u, e):
    """Token `u` of this round on stream `k`; leaves its entry in `e`."""
    i = POS[k]
    o(f'movzx ecx, byte ptr [{B}+{i}+{C+u}]')
    o(f'movzx eax, byte ptr [{B}+{i}+{D-1+u}]')
    o(f'movzx {S32[e]}, word ptr [{B}+rax*4+{STK[k]+2}]')
    o(f'add ecx, {S32[e]}')
    o(f'mov {e}, qword ptr [{B}+rcx*8+{T}]')
    o(f'mov qword ptr [{B}+rax*4+{STK[k]}], {e}')

def kernel(name, streams, group):
    """extern "sysv64" fn(run: *mut Run). `count` rounds of `group` tokens on each stream.
    Run = { arena, role, count, i: [u64; 8] }. With `group` 2 two tokens of a stream follow each other, so that stores to
    one cache line are neighbours: this core can commit two of those per cycle, but only one to a new line."""
    out.append(f'.globl {name}\n.p2align 6\n{name}:')
    saved = ['rbx', 'rbp', 'r12', 'r13', 'r14', 'r15']
    for r in saved: o(f'push {r}')
    o('mov rax, rdi')
    for k in range(streams): o(f'mov {POS[k]}, [rax+{24+8*k}]')
    o('mov rsi, [rax+8]')
    o('mov rbp, [rax+16]')
    o('mov rdi, [rax]')
    out.append('.p2align 6\n2:')
    es = ['rdx', 'rbx']
    for k in range(streams):
        for u in range(group): step(k, u, es[u])
        for u in range(group): o(f'mov byte ptr [{R}+{POS[k]}+{u}], {S8[es[u]]}')
    for k in range(streams): o(f'add {POS[k]}, {group}')
    o('dec rbp')
    o('jnz 2b')
    for r in reversed(saved): o(f'pop {r}')
    o('ret')

names = []
for g in (1, 2):
    for s in (1, 2, 3, 4, 5, 6, 7, 8):
        name = f'vpa_{s}_{g}'
        names.append(name)
        kernel(name, s, g)
dir_ = sys.argv[1]
open(dir_ + '/kern.s', 'w').write('\n'.join(out) + '\n')
fns = '\n'.join(f'    pub fn {n}(run: *const Run);' for n in names)
table = ',\n    '.join('[' + ', '.join(f'vpa_{s}_{g}' for s in range(1, 9)) + ']' for g in (1, 2))
open(dir_ + '/kern.rs', 'w').write(f'''//! Written by gen/kern.py: the arena's layout and the step loops in kern.s.
pub const MAX_TOKENS: usize = {MAX};
pub const FRONT: usize = {FRONT};
/// Offsets of token 0 in the arena: class (and level), depth behind the token, key for the search of right ends.
pub const C: usize = {C};
pub const D: usize = {D};
pub const K: usize = {K};
/// The automaton's table; slots per stream, and one more set.
pub const T: usize = {T};
pub const STK: [usize; {len(STK)}] = {STK};
pub const SIZE: usize = {SIZE};

#[repr(C)]
pub struct Run {{
    pub arena: *mut u8,
    pub role: *mut u8,
    /// Rounds, at least 1.
    pub count: usize,
    pub i: [usize; 8],
}}

unsafe extern "sysv64" {{
{fns}
}}
/// By tokens per round and stream, then by streams, both from 1.
pub static KERNELS: [[unsafe extern "sysv64" fn(*const Run); 8]; 2] = [
    {table},
];
core::arch::global_asm!(include_str!("kern.s"), options(raw));
''')
