//! `Program::comments`: which token a comment belongs to, by the rules of `oxc_parser`'s `TriviaBuilder`, and where `/* @__PURE__ */` and
//! `/* @__NO_SIDE_EFFECTS__ */` stand. The lexer has found the comments and says what they are and whether lines end around them.
use crate::Input;
use crate::kinds::*;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::{Comment, CommentContent, CommentKind, CommentNewlines, CommentPosition};
use oxc_span::Span;
use std::mem::offset_of;

/// Comments in front of a token that say something about the expression, function or statement which starts with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub token: u32,
    /// From one comment up to another: the first and one past the last of this kind.
    pub pure: (u32, u32),
    pub no_side_effects: (u32, u32),
}

/// The comments of a program. The usual one has no marks.
#[derive(Default, Debug)]
pub struct Marks {
    /// By token.
    pub list: Vec<Mark>,
}
impl Marks {
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
    #[inline(always)]
    fn at(&self, token: usize) -> Option<&Mark> {
        if self.list.is_empty() {
            return None;
        }
        self.search(token)
    }
    #[cold]
    #[inline(never)]
    fn search(&self, token: usize) -> Option<&Mark> {
        self.list.binary_search_by_key(&(token as u32), |m| m.token).ok().map(|i| &self.list[i])
    }
    /// One more comment of this kind, the `i`th of all, in front of `token`. So far it had no effect.
    #[cold]
    #[inline(never)]
    fn add(&mut self, c: &mut Comment, i: usize, token: usize) {
        if self.list.last().is_none_or(|m| m.token != token as u32) {
            self.list.push(Mark { token: token as u32, ..Mark::default() });
        }
        let m = self.list.last_mut().unwrap();
        let (range, not_applied) = match c.content {
            CommentContent::Pure => (&mut m.pure, CommentContent::PureNotApplied),
            _ => (&mut m.no_side_effects, CommentContent::NoSideEffectsNotApplied),
        };
        if range.1 == 0 {
            range.0 = i as u32;
        }
        range.1 = i as u32 + 1;
        c.content = not_applied;
    }
    /// The comments `/* @__PURE__ */` in front of a token.
    #[inline(always)]
    pub fn pure(&self, token: usize) -> Option<(u32, u32)> {
        self.at(token).map(|m| m.pure).filter(|r| r.1 > 0)
    }
    /// The comments `/* @__NO_SIDE_EFFECTS__ */` in front of a token.
    #[inline(always)]
    pub fn no_side_effects(&self, token: usize) -> Option<(u32, u32)> {
        self.at(token).map(|m| m.no_side_effects).filter(|r| r.1 > 0)
    }
}

/// Notes in the comments that they had an effect.
#[cold]
#[inline(never)]
pub fn applied(comments: &mut [Comment], (from, to): (u32, u32), content: CommentContent) {
    let before = match content {
        CommentContent::Pure => CommentContent::PureNotApplied,
        _ => CommentContent::NoSideEffectsNotApplied,
    };
    for c in &mut comments[from as usize..to as usize] {
        if c.content == before {
            c.content = content;
        }
    }
}

