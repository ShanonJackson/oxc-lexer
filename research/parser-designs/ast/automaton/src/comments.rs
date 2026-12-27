//! `Program::comments`, by the rules of `ast_common::comments`, but window by window together with the leaves. All that has to be found out about a comment is
//! which tokens stand around it, and their spans are in the first cache then, while a pass of its own over the spans of a large file reads them from far
//! away.
//!
//! Most comments stand alone between two tokens, so that every one is looked at for itself, without a branch that depends on what it is.
use ast_common::Input;
use ast_common::comments::{Mark, Marks};
use ast_common::kinds;
use core::arch::x86_64::*;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::{Comment, CommentContent, CommentKind, CommentNewlines, CommentPosition};
use oxc_span::Span;

pub struct Comments<'a> {
    /// Those that have found their token. There is room for all.
    pub list: AVec<'a, Comment>,
    /// Where the next one starts.
    start: u32,
}

impl<'a> Comments<'a> {
    pub fn new(input: &Input<'a, '_>) -> Self {
        let found = input.tokens.comments();
        Self { list: AVec::with_capacity_in(found.len(), &input.allocator), start: found.first().map_or(u32::MAX, |c| c.span.start) }
    }

    /// The comments in front of the 64 tokens from `from` on, a multiple of 64.
    ///
    /// # Safety
    /// All windows have to be asked for in order, and then `rest`.
    #[inline(always)]
    pub unsafe fn window(&mut self, input: &Input, marks: &mut Marks, from: usize) {
        if from + 64 > input.n {
            return;
        }
        let last = input.spans.get_unchecked(from + 63).start;
        if self.start < last {
            if last < i32::MAX as u32 { self.attach::<true>(input, marks, from, last) } else { self.attach::<false>(input, marks, from, last) }
        }
    }
    /// Those behind the last whole window.
    pub fn rest(&mut self, input: &Input, marks: &mut Marks) {
        if self.list.len() < input.tokens.comments().len() {
            // SAFETY: all windows are done.
            unsafe { self.attach::<false>(input, marks, input.n / 64 * 64, u32::MAX) }
        }
    }

    /// Takes the comments that start in front of `limit`, of which there is at least one, and whose next token is `from` or a later one. If `WHOLE`, that is
    /// one of 64.
    #[inline(never)]
    unsafe fn attach<const WHOLE: bool>(&mut self, input: &Input, marks: &mut Marks, from: usize, limit: u32) {
        let found = input.tokens.comments();
        let (n, kinds, spans) = (input.n, input.kinds.as_ptr(), input.spans.as_ptr());
        let all = self.list.as_mut_ptr();
        let mut i = self.list.len();
        // The first token behind the comment at hand, the first comment in front of that, and whether the line goes on in which the token in front of them ends
        let (mut next, mut gap, mut open) = (usize::MAX, 0, false);
        loop {
            let c = found.get_unchecked(i);
            let to = all.add(i);
            std::ptr::copy_nonoverlapping(c, to, 1);
            let last = next;
            let place = c.span.start;
            next = from + if WHOLE { in_front(spans.add(from), place) } else { input.spans[from..n].partition_point(|s| s.start < place) };
            let first = next != last;
            if first {
                gap = i;
            }
            let before = next - (next > 0) as usize;
            let (left, right) = (ABOUT[*kinds.add(before) as usize], ABOUT[*kinds.add(next) as usize]);
            let line = LINES >> c.kind as u32 & 1 != 0;
            let stays = STAYS >> c.content as u32 & 1 != 0;
            let (preceded, followed) = (c.preceded_by_newline(), c.followed_by_newline());
            open = if first { !preceded & (next > 0) } else { open };
            // The last comment in the line belongs to what stands in front of it,
            let ends = open & !stays & if line { left & HOLDS == 0 } else { followed };
            open &= !(line | followed);
            // and one inside of an expression does so as well.
            let mut inside = (next > 0) & (left & ENDS != 0) & (right & CONTINUES != 0);
            if inside & (left & NAME != 0) {
                inside = !is_reserved(input, before);
            }
            let between = (next > 0) & (next == n) | inside;
            let trailing = ends | !preceded & !stays & between;
            let (start, end) = ((*spans.add(next)).start, (*spans.add(before)).end);
            (*to).position = if trailing { CommentPosition::Trailing } else { CommentPosition::Leading };
            (*to).attached_to = if trailing { end } else { start };
            // It takes the others in its line with it.
            if ends & !first {
                for c in std::slice::from_raw_parts_mut(all.add(gap), i - gap) {
                    c.position = CommentPosition::Trailing;
                    c.attached_to = end;
                }
            }
            if c.content as u8 & !2 == CommentContent::Pure as u8 {
                mark(marks, &mut *to, i as u32, next as u32);
            }
            i += 1;
            self.start = if i < found.len() { found.get_unchecked(i).span.start } else { u32::MAX };
            if self.start >= limit {
                break;
            }
        }
        self.list.set_len(i);
    }
}

