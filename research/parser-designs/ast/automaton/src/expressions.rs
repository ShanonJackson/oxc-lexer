//! Operators, calls, members, literals of arrays and objects, templates.
//!
//! An operand is complete when the token behind it comes, and it is found at `val` of the last token it has. The step for that event writes it to `hole`, the
//! place that waits for it. An operator with something on its left then takes the expression there and puts its own node in its place; its right side is
//! the next hole. No operator waits for its end: that is the end of its last child, and `settle` fills it in when the function is complete.
use crate::events::*;
use crate::machine::*;
use crate::nodes::*;
use crate::tables::*;
use ast_common::raw::Val;
use core::arch::x86_64::_bzhi_u64;
use lanes::lean::Nodes;
use lanes::roles::*;

/// Where the expression is that an operator of level `$level` takes as its left side: the outermost one whose operator holds at least as tightly, or the
/// last operand.
macro_rules! left_side { ($z:ident, $level:expr) => {{
    let level = $level as usize;
    let open = $z.pending >> level;
    if open != 0 { *(&raw const frame!($z).slots).cast::<*mut u8>().add(level + open.trailing_zeros() as usize) } else { $z.hole }
}}; }
/// At `$at` stands an operator that is right associative, or a prefix: the outermost one of this level counts.
macro_rules! tight { ($z:ident, $level:expr, $at:expr) => {{
    let at = $at;
    if $z.pending >> $level & 1 == 0 {
        frame!($z).slots[$level] = at;
    }
    $z.pending |= 1 << $level;
}}; }

step!(
/// `a + b`, `a && b`
binary(z) {
    let then = ahead!(z, z.tab);
    let o = INFIX[kind!(z, z.i) as usize];
    if unlikely(o & RARE != 0) {
        go!(z, binary_rare)
    }
    operand!(z);
    let level = o & 15;
    let at = left_side!(z, level);
    let n = alloc!(z, 48);
    set_start(n, start(node_at(at)));
    set_id(n, id(z.i, 2), o >> 16);
    copy16(n.add(16), at);
    put_new(at, (o >> 8) as u8, n);
    *(&raw mut frame!(z).slots).cast::<*mut u8>().add(level as usize) = at;
    z.pending = _bzhi_u64(z.pending, level) | 1 << level;
    z.hole = n.add(32);
    ends_with!(z, n, 40);
    next!(z, then)
});
step!(
/// `a ** b`, `a in b`, `#a in b`
binary_rare(z) {
    let then = ahead!(z, z.tab);
    let x = operand!(z);
    let o = INFIX[kind!(z, z.i) as usize];
    let level = o & 15;
    let i = z.i;
    if level == 14 {
        // `a ** b ** c`: what stands on the left is the last operand alone, or `++b`.
        let at = if z.pending >> PREFIXED & 1 != 0 { frame!(z).slots[PREFIXED] } else { z.hole };
        z.pending &= !(1 << PREFIXED);
        let n = alloc!(z, 48);
        set_start(n, start(node_at(at)));
        set_id(n, id(i, 2), o >> 16);
        copy16(n.add(16), at);
        put_new(at, BINARY, n);
        tight!(z, 14, at);
        z.hole = n.add(32);
        ends_with!(z, n, 40);
        next!(z, then)
    }
    let private = x.tag() == IDENTIFIER && kind!(z, i - 1) | 16 == kinds::PrivateIdentEscaped;
    let at = left_side!(z, level);
    let n = alloc!(z, 64);
    set_start(n, start(node_at(at)));
    if private {
        set_id(n, id(i, 2), 0);
        copy32(n.add(16), x.node());
        put_new(at, PRIVATE_IN, n);
        z.hole = n.add(48);
        ends_with!(z, n, 56);
    } else {
        set_id(n, id(i, 2), o >> 16);
        copy16(n.add(16), at);
        put_new(at, BINARY, n);
        z.hole = n.add(32);
        ends_with!(z, n, 40);
    }
    frame!(z).slots[level as usize] = at;
    z.pending = _bzhi_u64(z.pending, level) | 1 << level;
    next!(z, then)
});

