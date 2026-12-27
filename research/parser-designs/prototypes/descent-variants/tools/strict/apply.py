"""Makes src/ra.rs as strict as the corrected rd: reads the version before (tools/before_strict/ra.rs), writes src/ra.rs."""
import pathlib
import re

ROOT = pathlib.Path(__import__('os').environ['S'] + "/swarm/rdmax")
s = (ROOT / "tools/before_strict/ra.rs").read_text()


def sub(old, new, count=1):
    global s
    n = s.count(old)
    assert n == count, (n, old[:120])
    s = s.replace(old, new)


def step(name, body):
    """Replaces a whole step, with the comment lines directly in front of it if the new text brings some."""
    global s
    m = re.search(r"((?:^///[^\n]*\n)*)^step!\(" + re.escape(name) + r", z => \{\n.*?^\}\);\n", s, re.S | re.M)
    assert m, name
    s = s[: m.start()] + body.strip("\n") + "\n" + s[m.end() :]


# ---------------------------------------------------------------------------------------- constants and state
sub(
    "pub const AWAIT_CTX: u32 = 4;\n",
    """pub const AWAIT_CTX: u32 = 4;
/// Inside a function, where `return` may stand.
pub const RETURN_CTX: u32 = 8;
/// No context, see `RESERVED`.
const ANY: u32 = 128;
""",
)
sub(
    "LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, SEMI = 11, TM = 12,\n        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 19,",
    "LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, SEMI = 11, TM = 12,\n        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, QQ = 18, OROR = 19,",
)
sub("OptionalChain => QDOT, Nullish | PipePipe => OROR,", "OptionalChain => QDOT, Nullish => QQ, PipePipe => OROR,")
sub(
    "const NO: u32 = u32::MAX;\n",
    """/// The contexts in which a kind cannot be a name: `yield` in generators, `await` in async code and at the top of modules, anything that is
/// no identifier in all of them.
static RESERVED: [u8; 256] = {
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if is_ident_kind(i as u8) {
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
/// Whether kind `k` can be a name in `ctx`.
#[inline(always)]
fn is_name(k: u8, ctx: u32) -> bool {
    RESERVED[k as usize] as u32 & (ctx | ANY) == 0
}

const NO: u32 = u32::MAX;
/// No token.
const NONE: usize = usize::MAX;
""",
)
sub(
    "/// Answer of `stmt_rare`: it is an expression.\nconst EXPRESSION: usize = usize::MAX;\n",
    """/// Answers of `stmt_rare`: it is an expression, or a keyword that is the name of a label.
const EXPRESSION: usize = usize::MAX;
const LABELED: usize = usize::MAX - 1;
""",
)
sub(
    """    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    ctx: u32,
""",
    """    /// The number of `{ a = 1 }` that no pattern has claimed yet, which they need to be legal, and the place of the last one read.
    covers: u32,
    cover: u32,
    /// Every token in front of this one has been read. A literal or a group that turns out to be a pattern or a parameter list takes its
    /// default values and computed keys from there: reading them again would double the work with every level of
    /// `(a = (b = (c = 1) => 1) => 1) => 1`.
    known: usize,
    module: bool,
    ctx: u32,
""",
)
sub("            cover: NO,\n            ctx: 0,\n", "            covers: 0,\n            cover: 0,\n            known: 0,\n            module: false,\n            ctx: 0,\n")
sub(
    """        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
""",
    """        self.covers = 0;
        self.cover = 0;
        self.known = 0;
        self.module = t.module;
        // The tape does not tell a script from a CommonJS module, whose top level is a function body: `return` passes there.
        self.ctx = if t.module { AWAIT_CTX } else { RETURN_CTX };
""",
)
sub(
    """            self.statements(0, L_PROGRAM, self.n + 60);
""",
    """            let mut first = 0;
            if t.kinds[0] == Hashbang {
                *self.role = HASHBANG;
                first = 1;
            }
            self.statements(first, L_PROGRAM, self.n + 60);
""",
)
sub(
    """            if self.cover != NO {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err""",
    """            if self.covers != 0 {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err""",
)
# Nothing is read twice any more.
m = re.search(r"    /// Classes again for tokens that are read a second time\.\n    #\[inline\(never\)\]\n    unsafe fn again.*?\n    \}\n", s, re.S)
assert m
s = s[: m.start()] + s[m.end() :]
sub(
    """    unsafe fn is_text(&self, i: usize, t: &[u8; 3]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            let p = self.src.add(s.start as usize);
            s.end - s.start == 3 && *p == t[0] && *p.add(1) == t[1] && *p.add(2) == t[2]
        }
    }
""",
    """    /// Whether token `i` is the plain identifier `t`.
    unsafe fn is_word(&self, i: usize, t: &[u8]) -> bool {
        unsafe {
            let s = &*self.spans.add(i);
            k!(self, i) == Ident && std::slice::from_raw_parts(self.src.add(s.start as usize), (s.end - s.start) as usize) == t
        }
    }
    /// The link written for token `i`.
    #[inline(always)]
    unsafe fn linked(&self, i: usize) -> usize {
        unsafe { *self.link.add(i) as usize }
    }
    /// The role of a token that has been read.
    #[inline(always)]
    unsafe fn norm(&self, i: usize) -> u8 {
        unsafe { NORM[get!(self, i) as usize] }
    }
""",
)

