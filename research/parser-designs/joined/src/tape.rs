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

/// Makes room for `n` entries; what was there is lost. The system hands out zeroed pages as they are touched, while `resize` would write
/// all of them, for every file that is larger than those before.
pub fn room<T: Clone + Default>(v: &mut Vec<T>, n: usize) {
    if v.len() < n {
        *v = vec![T::default(); n.max(2 * v.len())];
    }
}

/// The kinds in the numbering of `jl::columns`. A lexer that numbers its kinds this way makes this pass unnecessary.
#[inline(never)]
pub fn renumber(pad: &[u8], own: &mut Vec<u8>) {
    use crate::jl::columns::{CASE, CASEN, NUMBER, main::DOT};
    use crate::simd::*;
    let n = pad.len();
    own.clear();
    own.reserve(n + 32);
    // SAFETY: there is room for the last block, which is read from a copy.
    unsafe {
        let to = own.as_mut_ptr();
        let mut before = zero();
        for i in (0..n).step_by(32) {
            let x = if i + 32 <= n {
                ld(pad.as_ptr().add(i))
            } else {
                let mut last = [crate::kinds::Eof; 32];
                last[..n - i].copy_from_slice(&pad[i..]);
                ld(last.as_ptr())
            };
            let v = lut_kind(&NUMBER, x);
            // The lexer sees that a word stands behind a dot.
            let named = and(eq(v, b(CASE)), eq(prev1(v, before), b(DOT)));
            sv(to.add(i), sel(v, b(CASEN), named));
            before = v;
        }
        own.set_len(n);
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
