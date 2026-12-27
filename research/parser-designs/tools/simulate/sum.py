"""sum.py <folder of run.sh>: a table with instructions and wrong guesses per token. A `rep stosb` or `rep movsb` of the C library counts as one instruction, not
as one for every byte, which is how Valgrind sees it. The two numbers of wrong guesses are from two models of the predictor."""
import os, sys

LANGUAGES = ['js', 'min', 'ts', 'tsx', 'dts']
ROWS = [('flat', 'single'), ('flat', 'threaded-ts'), ('flat', 'automaton'), ('flat', 'descent-simd'),
        ('ast', 'threaded'), ('ast', 'descent-ahead'), ('ast', 'descent'), ('ast', 'automaton'), ('ast', 'inplace-uniform')]


def load(path):
    tokens = instructions = first = second = repeated = 0
    for line in open(path):
        if line.startswith('tokens'):
            p = line.split()
            tokens, instructions = int(p[1]), int(p[3])
        elif line.startswith('site'):
            head = line.split('|')[0].split()
            times, taken, m0, m1 = map(int, head[3:7])
            first += m0
            second += m1
            if '_erms' in line and head[2] == 'cond' and times > 1000 and taken > 0.98 * times:
                repeated += times
    low, high = sorted((100 * first / tokens, 100 * second / tokens))
    return f'{(instructions - repeated) / tokens:.0f} | {low:.0f} to {high:.0f}'


print('| tree | design | ' + ' | '.join(f'{x}: instructions | wrong guesses per 100 tokens' for x in LANGUAGES) + ' |')
print('|---|---|' + '---|---|' * len(LANGUAGES))
for tree, design in ROWS:
    cells = []
    for x in LANGUAGES:
        names = [f'{sys.argv[1]}/{tree}.{x}.{d}.bp' for d in (design, design + '-ts')]
        found = [n for n in names if os.path.exists(n) and os.path.getsize(n) > 1000]
        cells.append(load(found[0]) if found else ' | ')
    print(f'| {tree} | `{design}` | ' + ' | '.join(cells) + ' |')
