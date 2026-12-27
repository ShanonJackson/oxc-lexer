//! The tape as a syntax tree, one level above the lanes: what a token is, where what it opens ends, and how to get from
//! the end of an expression to its parts. The typed views that most code wants are in [`super::tree`]; this is what they
//! and all other consumers are made of.
//!
//! # The model
//!
//! There are no node objects. A node is a pair of token numbers, `start` and `at`:
//!
//! * `at` is the *anchor*, the token that makes the node what it is: the operator of `a + b`, the `(` of a call, the `.` of
//!   a member access, the `=>` of an arrow function, the keyword of a statement, the token itself for a name or literal.
//! * `start` is its first token. Everything applied to the same operand from the right shares it: in `a.b(c) + d` the
//!   member, the call and the sum all start at `a`.
//!
//! An expression is therefore a *spine*: an operand and the steps applied to it one after the other, each of which knows
//! where it ends. [`Ast::operand_end`] and [`Ast::step_end`] go over it from left to right without looking at any token
//! twice, which is the cheap direction. [`Ast::before`] goes the other way, from a step to the one it is applied to.
//!
//! # The two formats
//!
//! The same source is compiled for both, see [`SPANS`]. Every token has a role and the depth of brackets in both.
//!
//! * Links, 7 bytes a token: a link of four bytes from every bracket to its partner and from every operator to the end of its
//!   right side, and a level that says which commas and semicolons end what.
//! * Spans, 4.3 bytes a token: one byte with the distance to the end if that is at most 12 tokens, a list of the closers of
//!   longer brackets, and for every token how tightly it binds, with exact marks for statements that end at a line break.
//!
//! # Costs
//!
//! | operation | links | spans |
//! |---|---|---|
//! | kind, role, text, depth of a token | O(1) | O(1) |
//! | opening bracket to its closer | stored | stored |
//! | operator to the end of its right side | stored | stored up to 12 tokens, else a search |
//! | closing bracket to its opener, callee of a call | stored | a search backwards |
//! | name in front of a `.`, operand in front of an operator | O(1) | O(1) |
//! | end of an argument, property, declarator, statement | a search | a search |
//! | first token of an expression given only its anchor | the length of its spine | the same |
//! | enclosing bracket or function | a search backwards | the same |
//!
//! Searches look at 32 tokens a step; those forwards jump over long brackets. Neither format stores the ends of `if`, `do`
//! and `new`, so nesting hundreds of them without brackets costs quadratic time. With spans so do nested right sides
//! (`a = b = c = …`); [`super::ends`] helps against that if it matters.
//!
//! # Safety
//!
//! Single accesses are bounds-checked. Wide reads rely on the lengths of the lanes, which [`Reader::ast`] has checked and nobody
//! can change afterwards. A wrong tape can give wrong answers, a panic, an endless loop or a full stack, but no access outside of
//! the lanes (`bin/wrong.rs` tests that). The builders of oxc's AST (`build.rs`, `parts.rs`) trust the tape instead and are `unsafe`.
use super::SPANS;
use crate::auto::Auto;
use crate::kinds as k;
use crate::parsers::{Parser, V3};
use crate::roles::*;
use crate::tape::{Out, Tape};
use oxc_ast::ast_kind::AstType;
use oxc_span::Span;
use std::arch::x86_64::*;

pub type Ty = AstType;

/// Highest levels that end an assignment expression, and a statement.
pub const COMMA_LEVEL: u8 = if SPANS { 2 } else { 13 - 5 };
pub const TERM_LEVEL: u8 = if SPANS { 1 } else { 12 - 5 };
/// The part of the level lane that is the level.
const LEVEL: u8 = if SPANS { 15 } else { 255 };