/// What the rules want to know about the kinds of the tokens around a comment.
static ROLES: [u8; 256] = {
    let mut t = [0; 256];
    let mut k = 0;
    while k < 256 {
        let kind = k as u8;
        t[k] = ends_expression(kind) as u8 * ENDS | matches!(kind, Eq | LParen | Colon) as u8 * OPENS | (kind == Eof) as u8 * LAST;
        k += 1;
    }
    t
};
const ENDS: u8 = 1;
/// A line comment behind one of these belongs to what follows.
const OPENS: u8 = 2;
/// No token but the end of the program
const LAST: u8 = 4;
const fn ends_expression(k: u8) -> bool {
    matches!(
        k,
        Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | StringCooked | RegExp
            | TemplateNoSub | TemplateNoSubCooked | TemplateTail | TemplateTailCooked | JsxText | KwNull | KwTrue | KwFalse | KwThis | KwSuper
            | RParen | RBracket | RBrace | Gt | JsxTagEnd | PlusPlus | MinusMinus
    ) || (k > KwYield && k != KwAwait && k != Invalid)
}
/// The regular expressions and elements among them start with an operator, which is what `oxc_parser` reads first.
const fn continues_expression(k: u8) -> bool {
    matches!(
        k,
        EqEq | EqEqEq | BangEq | BangEqEq | Lt | Le | Gt | Ge | LShift | RShift | URShift | Plus | Minus | Star | Slash | Percent | Pipe | Caret | Amp
            | JsxLt | JsxTagEnd | RegExp | KwIn | KwInstanceof | StarStar | PipePipe | AmpAmp | Nullish | Eq | PlusEq | MinusEq | StarEq | SlashEq
            | PercentEq | LShiftEq | RShiftEq | URShiftEq | PipePipeEq | AmpAmpEq | PipeEq | CaretEq | AmpEq | NullishEq | StarStarEq
    )
}
/// `a.delete`, `<a class="b">`: for the lexer these are names, `oxc_parser` goes by the word, and none of these words ends an expression.
#[cold]
#[inline(never)]
fn is_reserved(word: &str) -> bool {
    let plain;
    let word = match word.contains('\\') {
        true => {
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
        }
        false => word,
    };
    matches!(
        word,
        "await" | "break" | "case" | "catch" | "class" | "const" | "continue" | "debugger" | "default" | "delete" | "do" | "else" | "enum" | "export"
            | "extends" | "finally" | "for" | "function" | "if" | "import" | "in" | "instanceof" | "new" | "return" | "switch" | "throw" | "try" | "typeof"
            | "var" | "void" | "while" | "with" | "yield"
    )
}
/// Whether an expression goes on from the token before `next`, which may end one, to that one, or the program ends there.
#[cold]
#[inline(never)]
fn goes_on(input: &Input, next: usize) -> bool {
    if next == input.n {
        return next > 0;
    }
    let (before, kind) = (input.kinds[next - 1], input.kinds[next]);
    let word = |i: usize| &input.text[input.spans[i].start as usize..input.spans[i].end as usize];
    // `<a b/* */in>`: also the name of an attribute
    (continues_expression(kind) || matches!(kind, Ident | IdentEscaped) && matches!(word(next), "in" | "instanceof"))
        && !(matches!(before, Ident | IdentEscaped) && is_reserved(word(next - 1)))
}
/// Bits by number of the kind of comment: those that run to the end of a line.
const LINES: u32 = 1 << CommentKind::Line as u32 | 1 << CommentKind::HtmlOpen as u32 | 1 << CommentKind::HtmlClose as u32;
/// Bits by number of the content: these stay with what follows them even at the end of a line.
const STAYS: u32 = {
    use CommentContent::*;
    1 << Legal as u32 | 1 << JsdocLegal as u32 | 1 << Pure as u32 | 1 << PureNotApplied as u32 | 1 << NoSideEffects as u32
        | 1 << NoSideEffectsNotApplied as u32 | 1 << PropertyKey as u32
};
const _: () = {
    use CommentContent::*;
    assert!(ENDS == 1 && OPENS == 1 << 1 && LAST == 1 << 2);
    assert!(size_of::<Span>() == 8 && offset_of!(Span, start) == 0 && offset_of!(Span, end) == 4);
    assert!(Pure as u8 == 4 && NoSideEffects as u8 == 6 && PureNotApplied as u8 == 5 && NoSideEffectsNotApplied as u8 == 7);
    assert!(CommentPosition::Leading as u8 == 0 && CommentPosition::Trailing as u8 == 1);
    assert!(CommentNewlines::Leading.bits() == 1 && CommentNewlines::Trailing.bits() == 2);
};

/// The comments of the program, each with its token.
#[inline]
pub fn comments<'a>(input: &Input<'a, '_>, marks: &mut Marks) -> AVec<'a, Comment> {
    marks.list.clear();
    if input.tokens.comments().is_empty() {
        return AVec::new_in(&input.allocator);
    }
    attach(input, marks)
}

