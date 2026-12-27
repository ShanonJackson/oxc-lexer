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

/// Most tokens a file may have.
pub const MAX_TOKENS: usize = 1 << 23;
/// Between two lanes, so that the same token's entries do not compete for the same cache sets.
const GAP: usize = 64 * 37;
/// Bytes from the start of the arena to the lanes. They are constants, so one register can serve all lanes.
pub const INFO_AT: usize = 4096;
pub const LINK_AT: usize = INFO_AT + 4 * MAX_TOKENS + GAP;
pub const ROLE_AT: usize = LINK_AT + 4 * MAX_TOKENS + GAP;
const SIZE: usize = ROLE_AT + MAX_TOKENS + GAP;

/// The tree, and a lane of four bytes per token for the parser's own use, in one piece of memory. Untouched pages cost nothing.
pub struct Out {
    pub role: &'static mut [u8],
    pub link: &'static mut [u32],
    /// The arena, aligned to a page.
    pub base: *mut u8,
    raw: *mut u8,
}

impl Out {
    fn layout() -> std::alloc::Layout {
        // Aligned by hand: `alloc_zeroed` touches every page if it is asked for more than 16.
        std::alloc::Layout::from_size_align(SIZE + 4096, 16).unwrap()
    }
    /// The largest file there is room for.
    pub fn room(&self) -> usize {
        self.role.len() - 64
    }
    pub fn base(&mut self) -> *mut u8 {
        self.base
    }
    pub fn with_len(n: usize) -> Self {
        assert!(n + 1024 < MAX_TOKENS);
        // SAFETY: both lanes lie inside of the allocation, which lives as long as they do.
        unsafe {
            let raw = std::alloc::alloc_zeroed(Self::layout());
            assert!(!raw.is_null());
            let base = raw.add(raw.align_offset(4096));
            Self {
                role: std::slice::from_raw_parts_mut(base.add(ROLE_AT), n + 64),
                link: std::slice::from_raw_parts_mut(base.add(LINK_AT).cast(), n + 64),
                base,
                raw,
            }
        }
    }
}
impl Drop for Out {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout.
        unsafe { std::alloc::dealloc(self.raw, Self::layout()) }
    }
}

pub fn lex(input: &Input, tokens: &mut Tokens) {
    let opts = LexOptions { source_type_module: input.module, ..Default::default() };
    Lexer::new().lex(&input.bytes, input.len, opts, tokens);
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
}