/// An assignment to `$x`, whose target is `$left`.
macro_rules! assignment { ($z:ident, $x:expr, $left:expr) => {{
    let then = ahead!($z, $z.tab);
    let n = alloc!($z, 48);
    set_start(n, $x.start());
    set_id(n, id($z.i, 2), OPERATOR[kind!($z, $z.i) as usize] as u32);
    put(n.add(16), $left);
    put_new($z.hole, ASSIGNMENT, n);
    $z.hole = n.add(32);
    $z.pending &= SEQUENCE;
    ends_with!($z, n, 40);
    next!($z, then)
}}; }
/// An expression as the target of an assignment, except for parentheses: names are variant 0.
#[inline(always)]
pub fn target(x: Val) -> Val {
    if x.tag() == IDENTIFIER { x.with_tag(0) } else { x }
}
/// What is in the parentheses.
#[inline(always)]
pub unsafe fn strip(mut x: Val) -> Val {
    while x.tag() == PARENTHESIZED {
        x = Val::read(x.node().add(16));
    }
    x
}
step!(assign(z) {
    let x = x!(z);
    if unlikely(x.tag() == PARENTHESIZED) {
        go!(z, assign_to_group)
    }
    assignment!(z, x, target(x))
});
step!(#[cold]
/// `(a) = b`
assign_to_group(z) {
    let x = x!(z);
    assignment!(z, x, target(strip(x)))
});

step!(
/// The `?` of `a ? b : c`
question(z) {
    let then = ahead!(z, z.tab);
    operand!(z);
    let open = z.pending & !SEQUENCE;
    let at = if open != 0 { *(&raw const frame!(z).slots).cast::<*mut u8>().add(open.trailing_zeros() as usize) } else { z.hole };
    let n = alloc!(z, 64);
    set_start(n, start(node_at(at)));
    set_id(n, id(z.i, 2), 0);
    copy16(n.add(16), at);
    put_new(at, CONDITIONAL, n);
    set8(n.add(56), frame!(z).conds as u64);
    frame!(z).conds = n;
    z.hole = n.add(32);
    z.pending &= SEQUENCE;
    ends_with!(z, n, 56);
    next!(z, then)
});
step!(
/// The `:` of `a ? b : c`
otherwise(z) {
    let then = ahead!(z, z.tab);
    operand!(z);
    let n = frame!(z).conds;
    frame!(z).conds = node_at(n.add(48));
    z.hole = n.add(48);
    z.pending &= SEQUENCE;
    next!(z, then)
});

/// Room for this many elements at first.
const COMMAS: usize = 4;
/// An entry of `ends` cannot reach more than twice as many.
const REACH: usize = 1 << 14;
step!(
/// `a, b`. What the comma is in is the statement or, with `BRACKET`, the bracket at hand, `AT` bytes into its node. The elements lie behind the node of the
/// sequence. If there is no room for one more, the sequence moves.
comma<const BRACKET: bool, const AT: usize>(z) {
    operand!(z);
    if z.pending & SEQUENCE == 0 {
        frame!(z).root = if BRACKET { frame!(z).node } else { frame!(z).stmt }.add(AT);
        go!(z, first_comma)
    }
    go!(z, next_comma)
});
step!(
/// `a, b` in a template
comma_in_template(z) {
    operand!(z);
    if z.pending & SEQUENCE == 0 {
        frame!(z).root = z.top.sub(32);
        go!(z, first_comma)
    }
    go!(z, next_comma)
});
step!(first_comma(z) {
    let then = ahead!(z, z.tab);
    let root = frame!(z).root;
    let n = alloc!(z, 40 + 16 * COMMAS);
    set_start(n, start(node_at(root)));
    set_id(n, id(z.i, 2), 0);
    copy16(n.add(40), root);
    put_new(root, SEQUENCE_EXPRESSION, n);
    set8(n.add(16), n.add(40) as u64);
    set8(n.add(24), 2 | (COMMAS as u64) << 32);
    set8(n.add(32), cx!(z).arena);
    z.hole = n.add(56);
    z.pending = SEQUENCE;
    ends_with!(z, n, 64);
    next!(z, then)
});
step!(next_comma(z) {
    let then = ahead!(z, z.tab);
    let n = node_at(frame!(z).root);
    let words = *n.add(24).cast::<u64>();
    let len = words as u32 as usize;
    if unlikely(len == (words >> 32) as usize) {
        go!(z, more_commas)
    }
    *n.add(24).cast::<u32>() = len as u32 + 1;
    z.hole = n.add(40 + 16 * len);
    z.pending = SEQUENCE;
    if len < REACH {
        ends_with!(z, n, 48 + 16 * len);
    }
    next!(z, then)
});
step!(#[cold]
more_commas(z) {
    let from = node_at(frame!(z).root);
    let len = *from.add(24).cast::<u32>() as usize;
    if len == REACH {
        let ast = &rest!(z).ast;
        let behind = ast.find(z.i + 1, ast.frame(z.i + 1), 1);
        set_end(from, end_of!(z, behind - 1));
    }
    room!(z, 40 + 32 * len, more_commas);
    let n = alloc!(z, 40 + 32 * len);
    std::ptr::copy_nonoverlapping(from, n, 40 + 16 * len);
    set8(n.add(16), n.add(40) as u64);
    set8(n.add(24), len as u64 | (2 * len as u64) << 32);
    set8(frame!(z).root.add(8), n as u64);
    go!(z, next_comma)
});