# ---------------------------------------------------------------------------------------- levels
sub(
    """/// What ends with the statement in it. An `if` may have an `else`.
const PLAIN: u32 = 8;
const IF_THEN: u32 = 9;
const STOP: u32 = 10;
""",
    """/// What ends with the statement in it: a statement alone, no declaration. In a `LAX` place (behind `else` and labels) a plain function may
/// stand all the same, and behind an `if`, which may have an `else`.
const PLAIN: u32 = 8;
const LAX: u32 = 9;
const IF_THEN: u32 = 10;
/// A statement that was read on its own: the body of `do`, or anything (behind `export`).
const STOP: u32 = 11;
const STOP_FREE: u32 = 12;
/// Whether a statement that `level` holds has to be one, not a declaration.
#[inline(always)]
fn is_body(level: u32) -> bool {
    level >= PLAIN && level <= STOP
}
""",
)
sub(
    "const UNARY_LV: u32 = 33;\n",
    """const UNARY_LV: u32 = 33;
/// Above all operators, so that what comes next takes the way of rare things: a `??`, which `&&` and `||` do not mix with, and the `?.` of an
/// operand, which is nothing to assign to.
const COALESCE: u32 = 40;
const CHAIN: u32 = 41;
""",
)

# ---------------------------------------------------------------------------------------- steps
step(
    "infix_after<const LEVEL: u32>",
    """
/// The operator in front holds at least as tightly.
step!(infix_after<const LEVEL: u32>, z => {
    loop {
        let level = lv!(z.top);
        if level < LEVEL {
            break;
        }
        if unlikely(level == COALESCE) {
            if LEVEL <= c::ANDAND as u32 {
                bad!(z, z.p)
            }
            break;
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    wait!(z, LEVEL, z.p);
    same!(z)
});
/// `??`. Neither side may be an unparenthesised `&&` or `||`.
step!(coalesce, z => {
    loop {
        let level = lv!(z.top);
        if level < INFIX {
            break;
        }
        if level <= c::ANDAND as u32 {
            bad!(z, z.p)
        }
        put!(z, pos!(z.top), z.p);
        z.top = z.top.sub(1);
    }
    wait!(z, COALESCE, z.p);
    same!(z)
});
""",
)
step(
    "power",
    """
step!(power, z => {
    while lv!(z.top) == CHAIN {
        z.top = z.top.sub(1);
    }
    // Right associative, and nothing prefixed on its left
    if lv!(z.top) == UNARY_LV {
        bad!(z, z.p)
    }
    wait!(z, c::POW as u32, z.p);
    same!(z)
});
""",
)
sub(
    """        // Only legal in front of `=>`: the group is read again as parameters.
        let open = pos!(z.fp);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s()).regroup(open, z.p);
        let i = call!(z, arrow_head(open));
""",
    """        // Only legal in front of `=>`: the elements in front are parameters, the rest is read as such.
        let open = pos!(z.fp);
        settle!(z);
        shut!(z);
        if lv!(z.top) >= INFIX {
            bad!(z, z.p)
        }
        (*z.s()).known = z.p;
        let i = call!(z, arrow_head(open));
""",
)
sub(
    """    let free = lv!(z.top) < INFIX;
    let i = call!(z, primary(z.p, *z.info.add(z.p) as u8 & 0x7F, free));
""",
    """    let i = call!(z, primary(z.p, *z.info.add(z.p) as u8 & 0x7F, lv!(z.top), no_in!(z)));
""",
)
sub(
    "step!(primary, z => {\n",
    """/// Whether this is the head of a `for`, which is over at an `in`.
macro_rules! no_in { ($z:ident) => { $z.tab == tab!(T_SEQ_NO_IN) || $z.tab == tab!(T_ONE_NO_IN) }; }
step!(primary, z => {
""",
)
step(
    "optional",
    """
step!(optional, z => {
    if unlikely(!matches!(class_at!(z, z.p + 1), c::QNAME | c::LP | c::LB)) {
        bad!(z, z.p + 1)
    }
    // Whatever follows, it is not assignable. (`?.` has no link: what is written there when the entry goes matters to nobody.)
    wait!(z, CHAIN, z.p);
    next!(z, entry!(z, D + (z.c & 0x7F)))
});
""",
)
step(
    "tagged",
    """
step!(tagged, z => {
    if unlikely(lv!(z.top) == CHAIN) {
        bad!(z, z.p)
    }
    *z.role.add(z.p) = TAGGED;
    after!(z)
});
""",
)
step(
    "tagged_long",
    """
step!(tagged_long, z => {
    if unlikely(lv!(z.top) == CHAIN) {
        bad!(z, z.p)
    }
    let i = call!(z, template(z.p, TAG_HEAD));
    from_token!(z, i);
    after!(z)
});
""",
)
sub(
    """    if !matches!(class_at!(z, z.p - 1), c::ID | c::NAME | c::RP | c::RB | c::RC) {
        bad!(z, z.p)
    }
""",
    """    let last = class_at!(z, z.p - 1);
    let member = last == c::NAME || last == c::RB && class_at!(z, *z.link.add(z.p - 1) as usize) == c::LB;
    if last != c::ID && (lv!(z.top) == CHAIN || !member && call!(z, target_start(z.p)) == NONE) {
        bad!(z, z.p)
    }
""",
)
step(
    "arrow_group",
    """
/// `=>` behind something that took a step: `(a, b) =>`, `let =>`.
step!(arrow_group, z => {
    if class_at!(z, z.p - 1) == c::ID {
        go!(z, arrow_name)
    }
    if lv!(z.top) >= INFIX || class_at!(z, z.p - 1) != c::RP {
        bad!(z, z.p)
    }
    let open = *z.link.add(z.p - 1) as usize;
    if class_at!(z, open) != GROUP {
        bad!(z, z.p)
    }
    (*z.s()).known = z.p;
    let i = call!(z, arrow_head(open));
    event_at!(z, i);
    go!(z, arrow)
});
""",
)
step(
    "arrow",
    """
/// `p` is `=>`.
step!(arrow, z => {
    if (*z.s()).nl(z.p) {
        bad!(z, z.p)
    }
    let old = (*z.s()).ctx;
    if z.c as u8 == c::LC | SELF {
        (*z.s()).ctx = RETURN_CTX;
        body!(z, L_ARROW, z.p, z.p, z.p + 1, old);
        statement!(z)
    }
    if unlikely(old & (YIELD_CTX | AWAIT_CTX) != 0) {
        let i = call!(z, arrow_value(z.p, no_in!(z)));
        whole!(z, i)
    }
    wait!(z, LOW, z.p);
    same!(z)
});
""",
)
sub(
    """step!(function<const DECL: bool>, z => {
    let old = (*z.s()).ctx;
""",
    """step!(function<const DECL: bool>, z => {
    if DECL && unlikely(is_body(lv!(z.top))) && (matches!(lv!(z.top), PLAIN | STOP) || k!((*z.s()), z.p + 1) == Star) {
        bad!(z, z.p)
    }
    let old = (*z.s()).ctx;
""",
)
sub(
    """        if level < PLAIN {
            break;
        }
        if level == STOP {
            return z.p;
        }
        if level == IF_THEN && z.c as u8 == c::ELSE | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, PLAIN, z.p);
""",
    """        if level < PLAIN {
            break;
        }
        if level >= STOP {
            return z.p;
        }
        if level == IF_THEN && z.c as u8 == c::ELSE | SELF {
            *z.top.cast::<u32>().add(1) = PLAIN;
            wait!(z, LAX, z.p);
""",
)
sub(
    """step!(var, z => {
    wait!(z, PLAIN, z.p);
""",
    """step!(var, z => {
    if unlikely(is_body(lv!(z.top))) && k!((*z.s()), z.p) == KwConst {
        bad!(z, z.p)
    }
    wait!(z, PLAIN, z.p);
""",
)
sub(
    """step!(let_, z => {
    if class_at!(z, z.p + 1) == c::ID || {
""",
    """step!(let_, z => {
    if unlikely(is_body(lv!(z.top))) {
        // A name. `if (a) let` needs a line break or `;` behind it like any expression.
        if class_at!(z, z.p + 1) == c::LB {
            bad!(z, z.p)
        }
        go!(z, statement_rare)
    }
    if class_at!(z, z.p + 1) == c::ID || {
""",
)
sub(
    """    let mut i = z.p + 1;
    if class_at!(z, i) == c::ID {
        *z.role.add(i) = BIND;
        i += 1;
    } else {
        i = call!(z, binding_rare(i));
    }
""",
    """    let start = z.p + 1;
    let mut i = start + 1;
    if class_at!(z, start) == c::ID {
        *z.role.add(start) = BIND;
    } else {
        i = call!(z, binding_rare(start));
    }
""",
)
sub(
    """        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    whole!(z, i)
});
step!(return_, z => {
""",
    """        wait!(z, LOW, i);
        from_token!(z, i + 1);
        operand!(z)
    }
    if i != start + 1 {
        // A pattern without a value
        bad!(z, i)
    }
    whole!(z, i)
});
step!(return_, z => {
    if unlikely((*z.s()).ctx & RETURN_CTX == 0) {
        bad!(z, z.p)
    }
""",
)
sub(
    """    *z.role.add(z.p - 1) = LABEL;
    *z.role.add(z.p) = LABEL_COLON;
    wait!(z, PLAIN, z.p);
""",
    """    *z.role.add(z.p - 1) = LABEL;
    *z.role.add(z.p) = LABEL_COLON;
    // A label may name a function, but not where the labelled statement itself could not be one.
    let level = if matches!(lv!(z.top), PLAIN | STOP) { PLAIN } else { LAX };
    wait!(z, level, z.p);
""",
)
sub(
    """        go!(z, T_STMT[B + x as usize].0)
    }
""",
    """        go!(z, T_STMT[B + x as usize].0)
    }
    if i == LABELED {
        event_at!(z, z.p + 1);
        go!(z, label)
    }
""",
)
sub(
    "            OROR => infix::<{ c::OROR as u32 }>, ANDAND",
    "            QQ => coalesce, OROR => infix::<{ c::OROR as u32 }>, ANDAND",
)

