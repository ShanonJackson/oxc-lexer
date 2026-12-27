//! Patterns: `[a, b = 1, ...c]` and `{ a, b: c = 1, ...d }` in declarations and parameters, and the same as targets of assignments (`TARGET`), whose nodes
//! have other names but nearly the same shapes.
//!
//! What stands in front of an event is an element or, in the tables whose name ends with `VALUE`, a default value.
use crate::events::*;
use crate::expressions::{array, elision, property, strip, target, word};
use crate::machine::*;
use crate::nodes::*;
use crate::tables::*;
use ast_common::raw::Val;
use joined::roles::*;

/// An expression as an element of a pattern. Only in an assignment there may be parentheses around it.
#[inline(always)]
unsafe fn element_of<const TARGET: bool>(x: Val) -> Val {
    target(if TARGET { strip(x) } else { x })
}
/// The operand in front of the event goes where it belongs, as an element or as a value.
macro_rules! part { ($z:ident, $target:expr, $value:expr) => {{
    let x = x!($z);
    put($z.hole, if $value { x } else { element_of::<$target>(x) });
    if $value {
        $z.tab = frame!($z).home;
    }
    x
}}; }

step!(array_pattern<const TARGET: bool>(z) {
    let table = if TARGET { ARRAY_TARGET_TABLE.as_ptr() } else { ARRAY_PATTERN_TABLE.as_ptr() };
    let n = array!(z, 48, ARRAY_PATTERN_TABLE);
    set8(n.add(40), 0);
    z.tab = table;
    frame!(z).home = table;
    next!(z)
});
step!(array_pattern_separator<const TARGET: bool, const VALUE: bool>(z) {
    let x = part!(z, TARGET, VALUE);
    if unlikely(nothing!(z, x)) {
        elision!(z);
    }
    element!(z);
    next!(z)
});
step!(array_pattern_close<const TARGET: bool, const VALUE: bool>(z) {
    let x = part!(z, TARGET, VALUE);
    if nothing!(z, x) {
        z.top = z.top.sub(16);
    }
    go!(z, array_pattern_done::<TARGET>)
});
step!(array_pattern_done<const TARGET: bool>(z) {
    let n = frame!(z).node;
    let base = frame!(z).base;
    let bytes = listed!(z);
    list!(z, n.add(16), base, bytes, array_pattern_done::<TARGET>);
    set_end(n, end_of!(z, z.i));
    *z.val.add(z.i) = Val::new(if TARGET { ARRAY_TARGET } else { ARRAY_PATTERN }, n);
    z.top = base;
    pop!(z);
    next!(z)
});

step!(
/// `=` behind an element: both kinds of node have the same shape.
default_value<const TARGET: bool>(z) {
    let x = x!(z);
    if TARGET && role!(z, z.i - 1) == SHORT {
        // `{ a = 1 }` has room for it in the property.
        z.hole = node_at(z.top.sub(16)).add(48);
    } else {
        let n = alloc!(z, 48);
        set_start(n, x.start());
        set_id(n, id(z.i, 2), 0);
        put(n.add(16), element_of::<TARGET>(x));
        put_new(z.hole, if TARGET { DEFAULT_TARGET } else { DEFAULT_PATTERN }, n);
        z.hole = n.add(32);
        ends_with!(z, n, 40);
    }
    // The table with the same name for values lies behind it.
    z.tab = frame!(z).home.add(256);
    next!(z)
});
step!(
/// `...a` at the end. The node of the pattern has a field for it.
rest_element(z) {
    let r = alloc!(z, 32);
    set_start(r, start_of!(z, z.i));
    set_id(r, id(z.i, 2), 0);
    set8(frame!(z).node.add(40), r as u64);
    z.hole = r.add(16);
    // In front of it stands no element, neither in the list of an array nor in that of an object.
    z.tab = frame!(z).home.add(512);
    next!(z)
});
step!(rest_close<const TARGET: bool, const ARRAY: bool>(z) {
    put(z.hole, element_of::<TARGET>(x!(z)));
    set_end(*frame!(z).node.add(40).cast::<*mut u8>(), end_of!(z, z.i - 1));
    if ARRAY {
        z.top = z.top.sub(16);
        go!(z, array_pattern_done::<TARGET>)
    }
    go!(z, object_pattern_done::<TARGET>)
});

