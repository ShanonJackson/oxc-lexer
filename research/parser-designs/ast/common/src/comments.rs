//! `Program::comments`: which token a comment belongs to, by the rules of `oxc_parser`'s `TriviaBuilder`, and where `/* @__PURE__ */` and
//! `/* @__NO_SIDE_EFFECTS__ */` stand. The lexer has found the comments and says what they are and whether lines end around them.
use crate::Input;
use crate::kinds::*;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::{Comment, CommentContent, CommentPosition};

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

/// These stay with what follows them even at the end of a line.
fn stays(c: &Comment) -> bool {
    use CommentContent::*;
    matches!(c.content, Legal | JsdocLegal | Pure | PureNotApplied | NoSideEffects | NoSideEffectsNotApplied | PropertyKey)
}
fn ends_expression(k: u8) -> bool {
    matches!(
        k,
        Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped | Number | BigInt | Decimal | Float | Binary | Octal | Hex | String | StringCooked | RegExp
            | TemplateNoSub | TemplateNoSubCooked | TemplateTail | TemplateTailCooked | JsxText | KwNull | KwTrue | KwFalse | KwThis | KwSuper
            | RParen | RBracket | RBrace | Gt | JsxTagEnd | PlusPlus | MinusMinus
    ) || (k > KwYield && k != KwAwait && k != Invalid)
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
        "await" | "break" | "case" | "catch" | "class" | "const" | "continue" | "debugger" | "default" | "delete" | "do" | "else" | "enum" | "export" | "extends"
            | "finally" | "for" | "function" | "if" | "import" | "in" | "instanceof" | "new" | "return" | "switch" | "throw" | "try" | "typeof" | "var" | "void"
            | "while" | "with" | "yield"
    )
}
/// The regular expressions and elements among them start with an operator, which is what `oxc_parser` reads first.
fn continues_expression(k: u8) -> bool {
    matches!(
        k,
        EqEq | EqEqEq | BangEq | BangEqEq | Lt | Le | Gt | Ge | LShift | RShift | URShift | Plus | Minus | Star | Slash | Percent | Pipe | Caret | Amp
            | JsxLt | JsxTagEnd | RegExp | KwIn | KwInstanceof | StarStar | PipePipe | AmpAmp | Nullish | Eq | PlusEq | MinusEq | StarEq | SlashEq | PercentEq | LShiftEq | RShiftEq
            | URShiftEq | PipePipeEq | AmpAmpEq | PipeEq | CaretEq | AmpEq | NullishEq | StarStarEq
    )
}

/// The comments of the program, each with its token.
#[inline]
pub fn comments<'a>(input: &Input<'a, '_>, marks: &mut Marks) -> AVec<'a, Comment> {
    marks.list.clear();
    if input.tokens.comments().is_empty() {
        return AVec::new_in(&input.allocator);
    }
    attach(input, marks)
}

#[inline(never)]
fn attach<'a>(input: &Input<'a, '_>, marks: &mut Marks) -> AVec<'a, Comment> {
    let found = input.tokens.comments();
    let mut all = AVec::<Comment>::with_capacity_in(found.len(), &input.allocator);
    // SAFETY: there is room for them, and comments are plain data.
    unsafe {
        std::ptr::copy_nonoverlapping(found.as_ptr(), all.as_mut_ptr(), found.len());
        all.set_len(found.len());
    }
    // The first token behind the comments at hand.
    let mut next = 0;
    let mut from = 0;
    while from < all.len() {
        // All comments between two tokens.
        let place = all[from].span.start;
        next = ahead(input, next, place);
        let limit = input.spans[next].start;
        let mut to = from + 1;
        while to < all.len() && (next == input.n || all[to].span.start < limit) {
            to += 1;
        }
        gap(input, &mut all[from..to], next);
        for (i, c) in all.iter_mut().enumerate().take(to).skip(from) {
            let (content, first) = match c.content {
                CommentContent::Pure => (CommentContent::PureNotApplied, true),
                CommentContent::NoSideEffects => (CommentContent::NoSideEffectsNotApplied, false),
                _ => continue,
            };
            c.content = content;
            if marks.list.last().is_none_or(|m| m.token != next as u32) {
                marks.list.push(Mark { token: next as u32, ..Mark::default() });
            }
            let m = marks.list.last_mut().unwrap();
            let range = if first { &mut m.pure } else { &mut m.no_side_effects };
            if range.1 == 0 {
                range.0 = i as u32;
            }
            range.1 = i as u32 + 1;
        }
        from = to;
    }
    all
}

/// The first token from `i` on that starts at `place` or behind it, where no token is.
#[inline(always)]
fn ahead(input: &Input, mut i: usize, place: u32) -> usize {
    use core::arch::x86_64::*;
    // As numbers of 64 bits spans are in order, and the end counts most.
    // SAFETY: eight spans at the end of the text follow the last one.
    unsafe {
        let p = input.spans.as_ptr().cast::<__m256i>();
        let limit = _mm256_set1_epi64x(((place as u64) << 32 | 0xFFFF_FFFF) as i64);
        let behind = |i: usize| _mm256_movemask_pd(_mm256_castsi256_pd(_mm256_cmpgt_epi64(_mm256_loadu_si256(p.byte_add(8 * i)), limit))) as u32;
        let most = i + 256;
        loop {
            let m = behind(i) | behind(i + 4) << 4;
            if m != 0 {
                return (i + m.trailing_zeros() as usize).min(input.n);
            }
            i += 8;
            if i >= most {
                return far(input, i, place);
            }
        }
    }
}
#[cold]
#[inline(never)]
fn far(input: &Input, i: usize, place: u32) -> usize {
    if i >= input.n {
        return input.n;
    }
    i + input.spans[i..input.n].partition_point(|s| s.start < place)
}

/// The comments between tokens `next - 1` and `next`.
fn gap(input: &Input, comments: &mut [Comment], next: usize) {
    let (before, end) = if next == 0 { (Eof, 0) } else { (input.kinds[next - 1], input.spans[next - 1].end) };
    let trailing = |c: &mut [Comment]| {
        for c in c {
            c.position = CommentPosition::Trailing;
            c.attached_to = end;
        }
    };
    let mut line_ended = comments[0].preceded_by_newline() || next == 0;
    let mut waiting = 0;
    for i in 0..comments.len() {
        let c = &comments[i];
        let mine = if c.is_line() {
            !line_ended && !stays(c) && !matches!(before, Eq | LParen | Colon)
        } else if c.followed_by_newline() {
            !line_ended && !stays(c)
        } else {
            continue;
        };
        line_ended = true;
        if mine {
            trailing(&mut comments[waiting..=i]);
            waiting = i + 1;
        }
    }
    let (kind, start) = (input.kinds[next], input.spans[next].start);
    let word = |i: usize| &input.text[input.spans[i].start as usize..input.spans[i].end as usize];
    let backwards = next > 0
        && (next == input.n
            || ends_expression(before)
                // `<a b/* */in>`: also the name of an attribute
                && (continues_expression(kind) || matches!(kind, Ident | IdentEscaped) && matches!(word(next), "in" | "instanceof"))
                && !(matches!(before, Ident | IdentEscaped) && is_reserved(word(next - 1))));
    for c in &mut comments[waiting..] {
        if !c.preceded_by_newline() && !stays(c) && backwards {
            c.position = CommentPosition::Trailing;
            c.attached_to = end;
        } else {
            c.position = CommentPosition::Leading;
            c.attached_to = start;
        }
    }
}