sub(
    """        (*z.s()).known = z.p;
        let i = call!(z, arrow_head(open));
        event_at!(z, i);
        go!(z, arrow)
    }
    go!(z, comma_seq)
""",
    """        (*z.s()).known = z.p;
        let i = call!(z, arrow_head(open));
        if class_at!(z, i) != c::ARROW {
            bad!(z, i)
        }
        event_at!(z, i);
        go!(z, arrow)
    }
    go!(z, comma_seq)
""",
)
sub(
    """            let i = call!(z, arrow_head(z.p));
            event_at!(z, i);
""",
    """            let i = call!(z, arrow_head(z.p));
            if class_at!(z, i) != c::ARROW {
                bad!(z, i)
            }
            event_at!(z, i);
""",
)
sub(
    """    if class_at!($z, i) == c::TPL {
        *$z.role.add(i) = TAGGED;
""",
    """    if class_at!($z, i) == c::TPL {
        if lv!($z.top) == CHAIN {
            bad!($z, i)
        }
        *$z.role.add(i) = TAGGED;
""",
)

# ---------------------------------------------------------------------------------------- the rest
sub(
    """    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, tab!(T_SEQ)) }
    }
""",
    """    /// The same, over at an `in` if `no_in`.
    unsafe fn value(&mut self, p: usize, no_in: bool) -> usize {
        unsafe { self.expression(p, if no_in { tab!(T_ONE_NO_IN) } else { tab!(T_ONE) }) }
    }
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.expression(p, tab!(T_SEQ)) }
    }
""",
)
i = s.index("    /// `function name(params)`; returns the position of the brace.\n")
s = s[:i] + (ROOT / "tools/strict/rest1.rs").read_text() + (ROOT / "tools/strict/rest2.rs").read_text()
s = s.replace("        is!(k, NAMEISH) || k == String || k == StringCooked\n", "        IS[k as usize] & NAMEISH != 0 || k == String || k == StringCooked\n")
(ROOT / "src/ra.rs").write_text(s)
print(s.count("\n"), "lines")

