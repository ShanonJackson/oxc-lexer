//! Functions, their parameters and bodies, and classes.
//!
//! The nodes of a function, of its parameters and of its body are made at once and lie behind each other. One frame serves for the parameters and then for the
//! body.
use crate::events::*;
use crate::expressions::{first_token, property, target, word};
use crate::machine::*;
use crate::nodes::*;
use crate::tables::*;
use ast_common::raw::Val;
use lanes::roles::*;

/// Where the parameters and the body lie behind the function, and all of it.
const PARAMETERS: usize = 96;
const BODY: usize = PARAMETERS + 48;
const FUNCTION: usize = BODY + 64;
/// The parameters behind an arrow function.
const ARROW: usize = 64;
/// The parameters of `a => b` have one element.
const PARAMETER: usize = 72;
/// The body behind a class.
const CLASS: usize = 144;

/// Whether the function whose first token without modifiers is `$i` is asynchronous. In front of the first token there are kinds, but no roles.
macro_rules! is_async { ($z:ident, $i:expr) => {{
    let i: usize = $i;
    kind!($z, i.wrapping_sub(1)) == kinds::KwAsync && role!($z, i - 1) == ASYNC
}}; }
/// The name at token `$i` or none goes to `$to`.
macro_rules! name_or_none { ($z:ident, $to:expr, $i:expr, $named:expr) => {
    copy32($to, if $named { val!($z, $i).node() } else { (&raw const cx!($z).blank.name).cast() })
}; }
/// The fields of a function whose parameters open with token `$open`, all but start, id and name.
macro_rules! function { ($z:ident, $n:expr, $open:expr, $parameters:expr, $kind:expr, $is_async:expr, $generator:expr) => {{
    let (n, open): (*mut u8, usize) = ($n, $open);
    zero16(n.add(48));
    set8(n.add(64), n.add(PARAMETERS) as u64);
    set8(n.add(72), 0);
    set8(n.add(80), n.add(BODY) as u64);
    set8(n.add(88), $kind | ($generator as u64) << 8 | ($is_async as u64) << 16);
    let p = n.add(PARAMETERS);
    set_start(p, start_of!($z, open));
    set_id(p, id(open, 2), $parameters);
    set8(p.add(40), 0);
}}; }
/// What the frame of a function holds besides what every bracket has.
macro_rules! enter { ($z:ident, $owner:expr, $list:expr, $home:expr) => {{
    let f = $z.fp;
    (*f).owner = $owner;
    (*f).base = $z.top;
    (*f).list = $list.as_ptr();
    (*f).home = $home.as_ptr();
    (*f).ends = cx!($z).ends;
}}; }
/// Function `$owner` interrupts the expression at hand.
macro_rules! enter_inside { ($z:ident, $node:expr, $owner:expr, $list:expr, $home:expr, $result:expr) => {{
    push!($z, $node, $home);
    frame!($z).result = $result;
    enter!($z, $owner, $list, $home);
}}; }

step!(function_declaration(z) {
    let ev = behind_bracket!(z);
    let then = ahead!(z, FUNCTION_PARAMETERS.as_ptr(), ev);
    let i = z.i;
    let n = frame!(z).stmt;
    alloc!(z, FUNCTION - 32);
    put_new(frame!(z).slot, FUNCTION_DECLARATION, n);
    set_id_scope(n, id(i, 2));
    let generator = role!(z, i + 1) == FN_STAR;
    let name = i + 1 + generator as usize;
    let named = role!(z, name) == BIND;
    name_or_none!(z, n.add(16), name, named);
    function!(z, n, name + named as usize, FORMAL, IS_DECLARATION, is_async!(z, i), generator);
    // For `/* @__NO_SIDE_EFFECTS__ */`
    val!(z, i) = Val::new(0, n);
    z.fp = z.fp.add(1);
    frame!(z).node = n.add(PARAMETERS);
    enter!(z, n, STATEMENT_BODY, FUNCTION_PARAMETERS);
    z.pending = 0;
    skip!(z, ev, FUNCTION_PARAMETERS.as_ptr(), PARAMETERS_OPEN);
    next!(z, then)
});
step!(function_expression(z) {
    let ev = behind_bracket!(z);
    let then = ahead!(z, FUNCTION_PARAMETERS.as_ptr(), ev);
    let i = z.i;
    let n = alloc!(z, FUNCTION);
    let is_async = is_async!(z, i);
    set_start(n, start_of!(z, i - is_async as usize));
    set_id_scope(n, id(i, 2));
    let generator = role!(z, i + 1) == FN_STAR;
    let name = i + 1 + generator as usize;
    let named = role!(z, name) == BIND;
    name_or_none!(z, n.add(16), name, named);
    function!(z, n, name + named as usize, FORMAL, IS_EXPRESSION, is_async, generator);
    val!(z, i) = Val::new(0, n);
    enter_inside!(z, n.add(PARAMETERS), n, EXPRESSION_BODY, FUNCTION_PARAMETERS, Val::new(FUNCTION_EXPRESSION, n));
    skip!(z, ev, FUNCTION_PARAMETERS.as_ptr(), PARAMETERS_OPEN);
    next!(z, then)
});
step!(parameters_open(z) {
    z.tab = frame!(z).home;
    next!(z)
});