/// A parsed file: its [`Lanes`] and what can be asked about them.
///
/// The lanes can be read by everybody and changed by nobody: wide reads go up to 64 tokens beyond the end without looking, and
/// rely on what [`Reader::ast`] has checked.
#[derive(Clone, Copy)]
pub struct Ast<'t>(Lanes<'t>);
impl<'t> std::ops::Deref for Ast<'t> {
    type Target = Lanes<'t>;
    #[inline(always)]
    fn deref(&self) -> &Lanes<'t> {
        &self.0
    }
}
#[derive(Clone, Copy)]
pub struct Lanes<'t> {
    /// Lexer kinds, spans and the source.
    pub kinds: &'t [u8],
    pub spans: &'t [Span],
    pub src: &'t [u8],
    /// Roles as the parser stores them; read them through [`Ast::role`].
    pub raw: &'t [u8],
    /// Bracket depth in front of each token: the frame the token stands in.
    pub frames: &'t [u8],
    /// How tightly each token holds to what stands in front of it. With spans the frame is in the upper half.
    pub levels: &'t [u8],
    /// Where what a token opens ends, a closer its opener. Empty with spans.
    pub links: &'t [u32],
    /// With spans: the distance to that end if it is short, else 0. Empty with links.
    pub near: &'t [u8],
    pub far: Far<'t>,
    pub n: usize,
    /// Bytes of source; `src` is longer.
    len: usize,
    pub module: bool,
}
/// Ends that are too far away for `near`: a bit per token that has one here, the number of bits in front of each word, and
/// the ends. The parser stores those of brackets, [`super::ends`] also those of operators.
#[derive(Clone, Copy, Default)]
pub struct Far<'t> {
    pub mask: &'t [u64],
    pub rank: &'t [u32],
    pub to: &'t [u32],
}

/// A parser for the format this module reads, with what it knows about its last file.
#[derive(Default)]
pub struct Reader {
    links: Option<Box<V3>>,
    spans: Option<Box<Auto>>,
}
impl Reader {
    /// False if the parser refuses the file. The parser for spans has recursive descent behind it.
    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        let ok = if SPANS { self.spans.get_or_insert_default().parse_all(t, out).is_ok() } else { self.links.get_or_insert_default().parse(t, out) };
        // Walks stop at the token behind the last one, and scans look at 32 tokens at a time. The parsers leave roles
        // of longer files there.
        out.role[t.n..t.n + 64].fill(NONE);
        ok
    }
    pub fn reserve(&mut self, n: usize) {
        if SPANS { self.spans.get_or_insert_default().reserve(n) } else { self.links.get_or_insert_default().reserve(n) }
    }
    /// Whether the last file was read by recursive descent.
    pub fn fell_back(&self) -> bool {
        self.spans.as_ref().is_some_and(|p| p.fell_back)
    }
    /// The tree of the last file.
    ///
    /// # Safety
    /// `t` and `out` are those of the last call of [`Reader::parse`], which returned true.
    pub unsafe fn ast<'t>(&'t self, t: &Tape<'t>, out: &'t Out) -> Ast<'t> {
        let n = t.n;
        assert!(out.role.len() >= n + 64 && t.pad.len() >= n + 192);
        let mut a = Lanes {
            kinds: &t.pad[64..],
            spans: t.spans,
            src: t.src,
            raw: &out.role,
            frames: &[],
            levels: &[],
            links: &[],
            near: &[],
            far: Far::default(),
            n,
            len: t.src.len() - oxc_lexer::PAD,
            module: t.module,
        };
        // SAFETY: both parsers keep their lanes until the next parse, from one token in front of the first (depth
        // only) to at least 96 behind the last, all of it initialised.
        unsafe {
            if SPANS {
                let x = self.spans.as_ref().expect("has parsed").ast(t, out.role.as_ptr());
                a.frames = std::slice::from_raw_parts(x.depth.sub(1), n + 97);
                a.levels = std::slice::from_raw_parts(x.key, n + 96);
                a.near = std::slice::from_raw_parts(x.span, n + 96);
                // It belongs to `self` and not to `t`, as the signature of `ast` has it.
                let f: *const crate::spans::Far = x.far.expect("the closers of long brackets");
                let f: &'t crate::spans::Far = &*f;
                let words = n.div_ceil(64);
                let count = if words == 0 { 0 } else { f.rank[words - 1] + f.mask[words - 1].count_ones() };
                a.far = Far { mask: &f.mask[..words], rank: &f.rank[..words], to: &f.to[..count as usize] };
            } else {
                let (depth, level) = self.links.as_ref().expect("has parsed").lanes().expect("v3 has lanes");
                a.frames = std::slice::from_raw_parts(depth.sub(1), n + 97);
                a.levels = std::slice::from_raw_parts(level, n + 96);
                a.links = &out.link;
            }
        }
        Ast(a)
    }
}

