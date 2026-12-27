//! The conventional way to parse, against which the other designs are measured: recursive descent with a function for every rule of the grammar, which
//! writes `oxc_ast` directly.
//!
//! A rule is a method of `Parser` that takes a token and a context and gives back a node and the token behind it. A node travels as a `Val`: its address
//! and the number of its variant in one register. It takes its memory as soon as it is clear what it is, and what is known of it is written at once, so that a
//! rule has little to keep while it calls others. Lists wait on a stack of their own until they are complete. An error is remembered, and from then on every
//! rule finds itself at the end of the file, so that nobody has to pass it on.
//!
//! Two passes run in front of the rules, a few thousand tokens at a time: `ast_common::leaves` makes the nodes of all names and literals, and `ahead.rs` finds
//! out for every token what follows if an operand starts there. Expressions and statements ask that first. Where it does not say enough, and in types, classes
//! and everything else, a rule looks at the kinds of the tokens as usual.
//!
//! | file | rules |
//! |---|---|
//! | `parser.rs` | none: tokens, memory, lists, errors, attempts |
//! | `nodes.rs` | none: layouts and numbers of variants |
//! | `ahead.rs` | none: what follows a simple operand, for every token |
//! | `leaves.rs` | names and literals that become something else than an expression |
//! | `expressions.rs` | expressions, arrow functions |
//! | `targets.rs` | expressions that become targets of assignments or parameters |
//! | `functions.rs` | functions, parameters, patterns, bodies |
//! | `statements.rs` | statements, the program |
//! | `classes.rs` | classes, members, decorators |
//! | `modules.rs` | `import`, `export` |
//! | `types.rs` | types, their parameters and arguments |
//! | `declarations.rs` | declarations that only TypeScript has |
//! | `jsx.rs` | JSX |
#![allow(non_upper_case_globals, reason = "the kinds of tokens have the names of the lexer")]
#![allow(clippy::missing_safety_doc, reason = "all rules have the condition of `Parser::new`: the lanes and the block are those of the program")]
#![allow(unsafe_op_in_unsafe_fn, reason = "nearly every line of a rule reads a lane or writes a node")]
mod ahead;
mod classes;
mod declarations;
mod expressions;
mod functions;
mod jsx;
mod leaves;
mod modules;
mod nodes;
mod parser;
mod statements;
mod targets;
mod types;

use ast_common::comments::{Marks, comments};
use ast_common::kinds::KwAwait;
use ast_common::program::program;
use ast_common::raw::give_back;
use ast_common::{Design, Input};
use nodes::Blank;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::SourceType;
use parser::{AWAITS, MODULE, Memory, NO_ERROR, Parser, SURELY_AWAITS, most};
use std::alloc::Layout;
use std::mem::MaybeUninit;

/// The design.
#[derive(Default)]
pub struct Descent {
    memory: Memory,
    marks: Marks,
    blank: Blank,
}

impl Design for Descent {
    fn name(&self) -> &'static str {
        "descent-ahead"
    }
    fn about(&self) -> &'static str {
        "conventional recursive descent, a function for every rule"
    }
    fn takes(&self, _: SourceType) -> bool {
        true
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        let (tree, found) = self.tree(input, false);
        if input.source_type.is_unambiguous() { self.decide(input, tree, found) } else { tree }
    }
}

impl Descent {
    /// Finds out what a source is that may be a script or a module, and has been read as a module.
    fn decide<'a>(&mut self, input: &Input<'a, '_>, tree: Result<Program<'a>, usize>, found: u32) -> Result<Program<'a>, usize> {
        let mut module = found & (MODULE | SURELY_AWAITS) != 0;
        let mut tree = tree;
        // `await` can be a name in a script. If the text makes sense in both ways, it is one.
        let maybe = if tree.is_ok() { !module && found & AWAITS != 0 } else { found & MODULE == 0 && input.kinds[..input.n].contains(&KwAwait) };
        if maybe {
            match self.tree(input, true) {
                (Ok(script), found) if found & (MODULE | SURELY_AWAITS) == 0 => (tree, module) = (Ok(script), false),
                _ => module = true,
            }
        }
        let mut program = tree?;
        program.source_type = program.source_type.with_module(module).with_script(!module);
        Ok(program)
    }

    /// The tree and `Parser::found`.
    fn tree<'a>(&mut self, input: &Input<'a, '_>, script: bool) -> (Result<Program<'a>, usize>, u32) {
        let mut comments = comments(input, &mut self.marks);
        self.memory.prepare(input.n, &self.marks);
        // Nodes go down from the end of the block, and the leaves lie behind them.
        let (nodes, leaves) = (most(input.n).next_multiple_of(64), ast_common::leaves::most(input).next_multiple_of(64));
        // SAFETY: the nodes of a token take less than what `most` counts for it, wherever the parser stops.
        unsafe {
            let block = input.allocator.alloc_layout(Layout::from_size_align_unchecked(nodes + leaves, 64)).as_ptr();
            let end = block.add(nodes);
            let mut parser = Parser::new(*input, end, &self.marks, comments.as_mut_slice(), &self.blank, &mut self.memory);
            let mut directives = MaybeUninit::<AVec<Directive>>::uninit();
            let mut body = MaybeUninit::<AVec<Statement>>::uninit();
            parser.program(script, directives.as_mut_ptr().cast(), body.as_mut_ptr().cast());
            let (err, found, low) = (parser.err, parser.found, parser.bump);
            parser.finish(&mut self.memory);
            if err != NO_ERROR {
                give_back(input.allocator, block, end.add(leaves));
                return (Err(err), found);
            }
            give_back(input.allocator, block, low);
            (Ok(program(input, comments, directives.assume_init(), body.assume_init())), found)
        }
    }
}

/// What there is to compare.
pub fn all() -> Vec<Box<dyn Design>> {
    vec![Box::new(Descent::default())]
}
