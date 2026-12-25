#![allow(non_upper_case_globals)]
use oxc_lexer::TokenKind as K;
macro_rules! k { ($($n:ident)+) => { $(pub const $n: u8 = K::$n as u8;)+ }; }
k! { Eof Hashbang Ident PrivateIdent Number BigInt String RegExp TemplateNoSub TemplateHead TemplateMiddle TemplateTail
 StringCooked IdentEscaped PrivateIdentEscaped TemplateNoSubCooked TemplateHeadCooked TemplateMiddleCooked
 TemplateTailCooked Decimal Float Binary Octal Hex JsxText JsxTagEnd JsxLt LBrace RBrace LParen RParen LBracket RBracket
 Dot Ellipsis Semi Comma Colon Question OptionalChain Nullish NullishEq Arrow Lt Le Gt Ge Eq EqEq EqEqEq Bang
 BangEq BangEqEq Plus PlusPlus PlusEq Minus MinusMinus MinusEq Star StarStar StarEq StarStarEq Slash SlashEq
 Percent PercentEq Amp AmpAmp AmpEq AmpAmpEq Pipe PipePipe PipeEq PipePipeEq Caret CaretEq Tilde LShift LShiftEq
 RShift RShiftEq URShift URShiftEq At KwBreak KwCase KwCatch KwClass KwConst KwContinue KwDebugger KwDefault
 KwDelete KwDo KwElse KwEnum KwExport KwExtends KwFalse KwFinally KwFor KwFunction KwIf KwImport KwIn KwInstanceof
 KwNew KwNull KwReturn KwSuper KwSwitch KwThis KwThrow KwTrue KwTry KwTypeof KwVar KwVoid KwWhile KwWith KwYield
 KwLet KwStatic KwAsync KwAwait KwOf KwFrom KwAs KwAccessor KwUsing Invalid
 KwAbstract KwAny KwAsserts KwBigInt KwBoolean KwDeclare KwGlobal KwImplements KwInfer KwInterface KwIntrinsic KwIs KwKeyof
 KwModule KwNamespace KwNever KwNumber KwObject KwOut KwOverride KwPackage KwPrivate KwProtected KwPublic KwReadonly KwRequire
 KwSatisfies KwString KwSymbol KwType KwUndefined KwUnique KwUnknown }

const fn table<const N: usize>(on: [u8; N]) -> [bool; 256] {
    let mut t = [false; 256];
    let mut i = 0;
    while i < N {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
}
/// Kinds that can stand as an identifier.
pub static IDENT: [bool; 256] = {
    let mut t = table([Ident, IdentEscaped, KwLet, KwStatic, KwAsync, KwAwait, KwOf, KwFrom, KwAs, KwYield, KwUsing]);
    let mut i = KwAbstract as usize;
    while i <= KwUnknown as usize {
        t[i] = true;
        i += 1;
    }
    t[KwAccessor as usize] = true;
    t
};
/// Kinds a type can begin with.
pub static TYPE_START: [bool; 256] = {
    let mut t = table([
        KwVoid, KwConst, KwNull, KwTrue, KwFalse, KwThis, KwTypeof, KwNew, KwImport, LBrace, LBracket, LParen,
        Lt, Pipe, Amp, Minus, String, StringCooked, Number, BigInt, Decimal, Float, Binary, Octal, Hex,
        TemplateNoSub, TemplateNoSubCooked, TemplateHead, TemplateHeadCooked,
    ]);
    let mut i = 0;
    while i < 256 {
        t[i] |= IDENT[i];
        i += 1;
    }
    t
};
/// Whether no name of a variable, a namespace or a type can be spelled like this. The lexer calls every word behind a dot a name.
pub fn reserved(text: &[u8]) -> bool {
    const WORDS: [&str; 36] = [
        "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export", "extends", "false",
        "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true", "try",
        "typeof", "var", "void", "while", "with",
    ];
    WORDS.iter().any(|w| w.as_bytes() == text)
}
/// How TypeScript tells `a as b ? c : d` from a type `b?`: whether what stands behind the `?` at `i - 1` may be a type.
pub fn starts_type(kinds: &[u8], mut i: usize) -> bool {
    while kinds[i] == LParen {
        i += 1;
        if matches!(kinds[i], RParen | At | PrivateIdent | PrivateIdentEscaped) {
            return true;
        }
    }
    match kinds[i] {
        Star | Question | Bang | Ellipsis | JsxLt | KwFunction => true,
        KwConst => false,
        Minus => matches!(kinds[i + 1], Number | BigInt | Decimal | Float | Binary | Octal | Hex),
        k => TYPE_START[k as usize],
    }
}
pub const STRINGS: [u8; 9] = [String, StringCooked, Number, BigInt, Decimal, Float, Binary, Octal, Hex];
/// Kinds that end an operand.
pub static OPERAND: [bool; 256] = {
    let mut t = table([
        PrivateIdent, PrivateIdentEscaped, RegExp, TemplateNoSub, TemplateNoSubCooked, TemplateTail, TemplateTailCooked,
        RParen, RBracket, RBrace, KwThis, KwSuper, KwNull, KwTrue, KwFalse, PlusPlus, MinusMinus, Bang, JsxTagEnd,
    ]);
    let mut i = 0;
    while i < 256 {
        t[i] |= IDENT[i];
        i += 1;
    }
    t[KwAwait as usize] = false;
    t[KwYield as usize] = false;
    i = 0;
    while i < STRINGS.len() {
        t[STRINGS[i] as usize] = true;
        i += 1;
    }
    t
};

/// Words that are a type by themselves and take no arguments.
pub static WORD_TYPE: [bool; 256] = table([KwAny, KwUnknown, KwNumber, KwObject, KwBoolean, KwString, KwSymbol, KwNever, KwUndefined, KwBigInt, KwVoid]);

/// Words that stand in front of members and parameters.
pub fn modifier(x: u8) -> bool {
    matches!(x, KwPublic | KwPrivate | KwProtected | KwReadonly | KwOverride | KwAbstract | KwDeclare | KwAccessor | KwStatic)
}