step!(
/// `-a`, `typeof a`
unary(z) {
    let then = ahead!(z, z.tab);
    let at = z.hole;
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), OPERATOR[kind!(z, z.i) as usize] as u32);
    put_new(at, UNARY_EXPRESSION, n);
    tight!(z, 14, at);
    z.hole = n.add(16);
    ends_with!(z, n, 24);
    next!(z, then)
});
step!(await_(z) {
    let then = ahead!(z, z.tab);
    let at = z.hole;
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    put_new(at, AWAIT_EXPRESSION, n);
    tight!(z, 14, at);
    z.hole = n.add(16);
    ends_with!(z, n, 24);
    next!(z, then)
});
step!(
/// `yield`, `yield a`, `yield* a`
yield_(z) {
    let i = z.i;
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, i));
    set_id(n, id(i, 2), (role!(z, i + 1) == YIELD_STAR) as u32);
    put_new(z.hole, YIELD_EXPRESSION, n);
    z.pending &= SEQUENCE;
    if rest!(z).ast.level(i + 1) <= 2 {
        // Nothing follows. It is complete, and what stands in front of the next event has nowhere to go.
        *n.add(16).cast::<u64>() = NONE_EXPRESSION as u64;
        set_end(n, end_of!(z, i));
        val!(z, i) = Val::new(0, n);
        z.hole = scratch!(z);
    } else {
        z.hole = n.add(16);
        ends_with!(z, n, 24);
    }
    next!(z)
});
step!(
/// `++a`
prefix(z) {
    let then = ahead!(z, z.tab);
    let (i, at) = (z.i, z.hole);
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, i));
    set_id(n, id(i, 2), OPERATOR[kind!(z, i) as usize] as u32 | 1 << 8);
    put_new(at, UPDATE, n);
    tight!(z, PREFIXED, at);
    z.hole = n.add(16);
    ends_with!(z, n, 24);
    // Members have the same number as targets, a name alone has not.
    if !matches!(kind!(z, i + 2), kinds::Dot | kinds::LBracket | kinds::LParen) {
        val!(z, i + 1) = target(val!(z, i + 1));
    }
    next!(z, then)
});
step!(
/// `a++`
postfix(z) {
    let then = ahead!(z, z.tab);
    let (i, x) = (z.i, x!(z));
    let n = alloc!(z, 32);
    set8(n, x.start() as u64 | (end_of!(z, i) as u64) << 32);
    set_id(n, id(i, 2), OPERATOR[kind!(z, i) as usize] as u32);
    put(n.add(16), target(strip(x)));
    val!(z, i) = Val::new(UPDATE, n);
    next!(z, then)
});

step!(group(z) {
    let then = ahead!(z, GROUP_TABLE.as_ptr());
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    push!(z, n, GROUP_TABLE);
    z.hole = n.add(16);
    next!(z, then)
});
step!(group_close(z) {
    let then = ahead!(z, frame!(z).tab);
    operand!(z);
    let n = frame!(z).node;
    set_end(n, end_of!(z, z.i));
    val!(z, z.i) = Val::new(PARENTHESIZED, n);
    // A function in parentheses is probably called at once.
    let tag = *n.add(16);
    if tag == ARROW_FUNCTION {
        *node_at(n.add(16)).add(58) = 1;
    } else if tag == FUNCTION_EXPRESSION {
        *node_at(n.add(16)).add(93) = 1;
    }
    pop!(z);
    next!(z, then)
});

