#!/usr/bin/env python3
"""deepgen.py <out dir> <files per language> <seed>: valid programs with brackets nested 60 to 199 deep, as .js, .jsx, .ts and .tsx."""
import os, random, sys
out, count, seed = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
rng = random.Random(seed)
R = rng.random
pick = rng.choice

ATOMS = ['a', 'b1', '$', '42', "'s'", '`t`', 'this', 'null', '/re/g', 'x.y.z', 'f()', '-a', '!b', 'a + b * c', 'a ? b : c', 'p => p', 'new Foo', 'a || b && c', '[]', '({})', 'typeof q', 'a ** b', 'u?.v', 'i++']
ATYPES = ['string', 'T', 'A.B', "'k'", '1', 'any', 'unknown[]', 'typeof q', 'keyof T', 'null', 'A | B', 'A & B', 'this', 'void']
def atom(): return pick(ATOMS)
def atype(): return pick(ATYPES)

# Each takes an inner expression and gives one that holds it, with the number of brackets around it, `? :` and `case :` included.
def exprs(ts, jsx):
    w = [
        (1, lambda e: f'({e})'),
        (1, lambda e: f'f({atom()}, {e}, {atom()})'),
        (1, lambda e: f'[{atom()}, {e}, ...{atom_simple()}]'),
        (2, lambda e: f'({{ k: {e}, {atom_key()}: {atom()} }})'),
        (2, lambda e: f'({{ [{e}]: 1, m() {{ return 2 }} }})'),
        (1, lambda e: f'(a) ? {e} : b'),
        (1, lambda e: f'a * ({e}) + b'),
        (2, lambda e: f'(q ? ({e}) : r)'),
        (2, lambda e: f'(function () {{ return {e}; }})'),
        (2, lambda e: f'(function g(a, b = 1) {{\n  var x = {e}\n  return x\n}})'),
        (2, lambda e: f'((a, [b], {{ c }}) => {{ if (a) {{ b() }} else {{ c = {e} }} }})'),
        (1, lambda e: f'((x) => {e})' if not e.startswith('(a) ?') else f'((x) => ({e}))'),
        (1, lambda e: f'`p${{{e}}}q${{a}}`'),
        (1, lambda e: f'a[{e}].c'),
        (1, lambda e: f'new Foo({e}, 1)'),
        (3, lambda e: f'(class extends Q {{ static m(a) {{ return {e} }} get z() {{ return 1 }} }})'),
        (4, lambda e: f'(function () {{ switch (v) {{ case 1: return {e}; default: break }} }})'),
        (3, lambda e: f'(() => {{ for (const o of [{e}]) {{ continue }} }})'),
        (3, lambda e: f'(async () => {{ try {{ await ({e}) }} catch (y) {{ throw y }} finally {{ }} }})'),
        (1, lambda e: f'(a, {e}, b)'),
        (1, lambda e: f'-(({e}) + 1)'),
        (1, lambda e: f'x?.({e})'),
    ]
    if jsx:
        w += [
            (2, lambda e: f'<a.b c="d" e={{{e}}} {{...f}} />'),
            (3, lambda e: f'(<div>text {{{e}}} more</div>)'),
            (3, lambda e: f'(<><b>{{{e}}}</b><i /></>)'),
        ]
    if ts:
        w += [
            (1, lambda e: f'(({e}) as {atype()})'),
            (2, lambda e: f'f<{atype()}, {atype()}>({e})'),
            (2, lambda e: f'((x: {atype()}, y?: {atype()}): {pick(["void", "string", "T", "A.B"])} => ({e}))'),
            (2, lambda e: f'(function g<T extends {atype()}>(this: T, a: T): {pick(["void", "string", "T[]", "A.B"])} {{ return {e} }})'),
            (1, lambda e: f'({e})!'),
            (3, lambda e: f'(class<T> implements Q {{ private readonly p: {pick(["string", "T"])} = {e}; m?(): void }})'),
            (1, lambda e: f'(({e}) satisfies {atype()})'),
        ]
    return w
def atom_simple(): return pick(['a', 'b1', 'x.y'])
def atom_key(): return pick(['a', "'s'", '1', 'if', 'get', 'b1'])

TYPES = [
    (1, lambda t: f'Array<{t}>'),
    (1, lambda t: f'({t})[]'),
    (1, lambda t: f'[{atype()}, {t}, z: {atype()}]' if False else f'[{atype()}, {t}]'),
    (1, lambda t: f'{{ a: {t}; b?: {atype()} }}'),
    (1, lambda t: f'{{ a?: {atype()}, m(x: {t}): void }}'),
    (1, lambda t: f'(x: {t}, ...r: any[]) => {pick(["void", "T"])}'),
    (1, lambda t: f'(new () => {t})' ),
    (2, lambda t: f'(A extends B ? ({t}) : never)'),
    (1, lambda t: f'Map<{atype()}, {t}>'),
    (1, lambda t: f'{{ [K in keyof T]: {t} }}'),
    (1, lambda t: f'{{ readonly [k: string]: {t} }}'),
    (1, lambda t: f'T[({t})]'),
    (1, lambda t: f'(`a${{{pick(["string", "T"])}}}` | ({t}))'),
]
def nest(kinds, inner, depth):
    e, d = inner, 0
    while d < depth:
        by, w = pick(kinds)
        e = w(e)
        d += by
    return e

for lang in ('js', 'jsx', 'ts', 'tsx'):
    ts, jsx = lang.startswith('ts'), lang.endswith('x')
    for n in range(count):
        parts = []
        for _ in range(rng.randint(1, 5)):
            depth = rng.randint(60, 185) if R() < .7 else rng.randint(1, 30)
            if ts and R() < .4:
                parts.append(f'type T{len(parts)}<T> = {nest(TYPES, atype(), depth)};' if R() < .7 else f'let v{len(parts)}: {nest(TYPES, atype(), depth)} = {atom()};')
            else:
                e = nest(exprs(ts, jsx), atom(), depth)
                parts.append(pick(['x = {};', 'const q = {}\n', 'if (a) {{ x = {} }}', 'foo({});', 'export const w = {};']).format(e))
            if R() < .5: parts.append(pick(['y = 1 + 2 * 3;', 'function h(a, b) { return a }', '// c', 'for (;;) {}']))
        text = '\n'.join(parts) + '\n'
        d = os.path.join(out, lang)
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, f'd{n}.{lang}'), 'w').write(text)
