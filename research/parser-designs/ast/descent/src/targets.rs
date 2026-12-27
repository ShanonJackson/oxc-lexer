//! What has been read as an expression and turns out to be the target of an assignment or a parameter.
//!
//! The nodes on both sides look so much alike that most of the work is to change the number of a variant: an assignment has the layout of a target or binding
//! with a default value, a spread element that of a rest element, a name stays a name, and a property of an object literal is one of a pattern. New nodes are
//! needed for the patterns themselves, which have a field more than the literals.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{Val, vector};
use ast_common::tag;
use oxc_ast::ast::*;

const PROPERTY_KIND: u8 = tag!(ObjectPropertyKind::ObjectProperty);
const SPREAD_KIND: u8 = tag!(ObjectPropertyKind::SpreadProperty);
const SHORT_TARGET: u8 = tag!(AssignmentTargetProperty::AssignmentTargetPropertyIdentifier);
const LONG_TARGET: u8 = tag!(AssignmentTargetProperty::AssignmentTargetPropertyProperty);

/// The operand of a wrapper that means nothing at run time: parentheses, `a as b`, `<b>a`, `a!`.
unsafe fn unwrap(mut v: Val) -> Val {
    loop {
        v = match v.tag() {
            PAREN | AS | SATISFIES | NON_NULL | INSTANTIATION => Val::read(v.node().add(16)),
            ASSERTION => Val::read(v.node().add(32)),
            _ => return v,
        }
    }
}
/// The token that a node has its id from. Some nodes of the leaf pass have the complement of the number.
pub(crate) unsafe fn token(v: Val) -> usize {
    let id = *v.node().add(8).cast::<u32>();
    (id.min(!id) as usize).saturating_sub(4) / 4
}
/// Whether this is `a = b` and not `a += b`.
unsafe fn is_plain(v: Val) -> bool {
    v.tag() == ASSIGNMENT && *v.node().add(12) == 0
}

impl<const LEAVES: bool> Parser<'_, '_, LEAVES> {
    /// An expression as what stands in front of `=`: an `AssignmentTarget`.
    #[inline(always)]
    pub unsafe fn target(&mut self, v: Val) -> Val {
        match v.tag() {
            NAME => v.with_tag(BOUND),
            COMPUTED | STATIC | PRIVATE => v,
            _ => self.other_target(v, true),
        }
    }
    /// The same in front of `+=`, and the operand of `++`: no pattern.
    #[inline(always)]
    pub(crate) unsafe fn simple_target(&mut self, v: Val) -> Val {
        match v.tag() {
            NAME => v.with_tag(BOUND),
            COMPUTED | STATIC | PRIVATE => v,
            _ => self.other_target(v, false),
        }
    }
    #[inline(never)]
    unsafe fn other_target(&mut self, v: Val, pattern: bool) -> Val {
        if self.failed() {
            return v;
        }
        let same = matches!(unwrap(v).tag(), NAME | COMPUTED | STATIC | PRIVATE);
        match v.tag() {
            ARRAY if pattern => self.array_target(v),
            OBJECT if pattern => self.object_target(v),
            // `(a) = 1` but not `([a]) = 1`
            PAREN => {
                let inner = Val::read(v.node().add(16));
                self.simple_target(inner)
            }
            AS if same => v.with_tag(tag!(SimpleAssignmentTarget::TSAsExpression)),
            SATISFIES if same => v.with_tag(tag!(SimpleAssignmentTarget::TSSatisfiesExpression)),
            NON_NULL if same => v.with_tag(tag!(SimpleAssignmentTarget::TSNonNullExpression)),
            ASSERTION if same => v.with_tag(tag!(SimpleAssignmentTarget::TSTypeAssertion)),
            _ => {
                self.fail(token(v));
                v
            }
        }
    }
    /// A target with or without a default value.
    unsafe fn element_target(&mut self, v: Val) -> Val {
        if is_plain(v) { v.with_tag(DEFAULT_TARGET) } else { self.target(v) }
    }

    unsafe fn array_target(&mut self, v: Val) -> Val {
        let (node, rest) = self.pattern(v);
        let (items, len) = items(node.add(16));
        for i in 0..len {
            let place = items.add(16 * i);
            let element = Val::read(place);
            match element.tag() {
                HOLE => {}
                SPREAD => {
                    self.fail(token(element));
                    break;
                }
                _ => self.element_target(element).write(place),
            }
        }
        if !rest.is_null() {
            let target = self.target(Val::read(rest.add(16)));
            target.write(rest.add(16));
        }
        Val::new(ARRAY_TARGET, node)
    }
    unsafe fn object_target(&mut self, v: Val) -> Val {
        let (node, rest) = self.pattern(v);
        let (items, len) = items(node.add(16));
        for i in 0..len {
            let place = items.add(16 * i);
            let property = Val::read(place);
            if property.tag() != PROPERTY_KIND {
                self.fail(token(property));
                break;
            }
            let from = property.node();
            let value = Val::read(from.add(32));
            if *from.add(12) == 0 {
                self.element_target(value).write(from.add(32));
                property.with_tag(LONG_TARGET).write(place);
                continue;
            }
            // `{ a }`, `{ a = b }`
            let to = self.take(64);
            copy(from, to, 2);
            if value.tag() == ASSIGNMENT {
                self.covers -= 1;
                copy(Val::read(value.node().add(16)).node(), to.add(16), 4);
                copy(value.node().add(32), to.add(48), 2);
            } else {
                copy(value.node(), to.add(16), 4);
                Val(NONE_EXPRESSION as u64).write(to.add(48));
            }
            Val::new(SHORT_TARGET, to).write(place);
        }
        if !rest.is_null() {
            let target = self.simple_target(Val::read(rest.add(16)));
            target.write(rest.add(16));
        }
        Val::new(OBJECT_TARGET, node)
    }

