//! All names and literals of a program at once, before anything is parsed.
//!
//! A parser spends much of its time on the leaves: finding out which kind of token starts an operand is a branch that nobody can predict, and the
//! work behind it (the hash of the name, the value of the number) is the same every time. Here each kind of leaf has a loop of its own that walks over
//! the bits of a mask, so that nothing has to be predicted but the end of the loop, once for 64 tokens.
//!
//! A chain like `a.b.c` is a leaf as well: a name behind a dot gets the member expression that it is the property of, with the leaf in front of the dot
//! as its object. If something else stands there, `f().b`, the parser fills in the object and the start when it gets there (`Leaf::attach`).
//!
//! Every name gets its node, whatever it turns out to be: the nodes of references, bindings, labels and property names all look the same.
use crate::kinds::*;
use crate::raw::Val;
use crate::{Input, build::WithId, tag};
use core::arch::x86_64::*;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_str::{Ident as Name, JSStr, Str};

pub const IDENTIFIER: u8 = tag!(Expression::Identifier);
pub const STATIC: u8 = tag!(Expression::StaticMemberExpression);
pub const PRIVATE: u8 = tag!(Expression::PrivateFieldExpression);
const _: () = assert!(PRIVATE == STATIC + 1 && PrivateIdentEscaped == PrivateIdent | 16);

/// The most memory that the leaves of the program can take: a template without a substitution needs 112 bytes, and all decoded text is copied.
pub fn most(input: &Input) -> usize {
    112 * input.n + input.tokens.cooked_bytes().len() + 256
}

/// Ids of nodes: four for every token. The first is that of the name or literal, or of the property in a member expression, which has the second one.
#[inline(always)]
pub const fn id(token: usize, which: u32) -> u32 {
    4 * token as u32 + 4 + which
}

// What a kind of token is, to be read out of a table by a shuffle.
const NAME: u8 = 0x80;
const LITERAL: u8 = 0x40;
/// Not so frequent: templates and their parts, regular expressions and big integers.
const ODD: u8 = 0x20;
/// A name behind a dot.
const DOTTED: u8 = 0x10;
/// A name that is not written like that: with an escape, or with a `#` in front of it.
const DISGUISED: u8 = 0x08;

const _: () = assert!(KwUsing > KwUnknown && KwUsing < 208);
static FLAGS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = KwBreak as usize;
    while i <= KwUsing as usize {
        t[i] = DOTTED;
        // Contextual keywords, and what is one only in some places
        if i >= KwYield as usize {
            t[i] |= NAME;
        }
        i += 1;
    }
    t[Ident as usize] = NAME | DOTTED;
    t[IdentEscaped as usize] = NAME | DOTTED | DISGUISED;
    t[PrivateIdent as usize] = NAME | DOTTED | DISGUISED;
    t[PrivateIdentEscaped as usize] = NAME | DOTTED | DISGUISED;
    macro_rules! all { ($flags:expr, $($k:ident)+) => { $(t[$k as usize] |= $flags;)+ }; }
    // The lexer has kinds for strings and templates with escapes but does not use them.
    all!(LITERAL, Number Decimal Float Binary Octal Hex String KwThis KwNull KwTrue KwFalse KwSuper);
    all!(ODD, BigInt RegExp TemplateNoSub TemplateHead TemplateMiddle TemplateTail);
    t
};

#[derive(Clone, Copy)]
#[repr(C)]
struct Literal {
    size: u8,
    tag: u8,
    number: u8,
    string: u8,
}
static LITERALS: [Literal; 256] = {
    let mut t = [Literal { size: 0, tag: 0, number: 0, string: 0 }; 256];
    macro_rules! all { ($size:literal $variant:ident $number:literal $string:literal: $($k:ident)+) => {
        $(t[$k as usize] = Literal { size: $size, tag: tag!(Expression::$variant), number: $number, string: $string };)+
    }; }
    all!(16 ThisExpression 0 0: KwThis);
    all!(16 NullLiteral 0 0: KwNull);
    all!(16 BooleanLiteral 0 0: KwTrue KwFalse);
    all!(16 Super 0 0: KwSuper);
    all!(40 NumericLiteral 1 0: Number Decimal Float Binary Octal Hex);
    all!(48 StringLiteral 0 1: String);
    t
};

