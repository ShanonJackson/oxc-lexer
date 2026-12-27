//! All names and literals of a program at once, before anything is parsed.
//!
//! A parser spends much of its time on the leaves: finding out which kind of token starts an operand is a branch that nobody can predict, and the
//! work behind it (the hash of the name, the value of the number) is the same every time. Here each kind of leaf has a loop of its own, so that nothing
//! has to be predicted but its end. Since each end costs as much as two or three leaves, a loop goes over the leaves of `STRETCH` tokens and not of the
//! 64 that fit into a mask: `classify` makes masks and turns them into lists of tokens. Names are made four at a time. Literals differ in what they
//! consist of, but `LITERALS` says for each kind what to add, to leave out and to skip, so that one loop without a branch makes all of them.
//!
//! A chain like `a.b.c` is a leaf as well: a name behind a dot gets the member expression that it is the property of, with the leaf in front of the dot
//! as its object. If something else stands there, `f().b`, the parser fills in the object and the start when it gets there.
//!
//! Every name gets its node, whatever it turns out to be: the nodes of references, bindings, labels and property names all look the same.
//!
//! Text is borrowed from the source where it can be. What the lexer has decoded is copied only if it differs, which it does for few strings and templates.
use crate::kinds::*;
use crate::raw::{SOON, Val, soon};
use crate::{Input, build::WithId, tag};
use core::arch::x86_64::*;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_str::{Ident as Name, JSStr, Str};
use std::mem::MaybeUninit;

pub const IDENTIFIER: u8 = tag!(Expression::Identifier);
pub const STATIC: u8 = tag!(Expression::StaticMemberExpression);
pub const PRIVATE: u8 = tag!(Expression::PrivateFieldExpression);

/// Tokens that `all` takes at once: long enough for the ends of the loops not to matter, short enough for all that belongs to them to stay in the
/// nearest cache.
pub const STRETCH: usize = 512;
const WORDS: usize = STRETCH / 64;

/// The most memory that the leaves of the program can take. A name takes 32 bytes; a member 64, but it is two tokens; how many there are of what takes
/// more is known. Two bytes for each token are for the gaps in front of names and members, and the rest is for what is written behind the last leaf.
///
/// It is worth to be close: the arena hands out memory from its end, so that the start of a block, the part that is used, lies somewhere else for every
/// file, and the more so the larger the block is.
pub fn most(input: &Input) -> usize {
    let t = input.tokens;
    let more = 8 * t.numbers().len() + 16 * (t.strings().len() + t.bigints().len()) + 32 * t.regex_flags().len() + 80 * t.templates().len();
    34 * input.n + more + t.cooked_bytes().len() + 512
}

/// Ids of nodes: four for every token. The first is that of the name or literal, or of the property in a member expression, which has the second one.
#[inline(always)]
pub const fn id(token: usize, which: u32) -> u32 {
    4 * token as u32 + 4 + which
}

// What a kind of token is. Two shuffles look up both halves of the byte, and what they have in common counts.
/// Also `false`, which needs a bit of its own, and the contextual keywords, which `classify` adds.
const NAME: u8 = 0x80;
const LITERAL: u8 = 0x40;
const WORD: u8 = 0x20;
const FALSE: u8 = 0x10;
/// Not so frequent: templates and their parts, regular expressions and big integers.
const ODD: u8 = 0x08;
const DOT: u8 = 0x04;
/// Names that are not written like that: with a `#` in front of them or with an escape.
const HIDDEN: u8 = 0x02;
const ESCAPED: u8 = 0x01;
const fn class(k: u8) -> u8 {
    match k {
        Ident => NAME,
        IdentEscaped => NAME | ESCAPED,
        PrivateIdent | PrivateIdentEscaped => NAME | HIDDEN,
        // The lexer has more kinds for these but does not use them.
        Number | String => LITERAL,
        KwNull | KwSuper | KwThis | KwTrue => WORD,
        KwFalse => FALSE,
        BigInt | RegExp | TemplateNoSub | TemplateHead | TemplateMiddle | TemplateTail => ODD,
        Dot | OptionalChain => DOT,
        _ => 0,
    }
}
static CLASSES: [[u8; 16]; 2] = {
    let mut t = [[0; 16]; 2];
    let mut k = 0;
    while k < 256 {
        t[0][k & 15] |= class(k as u8);
        t[1][k >> 4] |= class(k as u8);
        k += 1;
    }
    let mut k = 0;
    while k < 256 {
        assert!(t[0][k & 15] & t[1][k >> 4] == class(k as u8));
        k += 1;
    }
    t
};

/// The places of the bits in a byte, times eight as in a `List`.
static PLACES: [[u8; 8]; 256] = {
    let mut t = [[0; 8]; 256];
    let mut m = 0;
    while m < 256 {
        let (mut i, mut n) = (0, 0);
        while i < 8 {
            if m >> i & 1 != 0 {
                t[m][n] = 8 * i as u8;
                n += 1;
            }
            i += 1;
        }
        m += 1;
    }
    t
};
/// Those in four bits.
static FOUR: [[u16; 4]; 16] = {
    let mut t = [[0; 4]; 16];
    let mut k = 0;
    while k < 64 {
        t[k / 4][k % 4] = PLACES[k / 4][k % 4] as u16 / 8;
        k += 1;
    }
    t
};

