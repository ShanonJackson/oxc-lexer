#!/usr/bin/env python3
"""mca.py <kernpair.s> <folder> <cpu>..: what llvm-mca says about each variant, cycles per token"""
import re, subprocess, sys
text = open(sys.argv[1]).read()
for m in re.finditer(r"\n(\w+)_(\d+)_(\d+)(j?):\n(.*?)\nret", text, re.S):
    name = f"{m[1]}_{m[2]}_{m[3]}{m[4]}"
    n = int(m[3]) * max(int(m[2]), 4)
    body = m[5].split("2:\n", 1)[1].replace("jne 2b\npop rbx", "").strip()
    path = f"{sys.argv[2]}/{name}.s"
    open(path, "w").write(".intel_syntax noprefix\n" + body + "\n")
    row = []
    for cpu in sys.argv[3:]:
        r = subprocess.run(["llvm-mca-18", f"-mcpu={cpu}", "-mtriple=x86_64", "-noalias=true", "-iterations=60", path], capture_output=True, text=True).stdout
        cycles = int(re.search(r"Total Cycles:\s+(\d+)", r)[1]) / 60 / n
        block = float(re.search(r"Block RThroughput: ([\d.]+)", r)[1]) / n
        row.append(f"{cpu} {cycles:.2f} (ports {block:.2f})")
    uops = body.count("\n") + 1
    print(f"{name:<12} {uops / n:5.2f} instr/token  " + "  ".join(row))