macro_rules! alloc_top { ($z:ident, $size:expr) => {{
    let p = $z.top;
    $z.top = p.add($size);
    p
}}; }
/// Parameter `$x`, which ends in front of the event.
macro_rules! parameter { ($z:ident, $x:expr) => {{
    let x = $x;
    let p = alloc_top!($z, PARAMETER);
    set8(p, x.start() as u64 | (end_of!($z, $z.i - 1) as u64) << 32);
    set_id(p, id($z.i - 1, 3), PLAIN_PARAMETER);
    copy32(p.add(16), (&raw const cx!($z).empty).cast());
    put(p.add(40), target(x));
    zero16(p.add(56));
}}; }
step!(parameters_separator(z) {
    let then = ahead!(z, z.tab);
    parameter!(z, x!(z));
    next!(z, then)
});
step!(
/// `a = ..`: the value lies in a box of its own.
parameter_default(z) {
    let then = ahead!(z, PARAMETER_VALUE.as_ptr());
    parameter!(z, x!(z));
    let value = alloc!(z, 16);
    set8(z.top.sub(8), value as u64);
    z.hole = value;
    z.pending = 0;
    z.tab = PARAMETER_VALUE.as_ptr();
    next!(z, then)
});
step!(parameter_value_separator(z) {
    let then = ahead!(z, frame!(z).home);
    operand!(z);
    set_end(z.top.sub(PARAMETER), end_of!(z, z.i - 1));
    z.tab = frame!(z).home;
    next!(z, then)
});
step!(parameter_value_close(z) {
    operand!(z);
    set_end(z.top.sub(PARAMETER), end_of!(z, z.i - 1));
    z.tab = frame!(z).home;
    as_if!(z, DONE)
});
step!(parameters_rest(z) {
    let i = z.i;
    let r = alloc!(z, 80);
    let start = start_of!(z, i);
    set_start(r, start);
    set_id(r, id(i, 2), 0);
    empty!(z, r.add(16));
    set_start(r.add(40), start);
    set_id(r.add(40), id(i, 3), 0);
    set8(r.add(72), 0);
    set8(frame!(z).node.add(40), r as u64);
    z.hole = r.add(56);
    z.tab = PARAMETER_REST.as_ptr();
    next!(z)
});
step!(parameters_rest_close(z) {
    put(z.hole, target(x!(z)));
    let r = *frame!(z).node.add(40).cast::<*mut u8>();
    let end = end_of!(z, z.i - 1);
    set_end(r, end);
    set_end(r.add(40), end);
    z.tab = frame!(z).home;
    as_if!(z, DONE)
});
/// The body that opens with token `$i`
macro_rules! body { ($z:ident, $b:expr, $i:expr) => {{
    let (b, i): (*mut u8, usize) = ($b, $i);
    set_start(b, start_of!($z, i));
    set_id(b, id(i, 2), 0);
    empty!($z, b.add(16));
    frame!($z).token = i + 1;
}}; }
step!(
/// The `)` of the parameters, behind one without a default value if `MORE`. The body follows.
function_parameters_close<const MORE: bool>(z) {
    let ev = behind_bracket!(z);
    let then = ahead!(z, frame!(z).list, ev);
    let x = x!(z);
    if MORE && !nothing!(z, x) {
        parameter!(z, x);
    }
    let i = z.i;
    let p = frame!(z).node;
    let base = frame!(z).base;
    let bytes = listed!(z);
    records!(z, p.add(16), base, bytes, 72, function_parameters_close::<false>);
    set_end(p, end_of!(z, i));
    let b = p.add(BODY - PARAMETERS);
    frame!(z).node = b;
    body!(z, b, i + 1);
    z.top = base.add(16);
    begin!(z, base, i + 2);
    skip!(z, ev, z.tab, BODY_OPEN);
    next!(z, then)
});
step!(
/// The same after a new window has begun: a statement has to be the last thing in memory.
body_open(z) {
    begin!(z, frame!(z).slot, z.i + 1);
    next!(z)
});