/// How a kind of literal is made, by the lower five bits of the kind, which are enough to tell them apart. All of them begin with span and id. A string
/// goes on with its value and its source text, a number with its source text and its value.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct Literal {
    /// What to add to address and length of the source text to get the value of a string
    value: [i64; 2],
    /// For numbers all bits, then the size of an entry in the lexer's table
    number: [i64; 2],
    /// For strings the size of an entry in the list of their lengths
    string: u64,
    /// What `true` has in the word with its id
    truth: u64,
    tag: u64,
    size: u64,
}
static LITERALS: [Literal; 32] = {
    let word = Literal { value: [0, 0], number: [0, 0], string: 0, truth: 0, tag: 0, size: 16 };
    let mut t = [word; 32];
    t[KwThis as usize & 31].tag = tag!(Expression::ThisExpression) as u64;
    t[KwNull as usize & 31].tag = tag!(Expression::NullLiteral) as u64;
    t[KwSuper as usize & 31].tag = tag!(Expression::Super) as u64;
    t[KwFalse as usize & 31].tag = tag!(Expression::BooleanLiteral) as u64;
    t[KwTrue as usize & 31] = Literal { tag: tag!(Expression::BooleanLiteral) as u64, truth: 1 << 32, ..word };
    t[Number as usize & 31] = Literal { tag: tag!(Expression::NumericLiteral) as u64, size: 40, number: [-1, 8], ..word };
    t[String as usize & 31] = Literal { tag: tag!(Expression::StringLiteral) as u64, size: 48, value: [1, -2], string: 4, ..word };
    // Nothing has been overwritten.
    assert!(t[Number as usize & 31].size == 40 && t[KwThis as usize & 31].size == 16 && t[KwNull as usize & 31].truth == 0);
    t
};

/// The bytes of a name that its hash is made of, by the lower four bits of its length, of which 16 is the last one: the first four, the last four, and
/// from 9 bytes on four in the middle. A name of up to three bytes gives its last, middle and first byte twice. Longer ones get their hash later.
#[repr(align(64))]
struct Pick([[u8; 16]; 16]);
static PICK: Pick = {
    let mut t = [[0x80u8; 16]; 16];
    let mut len = 1;
    while len <= 16 {
        let row = &mut t[len & 15];
        let mut i = 0;
        while i < 4 {
            if len >= 4 {
                row[i] = i as u8;
                row[4 + i] = (len - 4 + i) as u8;
            }
            if len > 8 {
                row[8 + i] = ((len >> 1) - 2 + i) as u8;
            }
            i += 1;
        }
        if len < 4 {
            let mut half = 0;
            while half < 8 {
                row[half] = len as u8 - 1;
                row[half + 1] = (len >> 1) as u8;
                row[half + 2] = 0;
                half += 4;
            }
        }
        len += 1;
    }
    Pick(t)
};
const SEEDS: u64 = 0x9E37_79B9 | 0x85EB_CA6B << 32;

/// What an address has to be multiplied with to get a `Val`, to which only the tag has to be added then.
#[inline(always)]
fn unit() -> u64 {
    Val::new(0, std::ptr::without_provenance(1)).0
}

/// An object that can be looked at where there is none: it starts at 0.
#[repr(align(64))]
struct Nothing([u8; 64]);
static NOTHING: Nothing = Nothing([0; 64]);

/// How far the lexer's tables of what is not so frequent have been read.
#[derive(Default, Clone, Copy)]
struct Read {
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
    /// Where the lexer's tables of numbers and strings go on
    number: *const i64,
    string: *const u64,
    read: Read,
    /// Whether the lexer has found something wrong. A string or template may be without an end then, and nothing is concluded from the length of its text.
    broken: bool,
    /// Room in the arena for the lexer's decoded text. Only what is needed gets copied, to the place it has in the lexer's buffer.
    cooked: *mut u8,
    /// What all vectors in this arena end with
    arena: u64,
    /// Parts of templates with escapes that are illegal unless a tag stands in front of the template.
    pub illegal: Vec<u32>,
}

/// Where the lexer's tables go on, for a parser that makes some leaves a second time.
#[derive(Clone, Copy)]
pub struct Turn {
    number: *const i64,
    string: *const u64,
    read: Read,
}
/// `most` for a part of the tokens, without decoded text.
pub fn most_of(kinds: &[u8]) -> usize {
    let more = |k: u8| match k {
        Number | Decimal | Float | Binary | Octal | Hex => 8,
        String | StringCooked | BigInt => 16,
        RegExp => 32,
        TemplateNoSub | TemplateNoSubCooked | TemplateHead | TemplateHeadCooked | TemplateMiddle | TemplateMiddleCooked | TemplateTail | TemplateTailCooked => 80,
        _ => 0,
    };
    34 * kinds.len() + kinds.iter().map(|&k| more(k)).sum::<usize>() + 512
}

