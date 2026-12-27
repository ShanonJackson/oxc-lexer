use oxc_lexer::{LexOptions, Lexer, TokenKind, Tokens};
use oxc_span::Span;

use crate::input::Input;

/// The lexer's output as the parsers read it.
#[derive(Clone, Copy)]
pub struct Tape<'a> {
    /// `n` kinds, then 8 Eof entries.
    pub kinds: &'a [u8],
    pub spans: &'a [Span],
    pub src: &'a [u8],
    pub n: usize,
    pub module: bool,
    pub ts: bool,
    pub jsx: bool,
    /// `kinds` again with 64 readable bytes in front and behind, as the lexer could hand it out.
    pub pad: &'a [u8],
}

pub struct Out {
    pub role: Vec<u8>,
    pub link: Vec<u32>,
}

impl Out {
    pub fn with_len(n: usize) -> Self {
        Self { role: vec![0; n + 64], link: vec![0; n + 64] }
    }
}

/// Lexes with a lexer that is kept between files, like a tool working on a project would.
pub fn lex(input: &Input, tokens: &mut Tokens) {
    thread_local!(static LEXER: std::cell::RefCell<Lexer> = std::cell::RefCell::new(Lexer::new()));
    let opts = LexOptions { source_type_module: input.module, ts: input.ts, jsx: input.jsx, ..Default::default() };
    LEXER.with_borrow_mut(|l| l.lex(&input.bytes, input.len, opts, tokens));
}

/// The kinds with room around them.
pub fn pad_kinds(tokens: &Tokens) -> Vec<u8> {
    let n = tokens.token_count();
    let mut v = vec![TokenKind::Semi as u8; 64];
    v.extend(tokens.kinds()[..n].iter().map(|&k| k as u8));
    v.resize(n + 64 + 128, TokenKind::Eof as u8);
    v
}

pub fn tape<'a>(input: &'a Input, tokens: &'a Tokens, pad: &'a [u8]) -> Tape<'a> {
    let kinds: &[TokenKind] = tokens.kinds();
    // SAFETY: TokenKind is repr(u8).
    let kinds = unsafe { std::slice::from_raw_parts(kinds.as_ptr().cast::<u8>(), kinds.len()) };
    Tape { kinds, spans: tokens.spans(), src: &input.bytes, n: tokens.token_count(), module: input.module, ts: input.ts, jsx: input.jsx, pad }
}

impl Tape<'_> {
    pub fn padded_kinds(&self) -> *const u8 {
        assert!(self.pad.len() >= self.n + 192);
        self.pad[64..].as_ptr()
    }
    pub fn text(&self, i: usize) -> &str {
        let s = self.spans[i];
        std::str::from_utf8(&self.src[s.start as usize..s.end as usize]).unwrap_or("?")
    }
}