impl<'t> Ast<'t> {
    /// The same tree with copies of everything the parser owns, which are never freed.
    ///
    /// # Safety
    /// `t` are the tokens this tree was made from.
    pub unsafe fn keep<'k>(&self, t: &Tape<'k>) -> Ast<'k> {
        fn copy<T: Copy>(x: &[T]) -> &'static [T] {
            Vec::leak(x.to_vec())
        }
        let n = self.n;
        assert!(t.n == n && t.src.len() == self.src.len());
        Ast(Lanes {
            kinds: &t.pad[64..],
            spans: t.spans,
            src: t.src,
            raw: copy(&self.raw[..n + 64]),
            frames: copy(self.frames),
            levels: copy(self.levels),
            links: if SPANS { &[] } else { copy(&self.links[..n + 64]) },
            near: copy(self.near),
            far: Far { mask: copy(self.far.mask), rank: copy(self.far.rank), to: copy(self.far.to) },
            n,
            len: self.len,
            module: self.module,
        })
    }
    /// The same tree with other lanes, for tests with wrong tapes.
    ///
    /// # Safety
    /// `n` stays, no lane is shorter than [`Reader::ast`] makes it, and kinds, spans and source are those of a file. Everything
    /// here that is not `unsafe` relies on that and on nothing else.
    pub unsafe fn with_lanes(mut self, change: impl FnOnce(&mut Lanes<'t>)) -> Self {
        change(&mut self.0);
        self
    }
    /// The same tree with another list of far ends, for [`super::ends`].
    pub(super) fn with_far(self, far: Far<'t>) -> Self {
        Self(Lanes { far, ..self.0 })
    }
    /// Bytes the tree takes on top of the tokens.
    pub fn bytes(&self) -> usize {
        let lanes = if SPANS { 4 * self.n } else { 7 * self.n };
        lanes + size_of_val(self.far.mask) + size_of_val(self.far.rank) + size_of_val(self.far.to)
    }

    // ---- tokens ----

    /// First token of the program. The lexer hands out a `#!` line as a token, the parsers ignore it.
    pub fn first(&self) -> usize {
        self.src.starts_with(b"#!") as usize
    }

    /// Length of the source without its padding.
    pub fn source_len(&self) -> usize {
        self.len
    }
    #[inline(always)]
    pub fn role(&self, i: usize) -> u8 {
        NORM[self.raw[i] as usize]
    }
    #[inline(always)]
    pub fn kind(&self, i: usize) -> u8 {
        self.kinds[i]
    }
    /// One past the right side of the operator, `=`, `=>` or `:` at `i`; the partner of the opening bracket, `?` or
    /// `case` at `i`. No answer for other tokens.
    #[inline(always)]
    pub fn link(&self, i: usize) -> usize {
        if !SPANS {
            return self.links[i] as usize;
        }
        let near = self.near[i];
        if near != 0 { i + near as usize } else { self.long(i) }
    }
    #[inline(never)]
    fn long(&self, i: usize) -> usize {
        let (m, bit) = (self.far.mask[i / 64], i % 64);
        if m >> bit & 1 != 0 {
            let below = m & ((1 << bit) - 1);
            return self.far.to[self.far.rank[i / 64] as usize + below.count_ones() as usize] as usize;
        }
        self.find(i + 1, self.frames[i + 1], self.bound(i))
    }
    /// The highest level that ends the right side of the token at `i`. With spans only.
    pub(super) fn bound(&self, i: usize) -> u8 {
        match self.role(i) {
            BIN => (self.levels[i] & LEVEL).min(13),
            r => crate::read::RIGHT[r as usize],
        }
    }
    /// The partner of the closing bracket at `i`.
    #[inline(always)]
    pub fn open(&self, i: usize) -> usize {
        if SPANS { self.last_below(i, self.frames[i]).expect("a closer has an opener") } else { self.links[i] as usize }
    }
    /// The `{` of the class at `i`.
    pub fn class_body(&self, i: usize) -> usize {
        if !SPANS {
            return self.open(self.links[i] as usize - 1);
        }
        let mut j = i + 1;
        while self.role(j) != CLASS_BODY {
            j = match self.role(j) {
                CLASS_EXPR => self.class_end(j),
                _ if self.is_opener(j) => self.link(j) + 1,
                _ => j + 1,
            };
        }
        j
    }
    /// One past the class at `i`.
    pub fn class_end(&self, i: usize) -> usize {
        if SPANS { self.link(self.class_body(i)) + 1 } else { self.links[i] as usize }
    }
    /// Whether a line break in front of token `i` ends a statement. With links the parser marks some other tokens, too:
    /// the first one behind a block, `in` and `of`.
    #[inline(always)]
    pub fn ended(&self, i: usize) -> bool {
        if SPANS {
            self.levels[i] & LEVEL == TERM_LEVEL && !matches!(self.raw[i], SEMI | EMPTY | FOR_SEMI | TPL_MID | FOR_IN | FOR_OF)
        } else {
            self.levels[i] == 0
        }
    }
    #[inline(always)]
    pub fn frame(&self, i: usize) -> u8 {
        self.frames[i]
    }
    /// Whether token `i` opens a frame: a bracket, `?`, `case` or the start of a template.
    #[inline(always)]
    pub fn is_opener(&self, i: usize) -> bool {
        self.frames[i + 1] > self.frames[i]
    }
    pub fn text(&self, i: usize) -> &'t str {
        self.slice(self.spans[i])
    }
    pub fn slice(&self, s: Span) -> &'t str {
        std::str::from_utf8(&self.src[s.start as usize..s.end as usize]).expect("tokens end at characters")
    }
    /// Whether a line break lies in front of token `i`.
    pub fn newline_before(&self, i: usize) -> bool {
        let a = if i == 0 { 0 } else { self.spans[i - 1].end as usize };
        let gap = &self.src[a..self.spans[i].start as usize];
        gap.iter().enumerate().any(|(j, &c)| {
            c == b'\n' || c == b'\r' || (c == 0xE2 && gap[j + 1] == 0x80 && matches!(gap[j + 2], 0xA8 | 0xA9))
        })
    }

    // ---- searches ----

    /// First token from `j` on in frame `d` whose level is at most `bound`.
    pub fn find(&self, mut j: usize, d: u8, bound: u8) -> usize {
        loop {
            let (f, l) = (&self.frames[j..j + 33], &self.levels[j..j + 32]);
            // SAFETY: both slices have 32 readable bytes.
            let (same, low) = unsafe {
                let same = _mm256_cmpeq_epi8(_mm256_loadu_si256(f.as_ptr().cast()), _mm256_set1_epi8(d as i8));
                let mut lv = _mm256_loadu_si256(l.as_ptr().cast());
                if SPANS {
                    lv = _mm256_and_si256(lv, _mm256_set1_epi8(LEVEL as i8));
                }
                let low = _mm256_cmpeq_epi8(_mm256_min_epu8(lv, _mm256_set1_epi8(bound as i8)), lv);
                (_mm256_movemask_epi8(same) as u32, _mm256_movemask_epi8(low) as u32)
            };
            let m = same & low;
            if m != 0 {
                return j + m.trailing_zeros() as usize;
            }
            if same == 0 {
                j += 32;
                continue;
            }
            // Behind the last token of the frame is what that token opens.
            let last = j + 31 - same.leading_zeros() as usize;
            j = if self.frames[last + 1] > d { self.link(last) + 1 } else { j + 32 };
        }
    }

    /// The token that opened the frame token `i` stands in.
    pub fn opener(&self, i: usize) -> Option<usize> {
        let d = self.frames[i];
        if d == 0 { None } else { self.last_below(i, d) }
    }

    /// Last token in front of `i` that stands in a frame shallower than `d`.
    pub fn last_below(&self, i: usize, d: u8) -> Option<usize> {
        let mut e = i;
        while e >= 32 {
            let f = &self.frames[e - 32..e];
            // SAFETY: 32 readable bytes.
            let m = unsafe {
                let v = _mm256_loadu_si256(f.as_ptr().cast());
                let d = _mm256_set1_epi8(d as i8);
                !_mm256_movemask_epi8(_mm256_cmpeq_epi8(_mm256_max_epu8(v, d), v)) as u32
            };
            if m != 0 {
                return Some(e - 1 - m.leading_zeros() as usize);
            }
            e -= 32;
        }
        self.frames[..e].iter().rposition(|&f| f < d)
    }

    /// Start of the body of the innermost function around token `i`: the `{`, or the first token of an
    /// arrow function's expression. A parameter list belongs to its function.
    ///
    /// Goes backwards 32 tokens a step and skips over closed brackets, so the cost depends on what
    /// stands in front of `i` in the same brackets, not on how much those hold.
    pub fn enclosing_function(&self, mut i: usize) -> Option<usize> {
        loop {
            let o = match self.back(i) {
                Back::Arrow(j) => return Some(j + 1),
                Back::Start => return None,
                Back::Opener(o) => o,
            };
            match self.role(o) {
                FNBODY => return Some(o),
                PARAMS => return Some(self.link(o) + 1),
                ARROW_PARAMS => return Some(self.link(o) + 2),
                _ => i = o,
            }
        }
    }
    /// The bracket around token `i`, or an arrow function with an expression as body in the same bracket.
    fn back(&self, i: usize) -> Back {
        let d = self.frames[i];
        let mut e = i;
        while e >= 32 {
            let s = e - 32;
            let (f, r, l) = (&self.frames[s..e + 1], &self.raw[s..e], &self.levels[s..e]);
            // SAFETY: the slices have 33, 32 and 32 readable bytes.
            let (low, mut arrow, close) = unsafe {
                let (v, one) = (_mm256_loadu_si256(f.as_ptr().cast()), |x: u8| _mm256_set1_epi8(x as i8));
                let same = _mm256_cmpeq_epi8(v, one(d));
                let low = if d == 0 {
                    // Nothing opened this frame, but the statement starts somewhere.
                    let x = _mm256_and_si256(_mm256_loadu_si256(l.as_ptr().cast()), one(LEVEL));
                    _mm256_and_si256(same, _mm256_cmpeq_epi8(_mm256_min_epu8(x, one(TERM_LEVEL)), x))
                } else {
                    _mm256_xor_si256(_mm256_cmpeq_epi8(_mm256_max_epu8(v, one(d)), v), one(255))
                };
                let arrow = _mm256_and_si256(same, _mm256_cmpeq_epi8(_mm256_loadu_si256(r.as_ptr().cast()), one(ARROW)));
                // A bracket that closes back into this frame.
                let next = _mm256_loadu_si256(f.as_ptr().add(1).cast());
                let close = _mm256_and_si256(_mm256_cmpeq_epi8(next, one(d)), _mm256_cmpeq_epi8(v, one(d.wrapping_add(1))));
                (_mm256_movemask_epi8(low) as u32, _mm256_movemask_epi8(arrow) as u32, _mm256_movemask_epi8(close) as u32)
            };
            while arrow > low {
                let j = 31 - arrow.leading_zeros();
                if self.link(s + j as usize) > i {
                    return Back::Arrow(s + j as usize);
                }
                arrow ^= 1 << j;
            }
            if low != 0 {
                return if d == 0 { Back::Start } else { Back::Opener(e - 1 - low.leading_zeros() as usize) };
            }
            e = s;
            if close != 0 {
                e = e.min(self.open(s + close.trailing_zeros() as usize));
            }
        }
        for j in (0..e).rev() {
            if self.raw[j] == ARROW && self.frames[j] == d && self.link(j) > i {
                return Back::Arrow(j);
            }
            if self.frames[j] < d {
                return Back::Opener(j);
            }
        }
        Back::Start
    }

    // ---- expressions, left to right ----

    /// One past the operand that starts at `i`: everything in front of the first step.
    #[inline(always)]
    pub fn operand_end(&self, i: usize) -> usize {
        let reach = OPERAND[self.raw[i] as usize];
        if reach == ODD {
            return self.odd_operand_end(i);
        }
        (if reach == ONE { i } else { self.link(i) }) + (reach != LINK) as usize
    }
    #[inline(never)]
    fn odd_operand_end(&self, i: usize) -> usize {
        match self.role(i) {
            FN_EXPR | FN_DECL => self.function_end(i),
            BIND => self.link(i + 1),
            ARROW_PARAMS => self.link(self.link(i) + 1),
            ASYNC => self.operand_end(i + 1),
            NEW => self.new_parts(i).1,
            META => i + 3,
            CLASS_EXPR | CLASS_DECL => self.class_end(i),
            _ => self.link(i + 1) + 1,
        }
    }

    /// One past the step at `p`, or `None` if `p` is not applied to what stands in front of it.
    #[inline(always)]
    pub fn step_end(&self, p: usize) -> Option<usize> {
        let reach = STEP[self.raw[p] as usize];
        if reach == NOTHING {
            return None;
        }
        if reach == ODD {
            return Some(match self.role(p) {
                COND_Q => self.link(self.link(p)),
                _ if self.is_opener(p + 1) => self.link(p + 1) + 1,
                _ => p + 2,
            });
        }
        Some(if reach <= TWO { p + reach as usize } else { self.link(p) + (reach == PARTNER) as usize })
    }

    /// One past the assignment expression at `i`, by its spine.
    pub fn expr_end(&self, i: usize) -> usize {
        let mut p = self.operand_end(i);
        while let Some(e) = self.step_end(p) {
            p = e;
        }
        p
    }

    /// `[*] [name] ( … ) { … }` behind the `function` at `i`.
    pub fn function_end(&self, i: usize) -> usize {
        self.link(self.link(self.function_params(i)) + 1) + 1
    }
    pub fn function_params(&self, i: usize) -> usize {
        let mut j = i + 1;
        j += (self.role(j) == FN_STAR) as usize;
        j += (self.role(j) != PARAMS) as usize;
        j
    }

    /// For `new` at `i`: the token behind the callee and the token behind everything.
    pub fn new_parts(&self, i: usize) -> (usize, usize) {
        let mut j = self.operand_end(i + 1);
        loop {
            match self.role(j) {
                DOT => j += 2,
                TAGGED => j += 1,
                INDEX | TAG_HEAD => j = self.link(j) + 1,
                NEWARGS => return (j, self.link(j) + 1),
                _ => return (j, j),
            }
        }
    }

    // ---- expressions, from an anchor ----

    /// The step or operand that ends right in front of token `e`, for `e` inside a member chain:
    /// what `e`, a `.`, `[`, `(` or postfix operator, is applied to.
    #[inline(always)]
    pub fn before(&self, e: usize) -> usize {
        let t = e - 1;
        let r = self.role(t);
        // Branches and not arithmetic: a wrong guess costs less than waiting for one lane to find out
        // where to look in the next.
        if r == NAME && t > 0 && matches!(self.role(t - 1), DOT | QDOT) {
            return if t > 1 && self.role(t - 2) == META { t - 2 } else { t - 1 };
        }
        if matches!(r, CLOSE | TPL_TAIL) {
            return self.before_bracket(self.open(t));
        }
        t
    }
    #[inline(never)]
    fn before_bracket(&self, o: usize) -> usize {
        match self.role(o) {
            NEWARGS => self.new_before(o),
            FNBODY => self.function_before(o),
            CLASS_BODY => self.class_before(o),
            CALL if self.role(o - 1) == IMPORT_CALL => o - 1,
            CALL | INDEX if self.role(o - 1) == QDOT => o - 1,
            _ => o,
        }
    }

    /// First token of the member chain whose last step or operand is anchored at `at`.
    pub fn chain_start(&self, mut at: usize) -> usize {
        loop {
            match self.role(at) {
                DOT | QDOT | CALL | INDEX | TAGGED | TAG_HEAD | POSTFIX => at = self.before(at),
                // `async x => …` and the like start in front of their anchor.
                FN_EXPR | FN_DECL | ARROW_PARAMS | BIND if at > 0 && self.role(at - 1) == ASYNC => return at - 1,
                _ => return at,
            }
        }
    }

    /// The `new` that the argument list at `o` belongs to.
    fn new_before(&self, o: usize) -> usize {
        let mut s = self.chain_start(self.before(o));
        while s > 0 && self.role(s - 1) == NEW {
            s -= 1;
            // `new new X()()`: every argument list closes the innermost open `new`.
            if self.new_parts(s).0 == o {
                break;
            }
        }
        s
    }
    /// The `function` or method key that the body at `o` belongs to; the parameters for methods.
    fn function_before(&self, o: usize) -> usize {
        if self.role(o - 1) == ARROW {
            return o - 1;
        }
        let p = self.open(o - 1);
        let mut j = p - 1;
        j -= (self.role(j) == BIND && j > 0) as usize;
        j -= (self.role(j) == FN_STAR) as usize;
        if matches!(self.role(j), FN_EXPR | FN_DECL) { j } else { p }
    }
    fn class_before(&self, o: usize) -> usize {
        // `class [name] [extends …] {`; the heritage can hold anything, so search for the owner.
        let mut j = o - 1;
        loop {
            match self.role(j) {
                CLASS_DECL | CLASS_EXPR if self.class_body(j) == o => return j,
                CLOSE | TPL_TAIL => j = self.open(j) - 1,
                _ => j -= 1,
            }
        }
    }

    // ---- statements ----

    /// One past the statement at `i`.
    pub fn stmt_end(&self, i: usize) -> usize {
        match self.role(i) {
            BLOCK => self.link(i) + 1,
            SEMI | EMPTY => i + 1,
            IF => {
                let e = self.stmt_end(self.link(i + 1) + 1);
                if self.role(e) == ELSE { self.stmt_end(e + 1) } else { e }
            }
            FOR => self.stmt_end(self.link(i + 1 + (self.role(i + 1) == FOR_AWAIT) as usize) + 1),
            WHILE => self.stmt_end(self.link(i + 1) + 1),
            WITH => self.stmt_end(self.link(i + 1) + 1),
            DO => {
                let w = self.stmt_end(i + 1);
                self.semi(self.link(w + 1) + 1)
            }
            SWITCH => self.link(self.link(i + 1) + 1) + 1,
            TRY => {
                let mut e = self.link(i + 1) + 1;
                if self.role(e) == CATCH {
                    e = self.link(if self.role(e + 1) == CATCH_HEAD { self.link(e + 1) + 1 } else { e + 1 }) + 1;
                }
                if self.role(e) == FINALLY { self.link(e + 1) + 1 } else { e }
            }
            CLASS_DECL => self.class_end(i),
            FN_DECL => self.function_end(i),
            ASYNC if self.role(i + 1) == FN_DECL => self.function_end(i + 1),
            LABEL => self.stmt_end(i + 2),
            RETURN | BREAK | CONTINUE if self.newline_before(i + 1) && self.role(i + 1) != SEMI => i + 1,
            EXPORT => {
                let j = i + 1 + (self.role(i + 1) == EXPORT_DEFAULT) as usize;
                match self.role(j) {
                    FN_DECL | CLASS_DECL | VAR => self.stmt_end(j),
                    ASYNC if self.role(j + 1) == FN_DECL => self.function_end(j + 1),
                    _ => self.simple_end(j),
                }
            }
            VAR | RETURN | THROW | BREAK | CONTINUE | DEBUGGER | IMPORT => self.semi(self.find(i + 1, self.frame(i), TERM_LEVEL)),
            _ => self.simple_end(i),
        }
    }
    /// The first token can carry the mark that ends the statement before it.
    fn simple_end(&self, i: usize) -> usize {
        let j = if self.is_opener(i) { self.link(i) + 1 } else { i + 1 };
        self.semi(self.find(j, self.frame(i), TERM_LEVEL))
    }
    /// Steps over the `;` at `e`, if there is one.
    #[inline(always)]
    pub fn semi(&self, e: usize) -> usize {
        e + (self.role(e) == SEMI) as usize
    }
}