impl Leaves {
    /// What `turn_to` needs in order to make the tokens behind this place once more.
    pub fn turn(&self) -> Turn {
        Turn { number: self.number, string: self.string, read: self.read }
    }
    /// The next `stretch` begins with the token that did when `turn` gave this.
    pub fn turn_to(&mut self, turn: Turn) {
        (self.number, self.string, self.read) = (turn.number, turn.string, turn.read);
    }
    /// The next `stretch` begins with token `to`, although the last one did not go further than to `from`: for parsers that need the leaves of a few places.
    ///
    /// # Safety
    /// As for `stretch`; both are places where one could begin.
    pub unsafe fn skip(&mut self, input: &Input, from: usize, to: usize) {
        let mut counts = [0usize; 6];
        let mut i = from;
        while i < to {
            let x = _mm256_loadu_si256(input.kinds.as_ptr().add(i).cast());
            let is = |k: u8| _mm256_cmpeq_epi8(x, _mm256_set1_epi8(k as i8));
            let count = |x: __m256i| _mm256_movemask_epi8(x).count_ones() as usize;
            const _: () = assert!(TemplateNoSub == 7 && TemplateTail == 10);
            let template = _mm256_and_si256(_mm256_cmpgt_epi8(x, _mm256_set1_epi8(6)), _mm256_cmpgt_epi8(_mm256_set1_epi8(11), x));
            let atom = _mm256_or_si256(is(IdentEscaped), is(PrivateIdentEscaped));
            let here = [count(is(Number)), count(is(String)), count(is(BigInt)), count(template), count(atom), count(is(RegExp))];
            for (sum, n) in counts.iter_mut().zip(here) {
                *sum += n;
            }
            i += 32;
        }
        let [numbers, strings, bigints, templates, atoms, regexes] = counts;
        (self.number, self.string) = (self.number.add(numbers), self.string.add(strings));
        self.read.bigints += bigints;
        self.read.templates += templates;
        self.read.atoms += atoms;
        self.read.regexes += regexes;
    }
    /// The leaves go to another block, which is as large as the one for `new` and has the same place for the lexer's decoded text.
    ///
    /// # Safety
    /// As for `new`.
    pub unsafe fn move_to(&mut self, input: &Input, bump: *mut u8) {
        self.cooked = bump;
        self.bump = bump.add(input.tokens.cooked_bytes().len().next_multiple_of(32));
    }
    /// `new` was given a null pointer, so that `move_to` has to come before the first `stretch`.
    pub fn has_no_block(&self) -> bool {
        self.cooked.is_null()
    }
    /// What an entry of `val` holds that belongs to no leaf.
    pub fn nothing() -> Val {
        Val::new(0, NOTHING.0.as_ptr())
    }
    /// The start of the block is for the lexer's decoded text. A parser that sets `bump` before each `stretch` needs a block of `cooked_bytes().len()`
    /// bytes here, and there 512 bytes and 112 for each token, which is what a template takes.
    ///
    /// # Safety
    /// `val` needs room for `n + 64` entries behind it and two in front of it, `bump` for `most(input)` bytes, or it is null (see `has_no_block`). The other
    /// functions get the same `input`.
    pub unsafe fn new(input: &Input, val: *mut Val, bump: *mut u8, mut illegal: Vec<u32>) -> Self {
        illegal.clear();
        *val.sub(1) = Val::new(0, NOTHING.0.as_ptr());
        *val.sub(2) = Val::new(0, NOTHING.0.as_ptr());
        let nodes = bump.wrapping_add(input.tokens.cooked_bytes().len().next_multiple_of(32));
        // Every literal looks at the next number, be it only with an empty mask, and that takes long where there is no memory.
        let numbers = input.tokens.numbers();
        let number = if numbers.is_empty() { NOTHING.0.as_ptr().cast() } else { numbers.as_ptr().cast() };
        let string = input.tokens.strings().as_ptr().cast();
        let broken = !input.tokens.diagnostics().is_empty();
        Self { val, bump: nodes, number, string, read: Read::default(), broken, cooked: bump, arena: crate::raw::arena(input.allocator), illegal }
    }

    /// All of them.
    ///
    /// # Safety
    /// As for `new`, with `val` and `bump` from there.
    #[inline(never)]
    pub unsafe fn all(&mut self, input: &Input) {
        let mut i = 0;
        while i < input.n {
            self.next(input, i, input.n.min(i + STRETCH));
            i += STRETCH;
        }
    }

    /// The leaves among the 64 tokens from `base` on, a multiple of 64 below `n`. `stretch` says what the caller has to respect; it costs less, because it
    /// takes more tokens at once.
    ///
    /// # Safety
    /// As for `stretch`.
    #[inline(never)]
    pub unsafe fn chunk(&mut self, input: &Input, base: usize) {
        self.next(input, base, input.n.clamp(base, base + 64));
    }

    /// The leaves among the tokens `from..to`, at most `STRETCH`. This is for parsers that go through a program from front to back and want the leaves
    /// just ahead of them, so that a node is still in the nearest cache when its parent looks at it. It pays for programs that are larger than the caches:
    /// from 600 KB on, this pass and something that looks at every leaf took a quarter less time together, with a small buffer for `val`. 256 tokens at a
    /// time cost 7 % more than `STRETCH`, 128 a fifth, 64 two fifths, for this pass alone.
    ///
    /// What the caller has to respect:
    /// * Each token once and in order, since the lexer's tables are read along with them. `from` is a multiple of 64, and so is `to` unless it is `n`.
    /// * `val` is written from `from` on up to the next multiple of 64 behind `to`, and at `to`, where in the end nothing is. What the parser has put into
    ///   entries further in front stays there. Only the two in front of `from` are read: if the first tokens are `.b`, their object is whatever `val` holds
    ///   for the token in front of the dot by then, and its span has to begin where the object does.
    /// * So `val` can also be moved between two calls: a buffer for `to - from + 66` entries is enough if `val.wrapping_add(from)` is its third one and the
    ///   last two of the stretch before have been copied to its start.
    /// * A name behind a dot whose object is not a leaf gets as object, and as start, what `val` holds for the token in front of the dot. In `f().b.c` that is
    ///   nothing if both are made before the parser gets there, and `c` begins at 0 as `b` does; but if `b` was the last leaf of a stretch and has been
    ///   finished by the parser before the next one is made, `c` is right from the start. The parser has to be content with both.
    /// * `bump` can be moved in between, on by a multiple of 8 to put other nodes between the leaves, which need room of their own besides `most`, or into
    ///   another block. `new` says how much a stretch takes at most. The 256 bytes behind `bump` are overwritten with each call.
    ///
    /// # Safety
    /// As for `new`, and what is said above.
    #[inline(never)]
    pub unsafe fn stretch(&mut self, input: &Input, from: usize, to: usize) {
        self.next(input, from, to);
    }

