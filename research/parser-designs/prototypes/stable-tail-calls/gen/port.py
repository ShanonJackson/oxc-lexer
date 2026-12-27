import os; here = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/'
"""Brings the grammar of `tail.rs` up to that of `ra.rs` of 16:01 (which follows the `rd.rs` of 15:22): converts the rare part, edits the steps.
Reads asm/tail_1238.rs and asm/ra_1601.rs, writes final/src/tail.rs. Edits made by hand afterwards are not in here."""
import re
b = here + ''
s = open(b + 'asm/tail_1238.rs').read()

def rep(a, c, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, c)

# ------------------------------------------------------------ the rare part
def args_of(t, i):
    depth, at, out, j = 0, i, [], i
    while True:
        ch = t[j]
        if ch in '([{':
            depth += 1
        elif ch in ')]}':
            if depth == 0:
                out.append(t[at:j].strip())
                return out, j + 1
            depth -= 1
        elif ch == ',' and depth == 0:
            out.append(t[at:j].strip())
            at = j + 1
        j += 1

NAMES = {'get': 'at', 'set': 'set', 'link': 'link', 'k': 'kind', 'is': 'is', 'lv': 'level'}
PAT = re.compile(r'(?<![A-Za-z0-9_])(get|set|link|k|is|lv)!\(')
def convert(t):
    out, i = [], 0
    while True:
        m = PAT.search(t, i)
        if not m:
            return ''.join(out) + t[i:]
        out.append(t[i:m.start()])
        a, i = args_of(t, m.end())
        a = [convert(x) for x in a]
        f = NAMES[m[1]]
        if f in ('is', 'level'):
            out.append(f"{f}({', '.join(a)})")
        else:
            assert a[0] == 'self', a
            out.append(f"self.{f}({', '.join(a[1:])})")

new = open(b + 'asm/ra_1601.rs').read()
rare = convert(new[new.index("    /// `function name(params)`; returns the position of the brace."):])
rare = re.sub(r'\bnl\(', 'new_line(', rare).replace('stmt_rare', 'statement_rare')
rare = re.sub(r'\bNONE\b', 'NOWHERE', rare)
rare = re.sub(r'\bNO\b', 'NONE_AT', rare)
rare = rare.replace('IS[k as usize] & NAMEISH != 0', 'is(k, NAMEISH)')
rare = rare.replace('UNARY_LV', 'PREFIXED').replace('self.link.add', 'self.links.add').replace('self.k.add', 'self.kinds.add')
rare = rare.replace('self.expression(q, tab!(T_SEQ_NO_IN))', 'self.seq_no_in(q)')
assert not re.search(r'\bT_[A-Z]|tab!', rare), re.findall(r'\bT_\w+|tab!.*', rare)
# my own version of the common parameter lists, without SIMD
a = s.index("    /// `( a, b )` of a function; returns the position behind it.")
z = s.index("    /// Elements of an array pattern or a parameter list, holes allowed in the former.")
params = s[a:z].replace('self.binding_list(open, c::RP)', 'self.binding_list(open, RParen)')
a = rare.index("    /// `( a, b )` of a function: almost always plain names.")
z = rare.index("    /// Elements of an array pattern or a parameter list, holes allowed in the former.")
rare = rare[:a] + params + rare[z:]
rare = rare.replace('''            self.link(open, p);
            self.link(p, open);
''', '''            self.pair(open, p);
''')
i = s.index("    /// `function name(params)`; returns the position of the brace.")
s = s[:i] + rare

# ------------------------------------------------------------ helpers of the rare part
a = s.index("    /// Classes again for tokens that are read a second time.")
z = s.index("    #[cold]", a)
s = s[:a] + s[z:]
a = s.index("    unsafe fn is_text(")
z = s.index("    /// `function name(params)`; returns", a)
s = s[:a] + '''    /// Whether token `i` is the plain identifier `word`.
    unsafe fn is_word(&self, i: usize, word: &[u8]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            self.kind(i) == Ident && std::slice::from_raw_parts(self.src.add(s.start as usize), (s.end - s.start) as usize) == word
        }
    }
    /// The link written for token `i`.
    #[inline(always)]
    unsafe fn linked(&self, i: usize) -> usize {
        unsafe { *self.links.add(i) as usize }
    }
    /// The role of a token that has been read.
    #[inline(always)]
    unsafe fn norm(&self, i: usize) -> u8 {
        unsafe { NORM[self.at(i) as usize] }
    }

''' + s[z:]

