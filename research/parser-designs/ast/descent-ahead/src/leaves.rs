//! Names and literals. Their nodes exist already, from the pass over the leaves; a rule takes them from there, or copies them if a node has a name inside. Only
//! keywords that stand as names have no node yet.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::Val;
use oxc_ast::ast::*;
use oxc_str::Ident as Name;
use std::ptr::NonNull;

impl<'a> Parser<'a, '_> {
    /// The name at `p` as an expression. It must be one that is no reserved word.
    #[inline(always)]
    pub(crate) unsafe fn name(&mut self, p: usize) -> Val {
        self.leaf(p)
    }
    /// Another node for the name at `p`, which can be a reserved word, at a place inside of a node. `which` is the id, 0 for the first node.
    #[inline(always)]
    pub(crate) unsafe fn name_at(&mut self, node: *mut u8, p: usize, which: u32) {
        if matches!(self.k(p), KwBreak..KwYield) { self.keyword(node, p) } else { copy(self.leaf(p).node(), node, 4) }
        *node.add(8).cast::<u32>() = id(p, which);
    }
    /// The name at `p`, perhaps a reserved word, as a node of its own.
    #[inline(always)]
    pub(crate) unsafe fn key_name(&mut self, p: usize) -> *mut u8 {
        if !matches!(self.k(p), KwBreak..KwYield) {
            return self.leaf(p).node();
        }
        let node = self.take(32);
        self.keyword(node, p);
        node
    }
    /// The name at `p` as a node of its own at a place inside of a node, when there is a dot in front of it: then the leaf is a member expression.
    #[inline(always)]
    pub(crate) unsafe fn name_behind_dot(&mut self, node: *mut u8, p: usize) {
        copy(self.leaf(p).node().add(32), node, 4)
    }
    /// A keyword as a name.
    #[inline(never)]
    unsafe fn keyword(&mut self, node: *mut u8, p: usize) {
        *node.cast::<u64>() = *self.spans.add(p);
        // The upper half is the reference or symbol of other names, which there is none of yet.
        *node.cast::<u64>().add(1) = id(p, 0) as u64;
        node.add(16).cast::<Name>().write(Name::from(self.text(p)));
    }

    #[inline(always)]
    pub(crate) unsafe fn string(&mut self, p: usize) -> Val {
        self.leaf(p)
    }
    /// The literal at `p` at a place inside of a node.
    #[inline(always)]
    pub(crate) unsafe fn string_at(&mut self, node: *mut u8, p: usize) {
        copy(self.leaf(p).node(), node, 6)
    }
    /// The string at `p` for a typed constructor.
    pub(crate) unsafe fn string_literal(&mut self, p: usize) -> StringLiteral<'a> {
        self.leaf(p).node().cast::<StringLiteral>().read()
    }
    /// The part of a template that is the token at `p`: a `TemplateElement` of 48 bytes, to be copied into the list of the literal.
    #[inline(always)]
    pub(crate) unsafe fn template_element(&mut self, p: usize) -> *mut u8 {
        self.leaf(p).node()
    }
    /// A node for a field of a typed constructor.
    pub(crate) unsafe fn boxed<T>(&self, v: Val) -> oxc_allocator::Box<'a, T> {
        std::mem::transmute::<NonNull<u8>, oxc_allocator::Box<'a, T>>(NonNull::new_unchecked(v.node()))
    }
}