    #[inline(always)]
    unsafe fn next(&mut self, input: &Input, from: usize, to: usize) {
        let mut masks = MaybeUninit::<Masks>::uninit();
        let masks = masks.as_mut_ptr();
        let mut lists = MaybeUninit::<[List; 3]>::uninit();
        let lists = lists.as_mut_ptr().cast::<List>();
        let (names, literals, members) = (lists.cast::<u16>(), lists.add(1).cast::<u16>(), lists.add(2).cast::<u16>());
        let words = (to - from).div_ceil(64);
        let (kinds, spans) = (input.kinds.as_ptr().add(from), input.spans.as_ptr().add(from).cast());
        let place = Place { kinds, spans, val: self.val.wrapping_add(from), src: input.text.as_ptr(), from, end: to - from };

        let (found, counts) = classify(kinds, place.val, words, masks, lists);

        // Nodes of 32 bytes that do not cross the end of a cache line
        self.bump = self.bump.add(self.bump.align_offset(32));
        let block = self.bump;
        // The long ones are listed where the names have been.
        let long = names;
        let longs = place.names::<32>(names, counts[0], block, Val::new(IDENTIFIER, block), long, 0, block);
        self.bump = block.add(32 * counts[0]);

        self.literals(input, &place, literals, counts[1]);
        if found & ODD != 0 {
            let odd = literals;
            let count = few((&raw const (*masks).odd).cast(), words, odd);
            self.odd(input, &place, odd, count);
        }

        // The object comes first, then the name as in all others.
        self.bump = self.bump.add(self.bump.align_offset(64));
        let longs = place.names::<64>(members, counts[2], self.bump.add(32), Val::new(STATIC, self.bump), long, longs, block);
        self.bump = self.bump.add(64 * counts[2]);

        hash_long(block, long, longs);
        if found & (HIDDEN | ESCAPED) != 0 {
            self.disguised(input, from, words, (&raw const (*masks).members).cast());
        }
        // The loops over names end with some that are none.
        *place.val.add(place.end) = Val::new(0, NOTHING.0.as_ptr());
    }

    /// Strings, numbers and the words that stand for a value. What a node does not have is written behind it or left out by a mask.
    #[inline(never)]
    unsafe fn literals(&mut self, input: &Input, place: &Place, list: *const u16, count: usize) {
        let Place { kinds, spans, val, src, from, .. } = *place;
        // The lengths of the strings with their quotes. Every literal writes its own, but the next one goes on behind it only if it was a string.
        let mut lengths = MaybeUninit::<[u32; STRETCH + 4]>::uninit();
        let lengths = lengths.as_mut_ptr().cast::<u32>();
        let mut length = lengths;
        let (mut number, mut node) = (self.number, self.bump);
        let base = _mm_set_epi64x(0, src as i64);
        // Without this the compiler adds `from` to each token.
        let first = std::hint::black_box(id(from, 0) as u64);
        let (mut at, end) = (list, list.add(count));
        while at != end {
            let i = *at as usize;
            at = at.add(1);
            let l = &*LITERALS.as_ptr().add(*kinds.add(i / 8) as usize & 31);
            // Address and length of the source text
            let two = _mm_cvtepu32_epi64(_mm_loadl_epi64(spans.byte_add(i).cast()));
            let raw = _mm_add_epi64(_mm_sub_epi64(two, _mm_slli_si128::<8>(two)), base);
            // `volatile`, or else the compiler takes the vector from this register, which costs more than to load it.
            *node.cast::<u64>() = spans.byte_add(i).read_volatile();
            *node.cast::<u64>().add(1) = first + i as u64 / 2 + l.truth;
            _mm_storeu_si128(node.add(16).cast(), _mm_add_epi64(raw, _mm_load_si128(l.value.as_ptr().cast())));
            let is_number = _mm_load_si128(l.number.as_ptr().cast());
            let value = _mm_maskload_epi64(number, is_number);
            _mm_storeu_si128(node.add(32).cast(), _mm_or_si128(_mm_andnot_si128(is_number, raw), value));
            *val.byte_add(i) = Val(node as u64 * unit() | l.tag);
            _mm_storeh_pd(length.cast(), _mm_castsi128_pd(raw));
            length = length.byte_add(l.string as usize);
            number = number.byte_add(l.number[1] as usize);
            node = node.add(l.size as usize);
        }
        (self.number, self.bump) = (number, node);

        // Every escape is longer than what it stands for: the value of a string is its source text if that has two bytes more, the quotes. A surrogate
        // without the other one, which has a bit above the length, comes from an escape as well.
        _mm_storeu_si128(length.cast(), _mm_setzero_si128());
        let strings = length.offset_from_unsigned(lengths);
        let mut differs = _mm256_setzero_si256();
        let mut k = 0;
        while k < strings {
            // Not behind the end of the lexer's table
            let here = _mm256_cmpgt_epi64(_mm256_set1_epi64x((strings - k) as i64), _mm256_set_epi64x(3, 2, 1, 0));
            let s = _mm256_maskload_epi64(self.string.add(k).cast(), here);
            let decoded = _mm256_sub_epi64(_mm256_srli_epi64::<32>(s), _mm256_blend_epi32::<0b1010_1010>(s, _mm256_setzero_si256()));
            let raw = _mm256_cvtepu32_epi64(_mm_loadu_si128(lengths.add(k).cast()));
            let same = _mm256_cmpeq_epi64(_mm256_add_epi64(decoded, _mm256_set1_epi64x(2)), raw);
            differs = _mm256_or_si256(differs, _mm256_andnot_si256(same, here));
            k += 4;
        }
        if _mm256_testz_si256(differs, differs) == 0 || self.broken {
            self.escaped(input, place, list, count);
        }
        self.string = self.string.add(strings);
    }

    /// Gives the strings among the literals the values that the lexer has decoded, where they differ.
    #[cold]
    #[inline(never)]
    unsafe fn escaped(&mut self, input: &Input, place: &Place, list: *const u16, count: usize) {
        let mut string = self.string;
        for k in 0..count {
            let i = *list.add(k) as usize / 8;
            if *place.kinds.add(i) == String {
                let s = string.read_unaligned();
                string = string.add(1);
                let ([from, to], [start, end]) = ([s as u32, (s >> 32) as u32], *place.spans.add(i).cast::<[u32; 2]>());
                if to.wrapping_sub(from).wrapping_add(2) != end - start || self.broken {
                    let value = self.text(input, (from, to & !(1 << 31), to >> 31 != 0));
                    std::ptr::write((*place.val.add(i)).node().add(16).cast::<JSStr>(), value);
                }
            }
        }
    }