# ------------------------------------------------------------ classes, contexts, levels
rep('EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 19,', 'EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, QQ = 18, OROR = 19,')
rep('OptionalChain => QDOT, Nullish | PipePipe => OROR,', 'OptionalChain => QDOT, Nullish => QQ, PipePipe => OROR,')
rep('''#[inline(always)]
fn is(kind: u8, what: u8) -> bool {
    USE[kind as usize] & what != 0
}
''', '''#[inline(always)]
fn is(kind: u8, what: u8) -> bool {
    USE[kind as usize] & what != 0
}

/// What the code around a token is: in a generator `yield` is an operator, in async code and at the top of a module `await` is one, and `return`
/// belongs in functions.
const YIELD_CTX: u32 = 2;
const AWAIT_CTX: u32 = 4;
const RETURN_CTX: u32 = 8;
const ANY: u32 = 128;
/// The contexts in which a kind cannot be a name; whatever is no identifier is none in `ANY` of them.
static RESERVED: [u8; 256] = {
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if USE[i] & IDENTISH != 0 {
            t[i] = match i as u8 {
                KwYield => YIELD_CTX as u8,
                KwAwait => AWAIT_CTX as u8,
                _ => 0,
            };
        }
        i += 1;
    }
    t
};
#[inline(always)]
fn is_name(kind: u8, ctx: u32) -> bool {
    RESERVED[kind as usize] as u32 & (ctx | ANY) == 0
}
''')
rep('''const YIELD_CTX: u32 = 2;
const AWAIT_CTX: u32 = 4;
/// No position.
const NONE_AT: u32 = u32::MAX;
''', '''/// No position.
const NONE_AT: u32 = u32::MAX;
const NOWHERE: usize = usize::MAX;
''')
rep('''/// Answer of `statement_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;
''', '''/// Answers of `statement_rare`: it is an expression, or a keyword that is the name of a label.
const EXPRESSION: usize = usize::MAX;
const LABELED: usize = usize::MAX - 1;
''')
rep('''    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    /// Whether `yield` and `await` are operators here.
    ctx: u32,
''', '''    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the place of the last one.
    covers: u32,
    cover: u32,
    /// Every token in front of this one has been read. A literal or a group that turns out to be a pattern or a parameter list takes its default
    /// values and computed keys from there: reading them again would double the work with every level of `(a = (b = (c = 1) => 1) => 1) => 1`.
    known: usize,
    module: bool,
    /// See `YIELD_CTX`.
    ctx: u32,
''')
rep('''            cover: NONE_AT,
            ctx: 0,
''', '''            covers: 0,
            cover: 0,
            known: 0,
            module: false,
            ctx: 0,
''')
rep('''        self.cover = NONE_AT;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
''', '''        self.covers = 0;
        self.cover = 0;
        self.known = 0;
        self.module = t.module;
        // The tape does not tell a script from a CommonJS module, whose top level is the body of a function: `return` passes there.
        self.ctx = if t.module { AWAIT_CTX } else { RETURN_CTX };
''')
rep('''            self.statements(0, L_PROGRAM, self.n + 60);
        }
        if self.cover != NONE_AT {
''', '''            let hashbang = self.kind(0) == Hashbang;
            if hashbang {
                self.set(0, HASHBANG);
            }
            self.statements(hashbang as usize, L_PROGRAM, self.n + 60);
        }
        if self.covers != 0 {
''')
rep('''/// What ends with the statement in it: `else`, a loop, a label, `return`. An `if` may have an `else`.
const PLAIN: u32 = 8;
const IF_THEN: u32 = 9;
/// A single statement that was read on its own.
const STOP: u32 = 10;
''', '''/// What ends with the statement in it: a loop, `return`, ... That has to be a statement, no declaration. In a `LAX` place (behind `else` and most
/// labels) a plain function may stand all the same, and behind an `if`, which may have an `else`.
const PLAIN: u32 = 8;
const LAX: u32 = 9;
const IF_THEN: u32 = 10;
/// A single statement that was read on its own: the body of `do`, or anything (behind `export`).
const STOP: u32 = 11;
const STOP_FREE: u32 = 12;
/// Whether what an entry of this level holds has to be a statement, no declaration.
#[inline(always)]
fn is_body(level: u32) -> bool {
    level.wrapping_sub(PLAIN) <= STOP - PLAIN
}
''')
rep('''const PREFIXED: u32 = 33;
''', '''const PREFIXED: u32 = 33;
/// Above all operators, so that whatever comes next takes the way of rare things: a `??`, which does not mix with `&&` and `||`, and the `?.` of an
/// operand, which cannot be assigned to.
const COALESCE: u32 = 40;
const CHAIN: u32 = 41;
''')
rep('''    /// Whether the line certainly does not end''', '''    /// Whether this is the head of a `for`, where an `in` ends the expression.
    #[inline(always)]
    fn no_in(&self) -> bool {
        self.table == ONE_NO_IN.as_ptr() || self.table == SEQ_NO_IN.as_ptr()
    }
    /// Whether the line certainly does not end''')

