#!/usr/bin/env -S python3 -I
"""Lists of short programs that put every word, operator or type in every place where it could stand. Most of these programs are wrong: what counts is that
a parser and `oxc_parser` agree about them. `ast-bench --programs <file>` compares them. The parsers in `../ast` had passed all real files and
millions of damaged ones when these still found trees that were not those of `oxc_parser`.

    lists.py words ts,tsx             every word in every place of a type
    lists.py operators 3 ts           all sequences of up to 3 operators with `as T` among them
    lists.py types 3 ts               all short types with `!` and `?`, as comments write them
    lists.py bodies js,ts             what may follow the body of a function, in all places
    lists.py long <seed> <file>...    puts something long in the place of one name of every program of other lists, so that whatever is around it has to go far

The list goes to the standard output, its length to the standard error."""
import itertools
import random
import re
import sys

WORDS = '''a any as asserts async await bigint boolean break case catch class const continue debugger default delete do else enum export extends false finally
for from function get if implements import in infer instanceof interface intrinsic is keyof let module namespace never new null number object of out
private protected public readonly return satisfies set static string super switch symbol this throw true try type typeof undefined unique unknown
using var void while with yield accessor abstract declare global require override'''.split()
# `\n` stands for the end of a line.
PLACES_OF_WORDS = r'''let x:@
let x:@[]
let x:@[0]
let x:@.b
let x:a.@
let x:@<b>
let x:typeof @
let x:typeof @.b
let x:typeof @<b>
let x:typeof @[]
let x:typeof a.@
let x:keyof @
let x:readonly @[]
let x:unique @
let x:infer @
let x:@ extends b?c:d
let x:a extends @?c:d
let x:a extends infer @?c:d
let x:a extends infer b extends @?c:d
let x:@|b
let x:a|@
let x:|@
let x:[@]
let x:[@?]
let x:[...@]
let x:[@:b]
let x:[@?:b]
let x:[...@:b]
let x:{a:@}
let x:{@:a}
let x:{@}
let x:{@():a}
let x:{@?:a}
let x:{readonly @:a}
let x:{get @():a}
let x:{[@:string]:a}
let x:{[@ in a]:b}
let x:{[a in @]:b}
let x:{[a in b as @]:c}
let x:(@)
let x:(a:@)=>b
let x:(@:a)=>b
let x:(@)=>a
let x:(@?:a)=>b
let x:(...@:a)=>b
let x:({@})=>a
let x:(this:@)=>b
let x:()=>@
let x:()=>a is @
let x:()=>@ is a
let x:()=>asserts @
let x:()=>asserts @ is a
let x:()=>asserts a is @
let x:new()=>@
let x:<@>()=>a
let x:<a extends @>()=>b
let x:<a=@>()=>b
let x:`a${@}b`
let x:import("a").@
let x:import("a")<@>
type x=@
type x=@;a
type @=a
type x<@>=a
type x<@ extends a>=b
type x<@=a>=b
type x<in @>=a
type x<out @>=a
type x<const @>=a
type x=a<@>
type x=a<b,@>
type x=a<@,b>
x as @
x as @;y
x as @+y
x as @\ny
x as @[]
x as @|y
x satisfies @
x<@>(y)
x<@,y>(z)
x<@[]>(y)
x<@|y>(z)
x<@.y>(z)
x<typeof @>(y)
x<keyof @>(y)
x<y,@>(z)
x<{a:@}>(y)
x<@>`y`
x<@>
x<@>;y
new x<@>(y)
new x<@>
(x:@)=>y
(x:@,y:@)=>z
(x):@=>y
(x?:@)=>y
(x:@=y)=>z
({x}:@)=>y
a?(x:@)=>y:z
a?(x):@=>y:z
a?(x):@
async(x:@)=>y
async(x):@=>y
<@>(x)=>y
<x extends @>(y)=>z
<x,>(y:@)=>z
function x(y:@):@{}
function x(@:y){}
function x():@
function x<@>(){}
function x(y):@ is z{}
function x(y):asserts @{}
function x(y):y is @{}
class x{y:@}
class x{y:@=z}
class x{y?:@}
class x{y!:@}
class x{y():@{}}
class x{constructor(private y:@){}}
class x<@>{}
class x extends y<@>{}
class x implements @{}
class x implements y<@>{}
class x implements y,@{}
interface x extends @{}
interface x extends y<@>{}
interface x{y:@}
interface x{(y:@):@}
interface x{new(y:@):@}
interface @{}
var x:@
var x:@=y
var x:@,y:@
const x:@=y
for(let x:@=y;;);
for(let x:@ of y);
try{}catch(x:@){}
export default x as @
[x as @]
{x as @}
({x:y as @})
x=y as @
x?y as @:z
x&&y as @&&z
declare function x(y:@):@
declare let x:@
abstract class x{abstract y:@}
let x:@!
let x:!@
let x:@?
let x:?@
let x:@\ny
let x:@ y
<@>x'''.split('\n')
OPERATORS = [
    '||', '&&', '??', '|', '^', '&', '===', '<', 'in', '<<', '+', '*', '**', 'as T', 'satisfies T', 'as T[]', '=', '? b :', ',', 'instanceof',
    'as T as T',
]
IN_FRONT = [
    '-', '!', 'await ', 'a.b(', '(', 'x=>', '...', 'typeof ',
]
PARTS_OF_TYPES = [
    'a', '!', '?', '[', '(', ')', ']', '|', '&', '<', '>', ',', '=>', ' extends ', ':', 'string', '0', ' keyof ', '-', '.', '\n',
]
PLACES_OF_TYPES = [
    'let x:@', 'let x:@;', 'type x=@', 'x<@>(y)', 'x<@>y', 'x(@)', '(x:@)=>y', 'x=>{x as @}', 'x as @', '[@]=x', 'let x:[@]', 'let x:{y:@}',
    'x?(y):@=>y:z', 'x?(y):@:z', 'x?y:@', 'type x=y extends @?z:w', 'let x:(y:@)=>z', 'f(x<@,y>(z))', 'class x{y:@}', 'class x{y?:@=z}',
    'function x(y?:@){}', 'let x:[y:@]', 'let x:[...@]', 'x=y as @?z:w', 'let x:y<@>', 'let x:`a${@}b`', 'type x=typeof y<@>', 'interface x{y():@}',
    'x<y,@>`z`', 'new x<@>(y)', '<@>x', 'let x:y is @', 'function x():x is @{}',
]
BODIES = [
    '()=>{}', 'a=>{}', 'async()=>{}', 'async a=>{}', '()=>b', 'function(){}', 'class{}', 'yield', 'yield b', 'await b', 'a=b', 'a?b:c', 'a++', '-a',
    'a,()=>{}', 'x=>()=>{}', 'a=()=>{}', 'a?b:()=>{}', 'a||b', '{}', 'a=>{}\n', '()=>{}\n', 'a++\n', 'function(){}\n',
]
BEHIND_BODIES = [
    '+b', '-b', '*b', '/b', '%b', '**b', '<b', '>b', '<=b', '>=b', '<<b', '>>b', '>>>b', '==b', '===b', '&b', '|b', '^b', '&&b', '||b', '??b',
    ' in b', ' instanceof b', '=b', '+=b', '>>=b', '?b:c', '++', '--', '(b)', '[b]', '.b', '?.b', '`b`', '=>b', '!', '!b', ' as b', ' satisfies b',
    ' b', ' /b/', '{}', ':b', '...b', ' of b', '', ',b', ',...b', ',', '\n(b)', '\n[b]', '\n+b', '\n++', '\nb', '\n/b/', '<b>(c)', ';b',
]
PLACES_OF_BODIES = [
    '@', 'x=@', '(@)', '(a,@)', '(a,b,@)', 'a,@', 'a,@;b', '[@]', '[a,@]', 'f(@)', 'f(a,@)', '({x:@})', 'x?@:y', 'x?y:@', '(x?y:@)', '(a,x?y:@)',
    '(a,x=@)', '(a,b=>@)', 'b=>@', 'if(a,@);', 'if(@);', 'for(a,@;;);', 'for(@;;);', 'for(;a,@;);', 'for(;;a,@);', '`${a,@}`', '`${@}`',
    'class x{y=@}', 'class x{y=@;z}', 'var x=@', 'var x=@,y', 'for(var x=@;;);', 'for(var x=@ of y);', 'export default @',
    'function x(){return a,@}', 'function x(){return @}', 'function x(){throw a,@}', 'x[a,@]', 'x[@]', 'function*x(){a,@}',
    'async function x(){(a,@)}', 'switch(x){case a,@:}', 'switch(a,@){}', 'class x extends(a,@){}', '(x=@)=>y', '({x=@}=y)', '[x=@]=y',
    '({[a,@]:b})', 'x(...@)', 'import(@)', 'new x(a,@)', 'x?.[a,@]', '(a,@)=>y', '(a,@,)=>y', 'do a;while(a,@)b', 'with(a,@)b', 'async(a,@)',
    'async(a,@)=>b',
]
KEYWORDS = set('''break case catch class const continue debugger default delete do else enum export extends false finally for function if import in instanceof new null
return super switch this throw true try typeof var void while with async await yield let static of as from satisfies is infer keyof readonly unique
declare abstract type interface namespace module global asserts get set accessor out override private protected public implements require constructor
any unknown never string number boolean bigint symbol object undefined intrinsic using'''.split())


