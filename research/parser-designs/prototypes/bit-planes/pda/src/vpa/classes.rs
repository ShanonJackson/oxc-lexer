//! Token classes. The value of a class is also the level at which it ends a right side: everything up to `COMMA`
//! ends an assignment expression, `OROR..=POW` ascend by precedence, larger values end nothing. Closers are the
//! smallest non-zero values. One lane therefore serves the automaton, the operators and the readers of the tree.
//! `EQ..=CASE` can stand in front of an operand inside an expression, `CASE..=TH` open brackets, names differ by what
//! follows them, and `OF..=YIELD` need a look at their neighbours.
use crate::kinds as k;
use crate::roles;

macro_rules! classes {
    ($($n:ident = $v:expr, $r:ident;)+) => {
        $(pub const $n: u8 = $v;)+
        /// Name, value and the role a class has when the grammar gives none.
        pub static CLASSES: &[(&str, u8, u8)] = &[$((stringify!($n), $v, roles::$r)),+];
    };
}
classes! {
    EOF = 0, NONE; RP = 1, CLOSE; RB = 2, CLOSE; RC = 3, CLOSE; TT = 4, TPL_TAIL; COLC = 5, COND_C; SEMI = 6, SEMI;
    TM = 7, TPL_MID; COMMA = 8, SEP; EQ = 9, ASSIGN; ASOP = 10, ASSIGN; ARROW = 11, ARROW; QUES = 12, COND_Q; OROR = 13, BIN;
    NULLISH = 14, BIN; ANDAND = 15, BIN; BOR = 16, BIN; XOR = 17, BIN; BAND = 18, BIN; EQL = 19, BIN; REL = 20, BIN;
    INSTOF = 21, BIN; IN = 22, BIN; SHIFT = 23, BIN; ADD = 24, BIN; STAR = 25, STAR; MUL = 26, BIN; POW = 27, BIN;
    UNOP = 28, UNARY; KWOP = 29, UNARY; DOT = 30, DOT; QDOT = 31, QDOT; INCDEC = 32, POSTFIX; INC0 = 33, PREFIX;
    NEW = 34, NEW; AWAIT = 35, AWAIT; CASE = 36, CASE; LP = 37, GROUP; LPA = 38, ARROW_PARAMS; LB = 39, ARRAY;
    LC = 40, OBJECT; TH = 41, TPL_HEAD; ID = 42, REF; IDC = 43, REF; IDA = 44, BIND; KWC = 45, KEY; IDP = 46, REF;
    OF = 47, REF; FROM = 48, REF; THROW = 49, THROW; ASYNC = 50, ASYNC; STATIC = 51, STATIC; IMPORT = 52, IMPORT;
    YIELD = 53, YIELD; LBL = 54, LABEL; SN = 55, LIT; LIT = 56, LIT; TPL = 57, LIT; THIS = 58, THIS; SUPER = 59, SUPER;
    PRIV = 60, NAME; COLON = 61, PROP_COLON; SPREAD = 62, SPREAD; YIELD0 = 63, YIELD; FN = 64, FN_EXPR;
    CLASS = 65, CLASS_EXPR; EXTENDS = 66, EXTENDS; VAR = 67, VAR; IF = 68, IF; ELSE = 69, ELSE; FOR = 70, FOR;
    WHILE = 71, WHILE; WITH = 72, WITH; DO = 73, DO; RETURN = 74, RETURN; RET0 = 75, RETURN; BREAK = 76, BREAK;
    CONTINUE = 77, CONTINUE; DEBUGGER = 78, DEBUGGER; TRY = 79, TRY; CATCH = 80, CATCH; FINALLY = 81, FINALLY;
    SWITCH = 82, SWITCH; DEFAULT = 83, DEFAULT_CASE; IMPC = 84, IMPORT_CALL; IMPM = 85, META; EXPORT = 86, EXPORT;
    BAD = 87, ERROR;
}
pub const COLS: usize = 88;

/// The class of a kind before its neighbours are looked at.
pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [BAD; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = self::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwAs | KwAccessor | KwUsing => ID, KwOf => OF, KwFrom => FROM,
        String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex => SN,
        PrivateIdent | PrivateIdentEscaped => PRIV, RegExp | KwNull | KwTrue | KwFalse => LIT,
        TemplateNoSub | TemplateNoSubCooked => TPL, TemplateHead | TemplateHeadCooked => TH,
        TemplateMiddle | TemplateMiddleCooked => TM, TemplateTail | TemplateTailCooked => TT,
        LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB, RBracket => RB, Dot => DOT, Ellipsis => SPREAD,
        Semi => SEMI, Comma => COMMA, Colon => COLC, Question => QUES, OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW,
        Lt | Le | Gt | Ge => REL, KwInstanceof => INSTOF, KwIn => IN, Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL,
        Bang | Tilde => UNOP, KwTypeof | KwVoid | KwDelete => KWOP, Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star => STAR,
        StarStar => POW, Slash | Percent => MUL, Amp => BAND, AmpAmp => ANDAND, Pipe => BOR, PipePipe => OROR, Caret => XOR,
        LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwConst | KwVar | KwLet => VAR, KwContinue => CONTINUE,
        KwDebugger => DEBUGGER, KwDefault => DEFAULT, KwDo => DO, KwElse => ELSE, KwExport => EXPORT, KwExtends => EXTENDS,
        KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwImport => IMPORT, KwNew => NEW, KwReturn => RETURN,
        KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE, KwWith => WITH,
        KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC, KwAwait => AWAIT,
    }
    t
};

/// Tokens in the grammar's spelling.
pub static SPELLED: &[(&str, u8)] = &[
    ("(", LP), (")", RP), ("[", LB), ("]", RB), ("{", LC), ("}", RC), (";", SEMI), (",", COMMA), (":", COLON), ("?", QUES), ("=", EQ),
    ("=>", ARROW), (".", DOT), ("?.", QDOT), ("...", SPREAD),
];