# ------------------------------------------------------------ steps
rep('''macro_rules! behind { ($z:ident) => {{
    let i = (*$z.cx()).before($z.p);
    if $z.at(i) == c::TPL {
''', '''macro_rules! behind { ($z:ident) => {{
    let i = (*$z.cx()).before($z.p);
    if $z.at(i) == c::TPL {
        if level($z.top) == CHAIN {
            bad!($z, i)
        }
''')
rep('''    power => {
        if level(z.top) >= PREFIXED {
''', '''    power => {
        while level(z.top) == CHAIN {
            z.top = z.top.sub(1);
        }
        if level(z.top) == PREFIXED {
''')
rep('''    unary => {
        z.set(z.p, UNARY);
''', '''    // `??`: neither side may be an `&&` or `||` without parentheses.
    coalesce => {
        loop {
            let level = level(z.top);
            if level < INFIX {
                break;
            }
            if level <= c::ANDAND as u32 {
                bad!(z, z.p)
            }
            z.link(position(z.top), z.p);
            z.top = z.top.sub(1);
        }
        z.wait(COALESCE, z.p);
        same!(z)
    }
    unary => {
        z.set(z.p, UNARY);
''')
rep('''            let i = (*z.call()).arrow_head(z.p);
            z.go_to(i);
            go!(z, F::arrow)
        }
        z.set(z.p, GROUP);
''', '''            let i = (*z.call()).arrow_head(z.p);
            if z.at(i) != c::ARROW {
                bad!(z, i)
            }
            z.go_to(i);
            go!(z, F::arrow)
        }
        z.set(z.p, GROUP);
''')
rep('''    // `(a, )` and `(a, ...b)` are only legal in front of `=>`: the group is read again as parameters.
    group_is_params => {
        let open = position(z.fp);
        z.shut();
        if level(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.cx()).regroup(open, z.p);
        let i = (*z.call()).arrow_head(open);
        z.go_to(i);
        go!(z, F::arrow)
    }
''', '''    // `(a, )` and `(a, ...b)` are only legal in front of `=>`: the elements in front are parameters, and the rest is read as such.
    group_is_params => {
        settle!(z);
        let open = position(z.fp);
        z.shut();
        if level(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.cx()).known = z.p;
        let i = (*z.call()).arrow_head(open);
        if z.at(i) != c::ARROW {
            bad!(z, i)
        }
        z.go_to(i);
        go!(z, F::arrow)
    }
''')
rep('''    // `=>` behind `(a = 1, {b})`: the group is read again as parameters.
    arrow_group => {
        let open = *z.links().add(z.p - 1) as usize;
        if level(z.top) >= INFIX || z.at(z.p - 1) != c::RP || z.at(open) != GROUP || !(*z.cx()).alone(open) {
            bad!(z, z.p)
        }
        (*z.cx()).regroup(open, z.p);
        let i = (*z.call()).arrow_head(open);
        z.go_to(i);
        go!(z, F::arrow)
    }
''', '''    // `=>` behind something that took a step: `(a = 1, {b}) =>`, which was read as a group, or `let =>`.
    arrow_group => {
        if z.at(z.p - 1) == c::ID {
            go!(z, F::arrow_name)
        }
        if level(z.top) >= INFIX || z.at(z.p - 1) != c::RP {
            bad!(z, z.p)
        }
        let open = *z.links().add(z.p - 1) as usize;
        if z.at(open) != GROUP {
            bad!(z, z.p)
        }
        (*z.cx()).known = z.p;
        let i = (*z.call()).arrow_head(open);
        if z.at(i) != c::ARROW {
            bad!(z, i)
        }
        z.go_to(i);
        go!(z, F::arrow)
    }
''')
rep('''    arrow_here => {
        if z.c as u8 == c::LC | ITSELF {
            let outer = (*z.cx()).ctx;
            (*z.cx()).ctx = outer & AWAIT_CTX;
            z.open_body(L_ARROW, z.p, z.p, z.p + 1, outer);
            statement!(z)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
''', '''    arrow_here => {
        let outer = (*z.cx()).ctx;
        if z.c as u8 == c::LC | ITSELF {
            (*z.cx()).ctx = RETURN_CTX;
            z.open_body(L_ARROW, z.p, z.p, z.p + 1, outer);
            statement!(z)
        }
        if unlikely(outer & (YIELD_CTX | AWAIT_CTX) != 0) {
            go!(z, F::arrow_value)
        }
        z.wait(LOW, z.p);
        same!(z)
    }
    // The expression behind `=>`, where the code around it is async or a generator: `yield` and `await` end here.
    arrow_value => {
        let i = (*z.call()).arrow_body(z.p, 0, z.no_in());
        whole!(z, i)
    }
''')
rep('''        let free = level(z.top) < INFIX;
        // The class that the first pass saw: `statement_rare` has given some of these tokens a role already.
        let class = *z.info.add(z.p) as u8 & !ITSELF;
        let i = (*z.call()).primary(z.p, class, free);
''', '''        // The class that the first pass saw: `statement_rare` has given some of these tokens a role already.
        let class = *z.info.add(z.p) as u8 & !ITSELF;
        let i = (*z.call()).primary(z.p, class, level(z.top), z.no_in());
''')
rep('''        // Whatever follows, it cannot be assigned to
        next!(''', '''        // Whatever follows, it cannot be assigned to. (`?.` has no link: what is written there matters to nobody.)
        z.wait(CHAIN, z.p);
        next!(''')