/// `a(`, `a?.(`
macro_rules! call { ($z:ident, $x:expr, $optional:literal) => {{
    let then = ahead!($z, ARGUMENTS.as_ptr());
    let x = $x;
    let n = alloc!($z, 64);
    set_start(n, x.start());
    set_id(n, id($z.i, 2), $optional);
    put(n.add(16), x);
    set8(n.add(32), 0);
    push!($z, n, ARGUMENTS);
    frame!($z).base = $z.top;
    element!($z);
    next!($z, then)
}}; }
step!(call(z) { call!(z, x!(z), 0) });
step!(optional_call(z) { call!(z, val!(z, z.i - 2), 1) });
/// `$bytes` of elements on the stack, without the place that has been made for one that did not come
macro_rules! elements { ($z:ident, $x:expr) => { listed!($z) - if nothing!($z, $x) { 16 } else { 0 } }; }
step!(
/// The `)` of a call, or of `new a()`
arguments_close<const TAG: u8>(z) {
    let then = ahead!(z, frame!(z).tab);
    let x = operand!(z);
    let n = frame!(z).node;
    let bytes = elements!(z, x);
    let base = frame!(z).base;
    list!(z, n.add(40), base, bytes, arguments_close::<TAG>);
    set_end(n, end_of!(z, z.i));
    val!(z, z.i) = Val::new(TAG, n);
    z.top = base;
    pop!(z);
    next!(z, then)
});
step!(arguments_separator(z) {
    let then = ahead!(z, z.tab);
    operand!(z);
    element!(z);
    next!(z, then)
});
step!(
/// `new a`. The arguments may not come at all, and it takes the place of an operator then.
new(z) {
    let i = z.i;
    // Nearly always a name or `a.b` stands behind it.
    let mut end = i + 2;
    while role!(z, end) == DOT {
        end += 2;
    }
    if role!(z, end) == NEWARGS || {
        end = rest!(z).ast.new_end(i) - 1;
        role!(z, end) == CLOSE && role!(z, rest!(z).ast.open(end)) == NEWARGS
    } {
        frame!(z).new = i;
        next!(z)
    }
    let at = z.hole;
    let n = alloc!(z, 64);
    set_start(n, start_of!(z, i));
    set_id(n, id(i, 2), 0);
    set8(n.add(32), 0);
    empty!(z, n.add(40));
    put_new(at, NEW_EXPRESSION, n);
    // For `/* @__PURE__ */`
    val!(z, i) = Val::new(0, n);
    tight!(z, PREFIXED, at);
    z.hole = n.add(16);
    ends_with!(z, n, 24);
    next!(z)
});
step!(new_arguments(z) {
    let then = ahead!(z, NEW_ARGUMENTS.as_ptr());
    let x = x!(z);
    let n = alloc!(z, 64);
    set_start(n, start_of!(z, frame!(z).new));
    set_id(n, id(z.i, 2), 0);
    put(n.add(16), x);
    set8(n.add(32), 0);
    push!(z, n, NEW_ARGUMENTS);
    frame!(z).base = z.top;
    element!(z);
    next!(z, then)
});
step!(
/// `import(a)`: takes the bracket as well.
import_call(z) {
    let i = z.i;
    let n = alloc!(z, 48);
    set_start(n, start_of!(z, i));
    set_id(n, id(i, 2), NO_PHASE as u32);
    *n.add(32).cast::<u64>() = NONE_EXPRESSION as u64;
    push!(z, n, IMPORT_ARGUMENTS);
    z.hole = n.add(16);
    skip!(z, behind_bracket!(z), IMPORT_ARGUMENTS.as_ptr(), IMPORT_OPEN);
    next!(z)
});
step!(import_open(z) {
    z.tab = IMPORT_ARGUMENTS.as_ptr();
    next!(z)
});
step!(import_separator(z) {
    operand!(z);
    // Behind the second one nothing follows.
    let options = frame!(z).node.add(32);
    z.hole = if *options == NONE_EXPRESSION { options } else { scratch!(z) };
    z.pending = 0;
    next!(z)
});
step!(import_close(z) {
    let x = x!(z);
    if !nothing!(z, x) {
        put(z.hole, x);
    }
    let n = frame!(z).node;
    set_end(n, end_of!(z, z.i));
    val!(z, z.i) = Val::new(IMPORT_EXPRESSION, n);
    pop!(z);
    next!(z)
});