    /// Decoded text, by an entry of one of the lexer's tables: where it starts and ends, and whether it holds a surrogate without the other one.
    unsafe fn text<'a>(&self, input: &Input, (from, to, lone): (u32, u32, bool)) -> JSStr<'a> {
        if from == to {
            return JSStr::empty();
        }
        let text = &input.tokens.cooked_bytes()[from as usize..to as usize];
        let copy = self.cooked.add(from as usize);
        std::ptr::copy_nonoverlapping(text.as_ptr(), copy, text.len());
        // The lexer writes UTF-8 with lone surrogates in three bytes each.
        JSStr::from_bytes_unchecked(std::slice::from_raw_parts(copy, text.len()), lone)
    }

    /// Parts of templates and regular expressions, unless there is something special about them; `rare` for those and for big integers. The list is not one
    /// of `classify` but has the tokens as they are.
    #[inline(never)]
    unsafe fn odd(&mut self, input: &Input, place: &Place, list: *const u16, count: usize) {
        const TEMPLATE: u64 = tag!(Expression::TemplateLiteral) as u64;
        const _: () = assert!(TemplateNoSub == 7 && TemplateHead == 8 && TemplateMiddle == 9 && TemplateTail == 10 && size_of::<RegExpFlags>() == 1);
        let Place { kinds, spans, val, src, from, .. } = *place;
        // A vector without elements behind the end of another one
        let empty = _mm256_set_epi64x(self.arena as i64, 0, align_of::<Expression>() as i64, self.arena as i64);
        for k in 0..count {
            let i = *list.add(k) as usize;
            let kind = *kinds.add(i);
            let [start, end] = *spans.add(i).cast::<[u32; 2]>();
            let node = self.bump.cast::<u64>();
            // Ids are written the way `NodeId` keeps them, as the constructors in `rare` do: other nodes of the same token have the same numbers but not that.
            if kind >= TemplateNoSub && kind <= TemplateTail {
                let s = input.tokens.templates()[self.read.templates];
                let whole = (kind == TemplateNoSub) as usize;
                let tail = kind == TemplateNoSub || kind == TemplateTail;
                // Between the quotes, or up to `${`
                let len = (end - start).wrapping_sub(3 - tail as u32);
                let text = src.add(start as usize + 1);
                // If the decoded text is as long there are no escapes in it.
                let same = s.end_and_flags.wrapping_sub(s.start) == len && (s.start | s.end_and_flags) >> 31 == 0 && !self.broken;
                if same && !returns(text, len as usize) {
                    let text = _mm_set_epi64x(len as i64, text as i64);
                    *node = (start + 1) as u64 | ((start + 1 + len) as u64) << 32;
                    *node.add(1) = !id(from + i, 3) as u64 | (tail as u64) << 32;
                    _mm_storeu_si128(node.add(2).cast(), text);
                    _mm_storeu_si128(node.add(4).cast(), text);
                    // One without substitutions is a literal, which comes behind its only part.
                    let literal = node.add(6);
                    *literal = start as u64 | (end as u64) << 32;
                    *literal.add(1) = !id(from + i, 0) as u64;
                    *literal.add(2) = node as u64;
                    *literal.add(3) = 1 | 1 << 32;
                    _mm256_storeu_si256(literal.add(4).cast(), empty);
                    *val.add(i) = Val(node.add(6 * whole) as u64 * unit() | TEMPLATE * whole as u64);
                    self.bump = self.bump.add(48 + 64 * whole);
                    self.read.templates += 1;
                    continue;
                }
            } else if kind == RegExp {
                let flags = input.tokens.regex_flags()[self.read.regexes];
                let (text, len) = (src.add(start as usize), end - start);
                let behind = flags.bits().count_ones() + 1;
                // Not so if the end is missing or a flag is wrong
                if len > behind && *src.add((end - behind) as usize) == b'/' {
                    *node = start as u64 | (end as u64) << 32;
                    *node.add(1) = !id(from + i, 0) as u64;
                    *node.add(2) = text as u64 + 1;
                    *node.add(3) = (len - behind - 1) as u64;
                    *node.add(4) = 0;
                    *node.add(5) = flags.bits() as u64;
                    *node.add(6) = text as u64;
                    *node.add(7) = len as u64;
                    *val.add(i) = Val::new(tag!(Expression::RegExpLiteral), self.bump);
                    self.bump = self.bump.add(64);
                    self.read.regexes += 1;
                    continue;
                }
            }
            self.rare(input, from + i);
        }
    }