def words(langs):
    for lang in langs.split(','):
        for place in PLACES_OF_WORDS:
            for word in WORDS:
                yield lang, place.replace('\\n', '\n').replace('@', word)


def operators(length, langs):
    for lang in langs.split(','):
        for m in range(1, int(length) + 1):
            for chosen in itertools.product(OPERATORS, repeat=m):
                if not any('T' in o for o in chosen):
                    continue
                text = 'a' + ''.join(' ' + o + ('' if 'T' in o else ' b') for o in chosen)
                yield lang, text
                if m < int(length):
                    for front in IN_FRONT:
                        yield lang, front + text + ')' if '(' in front else '[' + front + text + ']' if front == '...' else front + text
                    for text in (text + ' + -c', 'c ** ' + text, 'c || ' + text + ' * d', 'c && ' + text + ' ** d'):
                        yield lang, text


def types(length, langs):
    for lang in langs.split(','):
        for m in range(1, int(length) + 1):
            for parts in itertools.product(PARTS_OF_TYPES, repeat=m):
                if '!' in parts or '?' in parts:
                    for place in PLACES_OF_TYPES:
                        yield lang, place.replace('@', ''.join(parts))


def bodies(langs):
    for lang in langs.split(','):
        for place in PLACES_OF_BODIES:
            for body in BODIES:
                for behind in BEHIND_BODIES:
                    yield lang, place.replace('@', body + behind)