/// All fields of an arrow function that are known in front of the arrow, except for the body
macro_rules! arrow_function { ($z:ident, $n:expr, $start:expr, $is_async:expr) => {{
    let n: *mut u8 = $n;
    set_start(n, $start);
    set8(n.add(16), 0);
    set8(n.add(24), n.add(ARROW) as u64);
    set8(n.add(32), 0);
    set8(n.add(56), $is_async as u64);
}}; }
step!(
/// `(` in front of an arrow function. Its node is made here, because of its start.
arrow_parameters(z) {
    let then = ahead!(z, ARROW_PARAMETERS.as_ptr());
    let i = z.i;
    let is_async = is_async!(z, i);
    let n = alloc!(z, ARROW + 48);
    arrow_function!(z, n, start_of!(z, i - is_async as usize), is_async);
    let p = n.add(ARROW);
    set_start(p, start_of!(z, i));
    set_id(p, id(i, 2), ARROW_FORMAL);
    set8(p.add(40), 0);
    push!(z, p, ARROW_PARAMETERS);
    frame!(z).base = z.top;
    frame!(z).home = ARROW_PARAMETERS.as_ptr();
    next!(z, then)
});
step!(arrow_parameters_close<const MORE: bool>(z) {
    let then = ahead!(z, frame!(z).tab);
    let x = x!(z);
    if MORE && !nothing!(z, x) {
        parameter!(z, x);
    }
    let p = frame!(z).node;
    let base = frame!(z).base;
    let bytes = listed!(z);
    records!(z, p.add(16), base, bytes, 72, arrow_parameters_close::<false>);
    set_end(p, end_of!(z, z.i));
    val!(z, z.i) = Val::new(0, p.sub(ARROW));
    z.top = base;
    pop!(z);
    next!(z, then)
});
step!(
/// `=>`. If the body is in braces, its bracket becomes the operand behind the arrow.
arrow(z) {
    let then = ahead!(z, z.tab);
    let i = z.i;
    let x = x!(z);
    let mut n = x.node();
    if role!(z, i - 1) == BIND {
        // `a => ..`
        let is_async = is_async!(z, i - 1);
        n = alloc!(z, ARROW + 48 + PARAMETER);
        arrow_function!(z, n, start_of!(z, i - 1 - is_async as usize), is_async);
        let (p, a) = (n.add(ARROW), n.add(ARROW + 48));
        let span = *z.spans.add(i - 1);
        set8(p, span);
        set_id(p, id(i, 3), ARROW_FORMAL);
        vector(p.add(16), a, 1, cx!(z).arena);
        set8(p.add(40), 0);
        set8(a, span);
        set_id(a, id(i - 1, 3), PLAIN_PARAMETER);
        copy32(a.add(16), (&raw const cx!(z).empty).cast());
        put(a.add(40), target(x));
        zero16(a.add(56));
    }
    set_id_scope(n, id(i, 2));
    val!(z, i) = Val::new(0, n);
    put_new(z.hole, ARROW_FUNCTION, n);
    z.hole = n.add(40);
    z.pending &= SEQUENCE;
    ends_with!(z, n, 48);
    next!(z, then)
});
step!(arrow_body(z) {
    let then = ahead!(z, EXPRESSION_BODY.as_ptr());
    let i = z.i;
    let b = alloc!(z, 64);
    enter_inside!(z, b, b, EXPRESSION_BODY, EXPRESSION_BODY, Val::new(ARROW_BODY, b));
    body!(z, b, i);
    next_statement!(z, i + 1, then)
});

/// The end of a statement that is an expression without a `;` behind it, if there is one. The value is how many bytes the list of statements takes.
macro_rules! last_statement { ($z:ident) => {{
    let x = operand!($z);
    let n = frame!($z).stmt;
    set_end_and_id(n, end_of!($z, $z.i - 1), id($z.i, 1));
    put_new(frame!($z).slot, EXPRESSION_STATEMENT, n);
    let none = nothing!($z, x);
    if none {
        $z.top = $z.top.sub(16);
        $z.bump = n;
    }
    listed!($z)
}}; }
pub(crate) use last_statement;