rep('''    tagged => {
        z.set(z.p, TAGGED);
        after!(z)
    }
    tagged_long => {
''', '''    tagged => {
        if unlikely(level(z.top) == CHAIN) {
            bad!(z, z.p)
        }
        z.set(z.p, TAGGED);
        after!(z)
    }
    tagged_long => {
        if unlikely(level(z.top) == CHAIN) {
            bad!(z, z.p)
        }
''')
rep('''    postfix_here => {
        if unlikely(!matches!(z.at(z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC)) {
            bad!(z, z.p)
        }
        if unlikely(matches!(z.at(z.p + 1),''', '''    postfix_here => {
        let last = z.at(z.p - 1);
        if unlikely(last != c::ID && (last != c::NAME || level(z.top) == CHAIN)) {
            go!(z, F::postfix_checked)
        }
        go!(z, F::postfix_done)
    }
    // Behind anything but `a` and `a.b`
    postfix_checked => {
        let indexed = z.at(z.p - 1) == c::RB && z.at(*z.links().add(z.p - 1) as usize) == c::LB;
        if level(z.top) == CHAIN || !indexed && (*z.cx()).target_start(z.p) == NOWHERE {
            bad!(z, z.p)
        }
        go!(z, F::postfix_done)
    }
    postfix_done => {
        if unlikely(matches!(z.at(z.p + 1),''')
