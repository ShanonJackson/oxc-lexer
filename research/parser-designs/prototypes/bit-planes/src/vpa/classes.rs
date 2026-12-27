//! Token classes. The value of a class is also the level at which it ends a right side: everything up to `COMMA`
//! ends an assignment expression, `OROR..=POW` ascend by precedence, larger values end nothing. Closers are the
//! smallest non-zero values. One lane therefore serves the automaton, the operators and the readers of the tree.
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
    EOF = 0, NONE;
    RP = 1, CLOSE; RB = 2, CLOSE; RC = 3, CLOSE; TT = 4, TPL_TAIL; COLC = 5, COND_C;
    SEMI = 6, SEMI; TM = 7, TPL_MID; COMMA = 8, SEP; EQ = 9, ASSIGN; ASOP = 10, ASSIGN; ARROW = 11, ARROW; QUES = 12, COND_Q;
    OROR = 13, BIN; NULLISH = 14, BIN; ANDAND = 15, BIN; BOR = 16, BIN; XOR = 17, BIN; BAND = 18, BIN; EQL = 19, BIN;
    REL = 20, BIN; IN = 21, BIN; SHIFT = 22, BIN; ADD = 23, BIN; STAR = 24, STAR; MUL = 25, BIN; POW = 26, BIN;
    UNOP = 27, UNARY;
    LP = 28, GROUP; LPA = 29, ARROW_PARAMS; LB = 30, ARRAY; LC = 31, OBJECT; TH = 32, TPL_HEAD; CASE = 33, CASE;
    ID = 34, REF; IDC = 35, REF; IDA = 36, BIND; IDP = 37, REF; OF = 38, REF; SN = 39, LIT;
    LIT = 40, LIT; TPL = 41, LIT; THIS = 42, THIS; SUPER = 43, SUPER; PRIV = 44, NAME; DOT = 45, DOT; QDOT = 46, QDOT;
    COLON = 47, PROP_COLON; SPREAD = 48, SPREAD; INCDEC = 49, POSTFIX; NEW = 50, NEW; AWAIT = 51, AWAIT; YIELD = 52, YIELD;
    FN = 53, FN_EXPR; CLASS = 54, CLASS_EXPR; EXTENDS = 55, EXTENDS; ASYNC = 56, ASYNC; STATIC = 57, STATIC; VAR = 58, VAR;
    IF = 59, IF; ELSE = 60, ELSE; FOR = 61, FOR; WHILE = 62, WHILE; WITH = 63, WITH; DO = 64, DO; RETURN = 65, RETURN;
    THROW = 66, THROW; BREAK = 67, BREAK; CONTINUE = 68, CONTINUE; DEBUGGER = 69, DEBUGGER; TRY = 70, TRY; CATCH = 71, CATCH;
    FINALLY = 72, FINALLY; SWITCH = 73, SWITCH; DEFAULT = 74, DEFAULT_CASE; IMPORT = 75, IMPORT; IMPC = 76, IMPORT_CALL;
    IMPM = 77, META; EXPORT = 78, EXPORT; BAD = 79, ERROR;
}
pub const COLS: usize = 80;

/// The class of a kind before its neighbours are looked at.
pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [BAD; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = self::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwFrom | KwAs | KwAccessor | KwUsing => ID, KwOf => OF,
        String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex => SN,
        PrivateIdent | PrivateIdentEscaped => PRIV, RegExp | KwNull | KwTrue | KwFalse => LIT,
        TemplateNoSub | TemplateNoSubCooked => TPL, TemplateHead | TemplateHeadCooked => TH,
        TemplateMiddle | TemplateMiddleCooked => TM, TemplateTail | TemplateTailCooked => TT,
        LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB, RBracket => RB, Dot => DOT, Ellipsis => SPREAD,
        Semi => SEMI, Comma => COMMA, Colon => COLC, Question => QUES, OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW,
        Lt | Le | Gt | Ge | KwInstanceof => REL, KwIn => IN, Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL,
        Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP, Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star => STAR,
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
