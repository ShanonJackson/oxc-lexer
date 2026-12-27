//! The token automaton for JavaScript, with builders that write every value where it belongs at once.
//!
//! The automaton (`joined::pda`) says what every token is, how deep it stands and where its right side ends, and does not branch on what the program looks
//! like. An ordinary builder behind it takes a jump for every token, whose target is as hard to predict as the program, and so loses what the automaton has
//! won. These builders try to do without. All three write the tree of `oxc_parser`:
//!
//! | module | how |
//! |---|---|
//! | `backward` | from right to left, so that everything on the right of a token is finished when its turn comes; a loop for every kind of node |
//! | `ordered` | from left to right, one token after the other, a `match` by role |
//! | `uniform` | from left to right, but a loop for each step of the work, in which tables say what differs between roles |
//!
//! None of them has a stack of operands. In `ordered` and `uniform` every token that waits for something on its right has a place, a field of a finished
//! node; an operator finds the nearest open place on its left, makes what lies there its left side and lies there itself from then on. In `backward` a node
//! is the value of its own last token, and since inner nodes come first there, the token in front of the end of a right side has the whole of it. In all
//! three the elements of lists go to their final places: lists of one depth follow each other in the program, so every depth has a stream of its own in the
//! arena.
//!
//! It works, and it does not pay. `backward` has little more than half of the wrong guesses of `ordered`, but looks at the tokens again and again: with the
//! automaton in front it takes twice as many instructions as the tail-calling parser in `../threaded` from the tape to the tree, and 1.6 to 1.7 times as long.
#![allow(unsafe_op_in_unsafe_fn, reason = "nearly every line of a handler reads a lane or writes a node")]
#![allow(non_upper_case_globals, reason = "the kinds of tokens have the names of the lexer")]
#![allow(clippy::missing_safety_doc, reason = "all handlers have the condition of `Builder`: the lanes are those of an accepted program")]
pub mod backward;
pub mod nodes;
pub mod ordered;
pub mod uniform;

use ast_common::Design;
const _: () = assert!(nodes::target::BOUND_NAME == nodes::target::NAME);

/// The variants to compare, the best one first.
pub fn all() -> Vec<Box<dyn Design>> {
    vec![Box::new(backward::Backward::default()), Box::new(ordered::Ordered::default()), Box::new(uniform::Uniform::default())]
}