/// The bytes of a name that its hash is made of, by the lower five bits of its length: the first four, the last four, and from 9 bytes on four in the
/// middle. A name of up to three bytes gives its last, middle and first byte twice. Names of more than 16 bytes get their hash later.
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
            }
            if len > 8 {
                t[len][8 + i] = ((len >> 1) - 2 + i) as u8;
            }
            i += 1;
        }
        if len < 4 {
            let mut half = 0;
            while half < 8 {
                t[len][half] = len as u8 - 1;
                t[len][half + 1] = (len >> 1) as u8;
                t[len][half + 2] = 0;
                half += 4;
            }
        }
        len += 1;
    }
    Pick(t)
};
const SEEDS: u64 = 0x9E37_79B9 | 0x85EB_CA6B << 32;

/// The hash of a name of more than 16 bytes.
#[inline(always)]
unsafe fn long_hash(s: *const u8, len: usize) -> u32 {
    let at = |i: usize| s.add(i).cast::<u32>().read_unaligned();
    let a = at(0) ^ at(len / 3) ^ SEEDS as u32;
    let b = at(2 * len / 3) ^ at(len - 4) ^ (SEEDS >> 32) as u32;
    let m = a as u64 * b as u64;
    m as u32 ^ (m >> 32) as u32
}

/// An object that can be looked at where there is none: it starts at 0.
#[repr(align(64))]
struct Nothing([u8; 64]);
static NOTHING: Nothing = Nothing([0; 64]);

/// How far the lexer's tables have been read.
#[derive(Default, Clone, Copy)]
struct Read {
    numbers: usize,
    strings: usize,
    bigints: usize,
    templates: usize,
    atoms: usize,
    regexes: usize,
}

/// The pass over the tokens.
pub struct Leaves {
    /// For each token the node of the leaf that ends with it, or something that can be looked at. For the parts of a template this is their
    /// `TemplateElement`, which has to be copied into the list of the literal; one without substitutions is complete.
    pub val: *mut Val,
    /// The next free address, a multiple of 8.
    pub bump: *mut u8,
    read: Read,
    /// The lexer's decoded text, in the arena.
    cooked: *const u8,
    /// Parts of templates with escapes that are illegal unless a tag stands in front of the template.
    pub illegal: Vec<u32>,
}

impl Leaves {
    /// Copies the text that the lexer has decoded, which is that of all strings and templates.
    ///
    /// # Safety
    /// `val` needs room for `n + 64` entries behind it and two in front of it, `bump` for `most(input)` bytes.
    pub unsafe fn new(input: &Input, val: *mut Val, bump: *mut u8, mut illegal: Vec<u32>) -> Self {
        illegal.clear();
        *val.sub(1) = Val::new(0, NOTHING.0.as_ptr());
        *val.sub(2) = Val::new(0, NOTHING.0.as_ptr());
        let cooked = input.tokens.cooked_bytes();
        std::ptr::copy_nonoverlapping(cooked.as_ptr(), bump, cooked.len());
        Self { val, bump: bump.add(cooked.len().next_multiple_of(32)), read: Read::default(), cooked: bump, illegal }
    }

    /// All of them.
    ///
    /// # Safety
    /// As for `new`, with `val` and `bump` from there.
    #[inline(never)]
    pub unsafe fn all(&mut self, input: &Input) {
        let mut i = 0;
        while i < input.n {
            self.chunk(input, i);
            i += 64;
        }
    }

