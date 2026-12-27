//! Names and literals. With `LEAVES` their nodes exist already, and a rule takes them from `val`; without it they are made here, at the place where the rule
//! meets them. The nodes are the same, down to their ids.
//!
//! The lexer has tables for the values of numbers, strings and so on, in the order of the tokens. Since the rules read a program from left to right, one
//! place per table is all that has to be known; an attempt that fails has to put them back.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::Val;
use ast_common::tag;
use core::arch::x86_64::*;
use oxc_ast::ast::*;
use oxc_str::{Ident as Name, JSStr, Str};
use std::ptr::NonNull;

/// The bytes of a name that its hash is made of, by the lower five bits of its length: the first four, the last four, and from 9 bytes on four in the
/// middle. A name of up to three bytes gives its last, middle and first byte twice. Names of more than 16 bytes have a rule of their own.
#[repr(align(64))]
struct Pick([[u8; 16]; 32]);
static PICK: Pick = {
    let mut t = [[0x80u8; 16]; 32];
    let mut len = 1;
    while len <= 16 {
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
/// The most bytes that this holds for.
pub(crate) const USUAL: u32 = 16;
/// A token's place, length and text.
#[derive(Clone, Copy)]
pub(crate) struct Word {
    span: u64,
    pub len: u32,
    text: *const u8,
}

/// The hash of a name of more than 16 bytes.
unsafe fn long_hash(s: *const u8, len: usize) -> u32 {
    let at = |i: usize| s.add(i).cast::<u32>().read_unaligned();
    let a = at(0) ^ at(len / 3) ^ SEEDS as u32;
    let b = at(2 * len / 3) ^ at(len - 4) ^ (SEEDS >> 32) as u32;
    let m = a as u64 * b as u64;
    m as u32 ^ (m >> 32) as u32
}

/// What a kind of literal looks like as a variant of `Expression`.
static TAGS: [u8; 256] = {
    let mut t = [0; 256];
    t[KwThis as usize] = tag!(Expression::ThisExpression);
    t[KwNull as usize] = tag!(Expression::NullLiteral);
    t[KwTrue as usize] = tag!(Expression::BooleanLiteral);
    t[KwFalse as usize] = tag!(Expression::BooleanLiteral);
    t[KwSuper as usize] = SUPER;
    t
};

impl<'a, const LEAVES: bool> Parser<'a, '_, LEAVES> {
    /// The operand that is just the token at `p`, a name or a literal.
    #[inline(always)]
    pub(crate) unsafe fn leaf(&mut self, p: usize) -> Val {
        if LEAVES {
            return *self.val.add(p);
        }
        let k = self.k(p);
        if k == Ident {
            return self.name(p);
        }
        self.other_leaf(p, k)
    }
    /// `this`, `null`, `true` or `false`
    #[inline(always)]
    pub(crate) unsafe fn word_literal(&mut self, p: usize, k: u8) -> Val {
        let node = self.take(16);
        *node.cast::<u64>() = *self.spans.add(p);
        *node.cast::<u64>().add(1) = id(p, 0) as u64 | ((k == KwTrue) as u64) << 32;
        Val::new(*TAGS.get_unchecked(k as usize), node)
    }
    #[inline(never)]
    pub(crate) unsafe fn other_leaf(&mut self, p: usize, k: u8) -> Val {
        match k {
            String => self.string(p),
            Number | Decimal | Float | Binary | Octal | Hex => self.number(p),
            KwThis | KwNull | KwTrue | KwFalse | KwSuper => self.word_literal(p, k),
            TemplateNoSub => {
                let quasi = self.element(p).cast();
                let node = self.node(64, p, p + 1, id(p, 0), 0);
                ast_common::raw::vector(node.add(16), quasi, 1, self.arena);
                self.empty(node.add(40));
                Val::new(TEMPLATE, node)
            }
            BigInt => {
                let digits = self.bigint_text();
                let raw = Str::from(self.text(p));
                let x = BigIntLiteral::new(self.span(p, p + 1), digits.unwrap_or(raw), Some(raw), &self.with(id(p, 0)));
                self.put(tag!(Expression::BigIntLiteral), x)
            }
            RegExp => {
                let flags = self.input.tokens.regex_flags()[self.read.regexes];
                self.read.regexes += 1;
                let raw = self.text(p);
                let text = Str::from(&raw[1..raw.len() - 1 - flags.bits().count_ones() as usize]);
                let regex = oxc_ast::ast::RegExp { pattern: RegExpPattern { text, pattern: None }, flags };
                let x = RegExpLiteral::new(self.span(p, p + 1), regex, Some(Str::from(raw)), &self.with(id(p, 0)));
                self.put(tag!(Expression::RegExpLiteral), x)
            }
            _ => self.name(p),
        }
    }

    /// The name at `p` as an expression. It must be one that is no reserved word.
    #[inline(always)]
    pub(crate) unsafe fn name(&mut self, p: usize) -> Val {
        if LEAVES {
            return *self.val.add(p);
        }
        let node = self.take(32);
        self.make_name(node, p);
        Val::new(NAME, node)
    }
    /// Another node for the name at `p`, which can be a reserved word, at a place inside of a node. `which` is the id, 0 for the first node.
    #[inline(always)]
    pub(crate) unsafe fn name_at(&mut self, node: *mut u8, p: usize, which: u32) {
        if LEAVES && !matches!(self.k(p), KwBreak..KwYield) {
            _mm256_storeu_si256(node.cast(), _mm256_loadu_si256((*self.val.add(p)).node().cast()));
        } else {
            self.make_name(node, p);
        }
        *node.add(8).cast::<u32>() = id(p, which);
    }
    /// The name at `p`, perhaps a reserved word, as a node of its own.
    #[inline(always)]
    pub(crate) unsafe fn key_name(&mut self, p: usize) -> *mut u8 {
        if LEAVES && !matches!(self.k(p), KwBreak..KwYield) {
            return (*self.val.add(p)).node();
        }
        let node = self.take(32);
        self.make_name(node, p);
        node
    }

    /// The name at `p` as a node of its own at a place inside of a node, when there is a dot in front of it: then the leaf is a member expression.
    #[inline(always)]
    pub(crate) unsafe fn name_behind_dot(&mut self, node: *mut u8, p: usize) {
        if LEAVES { copy((*self.val.add(p)).node().add(32), node, 4) } else { self.make_name(node, p) }
    }

    /// Span, id and name, the 32 bytes that all nodes of names have in common.
    #[inline(always)]
    pub(crate) unsafe fn make_name(&mut self, node: *mut u8, p: usize) {
        if matches!(self.k(p), IdentEscaped | PrivateIdent | PrivateIdentEscaped) {
            return self.disguised(node, p);
        }
        let word = self.word(p);
        if word.len <= USUAL { self.fill_name(node, p, word, self.usual_hash(word)) } else { self.make_long_name(node, p) }
    }
    #[inline(never)]
    unsafe fn make_long_name(&mut self, node: *mut u8, p: usize) {
        let word = self.word(p);
        let hash = long_hash(word.text, word.len as usize);
        self.fill_name(node, p, word, _mm_cvtsi64_si128(word.len as i64 | (hash as i64) << 32));
    }
    /// The name at `p` if it is just an identifier that is not very long.
    #[inline(always)]
    pub(crate) unsafe fn usual_name(&mut self, p: usize) -> Option<Val> {
        if self.k(p) != Ident {
            return None;
        }
        if LEAVES {
            return Some(*self.val.add(p));
        }
        let word = self.word(p);
        if word.len > USUAL {
            return None;
        }
        let node = self.take(32);
        self.fill_name(node, p, word, self.usual_hash(word));
        Some(Val::new(NAME, node))
    }
    #[inline(always)]
    pub(crate) unsafe fn word(&self, p: usize) -> Word {
        let span = *self.spans.add(p);
        let start = span as u32;
        Word { span, len: (span >> 32) as u32 - start, text: self.src.add(start as usize) }
    }
    /// Length and hash of a word that is not too long, as they stand in the node.
    #[inline(always)]
    pub(crate) unsafe fn usual_hash(&self, word: Word) -> __m128i {
        let y = _mm_shuffle_epi8(_mm_loadu_si128(word.text.cast()), _mm_load_si128(PICK.0.as_ptr().cast::<__m128i>().add((word.len & 31) as usize)));
        let z = _mm_xor_si128(_mm_xor_si128(y, _mm_unpackhi_epi64(y, y)), _mm_cvtsi64_si128(SEEDS as i64));
        let w = _mm_mul_epu32(z, _mm_srli_epi64::<32>(z));
        _mm_unpacklo_epi32(_mm_cvtsi32_si128(word.len as i32), _mm_xor_si128(w, _mm_srli_epi64::<32>(w)))
    }
    #[inline(always)]
    pub(crate) unsafe fn fill_name(&self, node: *mut u8, p: usize, word: Word, len_and_hash: __m128i) {
        let node = node.cast::<u64>();
        *node = word.span;
        *node.add(1) = id(p, 0) as u64;
        *node.add(2) = word.text as u64;
        _mm_storel_epi64(node.add(3).cast(), len_and_hash);
    }
    /// A name with escapes, or one with a `#`, which does not belong to it.
    #[cold]
    #[inline(never)]
    unsafe fn disguised(&mut self, node: *mut u8, p: usize) {
        let text = if self.k(p) == PrivateIdent {
            &self.text(p)[1..]
        } else {
            let (before, at) = self.read.names;
            let between = |from: usize, to: usize| self.input.kinds[from..to].iter().filter(|&&k| matches!(k, IdentEscaped | PrivateIdentEscaped)).count();
            let before = if at <= p { before + between(at, p) } else { before - between(p, at) };
            self.read.names = (before, p);
            let s = self.input.tokens.atoms()[before];
            self.decoded(s.start(), s.end(), false).as_str().unwrap_or("")
        };
        *node.cast::<u64>() = *self.spans.add(p);
        // The upper half is the reference or symbol of other names, which there is none of yet.
        *node.cast::<u64>().add(1) = id(p, 0) as u64;
        node.add(16).cast::<Name>().write(Name::from(text));
    }

    /// Text that the lexer has decoded.
    unsafe fn decoded(&self, from: u32, to: u32, lone: bool) -> JSStr<'a> {
        if from == to {
            return JSStr::empty();
        }
        // The lexer writes UTF-8 with lone surrogates in three bytes each.
        JSStr::from_bytes_unchecked(std::slice::from_raw_parts(self.cooked.add(from as usize), (to - from) as usize), lone)
    }
    unsafe fn bigint_text(&mut self) -> Option<Str<'a>> {
        let s = self.input.tokens.bigints()[self.read.bigints];
        self.read.bigints += 1;
        self.decoded(s.start(), s.end(), false).as_arena_str()
    }

    #[inline(always)]
    pub(crate) unsafe fn number(&mut self, p: usize) -> Val {
        if LEAVES {
            return *self.val.add(p);
        }
        let node = self.take(40);
        let word = self.word(p);
        *node.cast::<u64>() = word.span;
        *node.cast::<u64>().add(1) = id(p, 0) as u64;
        *node.cast::<u64>().add(2) = word.text as u64;
        *node.cast::<u64>().add(3) = word.len as u64;
        *node.cast::<f64>().add(4) = *self.input.tokens.numbers().get_unchecked(self.read.numbers);
        self.read.numbers += 1;
        Val::new(NUMBER, node)
    }

    #[inline(always)]
    pub(crate) unsafe fn string(&mut self, p: usize) -> Val {
        if LEAVES {
            return *self.val.add(p);
        }
        let node = self.take(48);
        self.make_string(node, p);
        Val::new(STRING, node)
    }
    /// The literal at `p` at a place inside of a node.
    #[inline(always)]
    pub(crate) unsafe fn string_at(&mut self, node: *mut u8, p: usize) {
        if LEAVES { copy((*self.val.add(p)).node(), node, 6) } else { self.make_string(node, p) }
    }
    #[inline(always)]
    unsafe fn make_string(&mut self, node: *mut u8, p: usize) {
        let word = self.word(p);
        *node.cast::<u64>() = word.span;
        *node.cast::<u64>().add(1) = id(p, 0) as u64;
        // Where the decoded text starts, where it ends, and in the highest bit whether it holds a surrogate without the other one
        let string = self.input.tokens.strings().as_ptr().add(self.read.strings).cast::<u64>().read_unaligned();
        self.read.strings += 1;
        let from = string as u32 as u64;
        *node.cast::<u64>().add(2) = self.cooked as u64 + from;
        *node.cast::<u64>().add(3) = (string >> 32 & 0x7FFF_FFFF) - from | string >> 63 << 32;
        *node.cast::<u64>().add(4) = word.text as u64;
        *node.cast::<u64>().add(5) = word.len as u64;
    }
    /// The string at `p` for a typed constructor.
    pub(crate) unsafe fn string_literal(&mut self, p: usize) -> StringLiteral<'a> {
        self.string(p).node().cast::<StringLiteral>().read()
    }

    /// The part of a template that is the token at `p`: a `TemplateElement` of 48 bytes, to be copied into the list of the literal.
    #[inline(always)]
    pub(crate) unsafe fn element(&mut self, p: usize) -> *mut u8 {
        if LEAVES && self.k(p) != TemplateNoSub { (*self.val.add(p)).node() } else { self.make_element(p) }
    }
    #[inline(never)]
    unsafe fn make_element(&mut self, p: usize) -> *mut u8 {
        let s = self.input.tokens.templates()[self.read.templates];
        self.read.templates += 1;
        let tail = matches!(self.k(p), TemplateNoSub | TemplateTail);
        let mut span = self.span(p, p + 1);
        span.start += 1;
        span.end -= 2 - tail as u32;
        let text = &self.input.text[span.start as usize..span.end as usize];
        let cooked = (!s.cooked_invalid()).then(|| self.decoded(s.start(), s.end(), s.lone_surrogates()));
        if cooked.is_none() {
            self.illegal.push(p as u32);
        }
        let with = self.with(id(p, 3));
        // Lines of a template end with `\n` whatever the file says.
        let raw = match text.contains('\r') {
            true => Str::from_str_in(&text.replace("\r\n", "\n").replace('\r', "\n"), &with),
            false => Str::from(text),
        };
        self.put(0, TemplateElement::new(span, TemplateElementValue { raw, cooked }, tail, &with)).node()
    }
    /// A node for a field of a typed constructor.
    pub(crate) unsafe fn boxed<T>(&self, v: Val) -> oxc_allocator::Box<'a, T> {
        std::mem::transmute::<NonNull<u8>, oxc_allocator::Box<'a, T>>(NonNull::new_unchecked(v.node()))
    }
}
