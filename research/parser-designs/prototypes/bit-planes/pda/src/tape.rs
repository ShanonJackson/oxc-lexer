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
    let opts = LexOptions { source_type_module: input.module, ..Default::default() };
    LEXER.with_borrow_mut(|l| l.lex(&input.bytes, input.len, opts, tokens));
}

/// The kinds with room around them.
/// Behind them a bit per token: a line ends in front of it.
pub fn pad_kinds(input: &Input, tokens: &Tokens) -> Vec<u8> {
    let n = tokens.token_count();
    let mut v = vec![TokenKind::Semi as u8; 64];
    v.extend(tokens.kinds()[..n].iter().map(|&k| k as u8));
    v.resize(n + 64 + 128, TokenKind::Eof as u8);
    push_lines(&mut v, tokens.spans(), &input.bytes, n);
    v
}

/// Appends the bits for tokens `0..=n` and room to read 64 more.
fn push_lines(v: &mut Vec<u8>, spans: &[Span], src: &[u8], n: usize) {
    let at = v.len();
    v.resize(at + n / 8 + 1 + 16, 0);
    for i in 1..=n {
        let s = &src[spans[i - 1].end as usize..spans[i].start as usize];
        let nl = s.iter().enumerate().any(|(j, &c)| c == b'\n' || c == b'\r' || (c == 0xE2 && s[j + 1] == 0x80 && matches!(s[j + 2], 0xA8 | 0xA9)));
        v[at + i / 8] |= (nl as u8) << (i % 8);
    }
}

pub fn tape<'a>(input: &'a Input, tokens: &'a Tokens, pad: &'a [u8]) -> Tape<'a> {
    let kinds: &[TokenKind] = tokens.kinds();
    // SAFETY: TokenKind is repr(u8).
    let kinds = unsafe { std::slice::from_raw_parts(kinds.as_ptr().cast::<u8>(), kinds.len()) };
    Tape { kinds, spans: tokens.spans(), src: &input.bytes, n: tokens.token_count(), module: input.module, pad }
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
    /// A bit per token, `n + 1` of them: a line ends in front of it.
    pub fn lines(&self) -> *const u8 {
        self.pad[self.n + 192..self.n + 192 + self.n / 8 + 9].as_ptr()
    }
    #[inline(always)]
    pub unsafe fn line(&self, i: usize) -> bool {
        // SAFETY: the bits lie behind the kinds, see `pad_kinds`.
        unsafe { *self.pad.as_ptr().add(self.n + 192 + i / 8) >> (i % 8) & 1 != 0 }
    }
}
