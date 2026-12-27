"""map_steps.py <steps.bin> <names> <binary> <out prefix>: the steps with groups of them made one, as if their differences were data."""
import sys, re, numpy as np
sys.argv, args = sys.argv[:1] + sys.argv[2:4], sys.argv
src, out = args[1], args[4]
sys.path.insert(0, __import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/tools')
import step_names
ids = {s: i for i, n, s in step_names.names()}
a = np.fromfile(src, dtype=np.uint8)
infix = [s for s in ids if s.startswith('infix')]
steps = [
  ('ops', infix),
  ('ops_eq', infix + ['assign']),
  ('ops_eq_comma', infix + ['assign', 'comma_list', 'comma_seq', 'comma_all']),
  ('ops_eq_comma_close', infix + ['assign', 'comma_list', 'comma_seq', 'comma_all', 'close']),
  ('ops_eq_comma_close_semi', infix + ['assign', 'comma_list', 'comma_seq', 'comma_all', 'close', 'semicolon::<false>', 'semicolon::<true>']),
  ('ops_eq_comma_close_semi_open', infix + ['assign', 'comma_list', 'comma_seq', 'comma_all', 'close', 'semicolon::<false>', 'semicolon::<true>', 'call_open', 'index_open', 'group', 'array']),
]
for name, group in steps:
    m = np.arange(256, dtype=np.uint8)
    t = ids[group[0]]
    for g in group: m[ids[g]] = t
    m[a[a < 0]] = 0
    m[a].tofile(f'{out}.{name}.bin')
    print(f'{out}.{name}.bin')