    /// The leaves among the 64 tokens from `base` on, a multiple of 64.
    ///
    /// # Safety
    /// The chunks have to be asked for in order, each of them once.
    #[inline(always)]
    pub unsafe fn chunk(&mut self, input: &Input, base: usize) {
        let kinds = input.kinds.as_ptr().add(base);
        let spans = input.spans.as_ptr().add(base).cast::<u64>();
        let src = input.text.as_ptr();
        let val = self.val.add(base);

        // Which are which
        let (a, b) = (_mm256_loadu_si256(kinds.cast()), _mm256_loadu_si256(kinds.add(32).cast()));
        let (fa, fb) = (flags(a), flags(b));
        let mask = |a: __m256i, b: __m256i| _mm256_movemask_epi8(a) as u32 as u64 | (_mm256_movemask_epi8(b) as u32 as u64) << 32;
        let is = |k: u8| {
            let k = _mm256_set1_epi8(k as i8);
            mask(_mm256_cmpeq_epi8(_mm256_loadu_si256(kinds.sub(1).cast()), k), _mm256_cmpeq_epi8(_mm256_loadu_si256(kinds.add(31).cast()), k))
        };
        let names = mask(fa, fb);
        let literals = mask(_mm256_slli_epi16::<1>(fa), _mm256_slli_epi16::<1>(fb));
        let odd = mask(_mm256_slli_epi16::<2>(fa), _mm256_slli_epi16::<2>(fb));
        let dotted = mask(_mm256_slli_epi16::<3>(fa), _mm256_slli_epi16::<3>(fb));
        let disguised = mask(_mm256_slli_epi16::<4>(fa), _mm256_slli_epi16::<4>(fb));
        let optional = is(OptionalChain);
        let members = dotted & (is(Dot) | optional);
        let private = |x: __m256i| _mm256_cmpeq_epi8(_mm256_and_si256(x, _mm256_set1_epi8(!16)), _mm256_set1_epi8(PrivateIdent as i8));
        let privates = mask(private(a), private(b));
        // `a.this`, `a?.null`
        let (names, literals) = (names & !members, literals & !members);

        let nothing = _mm256_set1_epi64x(Val::new(0, NOTHING.0.as_ptr()).0 as i64);
        for i in 0..16 {
            _mm256_storeu_si256(val.add(4 * i).cast(), nothing);
        }

        let mut bump = self.bump;
        let mut long = [std::ptr::null_mut::<u8>(); 65];
        let mut longs = 0;
        let pick = PICK.0.as_ptr().cast::<__m128i>();
        let seeds = _mm_cvtsi64_si128(SEEDS as i64);
        let low = _mm_cvtsi64_si128(0xFFFF_FFFF);
        let text = _mm_cvtsi64_si128(src as i64);
        // Span, id and name: the 32 bytes of any kind of identifier. The names in this macro are those of the parts of a node.
        macro_rules! name {
            ($node:expr, $i:expr) => {{
                let (node, i): (*mut u8, usize) = ($node, $i);
                let start = *spans.add(i).cast::<u32>() as usize;
                let len = *spans.add(i).cast::<u32>().add(1) as usize - start;
                let y = _mm_shuffle_epi8(_mm_loadu_si128(src.add(start).cast()), _mm_load_si128(pick.add(len & 31)));
                let z = _mm_xor_si128(_mm_xor_si128(y, _mm_unpackhi_epi64(y, y)), seeds);
                let w = _mm_mul_epu32(z, _mm_srli_epi64::<32>(z));
                let hash = _mm_xor_si128(w, _mm_srli_epi64::<32>(w));
                let s = _mm_loadl_epi64(spans.add(i).cast());
                let from = _mm_and_si128(s, low);
                let size = _mm_sub_epi64(_mm_srli_epi64::<32>(s), from);
                _mm_storeu_si128(node.add(16).cast(), _mm_unpacklo_epi64(_mm_add_epi64(text, from), _mm_or_si128(size, _mm_slli_epi64::<32>(hash))));
                *node.cast::<u64>() = *spans.add(i);
                *node.cast::<u64>().add(1) = id(base + i, 0) as u64;
                long[longs] = node;
                longs += (len > 16) as usize;
            }};
        }

        let mut b = names;
        while b != 0 {
            let i = b.trailing_zeros() as usize;
            b &= b - 1;
            name!(bump, i);
            *val.add(i) = Val::new(IDENTIFIER, bump);
            bump = bump.add(32);
        }

        let mut b = literals;
        let mut read = self.read;
        // Every literal looks at the next number and the next string, whether it is one or not. Behind the last one that is the last one.
        let (numbers, strings) = (input.tokens.numbers(), input.tokens.strings());
        let (no_number, no_string) = ([0f64], [0u64]);
        let number_at = if numbers.is_empty() { no_number.as_ptr() } else { numbers.as_ptr() };
        let string_at = if strings.is_empty() { no_string.as_ptr() } else { strings.as_ptr().cast::<u64>() };
        let (last_number, last_string) = (numbers.len().saturating_sub(1), strings.len().saturating_sub(1));
        while b != 0 {
            let i = b.trailing_zeros() as usize;
            b &= b - 1;
            let k = *kinds.add(i);
            let l = *LITERALS.as_ptr().add(k as usize);
            let s = *spans.add(i);
            let start = s as u32 as u64;
            let (text, len) = (src as u64 + start, (s >> 32) - start);
            let number = *number_at.add(read.numbers.min(last_number)).cast::<u64>();
            // Where the decoded text starts, where it ends, and in the highest bit whether it holds a surrogate without the other one
            let string = string_at.add(read.strings.min(last_string)).read_unaligned();
            let from = string as u32 as u64;
            let value = (string >> 32 & 0x7FFF_FFFF) - from | string >> 63 << 32;
            let node = bump.cast::<u64>();
            *node = s;
            *node.add(1) = id(base + i, 0) as u64 | ((k == KwTrue) as u64) << 32;
            let is_string = l.string != 0;
            *node.add(2) = if is_string { self.cooked as u64 + from } else { text };
            *node.add(3) = if is_string { value } else { len };
            *node.add(4) = if is_string { text } else { number };
            *node.add(5) = len;
            *val.add(i) = Val::new(l.tag, bump);
            read.numbers += l.number as usize;
            read.strings += l.string as usize;
            bump = bump.add(l.size as usize);
        }
        self.read = read;
        if odd != 0 {
            bump = self.odd(input, base, odd, bump);
        }

        // From left to right, since the next one needs the start of this one.
        let mut b = members;
        while b != 0 {
            let i = b.trailing_zeros() as usize;
            b &= b - 1;
            name!(bump.add(32), i);
            let object = *val.offset(i as isize - 2);
            *bump.cast::<u32>() = object.start();
            *bump.cast::<u32>().add(1) = *spans.add(i).cast::<u32>().add(1);
            *bump.cast::<u64>().add(1) = id(base + i, 1) as u64 | (optional >> i & 1) << 32;
            object.write(bump.add(16));
            *val.add(i) = Val::new(STATIC + (privates >> i & 1) as u8, bump);
            bump = bump.add(64);
        }
        self.bump = bump;

        for &node in &long[..longs] {
            let len = *node.add(24).cast::<u32>() as usize;
            *node.add(28).cast::<u32>() = long_hash(*node.add(16).cast::<*const u8>(), len);
        }
        if disguised != 0 {
            self.disguised(input, base, disguised, members);
        }
    }