/// What a function body belongs to.
pub const DECLARED: u8 = 0;
pub const EXPRESSED: u8 = 1;
/// The node of the method lies in the list in front of the statements.
pub const METHOD: u8 = 2;
step!(
/// The `}` of a function, behind an expression without `;` if `MORE`.
body_close<const OF: u8, const MORE: bool>(z) {
    let then = ahead!(z, if OF == DECLARED { (*z.fp.sub(1)).list } else { frame!(z).tab });
    let bytes = if MORE { last_statement!(z) } else { listed!(z) };
    let i = z.i;
    let base = frame!(z).base;
    let b = frame!(z).node;
    if unlikely(kind!(z, frame!(z).token) == kinds::String) {
        go!(z, body_directives::<OF>)
    }
    list!(z, b.add(40), base, bytes, body_close::<OF, false>);
    let end = end_of!(z, i);
    set_end(b, end);
    set_end(frame!(z).owner, end);
    settle!(z, frame!(z).ends);
    z.top = base;
    if OF == DECLARED {
        z.fp = z.fp.sub(1);
        next_statement!(z, i + 1, then)
    }
    if OF == METHOD {
        set_end(node_at(base.sub(16)), end);
    }
    val!(z, i) = frame!(z).result;
    pop!(z);
    next!(z, then)
});
step!(#[cold]
/// The body begins with a string.
body_directives<const OF: u8>(z) {
    let mut t = z;
    crate::statements::directives(&mut t, frame!(z).node.add(16));
    z = t;
    // Nothing more to look for.
    frame!(z).token -= 1;
    go!(z, body_close::<OF, false>)
});

/// What stands in front of a key
#[derive(Default)]
struct Modifiers {
    /// 0, or 1 for `get` and 2 for `set`
    kind: u32,
    is_static: bool,
    is_async: bool,
    generator: bool,
}
macro_rules! modifiers { ($z:ident, $first:expr) => {{
    let mut k: usize = $first;
    let mut m = Modifiers::default();
    loop {
        match role!($z, k) {
            STATIC => m.is_static = true,
            ASYNC => m.is_async = true,
            METHOD_STAR => m.generator = true,
            GET => m.kind = 1,
            SET => m.kind = 2,
            _ => break,
        }
        k += 1;
    }
    m
}}; }
/// The function of a method begins with its parameters.
macro_rules! method_function { ($z:ident, $i:expr, $modifiers:expr) => {{
    let i: usize = $i;
    let n = alloc!($z, FUNCTION);
    set_start(n, start_of!($z, i));
    set_id_scope(n, id(i, 3));
    name_or_none!($z, n.add(16), i, false);
    function!($z, n, i, UNIQUE, IS_EXPRESSION, $modifiers.is_async, $modifiers.generator);
    n
}}; }
/// Where a method or field begins, in which `$x` is the key in front of the event, and its key.
macro_rules! member_key { ($z:ident, $x:expr, $step:expr) => {{
    let x: Val = $x;
    let mut key = KEYS[x.tag() as usize];
    if unlikely(key == 0) {
        rest!($z).again = Some(F($step));
        go!($z, word)
    }
    if kind!($z, $z.i - 1) | 16 == kinds::PrivateIdentEscaped {
        key = PRIVATE_KEY;
    }
    x.with_tag(key)
}}; }
/// Whether key `$x`, a leaf, is `constructor`, as a name or as a string.
macro_rules! is_constructor { ($x:expr) => {{
    let n = $x.node();
    // The text lies at the same place in both.
    $x.tag() != PRIVATE_KEY && *n.add(24).cast::<u32>() == 11 && *(*n.add(16).cast::<*const [u8; 11]>()) == *b"constructor"
}}; }

step!(
/// `(` behind a key in an object
object_method(z) {
    let then = ahead!(z, FUNCTION_PARAMETERS.as_ptr());
    let (i, x) = (z.i, x!(z));
    let (p, first);
    if x.tag() == COMPUTED_KEY {
        p = x.node();
        first = frame!(z).token;
    } else {
        let key = member_key!(z, x, object_method);
        p = alloc!(z, 40);
        first = first_token!(z, i - 1);
        put(p.add(16), key);
    }
    let modifiers = modifiers!(z, first);
    let n = method_function!(z, i, modifiers);
    set_start(p, start_of!(z, first));
    set_id(p, id(i - 1, 2), modifiers.kind);
    set8(p.add(32), n as u64);
    property!(z, PROPERTY_METHOD, p);
    // The method is no operand, only something that is not nothing.
    z.hole = scratch!(z);
    enter_inside!(z, n.add(PARAMETERS), n, METHOD_BODY, FUNCTION_PARAMETERS, Val::new(0, p));
    next!(z, then)
});

