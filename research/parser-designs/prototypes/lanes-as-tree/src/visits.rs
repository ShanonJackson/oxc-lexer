//! Complete visits that count nodes by type, for both formats.
use super::view::Ast;
use super::walk::{Visitor, Walker};
use oxc_ast::ast::Program;
use oxc_ast::ast_kind::{AstKind, AstType as T};
use oxc_ast_visit::{Visit, VisitJs};

/// One for all files, as a tool would keep it.
static TYPES: std::sync::Mutex<super::types::Types> = std::sync::Mutex::new(super::types::Types::new());

pub struct Count(pub [u32; 256]);
impl Default for Count {
    fn default() -> Self {
        Self([0; 256])
    }
}
impl Count {
    pub fn total(&self) -> u64 {
        self.0.iter().map(|&c| c as u64).sum()
    }
    /// Depends on every count.
    pub fn digest(&self) -> u64 {
        self.0.iter().enumerate().map(|(i, &c)| (i as u64 * i as u64 + 1) * c as u64).sum()
    }
}

struct A(Count);
impl<'a> Visit<'a> for A {
    #[inline(always)]
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.0.0[kind.ty() as usize] += 1;
    }
}
struct J(Count);
impl<'a> VisitJs<'a> for J {
    #[inline(always)]
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.0.0[kind.ty() as usize] += 1;
    }
}
struct W(Count);
impl Visitor for W {
    #[inline(always)]
    fn enter(&mut self, ty: T, _: usize, _: usize) {
        self.0.0[ty as usize] += 1;
    }
    #[inline(always)]
    fn leave(&mut self, _: T, _: usize, _: usize) {}
}

/// `oxc_ast_visit::Visit`.
pub fn ast(p: &Program) -> Count {
    let mut v = A(Count::default());
    v.visit_program(p);
    v.0
}
/// `oxc_ast_visit::VisitJs`, without the TypeScript parts.
pub fn ast_js(p: &Program) -> Count {
    let mut v = J(Count::default());
    v.visit_program(p);
    v.0
}
/// Tree-order walk over the tape.
pub fn tape(a: &Ast) -> Count {
    let mut w = Walker::new(*a, W(Count::default()));
    w.program();
    w.v.0
}
/// Token order, one decision per token.
pub fn tape_flat(a: &Ast) -> Count {
    let mut c = Count::default();
    super::flat::visit(a, |ty, _| c.0[ty as usize] += 1);
    c
}

/// The lane of types, then a histogram of it.
pub fn tape_types(t: &mut super::types::Types, a: &Ast) -> Count {
    t.fill(a);
    t.count()
}
/// The lane of types, then one call per node.
pub fn tape_types_each(t: &mut super::types::Types, a: &Ast) -> Count {
    t.fill(a);
    let mut c = Count::default();
    t.for_each(|ty, _| c.0[ty as usize] += 1);
    c
}

/// Tree order through the typed views.
pub fn typed(a: &Ast) -> Count {
    fn go(n: super::tree::Node, c: &mut Count) {
        c.0[n.ty as usize] += 1;
        n.for_each_child(|x| go(x, c));
    }
    let mut c = Count::default();
    go(a.program().0, &mut c);
    c
}

pub fn tape_variants() -> Vec<(&'static str, fn(&Ast) -> Count)> {
    let mut v: Vec<(&'static str, fn(&Ast) -> Count)> = vec![("tree", tape), ("flat", tape_flat), ("typed", typed)];
    if super::SPANS {
        v.push(("types", |a| tape_types(&mut TYPES.lock().unwrap(), a)));
        v.push(("types, each", |a| tape_types_each(&mut TYPES.lock().unwrap(), a)));
    }
    v
}

/// Runs `f` with the one arena that everything building ASTs in the harness shares, as a tool would keep one for all its
/// files. It is large enough for every file, so nobody ever asks for a second chunk.
pub fn arena<R>(f: impl for<'a> FnOnce(&'a oxc_allocator::Allocator) -> R) -> R {
    thread_local!(static ARENA: std::cell::RefCell<oxc_allocator::Allocator> = std::cell::RefCell::new(oxc_allocator::Allocator::with_capacity(1 << 30)));
    ARENA.with_borrow_mut(|a| {
        a.reset();
        f(a)
    })
}
