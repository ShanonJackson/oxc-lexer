//! What the lexer hands to the parser, and where the parser writes the tree.
use oxc_lexer::{TokenKind, Tokens};
use oxc_span::Span;

/// The lexer's output as the parser reads it.
pub struct Tape<'a> {
    pub spans: &'a [Span],
    /// With `oxc_lexer::PAD` zero bytes at the end.
    pub src: &'a [u8],
    pub n: usize,
    pub module: bool,
    /// The kinds of all tokens with 64 readable bytes in front and 128 times `Eof` behind them, as the lexer could hand them out.
    pad: Vec<u8>,
}
impl<'a> Tape<'a> {
    pub fn new(src: &'a [u8], tokens: &'a Tokens, module: bool) -> Self {
        let n = tokens.token_count();
        let mut pad = vec![TokenKind::Semi as u8; 64];
        pad.extend(tokens.kinds()[..n].iter().map(|&k| k as u8));
        pad.resize(n + 64 + 128, TokenKind::Eof as u8);
        Self { spans: tokens.spans(), src, n, module, pad }
    }
    pub fn padded_kinds(&self) -> *const u8 {
        self.pad[64..].as_ptr()
    }
}

/// Most tokens a file may have.
pub const MAX_TOKENS: usize = 1 << 23;
/// Between two lanes, so that the entries of one token do not compete for the same sets of the cache.
const GAP: usize = 64 * 37;
/// Bytes from the start of the arena to the lanes: the parser's own, the links, the roles. Because these are constants, the parser reaches all three
/// from one pointer.
pub const INFO_AT: usize = 4096;
pub const LINK_AT: usize = INFO_AT + 2 * MAX_TOKENS + GAP;
pub const ROLE_AT: usize = LINK_AT + 4 * MAX_TOKENS + GAP;
const SIZE: usize = ROLE_AT + MAX_TOKENS + GAP;

/// The tree, and the parser's own lane of two bytes per token, in one piece of address space. Pages that nobody touches cost nothing.
pub struct Out {
    base: *mut u8,
    raw: *mut u8,
}
// SAFETY: it owns the memory.
unsafe impl Send for Out {}

impl Out {
    fn layout() -> std::alloc::Layout {
        // Aligned by hand: `alloc_zeroed` touches every page if it is asked for more than 16.
        std::alloc::Layout::from_size_align(SIZE + 4096, 16).unwrap()
    }
    /// The largest file there is room for.
    pub fn room(&self) -> usize {
        MAX_TOKENS - 1024
    }
    /// Start of the arena, aligned to a page.
    pub fn base(&mut self) -> *mut u8 {
        self.base
    }
    /// Role of every token (`roles.rs`).
    pub fn roles(&self) -> &[u8] {
        // SAFETY: inside of the arena, and always initialised.
        unsafe { std::slice::from_raw_parts(self.base.add(ROLE_AT), MAX_TOKENS) }
    }
    /// Link of every token whose role has one.
    pub fn links(&self) -> &[u32] {
        // SAFETY: inside of the arena, aligned, and always initialised.
        unsafe { std::slice::from_raw_parts(self.base.add(LINK_AT).cast(), MAX_TOKENS) }
    }
}
impl Default for Out {
    fn default() -> Self {
        // SAFETY: the layout has a size, and `raw` has 4096 bytes more than the arena needs.
        unsafe {
            let raw = std::alloc::alloc_zeroed(Self::layout());
            assert!(!raw.is_null());
            Self { base: raw.add(raw.align_offset(4096)), raw }
        }
    }
}
impl Drop for Out {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout.
        unsafe { std::alloc::dealloc(self.raw, Self::layout()) }
    }
}