    /// Any big integer, regular expression or part of a template, even one that has no end.
    #[cold]
    #[inline(never)]
    unsafe fn rare(&mut self, input: &Input, i: usize) {
        let tokens = input.tokens;
        let mut span = input.spans[i];
        let source = &input.text[span.start as usize..span.end as usize];
        let raw = Str::from(source);
        let with = WithId { allocator: input.allocator, id: id(i, 0) };
        macro_rules! new { ($variant:ident $x:expr) => {{
            let x = $x;
            self.val.wrapping_add(i).write(Val::new(tag!(Expression::$variant), self.bump));
            let size = size_of_val(&x);
            std::ptr::write(self.bump.cast(), x);
            self.bump = self.bump.add(size);
        }}; }
        match input.kinds[i] {
            BigInt => {
                let s = tokens.bigints()[self.read.bigints];
                self.read.bigints += 1;
                let digits = self.text(input, (s.start(), s.end(), false)).as_arena_str().unwrap_or(raw);
                new!(BigIntLiteral BigIntLiteral::new(span, digits, Some(raw), &with));
            }
            RegExp => {
                let flags = tokens.regex_flags()[self.read.regexes];
                self.read.regexes += 1;
                let end = source.rfind('/').filter(|&e| e > 0).unwrap_or(source.len());
                let regex = oxc_ast::ast::RegExp { pattern: RegExpPattern { text: Str::from(&source[1..end]), pattern: None }, flags };
                new!(RegExpLiteral RegExpLiteral::new(span, regex, Some(raw), &with));
            }
            k => {
                let s = tokens.templates()[self.read.templates];
                self.read.templates += 1;
                let whole = span;
                let tail = matches!(k, TemplateNoSub | TemplateTail);
                let text = &source[1..];
                let text = text.strip_suffix(if tail { "`" } else { "${" }).unwrap_or(text);
                span.start += 1;
                span.end = span.start + text.len() as u32;
                let cooked = (!s.cooked_invalid()).then(|| self.text(input, (s.start(), s.end(), s.lone_surrogates())));
                if cooked.is_none() {
                    self.illegal.push(i as u32);
                }
                // Lines of a template end with `\n` whatever the file says.
                let raw = match text.contains('\r') {
                    true => Str::from_str_in(&text.replace("\r\n", "\n").replace('\r', "\n"), &with),
                    false => Str::from(text),
                };
                let quasi = self.bump;
                self.val.wrapping_add(i).write(Val::new(0, quasi));
                let with_3 = WithId { id: id(i, 3), ..with };
                std::ptr::write(quasi.cast(), TemplateElement::new(span, TemplateElementValue { raw, cooked }, tail, &with_3));
                self.bump = self.bump.add(size_of::<TemplateElement>());
                if k == TemplateNoSub {
                    let quasis = AVec::from_raw_parts_in(std::ptr::NonNull::new_unchecked(quasi.cast()), 1, 1, &with);
                    new!(TemplateLiteral TemplateLiteral::new(whole, quasis, AVec::new_in(&with), &with));
                }
            }
        }
    }

    /// Names with escapes and private names, which have a node already but with the text of the token.
    #[cold]
    #[inline(never)]
    unsafe fn disguised(&mut self, input: &Input, from: usize, words: usize, members: *const u64) {
        for k in 0..words {
            let half = |i: usize| {
                let x = _mm256_loadu_si256(input.kinds.as_ptr().add(from + 64 * k + i).cast());
                let is = |k: u8| _mm256_cmpeq_epi8(x, _mm256_set1_epi8(k as i8));
                _mm256_movemask_epi8(_mm256_or_si256(is(IdentEscaped), _mm256_or_si256(is(PrivateIdent), is(PrivateIdentEscaped)))) as u32 as u64
            };
            let mut b = half(0) | half(32) << 32;
            while b != 0 {
                let i = 64 * k + b.trailing_zeros() as usize;
                b &= b - 1;
                let kind = input.kinds[from + i];
                let text = if kind == PrivateIdent {
                    let span = input.spans[from + i];
                    &input.text[span.start as usize + 1..span.end as usize]
                } else {
                    let s = input.tokens.atoms()[self.read.atoms];
                    self.read.atoms += 1;
                    self.text(input, (s.start(), s.end(), false)).as_str().unwrap_or("")
                };
                let is_member = |i: usize| i < 64 * words && *members.add(i / 64) >> (i % 64) & 1 != 0;
                let val = self.val.wrapping_add(from + i);
                // The name lies at the same place in all of them.
                (*(*val).node().add(32 * is_member(i) as usize).cast::<IdentifierName>()).name = std::mem::transmute::<Name, Name>(Name::from(text));
                if is_member(i) && kind != IdentEscaped {
                    *val = (*val).with_tag(PRIVATE);
                    // `this.#a.b` has been made from it already.
                    if is_member(i + 2) && matches!(input.kinds[from + i + 1], Dot | OptionalChain) {
                        *(*val.add(2)).node().add(16) = PRIVATE;
                    }
                }
            }
        }
    }
}

/// Which token is what, a bit for each. For the names and the literals this is only a step on the way to the lists.
struct Masks {
    names: [u64; WORDS],
    members: [u64; WORDS],
    literals: [u64; WORDS],
    odd: [u64; WORDS],
}
/// Tokens by their place in the stretch, times eight, which is where their span and their entry in `val` are. There is room for some that mean nothing.
type List = [u16; STRETCH + 8];

