//! What comments say about calls and functions: `/* @__PURE__ */` and `/* @__NO_SIDE_EFFECTS__ */`.
//!
//! They are rare, so that the steps know nothing about them. When such a comment is found the roles say where the operand ends that begins behind it. As soon
//! as the steps have gone past that token, `val` has the expression that ends there, or for functions the node at `function` or `=>`.
use crate::machine::kinds;
use crate::nodes::*;
use ast_common::comments::{Marks, applied};
use ast_common::raw::Val;
use lanes::lean::Nodes;
use lanes::read::Ast;
use lanes::roles::*;
use core::arch::x86_64::*;
use oxc_ast::ast::{Comment, CommentContent};

/// The comments whose call or function is not complete yet.
pub struct Waiting {
    list: Vec<Mark>,
    /// The first token that one of them waits for.
    pub next: usize,
    /// Nobody makes calls and functions, so that there is nothing to wait for.
    pub never: bool,
}
struct Mark {
    token: usize,
    place: Place,
    content: CommentContent,
    /// The first of the comments and the one behind the last.
    comments: (u32, u32),
}
/// Where the field is that such a comment sets, seen from what `val` has for the token.
#[derive(Clone, Copy)]
enum Place {
    /// So many bytes into the node
    At(usize),
    /// In the outermost call of the expression
    Call,
    /// In the function in these parentheses
    Group,
}

impl Default for Waiting {
    fn default() -> Self {
        Self { list: Vec::new(), next: usize::MAX, never: false }
    }
}
impl Waiting {
    pub fn clear(&mut self) {
        self.list.clear();
        self.next = usize::MAX;
    }
    /// More of them. They are taken out of `marks`.
    #[cold]
    #[inline(never)]
    pub fn add(&mut self, marks: &mut Marks, ast: &Ast) {
        let tree = Tree { ast };
        for m in marks.list.drain(..) {
            let i = m.token as usize;
            if i >= ast.t.n {
                break;
            }
            if tree.before(i) == ASYNC {
                // Such a comment stands in front of `async`, not behind it.
                continue;
            }
            if self.never {
                continue;
            }
            for (content, comments) in [(CommentContent::Pure, m.pure), (CommentContent::NoSideEffects, m.no_side_effects)] {
                if comments.1 == 0 {
                    continue;
                }
                if let Some((token, place)) = if content == CommentContent::Pure { tree.call(i) } else { tree.function(i) } {
                    self.list.push(Mark { token, place, content, comments });
                }
            }
        }
        self.find_next();
    }
    fn find_next(&mut self) {
        self.next = self.list.iter().map(|m| m.token).min().unwrap_or(usize::MAX);
    }

    /// Sets the field `pure` where the token is in front of `to`, and notes in the comments that they had an effect.
    ///
    /// # Safety
    /// `val` has to be what the steps have left behind for these tokens.
    #[cold]
    #[inline(never)]
    pub unsafe fn apply(&mut self, comments: &mut [Comment], to: usize, val: *const Val) {
        self.list.retain(|m| {
            if m.token >= to {
                return true;
            }
            let x = *val.wrapping_add(m.token);
            let field = match m.place {
                Place::At(at) => Some(x.node().add(at)),
                Place::Call => call_of(x),
                Place::Group => function_of(x),
            };
            if let Some(field) = field {
                *field = 1;
                applied(comments, m.comments, m.content);
            }
            false
        });
        self.find_next();
    }
}
/// In a primary with calls and members behind it: the field of the outermost call or `new`.
unsafe fn call_of(mut x: Val) -> Option<*mut u8> {
    loop {
        let n = x.node();
        x = match x.tag() {
            CALL_EXPRESSION => return Some(n.add(PURE_CALL)),
            NEW_EXPRESSION => return Some(n.add(PURE_NEW)),
            CHAIN if *n.add(16) == CHAIN_CALL => Val::read(n.add(16)).with_tag(CALL_EXPRESSION),
            PARENTHESIZED | COMPUTED_MEMBER | STATIC_MEMBER | PRIVATE_MEMBER | CHAIN => Val::read(n.add(16)),
            _ => return None,
        };
    }
}
/// The same for a function in parentheses.
unsafe fn function_of(x: Val) -> Option<*mut u8> {
    let x = Val::read(x.node().add(16));
    match x.tag() {
        FUNCTION_EXPRESSION => Some(x.node().add(PURE_FUNCTION)),
        ARROW_FUNCTION => Some(x.node().add(PURE_ARROW)),
        _ => None,
    }
}

const PURE_FUNCTION: usize = 92;
const PURE_ARROW: usize = 57;
const PURE_CALL: usize = 13;
const PURE_NEW: usize = 12;

