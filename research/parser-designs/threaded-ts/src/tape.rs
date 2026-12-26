//! What the parser reads and writes.
use oxc_span::Span;

/// The lexer's output as the parser reads it.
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
    /// `kinds` again with 64 readable bytes in front and 128 behind.
    pub pad: &'a [u8],
}

impl Tape<'_> {
    pub fn padded_kinds(&self) -> *const u8 {
        assert!(self.pad.len() >= self.n + 192);
        self.pad[64..].as_ptr()
    }
}

/// The tree: for every token what it is, and one past the last token of what it opens.
#[derive(Default)]
pub struct Out {
    pub role: Vec<u8>,
    pub link: Vec<u32>,
}

impl Out {
    pub fn with_len(n: usize) -> Self {
        Self { role: vec![0; n + 64], link: vec![0; n + 64] }
    }
}