/// How far operands and steps reach, by what the parser stores.
const NOTHING: u8 = 0;
const ONE: u8 = 1;
const TWO: u8 = 2;
/// To the partner of the bracket.
const PARTNER: u8 = 3;
/// To where the link says.
const LINK: u8 = 4;
const ODD: u8 = 5;
const fn reach(first: u8, groups: &[(&[u8], u8)]) -> [u8; 256] {
    let mut t = [first; 256];
    let mut raw = 0;
    while raw < 256 {
        let mut g = 0;
        while g < groups.len() {
            let mut i = 0;
            while i < groups[g].0.len() {
                if NORM[raw] == groups[g].0[i] {
                    t[raw] = groups[g].1;
                }
                i += 1;
            }
            g += 1;
        }
        raw += 1;
    }
    t
}
static OPERAND: [u8; 256] = reach(
    ONE,
    &[
        (&[GROUP, ARRAY, OBJECT, ARRAY_TGT, OBJECT_TGT, TPL_HEAD], PARTNER),
        (&[UNARY, PREFIX, AWAIT, YIELD], LINK),
        (&[CLASS_EXPR, CLASS_DECL], if SPANS { ODD } else { LINK }),
        (&[FN_EXPR, FN_DECL, BIND, ARROW_PARAMS, ASYNC, NEW, META, IMPORT_CALL], ODD),
    ],
);
static STEP: [u8; 256] = reach(
    NOTHING,
    &[(&[POSTFIX, TAGGED], ONE), (&[DOT], TWO), (&[CALL, INDEX, TAG_HEAD], PARTNER), (&[BIN, ASSIGN], LINK), (&[COND_Q, QDOT], ODD)],
);