/// `a[`, `a?.[`
macro_rules! index { ($z:ident, $x:expr, $optional:literal) => {{
    let then = ahead!($z, INDEX_TABLE.as_ptr());
    let x = $x;
    let n = alloc!($z, 48);
    set_start(n, x.start());
    set_id(n, id($z.i, 2), $optional);
    put(n.add(16), x);
    push!($z, n, INDEX_TABLE);
    $z.hole = n.add(32);
    next!($z, then)
}}; }
step!(index(z) { index!(z, x!(z), 0) });
step!(optional_index(z) { index!(z, val!(z, z.i - 2), 1) });
step!(index_close(z) {
    let then = ahead!(z, frame!(z).tab);
    operand!(z);
    let n = frame!(z).node;
    set_end(n, end_of!(z, z.i));
    val!(z, z.i) = Val::new(COMPUTED_MEMBER, n);
    pop!(z);
    next!(z, then)
});

/// The members from token `$j` on, which are complete but for the first object, start where that does.
macro_rules! members { ($z:ident, $j:expr, $x:expr) => {{
    let (mut j, x): (usize, Val) = ($j, $x);
    put(val!($z, j).node().add(16), x);
    let start = x.start();
    loop {
        *val!($z, j).node().cast::<u32>() = start;
        // The leaf pass itself gets it right from here on.
        if !matches!(role!($z, j + 1), DOT | QDOT) || role!($z, j + 2) != NAME || j + 2 >= rest!($z).made() {
            break;
        }
        j += 2;
    }
}}; }
step!(
/// `.b` behind something that is no leaf. The leaf pass has made the member, but without its object.
member(z) {
    let then = ahead!(z, z.tab);
    members!(z, z.i + 1, x!(z));
    next!(z, then)
});
step!(
/// `new.target`, `import.meta`
meta(z) {
    let i = z.i;
    let n = alloc!(z, 16);
    set8(n, start_of!(z, i) as u64 | (end_of!(z, i + 2) as u64) << 32);
    set_id(n, id(i, 2), 0);
    let x = Val::new(if kind!(z, i) == kinds::KwNew { NEW_TARGET } else { IMPORT_META }, n);
    val!(z, i + 2) = x;
    if matches!(role!(z, i + 3), DOT | QDOT) && role!(z, i + 4) == NAME && i + 4 < rest!(z).made() {
        members!(z, i + 4, x);
    }
    next!(z)
});
step!(
/// The end of `a?.b.c`
chain_end(z) {
    let then = ahead!(z, z.tab);
    let x = x!(z);
    let n = alloc!(z, 32);
    set8(n, x.start() as u64 | (end_of!(z, z.i - 1) as u64) << 32);
    set_id(n, id(z.i - 1, 2), 0);
    put(n.add(16), if x.tag() == CALL_EXPRESSION { x.with_tag(CHAIN_CALL) } else { x });
    val!(z, z.i - 1) = Val::new(CHAIN, n);
    next!(z, then)
});

/// `[`, of an array or of an array pattern
macro_rules! open_array { ($z:ident, $size:literal, $table:expr) => {{
    let n = alloc!($z, $size);
    set_start(n, start_of!($z, $z.i));
    set_id(n, id($z.i, 2), 0);
    push!($z, n, $table);
    frame!($z).base = $z.top;
    element!($z);
    n
}}; }
pub(crate) use open_array;
/// A comma where an element should be
macro_rules! elision { ($z:ident) => {{
    let n = alloc!($z, 16);
    set8(n, *$z.spans.add($z.i));
    set_id(n, id($z.i, 2), 0);
    put_new($z.hole, NO_ELEMENT, n);
}}; }
pub(crate) use elision;
step!(array(z) {
    let then = ahead!(z, ARRAY_TABLE.as_ptr());
    open_array!(z, 40, ARRAY_TABLE);
    next!(z, then)
});
step!(array_separator(z) {
    let then = ahead!(z, z.tab);
    let x = operand!(z);
    if unlikely(nothing!(z, x)) {
        elision!(z);
    }
    element!(z);
    next!(z, then)
});
step!(array_close(z) {
    let then = ahead!(z, frame!(z).tab);
    let x = operand!(z);
    let n = frame!(z).node;
    let bytes = elements!(z, x);
    let base = frame!(z).base;
    list!(z, n.add(16), base, bytes, array_close);
    set_end(n, end_of!(z, z.i));
    val!(z, z.i) = Val::new(ARRAY_EXPRESSION, n);
    z.top = base;
    pop!(z);
    next!(z, then)
});
step!(
/// `...a` in arguments and arrays
spread(z) {
    let then = ahead!(z, z.tab);
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    put_new(z.hole, SPREAD_ELEMENT, n);
    z.hole = n.add(16);
    ends_with!(z, n, 24);
    next!(z, then)
});

