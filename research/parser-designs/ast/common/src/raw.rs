//! The nodes of `oxc_ast` as bytes. The compiler works out all numbers in here from the types, so that a change of the tree either changes them as
//! well or stops the build.
//!
//! What all nodes have in common is what makes writing them cheap: the span lies in bytes 0 to 8, the node id in 8 to 12, and small fields (an
//! operator, a flag, the id of a scope or symbol) in 12 to 16. An enum with boxes in its variants takes 16 bytes, the number of the variant in the first
//! and the pointer in the last eight; the seven bytes between them mean nothing and may hold anything.
use oxc_allocator::{Allocator, Box, Vec as AVec};
use oxc_ast::ast::*;
use oxc_str::JSStr;
use oxc_syntax::{node::NodeId, reference::ReferenceId, scope::ScopeId, symbol::SymbolId};
use std::cell::Cell;
use std::mem::{offset_of, size_of, transmute};
use std::ptr::NonNull;

/// How far to the left the address in a `Val` is.
pub const SHIFT: u32 = 16;
/// The nodes of a large program go to memory that is in no cache, and what the processor fetches ahead by itself ends with each page. So whoever writes many
/// nodes one after the other asks for the memory himself, so many bytes before he gets there. The distance hardly matters, from 512 up to 4096.
pub const SOON: usize = 1024;
/// The bytes around `at` will be written soon. It need not be an address that anything is at.
#[inline(always)]
pub fn soon(at: *const u8) {
    // SAFETY: this is a hint, which cannot fail.
    unsafe { core::arch::x86_64::_mm_prefetch::<{ core::arch::x86_64::_MM_HINT_ET0 }>(at.cast()) }
}

/// A node as the place that holds it sees it: the number of the variant in the lowest byte, the address above it. The byte between them is 0 here; a parser
/// can use it for its own.
///
/// Addresses of a process have 47 bits on x86-64, so that this fits. To write one into a node takes two stores and a shift.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Val(pub u64);
impl Val {
    #[inline(always)]
    pub fn new(tag: u8, node: *const u8) -> Self {
        Val((node as u64) << SHIFT | tag as u64)
    }
    #[inline(always)]
    pub fn tag(self) -> u8 {
        self.0 as u8
    }
    #[inline(always)]
    pub fn node(self) -> *mut u8 {
        (self.0 >> SHIFT) as *mut u8
    }
    /// The same node in another enum.
    #[inline(always)]
    pub fn with_tag(self, tag: u8) -> Self {
        Val(self.0 & !0xFF | tag as u64)
    }
    /// The first byte of the text that it was made from, which every node begins with.
    #[inline(always)]
    pub unsafe fn start(self) -> u32 {
        *self.node().cast::<u32>()
    }
    #[inline(always)]
    pub unsafe fn write(self, to: *mut u8) {
        *to.cast::<u64>() = self.0;
        *to.cast::<u64>().add(1) = self.0 >> SHIFT;
    }
    #[inline(always)]
    pub unsafe fn read(from: *const u8) -> Self {
        Val(*from.cast::<u64>().add(1) << SHIFT | *from as u64)
    }
    /// As the enum `T` that the tag belongs to.
    #[inline(always)]
    pub unsafe fn get<T>(self) -> T {
        const { assert!(size_of::<T>() == 16) };
        let words = [self.0, self.0 >> SHIFT];
        words.as_ptr().cast::<T>().read()
    }
    #[inline(always)]
    pub unsafe fn of<T>(x: T) -> Self {
        const { assert!(size_of::<T>() == 16) };
        Self::read((&raw const x).cast())
    }
}

