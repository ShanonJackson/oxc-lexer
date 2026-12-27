#![allow(non_upper_case_globals)]
use oxc_lexer::TokenKind as K;
macro_rules! k { ($($n:ident)+) => {
    $(pub const $n: u8 = K::$n as u8;)+
    pub static KIND_NAMES: &[(&str, u8)] = &[$((stringify!($n), $n)),+];
}; }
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