/// Most comments stand alone between two tokens, so that every comment is looked at for itself. Nobody can predict what the next one is, so there are only
/// branches for what is rare. All answers are the lowest bit of a byte, since the compiler makes branches of conditions.
#[inline(never)]
fn attach<'a>(input: &Input<'a, '_>, marks: &mut Marks) -> AVec<'a, Comment> {
    let found = input.tokens.comments();
    let mut all = AVec::<Comment>::with_capacity_in(found.len(), &input.allocator);
    let (kinds, spans) = (input.kinds.as_ptr(), input.spans.as_ptr());
    // The first token behind the comment at hand, and the first comment in front of it.
    let (mut next, mut gap) = (usize::MAX, 0);
    // Whether the line on which the last token ends goes on.
    let mut open = 0;
    for (i, c) in found.iter().enumerate() {
        // SAFETY: there is room for all of them, and comments are plain data. `next` is at most `n`, where an empty span and `Eof` stand, and there is a
        // semicolon in front of the first token.
        unsafe {
            let to = all.as_mut_ptr().add(i);
            std::ptr::copy_nonoverlapping(c, to, 1);
            let last = next;
            next = ahead(input, if last == usize::MAX { 0 } else { last }, c.span.start);
            let more = (next == last) as u8;
            gap = if next == last { gap } else { i };
            let (left, right) = (ROLES[*kinds.sub(1).add(next) as usize], ROLES[*kinds.add(next) as usize]);
            let line = (LINES >> c.kind as u32) as u8;
            let stays = (STAYS >> c.content as u32) as u8;
            let (preceded, followed) = (c.newlines.bits(), c.newlines.bits() >> 1);
            open = open & more | (next > 0) as u8 & !preceded & !more;
            // The last comment on the line belongs to what stands in front of it,
            let ends = open & !stays & (line & !(left >> 1) | !line & followed) & 1;
            open &= !(line | followed);
            // and one in the middle of a line that stands inside of an expression does so as well.
            let mut trailing = ends;
            if (left | right >> 2) & !(ends | preceded | stays) & 1 != 0 {
                trailing = goes_on(input, next) as u8;
            }
            // The token in front ends right before the start of this one in memory.
            (*to).position = if trailing != 0 { CommentPosition::Trailing } else { CommentPosition::Leading };
            (*to).attached_to = *spans.cast::<u32>().add(2 * next).sub(trailing as usize);
            // It takes the others on its line with it.
            if ends & more != 0 {
                for c in std::slice::from_raw_parts_mut(all.as_mut_ptr().add(gap), i - gap) {
                    c.position = CommentPosition::Trailing;
                    c.attached_to = (*to).attached_to;
                }
            }
            if c.content as u8 & !2 == CommentContent::Pure as u8 {
                marks.add(&mut *to, i, next);
            }
        }
    }
    // SAFETY: all of them are there.
    unsafe { all.set_len(found.len()) };
    all
}

/// The first token from `i` on that starts at `place` or behind it, where no token is.
#[inline(always)]
unsafe fn ahead(input: &Input, mut i: usize, place: u32) -> usize {
    use core::arch::x86_64::*;
    let (n, spans) = (input.n, input.spans.as_ptr());
    if n < 24 || place > i32::MAX as u32 - 1 {
        return far(input, i, place);
    }
    let most = i + 2048;
    while i + 32 <= n && (*spans.add(i + 32)).start <= place {
        i += 32;
        if i >= most {
            return far(input, i, place);
        }
    }
    // Eight empty spans at the end of the text follow the last one. A token in front of the comment starts and ends before `place + 1`.
    let i = i.min(n - 24);
    let limit = _mm256_set1_epi32(place as i32 + 1);
    let in_front = |k: usize| _mm256_cmpgt_epi32(limit, _mm256_loadu_si256(spans.add(i + 4 * k).cast()));
    let two = |k: usize| _mm256_packs_epi32(in_front(k), in_front(k + 1));
    let four = |k: usize| _mm256_movemask_epi8(_mm256_packs_epi16(two(k), two(k + 2))) as u32 as u64;
    i + ((four(0) | four(4) << 32).count_ones() / 2) as usize
}
#[cold]
#[inline(never)]
fn far(input: &Input, i: usize, place: u32) -> usize {
    if i >= input.n {
        return input.n;
    }
    i + input.spans[i..input.n].partition_point(|s| s.start < place)
}