rep('''    z.pop(LEVEL);
    z.wait(LEVEL, z.p);
    same!(z)
}}
impl F {''', '''    loop {
        let level = level(z.top);
        if level < LEVEL {
            break;
        }
        if unlikely(level == COALESCE) {
            if LEVEL <= c::ANDAND as u32 {
                bad!(z, z.p)
            }
            break;
        }
        z.link(position(z.top), z.p);
        z.top = z.top.sub(1);
    }
    z.wait(LEVEL, z.p);
    same!(z)
}}
impl F {''')
rep('''            if level == STOP {
                leave!(z, i)
            }
''', '''            if level >= STOP {
                leave!(z, i)
            }
''')
rep('''                put(z.top, PLAIN, position(z.top));
                z.wait(PLAIN, i);
''', '''                put(z.top, PLAIN, position(z.top));
                z.wait(LAX, i);
''')
rep('''    function_declaration => {
        let outer = (*z.cx()).ctx;
''', '''    function_declaration => {
        let level = level(z.top);
        if unlikely(is_body(level)) && (matches!(level, PLAIN | STOP) || (*z.cx()).kind(z.p + 1) == Star) {
            bad!(z, z.p)
        }
        let outer = (*z.cx()).ctx;
''')
rep('''    var => {
        z.wait(PLAIN, z.p);
''', '''    var => {
        if unlikely(is_body(level(z.top))) && (*z.cx()).kind(z.p) == KwConst {
            bad!(z, z.p)
        }
        z.wait(PLAIN, z.p);
''')
rep('''    let_ => {
        let next = (*z.cx()).kind(z.p + 1);
''', '''    let_ => {
        if unlikely(is_body(level(z.top))) {
            // A name. `if (a) let` needs a line break or `;` behind it like any expression.
            if z.at(z.p + 1) == c::LB {
                bad!(z, z.p)
            }
            go!(z, F::statement_rare)
        }
        let next = (*z.cx()).kind(z.p + 1);
''')
rep('''            z.wait(LOW, i);
            z.look(i + 1);
            operand!(z)
        }
        whole!(z, i)
    }
    return_ => {
''', '''            z.wait(LOW, i);
            z.look(i + 1);
            operand!(z)
        }
        if i != z.p + 2 {
            // A pattern without a value
            bad!(z, i)
        }
        whole!(z, i)
    }
    return_ => {
        if unlikely((*z.cx()).ctx & RETURN_CTX == 0) {
            bad!(z, z.p)
        }
''')
rep('''        z.set(z.p, LABEL_COLON);
        z.wait(PLAIN, z.p);
''', '''        z.set(z.p, LABEL_COLON);
        // A label may name a function, but not where the statement with the label could not be one itself.
        z.wait(if matches!(level(z.top), PLAIN | STOP) { PLAIN } else { LAX }, z.p);
''')
rep('''            go!(z, STATEMENT[DUE + (class | ITSELF) as usize])
        }
''', '''            go!(z, STATEMENT[DUE + (class | ITSELF) as usize])
        }
        if i == LABELED {
            z.go_to(z.p + 1);
            go!(z, F::label)
        }
''')
rep('''        OROR => infix_oror,''', '''        QQ => coalesce, OROR => infix_oror,''')
rep('''    /// The same two where `in` ends the expression.
    unsafe fn one_no_in(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, &ONE_NO_IN) }
    }
''', '''    /// An assignment expression that an `in` ends if `no_in`.
    unsafe fn value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { self.expression(p, if no_in { &ONE_NO_IN } else { &ONE_ALONE }) }
    }
''')
for name in ('    /// Line terminator behind token `i`; a space or nothing is the usual case.', '    /// The expression behind the `=>` at `p`, where the code around it'):
    assert s.count(name) <= 1, name
    if name in s:
        i = s.index(name)
        s = s[:i] + s[s.index('\n    }\n', i) + 7:].lstrip('\n')
open(b + 'final/src/tail.rs', 'w').write(s)
print(len(s.split('\n')), 'lines')