/// Finds out what the tokens are, lists the names, the literals and the members, and puts something to look at behind each token. Gives what there is at
/// all, and how many are in each list.
#[inline(always)]
unsafe fn classify(kinds: *const u8, val: *mut Val, words: usize, masks: *mut Masks, lists: *mut List) -> (u8, [usize; 3]) {
    let set = |x: u8| _mm256_set1_epi8(x as i8);
    let table = |t: &[u8; 16]| _mm256_broadcastsi128_si256(_mm_loadu_si128(t.as_ptr().cast()));
    let (low, high) = (table(&CLASSES[0]), table(&CLASSES[1]));
    let nothing = _mm256_set1_epi64x(Val::new(0, NOTHING.0.as_ptr()).0 as i64);
    let mut found = _mm256_setzero_si256();
    let mut after = matches!(*kinds.sub(1), Dot | OptionalChain) as u64;
    let mut at = _mm_setzero_si128();
    let mut counts = [0; 3];
    for k in 0..words {
        for i in 0..16 {
            _mm256_storeu_si256(val.add(64 * k + 4 * i).cast(), nothing);
        }
        for i in 0..8 {
            soon(val.wrapping_add(64 * k + 8 * i).cast::<u8>().wrapping_add(SOON));
        }
        let mut half = |at: usize| {
            let x = _mm256_loadu_si256(kinds.add(64 * k + at).cast());
            let by_low = _mm256_shuffle_epi8(low, _mm256_and_si256(x, set(15)));
            let class = _mm256_and_si256(by_low, _mm256_shuffle_epi8(high, _mm256_and_si256(_mm256_srli_epi16::<4>(x), set(15))));
            found = _mm256_or_si256(found, class);
            // Contextual keywords, and what is one only in some places, are names. Behind a dot all keywords are.
            const _: () = assert!(KwBreak == 128 && KwYield == 164 && KwUsing == 206);
            let contextual = _mm256_cmpgt_epi8(set(206 - 36 + 1), _mm256_subs_epu8(x, set(36)));
            let keyword = _mm256_cmpgt_epi8(set(207), x);
            const _: () = assert!(NAME == 0x80 && DOT << 5 == 0x80 && LITERAL | WORD | FALSE == 0x70);
            let bits = |x: __m256i| _mm256_movemask_epi8(x) as u32 as u64;
            [
                bits(_mm256_or_si256(class, contextual)),
                bits(_mm256_or_si256(class, keyword)),
                bits(_mm256_slli_epi16::<5>(class)),
                bits(_mm256_cmpgt_epi8(class, set(0x0F))),
                bits(_mm256_cmpeq_epi8(class, set(ODD))),
            ]
        };
        let (a, b) = (half(0), half(32));
        let [names, dotted, dots, literals, odd] = std::array::from_fn(|i| a[i] | b[i] << 32);
        let members = dotted & (dots << 1 | after);
        after = dots >> 63;
        (*masks).names[k] = names & !members;
        (*masks).members[k] = members;
        // `a.this`, `a?.null`
        (*masks).literals[k] = literals & !members;
        (*masks).odd[k] = odd;

        // For eight tokens after the other the places of the bits in each byte, which costs least if the bytes are loaded and not shifted out of the words
        let bytes: [*const u8; 3] = [(&raw const (*masks).names[k]).cast(), (&raw const (*masks).literals[k]).cast(), (&raw const (*masks).members[k]).cast()];
        for j in 0..8 {
            for l in 0..3 {
                let m = *bytes[l].add(j);
                let eight = _mm_cvtepu8_epi16(_mm_loadl_epi64(PLACES.as_ptr().add(m as usize).cast()));
                _mm_storeu_si128(lists.add(l).cast::<u16>().add(counts[l]).cast(), _mm_add_epi16(eight, at));
                counts[l] += m.count_ones() as usize;
            }
            at = _mm_add_epi16(at, _mm_set1_epi16(8 * 8));
        }
    }
    let found = _mm_or_si128(_mm256_castsi256_si128(found), _mm256_extracti128_si256::<1>(found));
    let found = _mm_cvtsi128_si64(_mm_or_si128(found, _mm_unpackhi_epi64(found, found)));
    let found = found | found >> 32;
    let found = found | found >> 16;
    ((found | found >> 8) as u8, counts)
}

/// Lists the bits where there are rarely more than four in 64: that many are always written. Gives how many there are.
#[inline(always)]
unsafe fn few(masks: *const u64, words: usize, list: *mut u16) -> usize {
    let mut n = 0;
    for k in 0..words {
        let mut b = *masks.add(k);
        let count = b.count_ones() as usize;
        let mut j = 0;
        while j < 4 || j < count {
            *list.add(n + j) = (64 * k + b.trailing_zeros() as usize) as u16;
            b &= b.wrapping_sub(1);
            j += 1;
        }
        n += count;
    }
    n
}

/// Whether there is a `\r`.
#[inline(always)]
unsafe fn returns(text: *const u8, len: usize) -> bool {
    let find = |at: usize| {
        let m = _mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_loadu_si256(text.add(at).cast()), _mm256_set1_epi8(b'\r' as i8)));
        _bzhi_u32(m as u32, (len - at).min(32) as u32)
    };
    let (mut m, mut at) = (find(0), 32);
    while at < len {
        m |= find(at);
        at += 32;
    }
    m != 0
}

/// Where the stretch lies in the lanes, and what it consists of.
#[derive(Clone, Copy)]
struct Place {
    kinds: *const u8,
    spans: *const u64,
    val: *mut Val,
    src: *const u8,
    from: usize,
    /// The token behind the last one
    end: usize,
}