/// The number of a variant.
#[macro_export]
macro_rules! tag {
    ($enum:ident :: $variant:ident) => {
        const {
            // SAFETY: a box is a pointer that is not null. Nobody follows it.
            let x: $enum<'static> = $enum::$variant(unsafe { std::mem::transmute::<usize, oxc_allocator::Box<'static, _>>(8) });
            // SAFETY: the first byte of these enums is the number of the variant.
            unsafe { *(&raw const x).cast::<u8>() }
        }
    };
}
/// The number that says `None`.
macro_rules! none {
    ($enum:ident) => {{
        let x: Option<$enum<'static>> = None;
        // SAFETY: as above, `None` is a number that no variant has.
        unsafe { *(&raw const x).cast::<u8>() }
    }};
}

pub const NONE_EXPRESSION: u8 = none!(Expression);
pub const NONE_STATEMENT: u8 = none!(Statement);

/// What the fields for ids of the semantic analysis hold before there is one.
// SAFETY: these are `u32`s with a niche.
pub const NO_SCOPE: u32 = unsafe { transmute::<Option<ScopeId>, u32>(None) };
pub const NO_SYMBOL: u32 = unsafe { transmute::<Option<SymbolId>, u32>(None) };
pub const NO_REFERENCE: u32 = unsafe { transmute::<Option<ReferenceId>, u32>(None) };
/// The highest number of a node.
pub const MAX_ID: u32 = u32::MAX - 1;

#[inline(always)]
pub fn node_id(id: u32) -> Cell<NodeId> {
    // SAFETY: ids are far below 2^32 - 1.
    Cell::new(unsafe { NodeId::from_raw_unchecked(id) })
}