/// All fields of a class but its start.
macro_rules! class { ($z:ident, $n:expr, $kind:expr) => {{
    let (n, i): (*mut u8, usize) = ($n, $z.i);
    set_id_scope(n, id(i, 2));
    empty!($z, n.add(16));
    let named = role!($z, i + 1) == BIND;
    name_or_none!($z, n.add(40), i + 1, named);
    set8(n.add(72), 0);
    // This writes the first word of the next field, too.
    copy32(n.add(80), (&raw const cx!($z).blank.heritage).cast());
    empty!($z, n.add(104));
    set8(n.add(128), n.add(CLASS) as u64);
    set8(n.add(136), $kind);
    frame!($z).owner = n;
    frame!($z).token = (role!($z, i + 1 + named as usize) == EXTENDS) as usize;
}}; }
step!(class_declaration(z) {
    let n = frame!(z).stmt;
    alloc!(z, CLASS + 40 - 32);
    put_new(frame!(z).slot, CLASS_DECLARATION, n);
    z.fp = z.fp.add(1);
    frame!(z).node = n.add(CLASS);
    class!(z, n, IS_DECLARATION);
    frame!(z).home = DECLARED_CLASS.as_ptr();
    z.tab = CLASS_HEAD.as_ptr();
    z.pending = 0;
    next!(z)
});
step!(class_expression(z) {
    let n = alloc!(z, CLASS + 40);
    set_start(n, start_of!(z, z.i));
    push!(z, n.add(CLASS), CLASS_HEAD);
    class!(z, n, IS_EXPRESSION);
    frame!(z).home = EXPRESSED_CLASS.as_ptr();
    next!(z)
});
step!(class_body(z) {
    let then = ahead!(z, frame!(z).home);
    let n = frame!(z).owner;
    if frame!(z).token != 0 {
        put(n.add(80), x!(z));
        set8(n.add(96), 0);
    }
    let b = n.add(CLASS);
    set_start(b, start_of!(z, z.i));
    set_id(b, id(z.i, 2), 0);
    frame!(z).base = z.top;
    z.tab = frame!(z).home;
    next!(z, then)
});
/// Whether a key stands in front of the event, where only a field without a value can end.
macro_rules! is_field { ($z:ident) => { role!($z, $z.i - 1) == KEY || x!($z).tag() == COMPUTED_KEY }; }
step!(class_close<const DECLARATION: bool, const MORE: bool>(z) {
    let then = ahead!(z, if DECLARATION { (*z.fp.sub(1)).list } else { frame!(z).tab });
    if MORE && is_field!(z) {
        rest!(z).again = Some(F(class_close::<DECLARATION, false>));
        go!(z, last_field)
    }
    let i = z.i;
    let n = frame!(z).owner;
    let base = frame!(z).base;
    let bytes = listed!(z);
    list!(z, n.add(CLASS + 16), base, bytes, class_close::<DECLARATION, false>);
    let end = end_of!(z, i);
    set_end(n, end);
    set_end(n.add(CLASS), end);
    z.top = base;
    if DECLARATION {
        z.fp = z.fp.sub(1);
        next_statement!(z, i + 1, then)
    }
    val!(z, i) = Val::new(CLASS_EXPRESSION, n);
    pop!(z);
    next!(z, then)
});

