//! The rules for parsers that work in another way, and leave to this one what is rare or not worth their trouble.
//!
//! `Rules` can be put together at any token of a file, by a parser that has got there on its own. The tokens come from `Input`, all else from `Parts`: free
//! memory, the comments that say something about the code, and either the leaves or how far the lexer's tables of values have been read. A rule takes the token
//! to start with and a context, which says what the code around it allows: `IN | ANY | AWAIT` is right for an expression in an async function. It gives back a
//! node and the token behind it. After an error that is the end of the file, the node has no meaning, and `err` knows the token.
//!
//! Nodes take their memory from the end of the free part downwards. A caller whose own nodes go upwards can use the other end of the same block.
//!
//! What the caller has to care for, since the rules cannot see it: directives, which only stand at the start of a body; that a source with `import` is a module
//! (`found`); that nothing is left of `covers` in the end; and comments with a meaning in front of an operand that it has begun itself.
pub use crate::functions::Parameters;
pub use crate::nodes::Blank;
use crate::parser::Parser;
pub use crate::parser::{
    ALONE, AMBIENT, ANY, AWAIT, AWAITS, BODY, BRANCH, CALLEE, DECORATOR, FUNCTION_TOO, IN, MODULE, OUTER, RETURN, SURELY_AWAITS, UNDECIDED, YIELD, fresh,
};
pub use crate::parser::{Cursors, Memory, Parts, most};
pub use crate::types::{CONST_ALLOWED, VARIANCE_ALLOWED};
use ast_common::Input;
use ast_common::raw::Val;
use oxc_ast::ast::FormalParameterKind;