macro_rules! layout {
    ($($t:ident $size:literal { $($f:ident $at:literal),* $(,)? })+) => { $(const _: () = {
        assert!(size_of::<$t>() == $size && offset_of!($t, span) == 0 && offset_of!($t, node_id) == 8);
        $(assert!(offset_of!($t, $f) == $at);)*
    };)+ };
}
layout! {
    IdentifierReference 32 { reference_id 12, name 16 }
    IdentifierName 32 { name 16 }
    BindingIdentifier 32 { symbol_id 12, name 16 }
    LabelIdentifier 32 { name 16 }
    PrivateIdentifier 32 { name 16 }
    ThisExpression 16 {}
    NullLiteral 16 {}
    BooleanLiteral 16 { value 12 }
    NumericLiteral 40 { raw 16, value 32 }
    StringLiteral 48 { value 16, raw 32 }
    BigIntLiteral 48 { value 16, raw 32 }
    RegExpLiteral 64 { regex 16, raw 48 }
    TemplateLiteral 64 { quasis 16, expressions 40 }
    TemplateElement 48 { tail 12, value 16 }
    StaticMemberExpression 64 { optional 12, object 16, property 32 }
    PrivateFieldExpression 64 { optional 12, object 16, field 32 }
    ComputedMemberExpression 48 { optional 12, object 16, expression 32 }
    CallExpression 64 { optional 12, pure 13, callee 16, type_arguments 32, arguments 40 }
    NewExpression 64 { pure 12, callee 16, type_arguments 32, arguments 40 }
    BinaryExpression 48 { operator 12, left 16, right 32 }
    LogicalExpression 48 { operator 12, left 16, right 32 }
    AssignmentExpression 48 { operator 12, left 16, right 32 }
    ConditionalExpression 64 { test 16, consequent 32, alternate 48 }
    UnaryExpression 32 { operator 12, argument 16 }
    UpdateExpression 32 { operator 12, prefix 13, argument 16 }
    AwaitExpression 32 { argument 16 }
    YieldExpression 32 { delegate 12, argument 16 }
    ParenthesizedExpression 32 { expression 16 }
    ChainExpression 32 { expression 16 }
    SpreadElement 32 { argument 16 }
    SequenceExpression 40 { expressions 16 }
    ArrayExpression 40 { elements 16 }
    ObjectExpression 40 { properties 16 }
    ObjectProperty 48 { shorthand 12, key 16, value 32 }
    ObjectMethodProperty 40 { kind 12, key 16, value 32 }
    ExpressionStatement 32 { expression 16 }
    ReturnStatement 32 { argument 16 }
    ThrowStatement 32 { argument 16 }
    BlockStatement 40 { scope_id 12, body 16 }
    IfStatement 64 { test 16, consequent 32, alternate 48 }
    VariableDeclaration 40 { kind 12, declare 13, declarations 16 }
    VariableDeclarator 56 { definite 12, id 16, type_annotation 32, init 40 }
    FormalParameters 48 { kind 12, items 16, rest 40 }
    FormalParameter 72 { optional 12, accessibility 13, readonly 14, r#override 15, decorators 16, pattern 40, type_annotation 56, initializer 64 }
    FunctionBody 64 { directives 16, statements 40 }
}

/// The layout of `Ident`: the address, the length and the hash. `verify` checks what the compiler cannot tell from outside the crate.
const _: () = assert!(size_of::<Ident>() == 16 && size_of::<Str>() == 16 && size_of::<JSStr>() == 16 && size_of::<AVec<u64>>() == 24);

/// Makes sure at run time that private types look as expected: names, strings and vectors.
pub fn verify() {
    let allocator = Allocator::default();
    let text = "abcdefghijklmnopqrstuvwxyz";
    // SAFETY: all of these are plain data of the sizes asserted above.
    unsafe {
        let ident = transmute::<Ident, [u64; 2]>(Ident::from(text));
        assert_eq!((ident[0], ident[1] as u32), (text.as_ptr() as u64, 26), "Ident");
        assert_eq!(transmute::<Str, [u64; 2]>(Str::from(text)), [text.as_ptr() as u64, 26], "Str");
        let s = JSStr::from(text);
        let words = (&raw const s).cast::<u32>();
        assert_eq!((words.cast::<u64>().read(), words.add(2).read(), *words.add(3).cast::<u8>()), (text.as_ptr() as u64, 26, 0), "JSStr");
        let v = AVec::<u64>::from_raw_parts_in(NonNull::new_unchecked(64 as *mut u64), 3, 5, &&allocator);
        assert_eq!(transmute::<AVec<u64>, [u64; 3]>(v), [64, 3 | 5 << 32, arena(&allocator)], "Vec");
        assert_eq!(transmute::<Box<u64>, u64>(transmute::<u64, Box<u64>>(64)), 64);
    }
}

/// What the third word of every vector in this arena is.
pub fn arena(allocator: &Allocator) -> u64 {
    let v = AVec::<u64>::new_in(&allocator);
    // SAFETY: `verify` looks at the layout.
    unsafe { transmute::<AVec<u64>, [u64; 3]>(v)[2] }
}

/// Gives the arena back what lies between `from` and `to`, unless it has handed out something else since. Nodes go down in their block, so that the part of it
/// that they did not need is what the arena would hand out next.
///
/// # Safety
/// `from` is where a block starts that `allocator` has handed out, and nobody uses anything of it that lies in front of `to`.
pub unsafe fn give_back(allocator: &Allocator, from: *mut u8, to: *const u8) {
    // An empty vector that lets go of its room
    AVec::<u64>::from_raw_parts_in(NonNull::new_unchecked(from.cast()), 0, to.offset_from_unsigned(from) / 8, &allocator).shrink_to_fit();
}

/// Span, node id and small fields.
#[inline(always)]
pub unsafe fn head(node: *mut u8, start: u32, end: u32, id: u32, small: u32) {
    *node.cast::<u64>() = start as u64 | (end as u64) << 32;
    *node.cast::<u64>().add(1) = id as u64 | (small as u64) << 32;
}
#[inline(always)]
pub unsafe fn set_end(node: *mut u8, end: u32) {
    *node.cast::<u32>().add(1) = end;
}
/// A vector of `len` elements at `items`, with nothing to grow into.
#[inline(always)]
pub unsafe fn vector(to: *mut u8, items: *const u8, len: usize, arena: u64) {
    *to.cast::<u64>() = items as u64;
    *to.cast::<u64>().add(1) = len as u64 | (len as u64) << 32;
    *to.cast::<u64>().add(2) = arena;
}