/// The properties of a binding pattern lie in the list themselves.
const PROPERTY: usize = 48;
step!(object_pattern<const TARGET: bool>(z) {
    let table = if TARGET { OBJECT_TARGET_TABLE.as_ptr() } else { OBJECT_PATTERN_TABLE.as_ptr() };
    let n = alloc!(z, 48);
    set_start(n, start_of!(z, z.i));
    set_id(n, id(z.i, 2), 0);
    set8(n.add(40), 0);
    push!(z, n, OBJECT_PATTERN_TABLE);
    z.tab = table;
    frame!(z).home = table;
    frame!(z).base = z.top;
    z.hole = scratch!(z);
    next!(z)
});
/// The property that ends in front of the event
macro_rules! last_property { ($z:ident, $target:expr) => { if $target { node_at($z.top.sub(16)) } else { $z.top.sub(PROPERTY) } }; }
step!(object_pattern_separator<const TARGET: bool, const VALUE: bool>(z) {
    part!(z, TARGET, VALUE);
    set_end(last_property!(z, TARGET), end_of!(z, z.i - 1));
    z.hole = scratch!(z);
    z.pending = 0;
    next!(z)
});
step!(object_pattern_close<const TARGET: bool, const VALUE: bool>(z) {
    let x = part!(z, TARGET, VALUE);
    if !nothing!(z, x) {
        set_end(last_property!(z, TARGET), end_of!(z, z.i - 1));
    }
    go!(z, object_pattern_done::<TARGET>)
});
step!(object_pattern_done<const TARGET: bool>(z) {
    let n = frame!(z).node;
    let base = frame!(z).base;
    let bytes = listed!(z);
    if TARGET {
        list!(z, n.add(16), base, bytes, object_pattern_done::<TARGET>);
    } else {
        records!(z, n.add(16), base, bytes, 48, object_pattern_done::<TARGET>);
    }
    set_end(n, end_of!(z, z.i));
    *z.val.add(z.i) = Val::new(if TARGET { OBJECT_TARGET } else { OBJECT_PATTERN }, n);
    z.top = base;
    pop!(z);
    next!(z)
});
step!(
/// `a:`
pattern_property<const TARGET: bool>(z) {
    let x = x!(z);
    let key = KEYS[x.tag() as usize];
    let p;
    if TARGET {
        if x.tag() == COMPUTED_KEY {
            p = x.node();
        } else {
            if key == 0 {
                rest!(z).again = Some(F(pattern_property::<TARGET>));
                go!(z, word)
            }
            p = alloc!(z, 48);
            put(p.add(16), x.with_tag(key));
            set_start(p, x.start());
        }
        property!(z, TARGET_PROPERTY, p);
    } else if x.tag() == COMPUTED_KEY {
        // It lies in the list already.
        p = x.node();
    } else {
        if key == 0 {
            rest!(z).again = Some(F(pattern_property::<TARGET>));
            go!(z, word)
        }
        p = z.top;
        z.top = p.add(PROPERTY);
        put(p.add(16), x.with_tag(key));
        set_start(p, x.start());
    }
    set_id(p, id(z.i, 2), 0);
    z.hole = p.add(32);
    next!(z)
});
step!(
/// `[` of a computed key
pattern_key<const TARGET: bool>(z) {
    let p;
    if TARGET {
        p = alloc!(z, 48);
    } else {
        p = z.top;
        z.top = p.add(PROPERTY);
    }
    set_start(p, start_of!(z, z.i));
    push!(z, p, KEY_TABLE);
    z.hole = p.add(16);
    next!(z)
});
step!(
/// `a` in `{ a }`: the key is a copy of the value.
pattern_shorthand(z) {
    let i = z.i;
    let x = *z.val.add(i);
    let key = alloc!(z, 32);
    copy32(key, x.node());
    *key.add(8).cast::<u32>() = id(i, 1);
    let p = z.top;
    z.top = p.add(PROPERTY);
    set8(p, *z.spans.add(i));
    set_id(p, id(i, 2), 1);
    put_new(p.add(16), NAME_KEY, key);
    z.hole = p.add(32);
    next!(z)
});
step!(
/// The same in an assignment, where the name itself is a part of the node.
target_shorthand(z) {
    let i = z.i;
    let x = *z.val.add(i);
    let p = alloc!(z, 64);
    set8(p, *z.spans.add(i));
    set_id(p, id(i, 2), 0);
    copy32(p.add(16), x.node());
    *p.add(48).cast::<u64>() = NONE_EXPRESSION as u64;
    property!(z, TARGET_SHORT, p);
    // Nothing is left to be done for the name when the next event comes.
    z.hole = scratch!(z);
    next!(z)
});
