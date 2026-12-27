//! Names and literals for the functions in types.rs, rare.rs and declarations.rs, which come in two kinds.
//!
//! What the steps call finds the nodes of all names and literals made: `LEAVES`. The functions that read a declaration file make them where they meet them, and
//! most names directly at their place in the node that holds them. That costs less there: a pass in advance has to write them somewhere, and in declarations
//! every third word is something like `string` or `readonly`, whose name nobody asks for. In expressions the pass is worth its time, because the steps
//! need not find out what kind of operand starts somewhere.
//!
//! Without `LEAVES` only what declarations usually consist of is known here. Everything else ends in `unusual`, and the steps read that statement.
use crate::engine::*;
use crate::rare::with_tag;
use crate::simd::{likely, unlikely};
use ast_common::kinds::*;
use ast_common::tag;
use core::arch::x86_64::*;
use oxc_ast::ast::*;

/// The bytes of a name that its hash is made of, by its length up to 16: the first four, the last four, and from 9 bytes on four in the middle. A name of up to
/// three bytes gives its last, middle and first byte twice. Longer names have a rule of their own.
#[repr(align(64))]
struct Pick([[u8; 16]; 32]);
static PICK: Pick = {
    let mut t = [[0x80u8; 16]; 32];
    let mut len = 1;
    while len <= SHORT_NAME as usize {
        let mut i = 0;
        while i < 4 {
            if len >= 4 {
                t[len][i] = i as u8;
                t[len][4 + i] = (len - 4 + i) as u8;
            } else {
                t[len][4 * (i & 1)] = len as u8 - 1;
                t[len][4 * (i & 1) + 1] = (len >> 1) as u8;
                t[len][4 * (i & 1) + 2] = 0;
            }
            if len > 8 {
                t[len][8 + i] = ((len >> 1) - 2 + i) as u8;
            }
            i += 1;
        }
        len += 1;
    }
    Pick(t)
};
const SEEDS: u64 = 0x9E37_79B9 | 0x85EB_CA6B << 32;
const SHORT_NAME: u32 = 16;

/// Kinds whose text is not their name, and in the other bits what ends an expression that is one operand.
const DISGUISED: u8 = 1;
const ENDS: u8 = 2;
/// The same if the token is in the next line. The others there could go on with the expression.
const ENDS_LINE: u8 = 4;
static WHAT: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        if matches!(k, IdentEscaped | PrivateIdent | PrivateIdentEscaped) {
            t[i] |= DISGUISED;
        }
        if matches!(k, Comma | Semi | RBrace | RParen | RBracket | Eof) {
            t[i] |= ENDS;
        }
        if k == Ident || k >= KwBreak && !matches!(k, KwIn | KwInstanceof | KwAs | KwSatisfies | Invalid) {
            t[i] |= ENDS_LINE;
        }
        i += 1;
    }
    t
};

