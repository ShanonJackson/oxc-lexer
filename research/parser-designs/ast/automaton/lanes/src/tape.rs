use oxc_span::Span;

/// The lexer's output as the automaton reads it.
#[derive(Clone, Copy)]
pub struct Tape<'a> {
    /// `n` kinds, then 8 Eof entries.
    pub kinds: &'a [u8],
    pub spans: &'a [Span],
    pub src: &'a [u8],
    pub n: usize,
    pub module: bool,
    /// `kinds` again with 64 readable bytes in front and behind, as the lexer hands it out.
    pub pad: &'a [u8],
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

pub struct Out {
    pub role: Vec<u8>,
    /// For `rdl` only
    pub link: Vec<u32>,
}
impl Out {
    pub fn with_len(n: usize) -> Self {
        Self { role: vec![0; n + 64], link: vec![0; n + 64] }
    }
}

/// Makes room for `n` entries; what was there is lost. The system hands out zeroed pages as they are touched, while `resize` would write
/// all of them, for every file that is larger than those before.
#[inline(always)]
pub fn room<T: Clone + Default>(v: &mut Vec<T>, n: usize) {
    if v.len() < n {
        grow(v, n);
    }
}
#[cold]
#[inline(never)]
fn grow<T: Clone + Default>(v: &mut Vec<T>, n: usize) {
    *v = vec![T::default(); n.max(2 * v.len())];
}