enum Back {
    Opener(usize),
    Arrow(usize),
    /// Nothing is around: top level of the program.
    Start,
}

/// Type of the literal token of kind `kind`.
pub fn literal_type(kind: u8) -> Ty {
    match kind {
        k::String | k::StringCooked => Ty::StringLiteral,
        k::BigInt => Ty::BigIntLiteral,
        k::RegExp => Ty::RegExpLiteral,
        k::KwNull => Ty::NullLiteral,
        k::KwTrue | k::KwFalse => Ty::BooleanLiteral,
        k::TemplateNoSub | k::TemplateNoSubCooked => Ty::TemplateLiteral,
        _ => Ty::NumericLiteral,
    }
}
/// Type of the property name token of kind `kind`.
pub fn key_type(kind: u8) -> Ty {
    match kind {
        k::String | k::StringCooked => Ty::StringLiteral,
        k::BigInt => Ty::BigIntLiteral,
        k::Number | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex => Ty::NumericLiteral,
        k::PrivateIdent | k::PrivateIdentEscaped => Ty::PrivateIdentifier,
        _ => Ty::IdentifierName,
    }
}
pub fn is_logical(kind: u8) -> bool {
    matches!(kind, k::AmpAmp | k::PipePipe | k::Nullish)
}
pub fn is_private(kind: u8) -> bool {
    matches!(kind, k::PrivateIdent | k::PrivateIdentEscaped)
}
