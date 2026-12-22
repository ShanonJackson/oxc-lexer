use std::{mem::MaybeUninit, slice};

use oxc_simd::{Cpu, DynCpu, cpu_multiversion};
use oxc_span::Span;

use crate::{
    PAD,
    token::{SPAN_SENTINELS, TokenKind, debug_assert_kind_bytes, tk},
};

use crate::pipeline::{bitmap::Bitmap, find::ByteSet, kinds::Kinds, lex::Lex};

mod generic;
mod pair_luts;
mod simd;
mod values;

#[cfg(test)]
mod tests;

use generic::write_tokens_generic;
use simd::write_tokens_simd;

pub use simd::Stage;
pub use values::lanes_post;

/// The kinds of the tokens that aren't in the output. A hashbang comment is.
const TRIVIA: ByteSet<4> =
    ByteSet::new([tk!(LineComment), tk!(BlockComment), tk!(Whitespace), tk!(LineTerminator)]);

/// Fill kinds and spans with the significant tokens, then the sentinels; returns the token count.
#[cpu_multiversion]
#[inline(never)]
pub fn compress(
    lex: Lex,
    stage: &mut Stage,
    out_kinds: &mut Vec<TokenKind>,
    out_spans: &mut Vec<Span>,
    cpu: impl Cpu,
) -> usize {
    let Lex { src, bitmaps, kinds, .. } = lex;
    // Can't wrap: n + PAD fits in the source slice, and SPAN_SENTINELS is small.
    let capacity = src.len() + PAD + SPAN_SENTINELS;
    out_kinds.clear();
    out_kinds.reserve(capacity);
    out_spans.clear();
    out_spans.reserve(capacity);
    let spans = out_spans.spare_capacity_mut();
    let sig_kinds = kind_slots(out_kinds.spare_capacity_mut());
    let w = write_tokens(src.len(), bitmaps.token_start, kinds, stage, spans, sig_kinds, cpu);
    let len = w + SPAN_SENTINELS;
    let end = Span::new(src.len() as u32, src.len() as u32);
    spans[w..len].copy_from_slice(&[MaybeUninit::new(end); SPAN_SENTINELS]);
    sig_kinds[w..len].copy_from_slice(&[MaybeUninit::new(tk!(Eof)); SPAN_SENTINELS]);
    // SAFETY: write_tokens filled each slot below w with a Kinds byte, and the sentinels follow.
    unsafe {
        debug_assert_kind_bytes(slice::from_raw_parts(out_kinds.as_ptr().cast::<u8>(), len));
        out_kinds.set_len(len);
        out_spans.set_len(len);
    }
    w
}

/// The kind slots as bytes, for the kernels to fill from the staged kinds.
fn kind_slots(slots: &mut [MaybeUninit<TokenKind>]) -> &mut [MaybeUninit<u8>] {
    // SAFETY: TokenKind is repr(u8), and a MaybeUninit byte may hold any value.
    unsafe { slice::from_raw_parts_mut(slots.as_mut_ptr().cast(), slots.len()) }
}

/// Write the tokens that aren't trivia to every slot below the returned count, which compress
/// relies on.
#[cpu_multiversion]
#[inline(always)]
fn write_tokens(
    src_len: usize,
    token_start: Bitmap,
    kinds: Kinds,
    stage: &mut Stage,
    spans: &mut [MaybeUninit<Span>],
    sig_kinds: &mut [MaybeUninit<u8>],
    cpu: impl Cpu,
) -> usize {
    match DynCpu::from(cpu) {
        DynCpu::Avx2(cpu) => {
            write_tokens_simd(src_len, token_start, kinds, stage, spans, sig_kinds, cpu)
        }
        DynCpu::Neon(cpu) => {
            write_tokens_simd(src_len, token_start, kinds, stage, spans, sig_kinds, cpu)
        }
        DynCpu::Simd128(cpu) => {
            write_tokens_simd(src_len, token_start, kinds, stage, spans, sig_kinds, cpu)
        }
        DynCpu::Generic(_) => write_tokens_generic(src_len, token_start, kinds, spans, sig_kinds),
    }
}

/// Write a token to a slot. Returns 1 if it's kept, or 0 if it's trivia, which the next token has
/// to be written over.
#[inline(always)]
fn write_token(
    span: Span,
    kind: u8,
    slot: usize,
    spans: &mut [MaybeUninit<Span>],
    sig_kinds: &mut [MaybeUninit<u8>],
) -> usize {
    spans[slot].write(span);
    sig_kinds[slot].write(kind);
    usize::from(!TRIVIA.contains(kind))
}
