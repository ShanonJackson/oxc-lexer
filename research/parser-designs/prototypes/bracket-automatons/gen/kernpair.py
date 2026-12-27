#!/usr/bin/env python3
"""Writes variants of the automaton's step as assembly, for src/bin/kernpair.rs.
usage: kernpair.py <C> <D> <R> <TABLE> <ALL> > file.s
A variant: streams, tokens per turn, how column and depth are loaded, wide table layout, roles stored at the end of a turn."""
import sys
C, D, R, T, ALL = map(int, sys.argv[1:6])
S = 256
VARIANTS = [
    ("apart_2_8", 8, 2, "apart", False), ("pair_2_8", 8, 2, "pair", False), ("pair_4_8", 8, 4, "pair", False),
    ("pair_1_8", 8, 1, "pair", False), ("wide_2_8", 8, 2, "pair", True), ("wide_4_8", 8, 4, "pair", True),
    ("apart_2_12", 12, 2, "apart", False), ("pair_2_12", 12, 2, "pair", False), ("pair_4_12", 12, 4, "pair", False),
    ("pair_2_16", 16, 2, "pair", False), ("wide_2_12", 12, 2, "pair", True), ("wide_2_16", 16, 2, "pair", True),
    ("apart_1_8", 8, 1, "apart", False), ("apart_1_16", 16, 1, "apart", False), ("pair_1_16", 16, 1, "pair", False),
    ("apart_2_8j", 8, 2, "apart", False), ("pair_2_8j", 8, 2, "pair", False), ("pair_2_16j", 16, 2, "pair", False),
    ("wide_2_8j", 8, 2, "pair", True), ("wide_2_10j", 10, 2, "pair", True), ("wide_2_16j", 16, 2, "pair", True),
    ("wide_4_8j", 8, 4, "pair", True), ("bare_2_8", 8, 2, "pair", True), ("bare_2_16", 16, 2, "pair", True),
]
SR = ["r9", "r10", "r11", "rbx"]
def d32(r): return r + "d" if r[1].isdigit() else "e" + r[1:]
def d16(r): return r + "w" if r[1].isdigit() else r[1:]
out = [".intel_syntax noprefix", ".text"]
o = out.append
for name, n, turn, load, wide in VARIANTS:
    E = ALL // n
    joint = name.endswith("j")
    o(f".globl {name}\n.p2align 6\n{name}:\npush rbx\nxor esi, esi\n.p2align 6\n2:")
    step = max(turn, 4)
    for t in range(0, step, turn):
        for j in range(n):
            sm = j * S
            if load == "pair":
                size = {1: ("movzx eax, word ptr"), 2: "mov eax, dword ptr", 4: "mov rax, qword ptr"}[turn]
                o(f"{size} [rdi + 2*rsi + {C + 2 * (j * E + t)}]")
            for i in range(turn):
                u = t + i
                s = SR[i]
                if load == "apart":
                    o(f"movzx edx, byte ptr [rdi + rsi + {D + j * E + u - 1}]")
                    o(f"movzx r8d, byte ptr [rdi + rsi + {C + j * E + u}]")
                else:
                    o("movzx edx, ah")
                    o("movzx r8d, al")
                    if i + 1 < turn:
                        o("shr rax, 16" if turn == 4 else "shr eax, 16")
                k = 4 if wide else 2
                o(f"movzx {d32(s)}, word ptr [rdi + {k}*rdx + {sm}]")
                o(f"lea r8d, [r8 + 8*{s}]")
                o(f"mov {s}, qword ptr [rdi + 8*r8 + {T}]")
                if wide:
                    o(f"mov qword ptr [rdi + 4*rdx + {sm - 2}], {s}")
                else:
                    o(f"mov dword ptr [rdi + 2*rdx + {sm}], {d32(s)}")
                    o(f"shr {s}, {16 if joint and i % 2 else 32}")
            if name.startswith("bare"):
                continue
            if joint:
                for i in range(0, turn, 2):
                    x, y = SR[i], SR[i + 1]
                    if wide:
                        o(f"shl {d32(y)}, 16")
                    o(f"mov {d16(y)}, {d16(x)}")
                    o(f"mov dword ptr [rdi + 2*rsi + {R + 2 * (j * E + t + i)}], {d32(y)}")
                continue
            for i in range(turn):
                o(f"mov word ptr [rdi + 2*rsi + {R + 2 * (j * E + t + i)}], {d16(SR[i])}")
    o(f"add rsi, {step}\ncmp rsi, {E}\njne 2b\npop rbx\nret")
o(".att_syntax prefix")
print("\n".join(out))
