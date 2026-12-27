//! The AST builders, for the checker and the harness.
use super::view::Ast;
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_lexer::Tokens;
use std::mem::MaybeUninit;

#[derive(Default)]
pub struct Scratch {
    pub list: Vec<MaybeUninit<u64>>,
    pub linear: super::linear::Linear,
    pub side: super::bulk::Side,
}
pub struct AstBuilder {
    pub name: &'static str,
    /// # Safety
    /// See [`super::build::build`].
    pub run: for<'a> unsafe fn(&Ast, &Tokens, &'a str, bool, &'a Allocator, &mut Scratch) -> Program<'a>,
}
unsafe fn recursive<'a>(a: &Ast, t: &Tokens, s: &'a str, m: bool, alloc: &'a Allocator, x: &mut Scratch) -> Program<'a> {
    // SAFETY: the same promise.
    unsafe { super::build::build::<{ super::build::RECURSIVE }>(a, t, s, m, alloc, &mut x.list, &mut x.linear, &mut x.side) }
}
unsafe fn linear<'a>(a: &Ast, t: &Tokens, s: &'a str, m: bool, alloc: &'a Allocator, x: &mut Scratch) -> Program<'a> {
    // SAFETY: the same promise.
    unsafe { super::build::build::<{ super::build::LINEAR }>(a, t, s, m, alloc, &mut x.list, &mut x.linear, &mut x.side) }
}
/// Needs the lanes of the format with spans.
unsafe fn bulk<'a>(a: &Ast, t: &Tokens, s: &'a str, m: bool, alloc: &'a Allocator, x: &mut Scratch) -> Program<'a> {
    // SAFETY: the same promise.
    unsafe { super::build::build::<{ super::build::BULK }>(a, t, s, m, alloc, &mut x.list, &mut x.linear, &mut x.side) }
}
pub fn builders() -> Vec<AstBuilder> {
    let mut v = vec![AstBuilder { name: "recursive", run: recursive }, AstBuilder { name: "linear", run: linear }];
    if super::SPANS {
        v.push(AstBuilder { name: "bulk", run: bulk });
    }
    v
}
