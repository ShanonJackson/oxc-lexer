//! Token automatons for JavaScript: parsers that neither recurse nor branch on what the program looks like.
//!
//! # Why this can be faster than recursive descent
//!
//! Recursive descent asks "what comes next?" and jumps to the answer. On real code the processor guesses that jump wrong every four or five
//! tokens, which costs 15 to 28 cycles each time, depending on the processor, and code that branches cannot be taken many tokens at a time. Here
//! nothing is asked:
//!
//! 1. *Depth.* The kind of a token says whether it opens a bracket, closes one or does neither, so a running sum gives the nesting depth of every
//!    token before anything is parsed, 32 tokens at a time. The exceptions are settled first by their neighbours and by the line breaks around
//!    them: `? :` and `case :` are brackets, too, the colon of a key is none, and `a \n ++b` differs from `a ++`.
//! 2. *State.* What a token means depends on what has been read in the innermost open bracket and on what that bracket is, not on everything
//!    around it. So the parser needs one small number for each open bracket, and keeps it in memory at the depth of the bracket. An opening
//!    bracket writes one level deeper, a closing one just makes the level below count again. Nothing is pushed or popped.
//! 3. *Step.* A table says for the state and the token what the token is and what the state becomes. A step has no branch. It does wait for
//!    the table, about six cycles if it is near; but as the depths are known everywhere, the parser can start in the middle of the file. So eight places
//!    of the file take turns, and nobody waits. The states of the brackets that are open at such a place follow from the last token in each of
//!    them behind which only one state is possible (`cut`).
//! 4. *Ends.* Every token has a level, how tightly it holds to what is in front of it. With `16 * depth + level` as a key, what an operator, a
//!    statement or a bracket opens ends at the first token whose key is low enough: eight comparisons at once find nearly all of them, a list of
//!    far closers has the rest. Precedence costs nothing beyond that.
//! 5. *Second looks.* Some rules are no matter of the state: `a = 1` needs a target on its left, `(a, b)` in front of `=>` has to be a list of
//!    parameters, a statement without `;` needs a line break. The table marks such tokens, and `looks` checks them in the finished tree.
//!
//! An invalid program leads to a state without a step or fails a second look, so the parser is as strict as recursive descent. What its table
//! does not know, some valid programs among it (see below), is left to recursive descent as well.
//!
//! # The two parsers
//!
//! * [`pda`] takes one token per step.
//! * [`jl`] takes an operand and the punctuation behind it at once: 0.63 steps per token. Its input is the lexer's tape with the kinds numbered as
//!   in `jl::columns`, so that the number of a kind is the column of the table; [`tape::renumber`] makes that lane until the lexer does.
//!
//! `build.rs` generates the tables of both from `pda/grammar.txt`; they are constants of the program, shared by all parsers and threads.
//!
//! # The tree
//!
//! A node is a token: `a + b` is the token `+`. Four bytes per token (five per entry in `jl`) say its role, the depth behind it, its key and the
//! distance to the end of what it holds. `read::Ast` and `jl::view::View` answer the usual questions: what is this, where does it end, what is it
//! part of.
//!
//! # Limits
//!
//! * AVX2 and BMI2. Files up to 8 million tokens.
//! * Not known to the table, so left to recursive descent: `++(a.b)`, `new new a`, `new import.meta`, `new super.a`, a class that extends
//!   `import.meta`, `super.a` or a function, `let`, `yield`, `await`, `static`, `async` and `of` as names in unusual places, more than 120 open brackets.
//!   Also programs whose second looks take more than a fixed amount of work per token.
//! * `case a, b:`, methods called `case` and a label in the line behind `a++`: `pda` refuses a file with one of these at first and then reads it once more
//!   with other questions, so that no other file has to pay for them. `jl` leaves them to recursive descent.
//! * Not checked here, as in the recursive descent it is compared with: whatever needs scopes, strict mode or the text of names.
#![recursion_limit = "256"]
#![allow(unused_unsafe, non_upper_case_globals)]
pub mod jl;
pub mod kinds;
pub mod lean;
pub mod pda;
/// Recursive descent writing this tree; it reads assignment patterns again that were taken for expressions.
#[path = "../../descent/src/rd.rs"]
pub mod rdl;
pub mod read;
pub mod roles;
pub mod simd;
pub mod spans;
pub mod tape;