/// One more property of an object
macro_rules! property { ($z:ident, $tag:expr, $n:expr) => {{
    put_new($z.top, $tag, $n);
    $z.top = $z.top.add(16);
}}; }
pub(crate) use property;
step!(object(z) {
    let then = ahead!(z, OBJECT_TABLE.as_ptr());
    let n = alloc!(z, 40);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    push!(z, n, OBJECT_TABLE);
    frame!(z).base = z.top;
    z.hole = scratch!(z);
    next!(z, then)
});
step!(
/// `a:`
property_value(z) {
    let then = ahead!(z, z.tab);
    let x = x!(z);
    let key = KEYS[x.tag() as usize];
    if unlikely(key == 0) {
        go!(z, property_rare)
    }
    let p = alloc!(z, 48);
    set_start(p, x.start());
    set_id(p, id(z.i, 2), 0);
    put(p.add(16), x.with_tag(key));
    property!(z, PROPERTY, p);
    z.hole = p.add(32);
    next!(z, then)
});
step!(#[cold]
/// `[a]:`, `if:`
property_rare(z) {
    let x = x!(z);
    if x.tag() != COMPUTED_KEY {
        rest!(z).again = Some(F(property_value));
        go!(z, word)
    }
    let p = x.node();
    set_id(p, id(z.i, 2), 0);
    property!(z, PROPERTY, p);
    z.hole = p.add(32);
    next!(z)
});
step!(#[cold]
/// The token in front of the event is a reserved word but stands for a name.
word(z) {
    let mut t = z;
    crate::modules::name_of_word(&mut t, z.i - 1);
    z = t;
    let f = rest!(z).again.unwrap();
    go!(z, (f.0))
});
step!(
/// `a` in `{ a }`: the key is a copy of the value.
shorthand(z) {
    let then = ahead!(z, z.tab);
    let i = z.i;
    let x = val!(z, i);
    let p = alloc!(z, 48 + 32);
    let key = p.add(48);
    copy32(key, x.node());
    *key.add(8).cast::<u32>() = id(i, 1);
    set8(p, *z.spans.add(i));
    set_id(p, id(i, 2), 1);
    put_new(p.add(16), NAME_KEY, key);
    property!(z, PROPERTY, p);
    z.hole = p.add(32);
    next!(z, then)
});
step!(object_spread(z) {
    let then = ahead!(z, z.tab);
    let n = alloc!(z, 32);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    property!(z, PROPERTY_SPREAD, n);
    z.hole = n.add(16);
    next!(z, then)
});
step!(object_separator(z) {
    let then = ahead!(z, z.tab);
    operand!(z);
    set_end(node_at(z.top.sub(16)), end_of!(z, z.i - 1));
    z.hole = scratch!(z);
    z.pending = 0;
    next!(z, then)
});
step!(object_close(z) {
    let then = ahead!(z, frame!(z).tab);
    let x = operand!(z);
    let n = frame!(z).node;
    // Behind `{` or a comma no property ends.
    let last = if nothing!(z, x) { scratch!(z) } else { node_at(z.top.sub(16)) };
    set_end(last, end_of!(z, z.i - 1));
    let base = frame!(z).base;
    let bytes = listed!(z);
    list!(z, n.add(16), base, bytes, object_close);
    set_end(n, end_of!(z, z.i));
    val!(z, z.i) = Val::new(OBJECT_EXPRESSION, n);
    z.top = base;
    pop!(z);
    next!(z, then)
});
/// The first token of the member whose key begins with token `$k`: in front of the key may stand `static`, `async`, `*`, `get` and `set`, whose roles are found
/// nowhere else.
macro_rules! first_token { ($z:ident, $k:expr) => {{
    let mut k: usize = $k;
    while matches!(role!($z, k - 1), STATIC | ASYNC | METHOD_STAR | GET | SET) {
        k -= 1;
    }
    k
}}; }
pub(crate) use first_token;
step!(
/// `[` of a computed key in an object
computed_key(z) {
    let i = z.i;
    let first = first_token!(z, i);
    frame!(z).token = first;
    let p = alloc!(z, 48);
    set_start(p, start_of!(z, first));
    push!(z, p, KEY_TABLE);
    z.hole = p.add(16);
    next!(z)
});
step!(key_close(z) {
    let then = ahead!(z, frame!(z).tab);
    operand!(z);
    val!(z, z.i) = Val::new(COMPUTED_KEY, frame!(z).node);
    pop!(z);
    next!(z, then)
});

