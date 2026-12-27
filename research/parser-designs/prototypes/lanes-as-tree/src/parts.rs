//! Parts of oxc's pointer AST, built on request.
//!
//! For a tool that reads the tape and needs pointers for some statements only, for example to hand them to code that exists
//! for oxc's AST:
//!
//! ```ignore
//! // SAFETY: the parser has accepted the file.
//! let mut parts = unsafe { Parts::new(&tree, file.tokens(), src, &allocator, &mut scratch) };
//! for s in tree.program().body().filter(interesting) {
//!     let s: Statement = parts.statement(&s);
//! }
//! ```
//!
//! A part costs what its tokens cost in a complete build. On top of that comes a count of the literals between the last part and
//! this one, because the lexer keeps their values in the order of the tokens; going back starts that count again from the front.
use super::build::{Builder, RECURSIVE};
use super::builders::Scratch;
use super::tree::Stmt;
use super::view::Ast;
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_lexer::Tokens;

pub struct Parts<'a, 't> {
    b: Builder<'a, 't, RECURSIVE>,
    /// The values of all tokens in front of this one are counted.
    at: usize,
}
impl<'a, 't> Parts<'a, 't> {
    /// Node ids are given in the order of the calls, from 1 on.
    ///
    /// # Safety
    /// `tree` has to come from a parser that accepted the file, `tokens` and `src` have to be those of the file, and
    /// [`Parts::statement`] may only get statements as the tree gives them.
    pub unsafe fn new(tree: &Ast<'t>, tokens: &'t Tokens, src: &'a str, alloc: &'a Allocator, scratch: &'t mut Scratch) -> Self {
        Self { b: Builder::new(tree, tokens, src, alloc, &mut scratch.list, &mut scratch.linear, &raw mut scratch.side), at: 0 }
    }
    /// A statement anywhere in the file, with everything in it.
    pub fn statement(&mut self, s: &Stmt) -> Statement<'a> {
        assert!(s.tree.raw.as_ptr() == self.b.view.raw.as_ptr(), "a statement of another file");
        let i = s.start as usize;
        if i < self.at {
            self.b.values.restart();
            self.at = 0;
        }
        self.b.values.skip(&self.b.view.kinds[self.at..i]);
        self.b.i = i;
        let s = self.b.stmt();
        self.at = self.b.i;
        s
    }
}