// One type for each variant, not a generic one: see `Descent`.
macro_rules! rules {
    ($(#[$about:meta])* $name:ident, $leaves:literal) => {
        $(#[$about])*
        pub struct $name<'a, 't>(Parser<'a, 't, $leaves>);

        impl<'a, 't> $name<'a, 't> {
            /// # Safety
            /// `memory` has to be prepared for the file. In front of `parts.bump` there has to be room for 256 bytes and for all that the rules are going to
            /// read, of which `most` gives the upper bound. The leaves of these tokens have to exist, if this is the parser that expects them.
            pub unsafe fn new(input: Input<'a, 't>, parts: Parts<'t>, memory: &mut Memory) -> Self {
                Self(Parser::new(input, parts, memory))
            }
            /// Gives back the working memory and the parts of templates that have an illegal escape and no tag.
            pub fn finish(self, memory: &mut Memory) -> Vec<u32> {
                self.0.finish(memory)
            }
            /// The end of the free memory. It can be changed between two rules.
            pub fn bump(&mut self) -> &mut *mut u8 {
                &mut self.0.bump
            }
            /// How far the tables of the lexer have been read. The same.
            pub fn read(&mut self) -> &mut Cursors {
                &mut self.0.read
            }
            /// The token at which the program was refused.
            pub fn err(&self) -> Option<usize> {
                self.0.failed().then_some(self.0.err)
            }
            /// How many `{ a = 1 }` there are that no pattern has claimed.
            pub fn covers(&self) -> usize {
                self.0.covers
            }
            /// `MODULE`, `AWAITS` and `SURELY_AWAITS`, if the context had `UNDECIDED`.
            pub fn found(&self) -> u32 {
                self.0.found
            }

            /// A `Statement`. With `OUTER` it can be an import or export.
            pub unsafe fn statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.statement(p, ctx)
            }
            /// An `Expression`, perhaps with commas.
            pub unsafe fn expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.expression(p, ctx)
            }
            /// An `Expression` that ends in front of a comma.
            pub unsafe fn assignment(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.binary(p, ctx)
            }
            /// An `Expression`: `<a>b</a>` from its first token.
            pub unsafe fn jsx(&mut self, open: usize, ctx: u32) -> (Val, usize) {
                self.0.jsx(open, ctx)
            }
            /// An `Expression`: a function whose first token is `first`, which is `async` or like `keyword`.
            pub unsafe fn function_expression(&mut self, first: usize, keyword: usize, ctx: u32) -> (Val, usize) {
                self.0.function_expression(first, keyword, if first < keyword { AWAIT } else { 0 }, ctx)
            }
            /// The same as a `Statement`. Behind `export default` it may be `nameless`.
            pub unsafe fn function_declaration(&mut self, first: usize, keyword: usize, ctx: u32, nameless: bool) -> (Val, usize) {
                self.0.function_declaration(first, keyword, if first < keyword { AWAIT } else { 0 }, ctx, nameless)
            }
            /// An `Expression`: a class from its keyword or its first decorator.
            pub unsafe fn class_expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.class_expression(p, ctx)
            }
            /// The same as a `Statement`, which can also start with `abstract`.
            pub unsafe fn class_declaration(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.class_statement(p, ctx)
            }
            /// A `ClassElement`, for which there has to be one: a semicolon is none.
            pub unsafe fn class_member(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.class_member(p, ctx)
            }
            /// A `FormalParameters` and, for TypeScript, the parameter `this`.
            pub unsafe fn parameters(&mut self, open: usize, kind: FormalParameterKind, ctx: u32) -> Parameters {
                self.0.parameters(open, kind, ctx)
            }
            /// A `BindingPattern` without a default value.
            pub unsafe fn binding(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.binding(p, ctx)
            }
            /// A `Statement` that starts with `import`, but not `import(a)` or `import.meta`.
            pub unsafe fn import(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.import(p, ctx)
            }
            /// A `Statement` that starts with `export`.
            pub unsafe fn export(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.export(p, ctx)
            }

            /// A `TSType`.
            pub unsafe fn ty(&mut self, p: usize, ctx: u32) -> (Val, usize) {
                self.0.ty(p, ctx)
            }
            /// `: A`, a `TSTypeAnnotation`.
            pub unsafe fn annotation(&mut self, colon: usize, ctx: u32) -> (*const u8, usize) {
                self.0.annotation(colon, ctx)
            }
            /// The same behind the parameters of a function, where it can be `: a is B`.
            pub unsafe fn return_annotation(&mut self, colon: usize, ctx: u32) -> (*const u8, usize) {
                self.0.return_annotation(colon, ctx)
            }
            /// `<A, B>`, a `TSTypeParameterInstantiation`.
            pub unsafe fn type_arguments(&mut self, open: usize, ctx: u32) -> (*const u8, usize) {
                self.0.type_arguments(open, ctx)
            }
            /// `<A, B extends C>`, a `TSTypeParameterDeclaration`. `allowed` are the modifiers that its parameters can have, `CONST_ALLOWED` and
            /// `VARIANCE_ALLOWED`.
            pub unsafe fn type_parameters(&mut self, open: usize, ctx: u32, allowed: u8) -> (*const u8, usize) {
                self.0.type_parameters(open, ctx, allowed)
            }

            /// The `Expression` `v` as an `AssignmentTarget`, in front of `=`.
            pub unsafe fn target(&mut self, v: Val) -> Val {
                self.0.target(v)
            }
            /// The same in front of any other operator, or as the operand of `++`: a `SimpleAssignmentTarget`.
            pub unsafe fn simple_target(&mut self, v: Val) -> Val {
                self.0.simple_target(v)
            }
            /// The `Expression`s between the parentheses at `open` and in front of `end`, a spread element among them, as the `FormalParameters` of an arrow
            /// function.
            pub unsafe fn arrow_parameters(&mut self, open: usize, values: &[Val], end: usize) -> *mut u8 {
                let base = self.0.top;
                for &v in values {
                    self.0.push(v);
                }
                self.0.plain_parameters(open, base, end, std::ptr::null(), FormalParameterKind::ArrowFormalParameters)
            }
        }
    };
}
rules!(
    /// The rules for a parser that has the nodes of all names and literals from the pass over the leaves.
    Rules,
    true
);
rules!(
    /// The rules for a parser that makes the nodes of names and literals where it meets them.
    RulesInPlace,
    false
);
