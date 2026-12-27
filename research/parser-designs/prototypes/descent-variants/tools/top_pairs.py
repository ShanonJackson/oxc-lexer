"""top_pairs.py <steps.bin> <names> <binary> [n]: greedy choice of step pairs."""
import sys, numpy as np
sys.argv, args = sys.argv[:1] + sys.argv[2:4], sys.argv
sys.path.insert(0, __import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/tools')
import step_names, merge_steps_lib as M
name = {i: s for i, n, s in step_names.names()}
a = np.fromfile(args[1], dtype=np.uint8).astype(np.int32)
n = int(args[4]) if len(args) > 4 else 60
base = int(a.max()) + 1
z = base; tot = len(a); acc = 0
for k in range(n):
    v = a[:-1] * 256 + a[1:]
    v = v[(a[:-1] < base) & (a[1:] < base)]
    c = np.bincount(v, minlength=65536); j = int(c.argmax())
    acc += c[j]
    print(f'{k+1:3} {100*c[j]/tot:5.2f}% {100*acc/tot:5.1f}%  {name[j//256]} , {name[j%256]}')
    a = M.merge(a, j // 256, j % 256, z)