    /// The node of a pattern with the elements of the literal `v`, and the spread element at the end, which is not among them any more.
    unsafe fn pattern(&mut self, v: Val) -> (*mut u8, *mut u8) {
        let node = self.take(48);
        copy(v.node(), node, 5);
        let (items, len) = items(node.add(16));
        let mut rest = std::ptr::null_mut();
        if len > 0 {
            let last = Val::read(items.add(16 * (len - 1)));
            if last.tag() == if v.tag() == ARRAY { SPREAD } else { SPREAD_KIND } {
                if *v.node().add(12) != 0 {
                    // `[...a,] = b`
                    self.fail(token(last));
                }
                rest = last.node();
                // Its place is no room to grow into: an object pattern gets a list of its own, which has none.
                vector(node.add(16), items, len - 1, self.arena);
            }
        }
        *node.cast::<*mut u8>().add(5) = rest;
        (node, rest)
    }

    // ---- parameters of arrow functions

    /// An expression as a `BindingPattern`.
    pub(crate) unsafe fn binding_of(&mut self, v: Val) -> Val {
        if v.tag() == NAME {
            return v.with_tag(BOUND);
        }
        if self.failed() {
            return self.nothing();
        }
        match v.tag() {
            ARRAY => {
                let (node, rest) = self.pattern(v);
                let (items, len) = items(node.add(16));
                for i in 0..len {
                    let place = items.add(16 * i);
                    let element = Val::read(place);
                    if element.tag() != HOLE {
                        self.binding_of(element).write(place);
                    }
                }
                if !rest.is_null() {
                    self.rest_of(rest, true);
                }
                Val::new(ARRAY_PATTERN, node)
            }
            OBJECT => {
                let (node, rest) = self.pattern(v);
                let (items, len) = items(node.add(16));
                // Properties of patterns lie in the list itself.
                let to = self.take(48 * len);
                *node.cast::<*mut u8>().add(2) = to;
                for i in 0..len {
                    let property = Val::read(items.add(16 * i));
                    if property.tag() != PROPERTY_KIND {
                        self.fail(token(property));
                        break;
                    }
                    let place = to.add(48 * i);
                    copy(property.node(), place, 6);
                    let value = Val::read(place.add(32));
                    self.covers -= (*place.add(12) != 0 && value.tag() == ASSIGNMENT) as usize;
                    self.binding_of(value).write(place.add(32));
                }
                if !rest.is_null() {
                    self.rest_of(rest, false);
                }
                Val::new(OBJECT_PATTERN, node)
            }
            ASSIGNMENT if is_plain(v) => {
                let left = Val::read(v.node().add(16));
                if left.start() != v.start() {
                    // `(a) = 1`
                    self.fail(token(v));
                }
                self.binding_of_target(left, true).write(v.node().add(16));
                v.with_tag(DEFAULT_PATTERN)
            }
            _ => {
                self.fail(token(v));
                self.nothing()
            }
        }
    }
    /// `...a` at the end of a pattern, in one of an object only with a name.
    unsafe fn rest_of(&mut self, rest: *mut u8, any: bool) {
        let v = Val::read(rest.add(16));
        if !(v.tag() == NAME || any && matches!(v.tag(), ARRAY | OBJECT)) {
            self.fail(token(v));
        }
        self.binding_of(v).write(rest.add(16));
    }
    /// The target of an assignment as a `BindingPattern`, if it is one of a parameter: `([a] = b) => c`. `outside` says that the caller has made sure that it
    /// is not in parentheses, which a target does not show.
    unsafe fn binding_of_target(&mut self, v: Val, outside: bool) -> Val {
        if self.failed() {
            return self.nothing();
        }
        match v.tag() {
            // Whatever stands in front of a name in a pattern, it is no parenthesis.
            BOUND if outside || self.k(token(v).wrapping_sub(1)) != LParen => v,
            ARRAY_TARGET => {
                let node = v.node();
                let (items, len) = items(node.add(16));
                for i in 0..len {
                    let place = items.add(16 * i);
                    let element = Val::read(place);
                    if element.tag() != HOLE {
                        self.binding_of_element(element).write(place);
                    }
                }
                let rest = *node.cast::<*mut u8>().add(5);
                if !rest.is_null() {
                    self.binding_of_target(Val::read(rest.add(16)), false).write(rest.add(16));
                }
                Val::new(ARRAY_PATTERN, node)
            }
            OBJECT_TARGET => {
                let node = v.node();
                let (items, len) = items(node.add(16));
                let to = self.take(48 * len);
                *node.cast::<*mut u8>().add(2) = to;
                for i in 0..len {
                    let property = Val::read(items.add(16 * i));
                    let (from, place) = (property.node(), to.add(48 * i));
                    if property.tag() == LONG_TARGET {
                        copy(from, place, 6);
                        *place.cast::<u32>().add(3) = 0;
                        self.binding_of_element(Val::read(from.add(32))).write(place.add(32));
                        continue;
                    }
                    copy(from, place, 2);
                    *place.cast::<u32>().add(3) = 1;
                    // The name needs a second node again.
                    let name = self.take(32);
                    copy(from.add(16), name, 4);
                    let first = *name.cast::<u32>().add(2) & !3;
                    *name.cast::<u32>().add(2) = first;
                    *from.add(24).cast::<u32>() = first + 1;
                    Val::new(KEY_NAME, name).write(place.add(16));
                    let mut value = Val::new(BOUND, from.add(16));
                    let default = Val::read(from.add(48));
                    if default.tag() != NONE_EXPRESSION {
                        let p = token(value);
                        let pattern = self.take(48);
                        copy(from, pattern, 1);
                        *pattern.cast::<u64>().add(1) = id(p + 1, 2) as u64;
                        value.write(pattern.add(16));
                        default.write(pattern.add(32));
                        value = Val::new(DEFAULT_PATTERN, pattern);
                    }
                    value.write(place.add(32));
                }
                let rest = *node.cast::<*mut u8>().add(5);
                if !rest.is_null() {
                    let v = Val::read(rest.add(16));
                    if v.tag() != BOUND {
                        self.fail(token(v));
                    }
                    self.binding_of_target(v, false).write(rest.add(16));
                }
                Val::new(OBJECT_PATTERN, node)
            }
            _ => {
                self.fail(token(v));
                self.nothing()
            }
        }
    }
    unsafe fn binding_of_element(&mut self, v: Val) -> Val {
        if v.tag() != DEFAULT_TARGET {
            return self.binding_of_target(v, false);
        }
        self.binding_of_target(Val::read(v.node().add(16)), false).write(v.node().add(16));
        v.with_tag(DEFAULT_PATTERN)
    }