/// Reads out of the roles which token to wait for.
struct Tree<'a> {
    ast: &'a Ast<'a>,
}
impl Tree<'_> {
    fn role(&self, i: usize) -> u8 {
        self.ast.role(i)
    }
    /// The role in front of token `i`.
    fn before(&self, i: usize) -> u8 {
        if i == 0 { 0 } else { self.role(i - 1) }
    }
    /// The token behind the function expression with its keyword at `i`.
    fn behind_function(&self, i: usize) -> usize {
        let i = i + 1 + (self.role(i + 1) == FN_STAR) as usize;
        let parameters = i + (self.role(i) == BIND) as usize;
        self.ast.closer(self.ast.closer(parameters) + 1) + 1
    }

    /// The call or `new` that a comment in front of token `i` means: in the operand that starts there, calls and members included, the outermost one.
    fn call(&self, i: usize) -> Option<(usize, Place)> {
        if self.before(i) == NEW {
            return None;
        }
        let behind = match self.role(i) {
            REF | LIT | THIS | SUPER | GROUP | ARRAY | OBJECT | ARRAY_TGT | OBJECT_TGT | TPL_HEAD | META | IMPORT_CALL => i + 1,
            FN_EXPR => self.behind_function(i),
            ASYNC if self.role(i + 1) == FN_EXPR => self.behind_function(i + 1),
            CLASS_EXPR => self.ast.link(i),
            NEW => {
                let end = self.ast.new_end(i);
                if self.role(end - 1) != CLOSE || self.role(self.ast.open(end - 1)) != NEWARGS {
                    // Without arguments nothing can follow.
                    return Some((i, Place::At(PURE_NEW)));
                }
                end
            }
            _ => return None,
        };
        // SAFETY: the lanes have room behind the last token.
        Some((unsafe { self.behind_calls(i, behind) } - 1, Place::Call))
    }
    /// The first token from `j` on, a few tokens or a function behind the start `i` of an operand, that is no call or member of it.
    unsafe fn behind_calls(&self, i: usize, mut j: usize) -> usize {
        let load = |p: *const u8| _mm256_loadu_si256(p.cast());
        let all = |x: u8| _mm256_set1_epi8(x as i8);
        // The depth in front of a token is that of its frame, except for closers.
        let frame = all(self.ast.frame(i));
        loop {
            let role = load(self.ast.role.add(j));
            let is = |x: u8| _mm256_cmpeq_epi8(role, all(x));
            let or = |a: __m256i, b: __m256i| _mm256_or_si256(a, b);
            let goes_on = or(or(or(is(DOT), is(NAME)), or(is(QDOT), is(TAGGED))), or(or(is(CALL), is(INDEX)), is(TAG_HEAD)));
            let here = _mm256_cmpeq_epi8(load(self.ast.depth.add(j).sub(1)), frame);
            let m = _mm256_movemask_epi8(_mm256_andnot_si256(goes_on, here)) as u32;
            if m != 0 {
                return j + m.trailing_zeros() as usize;
            }
            j += 32;
        }
    }

    /// The function that a comment in front of token `i` means.
    fn function(&self, i: usize) -> Option<(usize, Place)> {
        match self.role(i) {
            EXPORT if self.role(i + 1) == EXPORT_DEFAULT => self.declared(i + 2).or_else(|| self.expressed(i + 2)),
            EXPORT => self.declared(i + 1).or_else(|| self.constant(i + 1)),
            EXPORT_DEFAULT => self.declared(i + 1).or_else(|| self.expressed(i + 1)),
            VAR if self.before(i) != FOR_HEAD => self.constant(i),
            GROUP => Some((self.ast.closer(i), Place::Group)),
            _ => self.declared(i).or_else(|| self.expressed(i)),
        }
    }
    fn declared(&self, i: usize) -> Option<(usize, Place)> {
        let i = i + (self.role(i) == ASYNC) as usize;
        if self.role(i) == FN_DECL { Some((i, Place::At(PURE_FUNCTION))) } else { None }
    }
    /// `const a = ..`
    fn constant(&self, i: usize) -> Option<(usize, Place)> {
        if self.role(i) != VAR || self.ast.t.kinds[i] != kinds::KwConst {
            return None;
        }
        let behind = if self.role(i + 1) == BIND { i + 2 } else { self.ast.closer(i + 1) + 1 };
        if self.role(behind) == INIT { self.expressed(behind + 1) } else { None }
    }
    /// The function from token `i` on, if it is not a part of a larger expression.
    fn expressed(&self, i: usize) -> Option<(usize, Place)> {
        let j = i + (self.role(i) == ASYNC) as usize;
        match self.role(j) {
            FN_EXPR if !matches!(self.before(i), BIN | UNARY | AWAIT | NEW | EXTENDS) && self.ast.level(self.behind_function(j)) <= 2 => {
                Some((j, Place::At(PURE_FUNCTION)))
            }
            BIND if self.role(j + 1) == ARROW => Some((j + 1, Place::At(PURE_ARROW))),
            ARROW_PARAMS => Some((self.ast.closer(j) + 1, Place::At(PURE_ARROW))),
            _ => None,
        }
    }
}
