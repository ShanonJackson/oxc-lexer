//! For oxc's typed constructors (`BigIntLiteral::new(span, value, raw, &builder)`), which ask their builder for memory and for the id of the node.
use oxc_allocator::{Allocator, GetAllocator};
use oxc_ast::builder::{AstBuild, GetAstBuilder};
use oxc_syntax::node::NodeId;
use std::cell::Cell;

/// Gives a node the id that the parser chose.
#[derive(Clone, Copy)]
pub struct WithId<'a> {
    pub allocator: &'a Allocator,
    pub id: u32,
}
/// Counts, as `oxc_parser` does. 0 is the program.
pub struct Counter<'a> {
    pub allocator: &'a Allocator,
    pub next: Cell<u32>,
}

impl<'a> AstBuild<'a> for WithId<'a> {
    #[inline(always)]
    fn node_id(&self) -> NodeId {
        // SAFETY: no program has 2^30 tokens.
        unsafe { NodeId::from_raw_unchecked(self.id) }
    }
}
impl<'a> AstBuild<'a> for Counter<'a> {
    #[inline(always)]
    fn node_id(&self) -> NodeId {
        let id = self.next.get();
        self.next.set(id + 1);
        // SAFETY: a program of less than 4 GB does not have that many nodes.
        unsafe { NodeId::from_raw_unchecked(id) }
    }
}
macro_rules! builder { ($($t:ident)+) => { $(
    impl<'a> GetAstBuilder<'a> for $t<'a> {
        type Builder = Self;
        #[inline(always)]
        fn builder(&self) -> &Self {
            self
        }
    }
    impl<'a> GetAllocator<'a> for $t<'a> {
        #[inline(always)]
        fn allocator(&self) -> &'a Allocator {
            self.allocator
        }
    }
)+ }; }
builder! { WithId Counter }