step!(
/// `(` behind a key in a class
class_method(z) {
    let then = ahead!(z, FUNCTION_PARAMETERS.as_ptr());
    let (i, x) = (z.i, x!(z));
    let (m, first);
    let mut constructor = false;
    if x.tag() == COMPUTED_KEY {
        m = x.node();
        first = frame!(z).token;
    } else {
        let key = member_key!(z, x, class_method);
        m = alloc!(z, 72);
        first = first_token!(z, i - 1);
        put(m.add(40), key);
        constructor = first == i - 1 && is_constructor!(key);
    }
    let modifiers = modifiers!(z, first);
    let n = method_function!(z, i, modifiers);
    set_start(m, start_of!(z, first));
    set_id(m, id(i - 1, 2), if constructor { 0 } else { modifiers.kind + 1 } << 8 | (modifiers.is_static as u32) << 16);
    empty!(z, m.add(16));
    set8(m.add(56), n as u64);
    set8(m.add(64), (NO_ACCESS as u64) << 8);
    property!(z, MEMBER_METHOD, m);
    enter_inside!(z, n.add(PARAMETERS), n, METHOD_BODY, FUNCTION_PARAMETERS, Val::new(0, m));
    next!(z, then)
});
/// The node of a field with key `$x` in front of the event
macro_rules! field { ($z:ident, $x:expr, $step:expr) => {{
    let x: Val = $x;
    let (p, first);
    if x.tag() == COMPUTED_KEY {
        p = x.node();
        first = frame!($z).token;
    } else {
        let key = member_key!($z, x, $step);
        p = alloc!($z, 88);
        first = first_token!($z, $z.i - 1);
        put(p.add(40), key);
    }
    set_start(p, start_of!($z, first));
    set_id(p, id($z.i - 1, 2), (role!($z, first) == STATIC) as u32 * (1 << 8));
    empty!($z, p.add(16));
    set8(p.add(56), 0);
    set8(p.add(80), (NO_ACCESS as u64) << 24);
    property!($z, MEMBER_PROPERTY, p);
    p
}}; }
step!(
/// `a = ..` in a class
field_value(z) {
    let then = ahead!(z, FIELD_VALUE.as_ptr());
    let p = field!(z, x!(z), field_value);
    z.hole = p.add(64);
    z.pending = 0;
    z.tab = FIELD_VALUE.as_ptr();
    next!(z, then)
});
step!(field_value_semicolon(z) {
    let then = ahead!(z, frame!(z).home);
    operand!(z);
    set_end(node_at(z.top.sub(16)), end_of!(z, z.i));
    z.tab = frame!(z).home;
    next!(z, then)
});
step!(field_value_end(z) {
    let then = ahead!(z, frame!(z).home);
    operand!(z);
    set_end(node_at(z.top.sub(16)), end_of!(z, z.i - 1));
    z.tab = frame!(z).home;
    next!(z, then)
});
step!(field_value_close(z) {
    operand!(z);
    set_end(node_at(z.top.sub(16)), end_of!(z, z.i - 1));
    z.tab = frame!(z).home;
    as_if!(z, DONE)
});
step!(
/// `a;` in a class
field_semicolon(z) {
    let then = ahead!(z, z.tab);
    let p = field!(z, x!(z), field_semicolon);
    *p.add(64).cast::<u64>() = NONE_EXPRESSION as u64;
    set_end(p, end_of!(z, z.i));
    next!(z, then)
});
step!(
/// `a` at the end of a line
field_end(z) {
    let then = ahead!(z, z.tab);
    let p = field!(z, x!(z), field_end);
    *p.add(64).cast::<u64>() = NONE_EXPRESSION as u64;
    set_end(p, end_of!(z, z.i - 1));
    next!(z, then)
});
step!(
/// `a }`
last_field(z) {
    let after = rest!(z).again.unwrap();
    if x!(z).tag() != COMPUTED_KEY && KEYS[x!(z).tag() as usize] == 0 {
        let mut t = z;
        crate::modules::name_of_word(&mut t, z.i - 1);
        z = t;
    }
    let p = field!(z, x!(z), last_field);
    *p.add(64).cast::<u64>() = NONE_EXPRESSION as u64;
    set_end(p, end_of!(z, z.i - 1));
    go!(z, (after.0))
});
step!(
/// `[` of a computed key in a class. The room is enough for a field, and the key of a method lies at the same place.
class_key(z) {
    let i = z.i;
    frame!(z).token = first_token!(z, i);
    let p = alloc!(z, 88);
    push!(z, p, KEY_TABLE);
    z.hole = p.add(40);
    next!(z)
});
step!(static_block(z) {
    let then = ahead!(z, STATIC_STATEMENTS.as_ptr());
    let i = z.i;
    let n = alloc!(z, 40);
    set_start(n, start_of!(z, i - 1));
    set_id_scope(n, id(i, 2));
    property!(z, MEMBER_BLOCK, n);
    push!(z, n, STATIC_STATEMENTS);
    frame!(z).base = z.top;
    frame!(z).list = STATIC_STATEMENTS.as_ptr();
    next_statement!(z, i + 1, then)
});
step!(static_block_close<const MORE: bool>(z) {
    let then = ahead!(z, frame!(z).tab);
    let bytes = if MORE { last_statement!(z) } else { listed!(z) };
    let n = frame!(z).node;
    let base = frame!(z).base;
    list!(z, n.add(16), base, bytes, static_block_close::<false>);
    set_end(n, end_of!(z, z.i));
    z.top = base;
    pop!(z);
    next!(z, then)
});