    /// Decoded text, by an entry of one of the lexer's tables: where it starts and ends, and whether it holds a surrogate without the other one.
    unsafe fn text<'a>(&self, (from, to, lone): (u32, u32, bool)) -> JSStr<'a> {
        if from == to {
            return JSStr::empty();
        }
        // The lexer writes UTF-8 with lone surrogates in three bytes each.
        JSStr::from_bytes_unchecked(std::slice::from_raw_parts(self.cooked.add(from as usize), (to - from) as usize), lone)
    }

    /// Big integers, regular expressions and the parts of templates.
    #[inline(never)]
    unsafe fn odd(&mut self, input: &Input, base: usize, mut b: u64, mut bump: *mut u8) -> *mut u8 {
        let tokens = input.tokens;
        while b != 0 {
            let i = base + b.trailing_zeros() as usize;
            b &= b - 1;
            let mut span = input.spans[i];
            let raw = Str::from(&input.text[span.start as usize..span.end as usize]);
            let with = WithId { allocator: input.allocator, id: id(i, 0) };
            macro_rules! new { ($variant:ident $x:expr) => {{
                let x = $x;
                self.val.add(i).write(Val::new(tag!(Expression::$variant), bump));
                let size = size_of_val(&x);
                std::ptr::write(bump.cast(), x);
                bump = bump.add(size);
            }}; }
            match input.kinds[i] {
                BigInt => {
                    let s = tokens.bigints()[self.read.bigints];
                    self.read.bigints += 1;
                    let digits = self.text((s.start(), s.end(), false)).as_arena_str().unwrap_or(raw);
                    new!(BigIntLiteral BigIntLiteral::new(span, digits, Some(raw), &with));
                }
                RegExp => {
                    let flags = tokens.regex_flags()[self.read.regexes];
                    self.read.regexes += 1;
                    let end = span.end as usize - 1 - flags.bits().count_ones() as usize;
                    let text = Str::from(&input.text[span.start as usize + 1..end]);
                    let regex = oxc_ast::ast::RegExp { pattern: RegExpPattern { text, pattern: None }, flags };
                    new!(RegExpLiteral RegExpLiteral::new(span, regex, Some(raw), &with));
                }
                k => {
                    let s = tokens.templates()[self.read.templates];
                    self.read.templates += 1;
                    let whole = span;
                    let tail = matches!(k, TemplateNoSub | TemplateTail);
                    span.start += 1;
                    span.end -= 2 - tail as u32;
                    let text = &input.text[span.start as usize..span.end as usize];
                    let cooked = (!s.cooked_invalid()).then(|| self.text((s.start(), s.end(), s.lone_surrogates())));
                    if cooked.is_none() {
                        self.illegal.push(i as u32);
                    }
                    // Lines of a template end with `\n` whatever the file says.
                    let raw = match text.contains('\r') {
                        true => Str::from_str_in(&text.replace("\r\n", "\n").replace('\r', "\n"), &with),
                        false => Str::from(text),
                    };
                    let quasi = bump;
                    self.val.add(i).write(Val::new(0, quasi));
                    let with_3 = WithId { id: id(i, 3), ..with };
                    std::ptr::write(quasi.cast(), TemplateElement::new(span, TemplateElementValue { raw, cooked }, tail, &with_3));
                    bump = bump.add(size_of::<TemplateElement>());
                    if k == TemplateNoSub {
                        let quasis = AVec::from_raw_parts_in(std::ptr::NonNull::new_unchecked(quasi.cast()), 1, 1, &with);
                        new!(TemplateLiteral TemplateLiteral::new(whole, quasis, AVec::new_in(&with), &with));
                    }
                }
            }
        }
        bump
    }