/// How many of the 64 tokens stand in front of `place`, where no token is.
#[inline(always)]
unsafe fn in_front(spans: *const Span, place: u32) -> usize {
    let half = 32 * ((*spans.add(31)).start < place) as usize;
    // What starts in front of the place ends there or in front of it.
    let limit = _mm256_set1_epi32(place as i32 + 1);
    let one = |k: usize| _mm256_cmpgt_epi32(limit, _mm256_loadu_si256(spans.add(half + 4 * k).cast()));
    let two = |k: usize| _mm256_packs_epi32(one(k), one(k + 1));
    let four = |k: usize| _mm256_movemask_epi8(_mm256_packs_epi16(two(k), two(k + 2))) as u32 as u64;
    half + ((four(0) | four(4) << 32).count_ones() / 2) as usize
}

/// Notes that `/* @__PURE__ */` or `/* @__NO_SIDE_EFFECTS__ */` stands in front of token `next`. So far it had no effect.
#[inline(always)]
fn mark(marks: &mut Marks, c: &mut Comment, i: u32, next: u32) {
    let pure = c.content == CommentContent::Pure;
    c.content = if pure { CommentContent::PureNotApplied } else { CommentContent::NoSideEffectsNotApplied };
    if marks.list.last().is_none_or(|m| m.token != next) {
        marks.list.push(Mark { token: next, ..Mark::default() });
    }
    let m = marks.list.last_mut().unwrap();
    let range = if pure { &mut m.pure } else { &mut m.no_side_effects };
    if range.1 == 0 {
        range.0 = i;
    }
    range.1 = i + 1;
}

/// The token can end an expression.
const ENDS: u8 = 1;
/// The token is an infix operator.
const CONTINUES: u8 = 2;
/// What follows this token in the next line belongs to it, and a comment in between belongs to that.
const HOLDS: u8 = 4;
/// For the lexer. `oxc_parser` goes by the word, see `is_reserved`.
const NAME: u8 = 8;
static ABOUT: [u8; 256] = {
    let mut t = [0; 256];
    let mut k = kinds::KwYield + 1;
    while k < kinds::Invalid {
        t[k as usize] = if k == kinds::KwAwait { 0 } else { ENDS };
        k += 1;
    }
    macro_rules! all { ($flag:ident: $($kind:ident)+) => { $(t[kinds::$kind as usize] |= $flag;)+ }; }
    all!(ENDS: Ident IdentEscaped PrivateIdent PrivateIdentEscaped Number BigInt Decimal Float Binary Octal Hex String RegExp TemplateNoSub TemplateTail
        JsxText KwNull KwTrue KwFalse KwThis KwSuper RParen RBracket RBrace Gt PlusPlus MinusMinus);
    // A regular expression starts with an operator, which is what `oxc_parser` reads first.
    all!(CONTINUES: EqEq EqEqEq BangEq BangEqEq Lt Le Gt Ge LShift RShift URShift Plus Minus Star Slash Percent Pipe Caret Amp KwIn KwInstanceof StarStar
        PipePipe AmpAmp Nullish Eq PlusEq MinusEq StarEq SlashEq PercentEq LShiftEq RShiftEq URShiftEq PipePipeEq AmpAmpEq PipeEq CaretEq AmpEq NullishEq
        StarStarEq RegExp);
    all!(HOLDS: Eq LParen Colon);
    all!(NAME: Ident IdentEscaped);
    t
};
/// By number of the kind of comment: those that run to the end of a line.
const LINES: u32 = 1 << CommentKind::Line as u32 | 1 << CommentKind::HtmlOpen as u32 | 1 << CommentKind::HtmlClose as u32;
/// By number of the content: these stay with what follows them even at the end of a line.
const STAYS: u32 = {
    use CommentContent::*;
    1 << Legal as u32 | 1 << JsdocLegal as u32 | 1 << Pure as u32 | 1 << PureNotApplied as u32 | 1 << NoSideEffects as u32 | 1 << NoSideEffectsNotApplied as u32
        | 1 << PropertyKey as u32
};
const _: () = {
    use CommentContent::*;
    assert!(Pure as u8 == 4 && NoSideEffects as u8 == 6 && PureNotApplied as u8 == 5 && NoSideEffectsNotApplied as u8 == 7);
    assert!(CommentNewlines::Leading.bits() == 1 && CommentNewlines::Trailing.bits() == 2);
};

/// Whether the name at token `i` is a reserved word, as in `a.delete`: none of these ends an expression.
#[cold]
#[inline(never)]
fn is_reserved(input: &Input, i: usize) -> bool {
    let word = &input.text[input.spans[i].start as usize..input.spans[i].end as usize];
    let plain;
    let word = if word.contains('\\') {
        // Every escape stands for one letter.
        let mut parts = word.split('\\');
        let mut s = parts.next().unwrap_or("").to_string();
        for part in parts {
            let (digits, rest) = match part.strip_prefix("u{") {
                Some(x) => x.split_once('}').unwrap_or((x, "")),
                None => part.get(1..).and_then(|x| x.split_at_checked(4)).unwrap_or(("", "")),
            };
            s.extend(u32::from_str_radix(digits, 16).ok().and_then(char::from_u32));
            s += rest;
        }
        plain = s;
        &plain
    } else {
        word
    };
    matches!(
        word,
        "await" | "break" | "case" | "catch" | "class" | "const" | "continue" | "debugger" | "default" | "delete" | "do" | "else" | "enum" | "export"
            | "extends" | "finally" | "for" | "function" | "if" | "import" | "in" | "instanceof" | "new" | "return" | "switch" | "throw" | "try" | "typeof"
            | "var" | "void" | "while" | "with" | "yield"
    )
}
