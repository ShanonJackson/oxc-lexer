//! The conventional way to parse, against which the other designs are measured: recursive descent with a function for every rule of the grammar, which
//! writes `oxc_ast` directly.
//!
//! A rule is a method of `Parser` that takes a token and a context and gives back a node and the token behind it. A node travels as a `Val`: its address
//! and the number of its variant in one register. Its bytes are written once, when all of its children are known; lists wait on a stack of their own until
//! they are complete. An error is remembered, and from then on every rule finds itself at the end of the file, so that nobody has to pass it on.
//!
//! | file | rules |
//! |---|---|
//! | `parser.rs` | none: tokens, memory, lists, errors, attempts |
//! | `nodes.rs` | none: layouts and numbers of variants |
//! | `leaves.rs` | names and literals |
//! | `expressions.rs` | expressions, arrow functions |
//! | `targets.rs` | expressions that become targets of assignments or parameters |
//! | `functions.rs` | functions, parameters, patterns, bodies |
//! | `statements.rs` | statements, the program |
//! | `classes.rs` | classes, members, decorators |
//! | `modules.rs` | `import`, `export` |
//! | `types.rs` | types, their parameters and arguments |
//! | `declarations.rs` | declarations that only TypeScript has |
//! | `jsx.rs` | JSX |
//! | `rules.rs` | none: what other parsers can call |
#![allow(non_upper_case_globals, reason = "the kinds of tokens have the names of the lexer")]
#![allow(clippy::missing_safety_doc, reason = "all rules have the condition of `Parser::new`: the lanes and the block are those of the program")]
#![allow(unsafe_op_in_unsafe_fn, reason = "nearly every line of a rule reads a lane or writes a node")]
mod classes;
mod declarations;
mod expressions;
mod functions;
mod jsx;
mod leaves;
mod modules;
mod nodes;
mod parser;
pub mod rules;
mod statements;
mod targets;
mod types;

use ast_common::comments::{Marks, comments};
use ast_common::kinds::KwAwait;
use ast_common::leaves::Leaves;
use ast_common::program::program;
use ast_common::raw::{Val, give_back};
use ast_common::{Design, Input};
use nodes::Blank;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::SourceType;
use parser::{AWAITS, Cursors, MODULE, Memory, NO_ERROR, Parser, Parts, SURELY_AWAITS, most};
use std::alloc::Layout;
use std::mem::MaybeUninit;

/// The design in two variants.
//
// Nothing generic is public: the compiler would have to keep all rules callable for other crates, and rules would call each other through a table.
#[derive(Default)]
pub struct Descent {
    /// Whether a pass over the tokens makes the nodes of all names and literals before the parser starts. Otherwise the parser makes them where it meets them.
    leaves: bool,
    memory: Memory,
    marks: Marks,
    val: Vec<Val>,
    illegal: Vec<u32>,
    blank: Blank,
}

impl Design for Descent {
    fn name(&self) -> &'static str {
        if self.leaves { "descent-leaves" } else { "descent" }
    }
    fn about(&self) -> &'static str {
        if self.leaves {
            "conventional recursive descent behind a pass that makes the nodes of names and literals"
        } else {
            "conventional recursive descent, a function for every rule"
        }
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
        if self.leaves { self.run::<true>(input, script) } else { self.run::<false>(input, script) }
    }
    fn run<'a, const LEAVES: bool>(&mut self, input: &Input<'a, '_>, script: bool) -> (Result<Program<'a>, usize>, u32) {
        let mut comments = comments(input, &mut self.marks);
        let n = input.n;
        self.memory.prepare(n, &self.marks);
        self.illegal.clear();
        // Nodes go down from the end of the block. The leaves, or just the lexer's decoded text, lie behind them.
        let behind = if LEAVES { ast_common::leaves::most(input) } else { input.tokens.cooked_bytes().len() }.next_multiple_of(64);
        // SAFETY: the nodes of a token take less than what `most` counts for it, wherever the parser stops.
        unsafe {
            let nodes = most(n).next_multiple_of(64);
            let block = input.allocator.alloc_layout(Layout::from_size_align_unchecked(nodes + behind, 64)).as_ptr();
            let end = block.add(nodes);
            let mut parts = Parts {
                val: self.val.as_ptr(),
                bump: end,
                cooked: end,
                marks: &self.marks,
                comments: comments.as_mut_slice(),
                illegal: std::mem::take(&mut self.illegal),
                read: Cursors::default(),
                blank: &self.blank,
            };
            if LEAVES {
                if self.val.len() < n + 130 {
                    self.val = vec![Val(0); (n + 130).next_power_of_two()];
                }
                let val = self.val.as_mut_ptr().add(2);
                let mut leaves = Leaves::new(input, val, end, parts.illegal);
                leaves.all(input);
                (parts.val, parts.illegal) = (val, leaves.illegal);
                parts.illegal.reverse();
            } else {
                let cooked = input.tokens.cooked_bytes();
                end.copy_from_nonoverlapping(cooked.as_ptr(), cooked.len());
            }
            let mut parser = Parser::<LEAVES>::new(*input, parts, &mut self.memory);
            let mut directives = MaybeUninit::<AVec<Directive>>::uninit();
            let mut body = MaybeUninit::<AVec<Statement>>::uninit();
            parser.program(script, directives.as_mut_ptr().cast(), body.as_mut_ptr().cast());
            let (err, found, low) = (parser.err, parser.found, parser.bump);
            self.illegal = parser.finish(&mut self.memory);
            if err != NO_ERROR {
                give_back(input.allocator, block, end.add(behind));
                return (Err(err), found);
            }
            give_back(input.allocator, block, low);
            (Ok(program(input, comments, directives.assume_init(), body.assume_init())), found)
        }
    }
}

/// The variants to compare, the best one first.
pub fn all() -> Vec<Box<dyn Design>> {
    vec![Box::new(Descent::default()), Box::new(Descent { leaves: true, ..Default::default() })]
}