    /// Names with escapes and private names, which have a node already but with the text of the token.
    #[cold]
    #[inline(never)]
    unsafe fn disguised(&mut self, input: &Input, base: usize, mut b: u64, members: u64) {
        while b != 0 {
            let bit = b.trailing_zeros() as usize;
            let i = base + bit;
            b &= b - 1;
            let k = input.kinds[i];
            let text = if k == PrivateIdent {
                let span = input.spans[i];
                &input.text[span.start as usize + 1..span.end as usize]
            } else {
                let s = input.tokens.atoms()[self.read.atoms];
                self.read.atoms += 1;
                self.text((s.start(), s.end(), false)).as_str().unwrap_or("")
            };
            let v = *self.val.add(i);
            let member = members >> bit & 1 != 0;
            // The name lies at the same place in all of them.
            (*v.node().add(32 * member as usize).cast::<IdentifierName>()).name = std::mem::transmute::<Name, Name>(Name::from(text));
        }
    }
}

#[inline(always)]
unsafe fn flags(x: __m256i) -> __m256i {
    let p = FLAGS.as_ptr();
    let row = |i: usize| _mm256_broadcastsi128_si256(_mm_loadu_si128(p.add(16 * i).cast()));
    let sel = |a, b, m| _mm256_blendv_epi8(a, b, m);
    let lo = _mm256_and_si256(x, _mm256_set1_epi8(15));
    let (b4, b5, b6) = (_mm256_slli_epi16::<3>(x), _mm256_slli_epi16::<2>(x), _mm256_slli_epi16::<1>(x));
    let r = |i| _mm256_shuffle_epi8(row(i), lo);
    // No punctuator is a leaf: what lies between 32 and 127 gives zero.
    let low = _mm256_andnot_si256(_mm256_cmpgt_epi8(x, _mm256_set1_epi8(31)), sel(r(0), r(1), b4));
    let high = sel(sel(sel(r(8), r(9), b4), sel(r(10), r(11), b4), b5), r(12), b6);
    sel(low, high, x)
}