impl Place {
    /// Span, id and name, the 32 bytes of any kind of identifier, for `count` tokens, four at a time: they lie `STEP` bytes apart from `to` on. For a member
    /// also what is in front of the name. The address in `first` is the one that `val` gets for the first of them.
    ///
    /// Names of more than 16 bytes are added to the `longs` ones in `long`, by the distance from `block` in units of eight bytes. This can be the start of
    /// `list`, which is read faster than that is written. Gives how many there are then.
    #[inline(always)]
    unsafe fn names<const STEP: usize>(
        &self, list: *mut u16, count: usize, to: *mut u8, first: Val, long: *mut u16, mut longs: usize, block: *mut u8,
    ) -> usize {
        let Place { kinds, spans, val, src, from, end } = *self;
        // Up to three more are made, of the token behind the last one, and that is looked at for four more.
        for k in 0..2 {
            list.add(count + 4 * k).cast::<u64>().write_unaligned(8 * end as u64 * 0x0001_0001_0001_0001);
        }
        let zero = _mm256_setzero_si256();
        let text = _mm256_set1_epi64x(src as i64);
        let seeds = _mm256_set1_epi64x(SEEDS as i64);
        let base = _mm256_set1_epi64x(id(from, 0) as i64);
        let sixteen = _mm256_set1_epi64x(16);
        let pair = |a: __m128i, b: __m128i| _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(a), b);
        let mut rows = MaybeUninit::<__m256i>::uninit();
        let rows = rows.as_mut_ptr();
        // The spans of four names side by side, and how long these are. That decides which row of `PICK` each of them takes, and the numbers of the rows go
        // through memory, which is cheaper than to take a vector apart but takes its time. So this is done one step ahead.
        // `volatile` here and below keeps the compiler from doing nevertheless with registers what is meant to be a load.
        let gather = |at: *const u16| {
            let span = |j: usize| spans.byte_add(*at.add(j) as usize);
            let two = |j: usize| _mm_castpd_si128(_mm_loadh_pd(_mm_castsi128_pd(_mm_loadl_epi64(span(j).cast())), span(j + 1).cast()));
            let s = pair(two(0), two(2));
            let len = _mm256_sub_epi64(_mm256_srli_epi64::<32>(s), _mm256_blend_epi32::<0b1010_1010>(s, zero));
            rows.write_volatile(_mm256_slli_epi64::<4>(len));
            (s, len)
        };
        let step = STEP as u64 * unit();
        let (mut v, mut node) = (first.0, to);
        // Where the four nodes are in the units of `long`: the place of the first one in all four parts, to which `FOUR` adds the rest
        let mut four = to.offset_from_unsigned(block) as u64 / 8 * 0x0001_0001_0001_0001;
        let (mut at, last) = (list, list.add(count));
        let mut next = gather(at);
        while at < last {
            for j in 0..STEP / 16 {
                soon(node.wrapping_add(SOON + 64 * j));
            }
            let (s, len) = next;
            let text_of = |j: usize| {
                let i = *at.add(j) as usize;
                let t = _mm_loadu_si128(src.add(spans.byte_add(i).cast::<u32>().read_volatile() as usize).cast());
                *val.byte_add(i) = Val(v + j as u64 * step);
                t
            };
            let (t0, t1, t2, t3) = (text_of(0), text_of(1), text_of(2), text_of(3));
            v += 4 * step;

            // The hash
            let row_of = |j: usize| _mm_load_si128(PICK.0.as_ptr().byte_add(rows.cast::<u8>().add(8 * j).read_volatile() as usize).cast());
            let y02 = _mm256_shuffle_epi8(pair(t0, t2), pair(row_of(0), row_of(2)));
            let y13 = _mm256_shuffle_epi8(pair(t1, t3), pair(row_of(1), row_of(3)));
            next = gather(at.add(4));
            let z = _mm256_xor_si256(_mm256_xor_si256(_mm256_unpacklo_epi64(y02, y13), _mm256_unpackhi_epi64(y02, y13)), seeds);
            let w = _mm256_mul_epu32(z, _mm256_srli_epi64::<32>(z));
            let hash = _mm256_xor_si256(w, _mm256_slli_epi64::<32>(w));

            // Span and id, name and its length and hash: columns become rows.
            let start = _mm256_blend_epi32::<0b1010_1010>(s, zero);
            let ids = _mm256_add_epi64(_mm256_srli_epi64::<1>(_mm256_cvtepu16_epi64(_mm_loadl_epi64(at.cast()))), base);
            let (a02, a13) = (_mm256_unpacklo_epi64(s, ids), _mm256_unpackhi_epi64(s, ids));
            let (name, len_hash) = (_mm256_add_epi64(start, text), _mm256_blend_epi32::<0b1010_1010>(len, hash));
            let (b02, b13) = (_mm256_unpacklo_epi64(name, len_hash), _mm256_unpackhi_epi64(name, len_hash));
            _mm256_storeu_si256(node.cast(), _mm256_permute2x128_si256::<0x20>(a02, b02));
            _mm256_storeu_si256(node.add(STEP).cast(), _mm256_permute2x128_si256::<0x20>(a13, b13));
            _mm256_storeu_si256(node.add(2 * STEP).cast(), _mm256_permute2x128_si256::<0x31>(a02, b02));
            _mm256_storeu_si256(node.add(3 * STEP).cast(), _mm256_permute2x128_si256::<0x31>(a13, b13));

            if STEP == size_of::<StaticMemberExpression>() {
                // From left to right, since the next one needs the start of this one.
                for j in 0..4 {
                    let i = *at.add(j) as usize;
                    let object = *val.byte_add(i).sub(2);
                    const _: () = assert!(Dot & 8 == 0 && OptionalChain & 8 == 8);
                    let optional = (*kinds.add(i / 8).sub(1) & 8) as u64;
                    let member = node.add(STEP * j).sub(32);
                    *member.cast::<u64>() = *spans.byte_add(i);
                    *member.cast::<u32>() = object.start();
                    *member.cast::<u64>().add(1) = id(from + i / 8, 1) as u64 | optional << 29;
                    object.write(member.add(16));
                }
            }

            let m = _mm256_movemask_pd(_mm256_castsi256_pd(_mm256_sub_epi64(sixteen, len))) as usize;
            let which = FOUR.as_ptr().add(m).cast::<u64>().read_unaligned();
            long.add(longs).cast::<u64>().write_unaligned(which * (STEP as u64 / 8) + four);
            longs += m.count_ones() as usize;
            four += 4 * STEP as u64 / 8 * 0x0001_0001_0001_0001;
            node = node.add(4 * STEP);
            at = at.add(4);
        }
        // Without those behind the last one, which are all the same.
        let [from, to] = *spans.add(end).cast::<[u32; 2]>();
        longs - at.offset_from_unsigned(last) * (to - from > 16) as usize
    }
}

/// The hash of the names with more than 16 bytes, which `Place::names` has listed.
#[inline(always)]
unsafe fn hash_long(block: *mut u8, long: *const u16, longs: usize) {
    for k in 0..longs {
        let node = block.add(8 * *long.add(k) as usize);
        let s = *node.add(16).cast::<*const u8>();
        let len = *node.add(24).cast::<u32>() as usize;
        let at = |i: usize| s.add(i).cast::<u32>().read_unaligned();
        let a = at(0) ^ at(len / 3) ^ SEEDS as u32;
        let b = at(2 * len / 3) ^ at(len - 4) ^ (SEEDS >> 32) as u32;
        let m = a as u64 * b as u64;
        *node.add(28).cast::<u32>() = m as u32 ^ (m >> 32) as u32;
    }
}
