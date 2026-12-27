"""mca.py <trace> <asm table> <tokens> [windows] [length]: simulates windows of the executed instructions with llvm-mca
(perfect branch prediction, L1 hits) and prints cycles per token for each CPU model."""
import re, struct, subprocess, sys, concurrent.futures as cf
tr, asm, tokens = sys.argv[1], sys.argv[2], int(sys.argv[3])
windows = int(sys.argv[4]) if len(sys.argv) > 4 else 24
length = int(sys.argv[5]) if len(sys.argv) > 5 else 2000
text = {}
for l in open(asm):
    o, s = l.rstrip('\n').split('\t', 1)
    text[int(o, 16)] = s
data = open(tr, 'rb').read()
steps = [x for x in struct.unpack(f'<{len(data)//4}I', data) if x != 0xFFFFFFFF]
def fix(s):
    op = s.split()[0]
    if op.startswith(('call', 'ret', 'notrack', 'leave', 'ud2', 'rep', 'syscall', 'endbr', 'data16', 'cs')):
        return 'nop'
    if op.startswith('j'):
        return 'jmp 0x1000' if op == 'jmp' and '[' not in s else ('nop' if op == 'jmp' else f'{op} 0x1000')
    s = re.sub(r'<.*?>', '', s)
    # CPUs rename the stack pointer of push and pop away; llvm-mca would chain them.
    if op == 'push':
        a = s.split(None, 1)[1]
        return f'mov qword ptr [rsp - 8], {a}' if '[' not in a else 'nop'
    if op == 'pop':
        return f'mov {s.split(None, 1)[1]}, qword ptr [rsp]'
    if op in ('sub', 'add') and re.match(r'\w+\s+rsp,', s):
        return 'nop'
    s = s.replace('XMMWORD PTR', 'xmmword ptr').replace('YMMWORD PTR', 'ymmword ptr')
    return s
def run(job):
    cpu, noalias, start = job
    body = '\n'.join(fix(text.get(o, 'nop')) for o in steps[start:start + length])
    r = subprocess.run(['llvm-mca-18', f'-mcpu={cpu}', '-iterations=1', '-x86-asm-syntax=intel', '-instruction-info=0', '-resource-pressure=0', f'-noalias={noalias}'],
                       input=body, capture_output=True, text=True)
    m = re.search(r'Total Cycles:\s+(\d+)', r.stdout); n = re.search(r'Instructions:\s+(\d+)', r.stdout)
    if not m:
        return cpu, noalias, None, r.stderr[:300]
    return cpu, noalias, int(m[1]), int(n[1])
ipt = len(steps) / tokens
starts = [int((len(steps) - length) * i / windows) for i in range(windows)]
jobs = [(c, a, s) for c in ('sapphirerapids', 'znver3') for a in ('true',) for s in starts]
res = {}
bad = None
with cf.ThreadPoolExecutor(2) as ex:
    for cpu, a, cyc, n in ex.map(run, jobs):
        if cyc is None: bad = n; continue
        t = res.setdefault((cpu, a), [0, 0]); t[0] += cyc - 20; t[1] += n
print(f'{ipt:.1f} instructions/token')
for (cpu, a), (c, n) in res.items():
    print(f'{cpu:15} noalias={a}: IPC {n / c:.2f}, {ipt * c / n:.2f} cycles/token without mispredictions and cache misses')
if bad: print('some windows failed:', bad)
