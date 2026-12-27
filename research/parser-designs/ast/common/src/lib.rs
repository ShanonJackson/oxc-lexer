//! What the parsers that write `oxc_ast` share: how they read the lexer's output, how nodes get into the arena, and the pass that makes all names
//! and literals.
//!
//! A tree counts as right if it is the one `oxc_parser` makes: equal by `ContentEq`, with the same spans, comments and source type, and with a node
//! id for every node that no other node has. `ast/bench --check` compares.
#![allow(unsafe_op_in_unsafe_fn, non_upper_case_globals, clippy::missing_safety_doc)]
use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program, PropertyKey};
use oxc_lexer::Tokens;
use oxc_span::{SourceType, Span};

pub mod build;
pub mod comments;
pub mod kinds;
pub mod leaves;
pub mod program;
pub mod raw;

/// Zero bytes that can be read behind the text.
pub const PAD: usize = oxc_lexer::PAD;
/// Entries that can be read in front of the first kind, and `Eof` entries behind the last one.
pub const BEFORE: usize = 64;
pub const BEHIND: usize = 128;

/// One file as a parser gets it.
#[derive(Clone, Copy)]
pub struct Input<'a, 't> {
    /// The tree borrows from it. At least `PAD` zero bytes lie behind it.
    pub text: &'a str,
    pub allocator: &'a Allocator,
    /// The lexer's tables of values and the comments.
    pub tokens: &'t Tokens,
    /// The kind of every token, then `BEHIND` times `Eof`. `BEFORE` semicolons lie in front of it.
    pub kinds: &'t [u8],
    /// The span of every token, then eight empty ones at the end of the text.
    pub spans: &'t [Span],
    /// The number of tokens.
    pub n: usize,
    pub source_type: SourceType,
}
impl<'a, 't> Input<'a, 't> {
    /// Copies the kinds into `pad`, since most designs want room around them: this is a part of parsing and has to be timed.
    ///
    /// # Safety
    /// `PAD` zero bytes have to lie behind `text`, and `tokens` have to be its tokens.
    #[inline]
    pub unsafe fn new(text: &'a str, allocator: &'a Allocator, tokens: &'t Tokens, source_type: SourceType, pad: &'t mut Vec<u8>) -> Self {
        let n = tokens.token_count();
        pad.clear();
        pad.resize(BEFORE, kinds::Semi);
        // SAFETY: `TokenKind` is one byte.
        pad.extend_from_slice(unsafe { std::slice::from_raw_parts(tokens.kinds().as_ptr().cast::<u8>(), n) });
        pad.resize(BEFORE + n + BEHIND, kinds::Eof);
        Self { text, allocator, tokens, kinds: &pad[BEFORE..], spans: tokens.spans(), n, source_type }
    }
    pub fn module(&self) -> bool {
        self.source_type.is_module()
    }
    pub fn ts(&self) -> bool {
        self.source_type.is_typescript()
    }
    pub fn jsx(&self) -> bool {
        self.source_type.is_jsx()
    }
    pub fn dts(&self) -> bool {
        self.source_type.is_typescript_definition()
    }
}

/// A parser. It keeps its working memory between files.
pub trait Design {
    fn name(&self) -> &'static str;
    fn about(&self) -> &'static str;
    fn takes(&self, source_type: SourceType) -> bool;
    /// The tree, or the token at which the program was refused.
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize>;
}

/// Whether these are options of an import type, `{with: {a: "b", "c": "d"}}`: one property, and in its object only names and strings as keys.
pub fn are_options(options: &ObjectExpression) -> bool {
    let plain = |property: &ObjectPropertyKind| match property {
        ObjectPropertyKind::ObjectProperty(p) => !p.shorthand && matches!(p.key, PropertyKey::StaticIdentifier(_) | PropertyKey::StaticStringLiteral(_)),
        _ => false,
    };
    let [ObjectPropertyKind::ObjectProperty(only)] = options.properties.as_slice() else { return false };
    match &only.value {
        Expression::ObjectExpression(attributes) => !only.shorthand && attributes.properties.iter().all(plain),
        _ => !only.shorthand,
    }
}
