//! Values of names and literals.
//!
//! The lexer keeps values in token order, without an index by token. [`Values`] counts its way forward
//! from the last token asked for, so asking in token order costs O(n / 32) for the whole file.
//! Nothing here is needed for the plain cases, a name or string without escapes: see [`Values::name`].
use crate::kinds as k;
use super::view::Ast;
use oxc_lexer::Tokens;
use std::borrow::Cow;

#[derive(Clone, Copy, Default)]
struct Cursor {
    token: usize,
    count: usize,
}
impl Cursor {
    /// How many tokens of the class lie in front of token `i`.
    #[inline(always)]
    fn seek(&mut self, kinds: &[u8], i: usize, class: impl Fn(u8) -> bool) -> usize {
        if i < self.token {
            *self = Self::default();
        }
        self.count += kinds[self.token..i].iter().map(|&x| class(x) as usize).sum::<usize>();
        self.token = i;
        self.count
    }
}

pub struct Values<'t> {
    kinds: &'t [u8],
    tokens: &'t Tokens,
    strings: Cursor,
    numbers: Cursor,
    bigints: Cursor,
    atoms: Cursor,
}
impl<'t> Values<'t> {
    pub fn new(a: &Ast<'t>, tokens: &'t Tokens) -> Self {
        let c = Cursor::default();
        Self { kinds: a.kinds, tokens, strings: c, numbers: c, bigints: c, atoms: c }
    }
    fn bytes(&self, s: u32, e: u32) -> &'t [u8] {
        &self.tokens.cooked_bytes()[s as usize..e as usize]
    }
    /// Value of the string token `i`; WTF-8 if it contains lone surrogates.
    #[cold]
    #[inline(never)]
    pub fn string(&mut self, i: usize) -> &'t [u8] {
        let s = &self.tokens.strings()[self.strings.seek(self.kinds, i, |x| x == k::String)];
        self.bytes(s.start(), s.end())
    }
    #[cold]
    #[inline(never)]
    pub fn number(&mut self, i: usize) -> f64 {
        self.tokens.numbers()[self.numbers.seek(self.kinds, i, |x| x == k::Number || (k::Decimal..=k::Hex).contains(&x))]
    }
    /// Decimal digits of the bigint token `i`.
    #[cold]
    #[inline(never)]
    pub fn bigint(&mut self, i: usize) -> &'t [u8] {
        let s = &self.tokens.bigints()[self.bigints.seek(self.kinds, i, |x| x == k::BigInt)];
        self.bytes(s.start(), s.end())
    }
    /// The name an identifier with escapes stands for.
    #[cold]
    #[inline(never)]
    pub fn atom(&mut self, i: usize) -> &'t [u8] {
        let s = &self.tokens.atoms()[self.atoms.seek(self.kinds, i, |x| x == k::IdentEscaped || x == k::PrivateIdentEscaped)];
        self.bytes(s.start(), s.end())
    }

    /// The property name that token `i`, a name or literal, stands for: `a`, `"a"`, `0x10` as `16`.
    #[inline(always)]
    pub fn name(&mut self, a: &Ast<'t>, i: usize) -> Cow<'t, [u8]> {
        let s = a.spans[i];
        let text = &a.src[s.start as usize..s.end as usize];
        match a.kinds[i] {
            k::String => {
                let inner = &text[1..text.len() - 1];
                Cow::Borrowed(if inner.contains(&b'\\') { self.string(i) } else { inner })
            }
            k::Number | k::Decimal | k::Float | k::Binary | k::Octal | k::Hex => {
                // Most numbers are written the way JavaScript prints them.
                if text.len() < 16 && text.iter().all(u8::is_ascii_digit) && (text[0] != b'0' || text.len() == 1) {
                    Cow::Borrowed(text)
                } else {
                    self.odd_number(i)
                }
            }
            k::BigInt => Cow::Borrowed(self.bigint(i)),
            k::IdentEscaped | k::PrivateIdentEscaped => Cow::Borrowed(self.atom(i)),
            k::TemplateNoSub => Cow::Owned(text[1..text.len() - 1].to_vec()),
            _ => Cow::Borrowed(text),
        }
    }
    #[cold]
    #[inline(never)]
    fn odd_number(&mut self, i: usize) -> Cow<'t, [u8]> {
        use oxc_syntax::number::ToJsString;
        Cow::Owned(self.number(i).to_js_string().into_bytes())
    }
}