/// The expressions and parts of a template lie side by side on the stack until its end is reached.
macro_rules! part { ($z:ident) => {{
    let part = val!($z, $z.i).node();
    $z.hole = $z.top;
    set8($z.top.add(16), part as u64);
    $z.top = $z.top.add(32);
    $z.pending = 0;
}}; }
step!(template(z) {
    let n = alloc!(z, 64);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    push!(z, n, TEMPLATE_TABLE);
    frame!(z).base = z.top;
    part!(z);
    next!(z)
});
step!(
/// a`b${
tagged_template(z) {
    let (i, x) = (z.i, x!(z));
    let n = alloc!(z, 104);
    set_start(n, x.start());
    set_id(n, id(i, 1), 0);
    put(n.add(16), x);
    set8(n.add(32), 0);
    set_start(n.add(40), start_of!(z, i));
    set_id(n.add(40), id(i, 2), 0);
    push!(z, n.add(40), TAGGED_TABLE);
    frame!(z).base = z.top;
    part!(z);
    next!(z)
});
step!(template_middle(z) {
    let then = ahead!(z, z.tab);
    operand!(z);
    part!(z);
    next!(z, then)
});
step!(template_close<const TAGGED: bool>(z) {
    operand!(z);
    let n = frame!(z).node;
    let base = frame!(z).base;
    let count = listed!(z) / 32;
    room!(z, 64 * count + 80, template_close::<TAGGED>);
    let expressions = alloc!(z, 16 * count);
    let parts = alloc!(z, 48 * count + 48);
    let mut k = 0;
    while k < count {
        copy16(expressions.add(16 * k), base.add(32 * k));
        let part = *base.add(32 * k + 16).cast::<*const u8>();
        copy32(parts.add(48 * k), part);
        copy16(parts.add(48 * k + 32), part.add(32));
        k += 1;
    }
    let part = val!(z, z.i).node();
    copy32(parts.add(48 * k), part);
    copy16(parts.add(48 * k + 32), part.add(32));
    vector(n.add(16), parts, count + 1, cx!(z).arena);
    vector(n.add(40), expressions, count, cx!(z).arena);
    let end = end_of!(z, z.i);
    set_end(n, end);
    if TAGGED {
        set_end(n.sub(40), end);
        val!(z, z.i) = Val::new(TAGGED_TEMPLATE, n.sub(40));
    } else {
        val!(z, z.i) = Val::new(TEMPLATE, n);
    }
    z.top = base;
    pop!(z);
    next!(z)
});
step!(
/// a`b`
tagged(z) {
    let then = ahead!(z, z.tab);
    let (i, x) = (z.i, x!(z));
    let n = alloc!(z, 104);
    set8(n, x.start() as u64 | (end_of!(z, i) as u64) << 32);
    set_id(n, id(i, 2), 0);
    put(n.add(16), x);
    set8(n.add(32), 0);
    let quasi = val!(z, i).node();
    copy32(n.add(40), quasi);
    copy32(n.add(72), quasi.add(32));
    val!(z, i) = Val::new(TAGGED_TEMPLATE, n);
    next!(z, then)
});