impl<const LEAVES: bool> Core<LEAVES> {
    /// The name that token `i` is as the 32 bytes at `to`. It must not be a reserved word.
    #[inline(always)]
    pub(crate) unsafe fn leaf_to(&mut self, to: *mut u8, i: usize) {
        if LEAVES { copy32(node(*self.val(i)), to) } else { self.write_name(to, i) }
    }
    /// The same for any word.
    #[inline(always)]
    pub(crate) unsafe fn word_to(&mut self, to: *mut u8, i: usize) {
        if LEAVES { copy32(node(self.word(i)), to) } else { self.write_name(to, i) }
    }
    /// The name that token `i` is as a node of its own. It must not be a reserved word.
    #[inline(always)]
    pub(crate) unsafe fn leaf(&mut self, i: usize) -> u64 {
        if LEAVES { *self.val(i) } else { self.word(i) }
    }
    /// The literal at `i`, or `this`.
    #[inline(always)]
    pub(crate) unsafe fn literal(&mut self, i: usize) -> u64 {
        if LEAVES { *self.val(i) } else { self.write_literal(i) }
    }
    /// Not what this kind of function can read: if the function was started without leaves, the steps have to read the statement. That holds even if it is a
    /// part of an attempt, which may fail for another reason than it would there.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn unusual(&mut self, i: usize) -> (usize, u64) {
        self.unusual = true;
        self.nothing(i)
    }

    #[inline(always)]
    unsafe fn write_name(&mut self, to: *mut u8, i: usize) {
        let span = *self.spans.add(i);
        let len = (span >> 32) as u32 - span as u32;
        let text = self.src.add(span as u32 as usize);
        w64(to, 0, span);
        w64(to, 8, id(i, 0) as u64);
        w64(to, 16, text as u64);
        if unlikely(len > SHORT_NAME || WHAT[self.kind(i) as usize] & DISGUISED != 0) {
            return self.odd_name(to, i);
        }
        let row = _mm_load_si128(PICK.0.as_ptr().cast::<__m128i>().add((len & 31) as usize));
        let y = _mm_shuffle_epi8(_mm_loadu_si128(text.cast()), row);
        let z = _mm_xor_si128(_mm_xor_si128(y, _mm_unpackhi_epi64(y, y)), _mm_cvtsi64_si128(SEEDS as i64));
        let w = _mm_mul_epu32(z, _mm_srli_epi64::<32>(z));
        let hash = _mm_xor_si128(w, _mm_srli_epi64::<32>(w));
        _mm_storel_epi64(to.add(24).cast(), _mm_unpacklo_epi32(_mm_cvtsi32_si128(len as i32), hash));
    }
    /// Long names, and private ones, whose name starts behind the `#`.
    #[inline(never)]
    unsafe fn odd_name(&mut self, to: *mut u8, i: usize) {
        let mut text = self.text(i);
        match self.kind(i) {
            PrivateIdent => text = &text[1..],
            IdentEscaped | PrivateIdentEscaped => {
                self.unusual(i);
                return;
            }
            _ => {}
        }
        let (s, len) = (text.as_ptr(), text.len());
        if len <= SHORT_NAME as usize {
            to.add(16).cast::<oxc_str::Ident>().write(oxc_str::Ident::from(std::str::from_utf8_unchecked(text)));
            return;
        }
        let at = |i: usize| s.add(i).cast::<u32>().read_unaligned();
        let a = at(0) ^ at(len / 3) ^ SEEDS as u32;
        let b = at(2 * len / 3) ^ at(len - 4) ^ (SEEDS >> 32) as u32;
        let m = a as u64 * b as u64;
        w64(to, 16, s as u64);
        w64(to, 24, len as u64 | (m as u32 ^ (m >> 32) as u32) as u64 * (1 << 32));
    }
    /// A string without escapes as the 48 bytes at `to`: then its value is what stands between the quotes.
    #[inline(always)]
    pub(crate) unsafe fn write_string(&mut self, to: *mut u8, i: usize) {
        let span = *self.spans.add(i);
        let len = ((span >> 32) as u32 - span as u32) as usize;
        let text = self.src.add(span as u32 as usize);
        w64(to, 0, span);
        w64(to, 8, id(i, 0) as u64);
        w64(to, 16, text as u64 + 1);
        w64(to, 24, len as u64 - 2);
        w64(to, 32, text as u64);
        w64(to, 40, len as u64);
        let mut at = 0;
        loop {
            let m = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(text.add(at).cast()), _mm256_set1_epi8(b'\\' as i8))) as u32;
            if unlikely(_bzhi_u32(m, (len - at).min(32) as u32) != 0) {
                self.unusual(i);
            }
            at += 32;
            if likely(at >= len) {
                break;
            }
        }
    }
    /// The same for a part of a template.
    pub(crate) unsafe fn write_part(&mut self, to: *mut u8, i: usize) {
        let tail = matches!(self.kind(i), TemplateNoSub | TemplateTail);
        let from = self.from(i) + 1;
        let len = (self.end(i) - from) as usize - 2 + tail as usize;
        let text = std::slice::from_raw_parts(self.src.add(from as usize), len);
        w64(to, 0, from as u64 | (from as u64 + len as u64) << 32);
        w64(to, 8, id(i, 3) as u64 | (tail as u64) << 32);
        for at in [16, 32] {
            w64(to, at, text.as_ptr() as u64);
            w64(to, at + 8, len as u64);
        }
        // What stands there is not the value then.
        if text.iter().any(|&c| c == b'\\' || c == b'\r') {
            self.unusual(i);
        }
    }
    #[inline(never)]
    unsafe fn write_literal(&mut self, i: usize) -> u64 {
        let k = self.kind(i);
        match k {
            String => {
                let x = self.take(48);
                self.write_string(x, i);
                entry(x, 0, t::STRING)
            }
            TemplateNoSub => {
                let x = self.take(64 + 48);
                self.write_part(x.add(64), i);
                w64(x, 0, *self.spans.add(i));
                w64(x, 8, id(i, 0) as u64);
                self.vector(x.add(16), x.add(64), 1);
                self.vector(x.add(40), std::ptr::null(), 0);
                entry(x, 0, tag!(Expression::TemplateLiteral))
            }
            Number => {
                let span = *self.spans.add(i);
                let len = ((span >> 32) as u32 - span as u32) as usize;
                let text = std::slice::from_raw_parts(self.src.add(span as u32 as usize), len);
                // Digits with at most one dot between them, and so few that both numbers of the quotient are exact: then it is rounded as it has to be.
                // `010` is something else.
                let dot = text.iter().position(|&d| d == b'.').unwrap_or(len - 1);
                let digits = text.iter().enumerate().all(|(i, d)| d.is_ascii_digit() || i == dot && 0 < dot && dot < len - 1);
                if len > 15 || !digits || text[0] == b'0' && len > 1 && dot != 1 {
                    return self.unusual(i).1;
                }
                let all = text.iter().filter(|&&d| d != b'.').fold(0u64, |x, &d| 10 * x + (d - b'0') as u64);
                let value = all as f64 / 10u64.pow((len - 1 - dot) as u32) as f64;
                let x = self.take(40);
                w64(x, 0, span);
                w64(x, 8, id(i, 0) as u64);
                w64(x, 16, text.as_ptr() as u64);
                w64(x, 24, len as u64);
                w64(x, 32, value.to_bits());
                entry(x, 0, t::NUMERIC)
            }
            KwTrue | KwFalse | KwNull | KwThis => {
                let x = self.take(16);
                w64(x, 0, *self.spans.add(i));
                w64(x, 8, id(i, 0) as u64 | ((k == KwTrue) as u64) << 32);
                let tag = match k {
                    KwNull => tag!(Expression::NullLiteral),
                    KwThis => t::THIS,
                    _ => tag!(Expression::BooleanLiteral),
                };
                entry(x, 0, tag)
            }
            _ => self.unusual(i).1,
        }
    }
    /// An assignment expression where there are no leaves: a literal, `-1` or a name like `a.b`, with something behind it that ends it for certain.
    #[inline(never)]
    pub(crate) unsafe fn plain_value(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let k = self.kind(p);
        let mut q = p + 1;
        let v = if k == Ident || is_name(k, ctx) && k != KwAsync {
            let v;
            (q, v) = self.members(p);
            v
        } else if k == Minus && self.kind(q) == Number {
            let v = self.write_literal(q);
            q += 1;
            self.wrap(t::UNARY, p, q, id(p, 2), UnaryOperator::UnaryNegation as u32, v)
        } else {
            self.write_literal(p)
        };
        let what = WHAT[self.kind(q) as usize];
        if likely(what & ENDS != 0) || what & ENDS_LINE != 0 && self.nl(q) { (q, v) } else { self.unusual(q) }
    }
    /// The name at `p` and what stands behind it with dots, `a.b.c`: the token behind it, and the expression.
    #[inline(always)]
    unsafe fn members(&mut self, p: usize) -> (usize, u64) {
        let mut v = self.word(p);
        let mut q = p + 1;
        while self.kind(q) == Dot && self.is(q + 1, NAMED) {
            let x = self.take(64);
            w64(x, 0, self.from(p) as u64 | (self.end(q + 1) as u64) << 32);
            w64(x, 8, id(q + 1, 1) as u64);
            put(&raw const v, x.add(16));
            self.write_name(x.add(32), q + 1);
            v = entry(x, 0, t::STATIC);
            q += 2;
        }
        (q, v)
    }
    /// What the class at `x` extends, at `p`, if that is a name like `a.b` with or without type arguments.
    pub(crate) unsafe fn plainly_extended(&mut self, x: *mut u8, p: usize, ctx: u32) -> usize {
        if !is_name(self.kind(p), ctx) {
            return self.unusual(p).0;
        }
        let (mut q, v) = self.members(p);
        let mut types = 0;
        if self.kind(q) == Lt {
            (q, types) = self.type_arguments(q, ctx);
        }
        put(&raw const v, x.add(80));
        w64(x, 96, types);
        if !matches!(self.kind(q), LBrace | KwImplements) {
            return self.unusual(q).0;
        }
        q
    }
    /// The private name at `i` as the name of a member.
    #[inline(always)]
    pub(crate) unsafe fn private_key(&mut self, i: usize) -> u64 {
        with_tag(self.leaf(i), tag!(PropertyKey::PrivateIdentifier))
    }
}
