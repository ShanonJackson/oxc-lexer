use oxc_span::Span;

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
    /// The same in the numbering of `jl::columns`, for `jl` only.
    pub own: &'a [u8],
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

/// The kinds in the numbering of `jl::columns`.
pub fn renumber(pad: &[u8], own: &mut Vec<u8>) {
    use crate::jl::columns::{CASE, CASEN, NUMBER, main::DOT};
    own.reserve(pad.len());
    for &k in pad {
        let x = NUMBER[k as usize];
        // The lexer sees that a word stands behind a dot.
        let x = if x == CASE && own.last() == Some(&DOT) { CASEN } else { x };
        own.push(x);
    }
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