# ---------------------------------------------------------------------------------------- without the machinery of the experiments
s = (ROOT / "src/ra.rs").read_text()


def cut(start, end, new=""):
    """Replaces everything from `start` up to `end` (which stays)."""
    global s
    assert s.count(start) == 1, (s.count(start), start[:100])
    i = s.index(start)
    j = s.index(end, i + len(start))
    s = s[:i] + new + s[j:]


cut("        new_salt();\n        make_slots();\n", "        self.err = NO;\n")
cut("            if WEAVING {\n                self.weave_start();\n            }\n", "            let mut first = 0;\n")
cut("            if WEAVING {\n                self.weave_end();\n            }\n", "            if self.covers != 0 {\n")
cut("    /// Experiment (variant `w`)", "    /// Classes of all tokens, names behind a dot recognised")
cut("struct Weave {\n", "/// One step of the parser. Steps do not return")
cut("/// For experiments: copies of this source", "macro_rules! go { ")
s = s.replace(
    "macro_rules! go { ",
    """use crate::simd::{likely, unlikely};
macro_rules! tab { ($t:ident) => { $t.as_ptr() }; }
macro_rules! entry { ($z:ident, $i:expr) => { *$z.tab.add($i) }; }
macro_rules! go { """,
    1,
)
sub("    $z.q = chain!($z.q + chain!(*w.add(1) as usize, 5), 6);\n    $z.c = chain!(*w as usize, 5);\n", "    $z.q += *w.add(1) as usize;\n    $z.c = *w as usize;\n")
sub("    let f = hold_back!(f);\n    flush!($z.p);\n", "")
sub("    $z.q = chain!(i - 1 + chain!(*w.add(1) as usize, 5), 6);\n    $z.c = chain!(*w as usize, 5);\n", "    $z.q = i - 1 + *w.add(1) as usize;\n    $z.c = *w as usize;\n")
sub("    weave!(z);\n", "")
for w in ["VARIANT", "weave", "WEAV", "chain!", "flush", "SLOT", "hold_back", "slow_condition"]:
    assert w not in s, w
(ROOT / "src/ra.rs").write_text(s)
print(s.count("\n"), "lines without the experiments")