    /// Whether `binding_of` would succeed. Only TypeScript has to know in advance: `a ? (b.c) : d => e`.
    pub(crate) unsafe fn can_bind(&self, v: Val) -> bool {
        if self.failed() {
            return false;
        }
        match v.tag() {
            NAME => true,
            ARRAY | OBJECT => {
                let array = v.tag() == ARRAY;
                let comma = *v.node().add(12) != 0;
                let (items, len) = items(v.node().add(16));
                for i in 0..len {
                    let element = Val::read(items.add(16 * i));
                    let fine = match element.tag() {
                        HOLE if array => true,
                        SPREAD | SPREAD_KIND if (element.tag() == SPREAD) == array => {
                            let v = Val::read(element.node().add(16));
                            i + 1 == len && !comma && (v.tag() == NAME || array && matches!(v.tag(), ARRAY | OBJECT) && self.can_bind(v))
                        }
                        _ if array => self.can_bind(element),
                        PROPERTY_KIND => self.can_bind(Val::read(element.node().add(32))),
                        _ => false,
                    };
                    if !fine {
                        return false;
                    }
                }
                true
            }
            ASSIGNMENT if is_plain(v) => {
                let left = Val::read(v.node().add(16));
                left.start() == v.start() && self.can_bind_target(left, true)
            }
            _ => false,
        }
    }
    unsafe fn can_bind_target(&self, v: Val, outside: bool) -> bool {
        match v.tag() {
            BOUND => outside || self.k(token(v).wrapping_sub(1)) != LParen,
            ARRAY_TARGET => {
                let (items, len) = items(v.node().add(16));
                let rest = *v.node().cast::<*mut u8>().add(5);
                (0..len).all(|i| {
                    let element = Val::read(items.add(16 * i));
                    element.tag() == HOLE || self.can_bind_element(element)
                }) && (rest.is_null() || self.can_bind_target(Val::read(rest.add(16)), false))
            }
            OBJECT_TARGET => {
                let (items, len) = items(v.node().add(16));
                let rest = *v.node().cast::<*mut u8>().add(5);
                (0..len).all(|i| {
                    let property = Val::read(items.add(16 * i));
                    property.tag() == SHORT_TARGET || self.can_bind_element(Val::read(property.node().add(32)))
                }) && (rest.is_null() || *rest.add(16) == BOUND)
            }
            _ => false,
        }
    }
    unsafe fn can_bind_element(&self, v: Val) -> bool {
        if v.tag() == DEFAULT_TARGET { self.can_bind_target(Val::read(v.node().add(16)), false) } else { self.can_bind_target(v, false) }
    }
}