LONG = [
    lambda n: '[' + 'a,' * n + 'a]',
    lambda n: '{' + 'a:b,' * (n // 2) + '}',
    lambda n: 'A<' + 'a,' * n + 'a>',
    lambda n: '(' + 'a,' * n + 'a)',
    lambda n: 'function(){' + 'a;' * n + '}',
    lambda n: '(' + 'a,' * n + 'a)=>a',
    lambda n: '((' + 'a:b,' * (n // 2) + 'a:b)=>a)',
    lambda n: 'f(' + 'a,' * n + 'a)',
    lambda n: '`' + '${a}' * (n // 2) + '`',
    lambda n: '(' + 'a+' * n + 'a)',
    lambda n: 'a' + '.a' * n,
    lambda n: '(async(' + 'a,' * n + 'a)=>{' + 'a;' * n + '})',
    lambda n: '(<T>(a:' + 'a|' * n + 'a):a=>a)',
    lambda n: '(' + 'a&' * n + 'a)',
    lambda n: '{' + 'a:a;' * (n // 2) + '}',
    lambda n: 'a' + '<a' * 40 + '>' * 40,
]


def long(seed, *files):
    chance = random.Random(int(seed))
    name = re.compile(r'(?<![\w$.#\\@"\'`/\u0080-\U0010ffff-])[A-Za-z_$][\w$]*(?![\w$\\\u0080-\U0010ffff-])')
    for file in files:
        for part in re.split(r'(?m)^(?=--- )', open(file, encoding='utf-8', errors='surrogateescape').read()):
            head, _, body = part.partition('\n')
            names = [m for m in name.finditer(body) if m[0] not in KEYWORDS]
            if head.startswith('--- ') and names:
                m = chance.choice(names)
                instead = chance.choice(LONG)(chance.choice([90, 170, 300, 600]))
                yield head.split()[1], (body[: m.start()] + instead + body[m.end() :]).removesuffix('\n')


def main():
    lists = {'words': words, 'operators': operators, 'types': types, 'bodies': bodies, 'long': long}
    if len(sys.argv) < 3 or sys.argv[1] not in lists:
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding='utf-8', errors='surrogateescape')
    count = 0
    for count, (lang, text) in enumerate(lists[sys.argv[1]](*sys.argv[2:]), 1):
        sys.stdout.write(f'--- {lang} {count}\n{text}\n')
    print(count, 'programs', file=sys.stderr)


main()
