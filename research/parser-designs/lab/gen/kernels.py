#!/usr/bin/env python3
"""kernels.py <out.s>: inner loops of the automaton in exact assembly.

State lives in memory: slot[d] is the state of the open frame at depth d. A token whose depth in front is f reads
slot[f], looks up (state, class) and writes two slots at once: slot[f] (what goes on in this frame) and slot[f + 1]
(where the body of a bracket starts). For a token that opens nothing slot[f + 1] is dead, for a closer slot[f] is. So
every token does the same thing: no compare, no conditional move, no stack pointer.

Entry, 8 bytes: role (in each of the low 4 bytes), slot[f], slot[f + 1].
W lane, 2 bytes per token: 2 * depth in front, class.

Variants: m_<streams>_<group>: `group` tokens of one stream, then of the next; roles are stored `group` bytes at a time.
r_<streams>: state in a register, stack in memory, conditional move (for comparison)."""
import sys
out = []
o = lambda s: out.append('    ' + s)
SLOT = 1024          # bytes of slots per stream
PTR = ['rsi', 'rdi', 'rbp', 'r8', 'r9', 'r10', 'r11', 'r12']
# r13 = W, r14 = R, r15 = T, rbx = temporary for roles, [rsp + SLOT * k] = slots, counter on the stack above them

def m(streams, group, unroll):
    name = f'k_m_{streams}_{group}'
    out.append(f'.globl {name}\n.p2align 6\n{name}:')
    for r in ('rbx', 'rbp', 'r12', 'r13', 'r14', 'r15'): o(f'push {r}')
    frame = SLOT * 8 + 64
    # rdi -> { W, R, T, count, slots, pos[8] }
    o('mov rax, rdi')
    o(f'mov r13, [rax]'); o('mov r14, [rax+8]'); o('mov r15, [rax+16]'); o('mov rcx, [rax+24]'); o('mov rdx, [rax+32]')
    o('mov rbx, rsp'); o('mov rsp, rdx')                 # the slots are the stack
    o(f'mov [rsp+{SLOT*8}], rcx'); o(f'mov [rsp+{SLOT*8+8}], rbx')
    for k in range(streams): o(f'mov {PTR[k]}, [rax+{40+8*k}]')
    out.append('.p2align 6\n2:')
    for g in range(0, unroll, group):
        for k in range(streams):
            p = PTR[k]
            for u in range(group):
                o(f'movzx eax, word ptr [r13+{p}*2+{2*(g+u)}]')
                o('movzx ecx, ah')
                o('movzx eax, al')
                o(f'movzx edx, word ptr [rsp+rax+{SLOT*k}]')
                o('add ecx, edx')
                o('mov rdx, [r15+rcx*8]')
                if group == 1:
                    o(f'mov [r14+{p}+{g}], dl')
                elif u == 0:
                    o('movzx ebx, dl')
                else:
                    o(f'mov ecx, edx'); o(f'and ecx, {0xFF << (8*u)}'); o('or ebx, ecx')
                o('shr rdx, 32')
                o(f'mov dword ptr [rsp+rax+{SLOT*k}], edx')
            if group == 2: o(f'mov word ptr [r14+{p}+{g}], bx')
            if group == 4: o(f'mov dword ptr [r14+{p}+{g}], ebx')
    for k in range(streams): o(f'add {PTR[k]}, {unroll}')
    o(f'dec qword ptr [rsp+{SLOT*8}]')
    o('jnz 2b')
    o(f'mov rsp, [rsp+{SLOT*8+8}]')
    for r in ('r15', 'r14', 'r13', 'r12', 'rbp', 'rbx'): o(f'pop {r}')
    o('ret')

names = []
for s in (1, 2, 3, 4, 5, 6, 8):
    m(s, 1, 4); names.append(f'k_m_{s}_1')
for s in (4, 6, 8):
    for g in (2, 4):
        m(s, g, 4); names.append(f'k_m_{s}_{g}')
open(sys.argv[1], 'w').write('\n'.join(out) + '\n')
print(' '.join(names))
