//! Token classes, the columns of the automaton. Brackets come first, so that one shuffle turns a class into its
//! effect on the depth. The others stand next to those they are seen with: eight columns share a cache line.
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
    LP = 6, GROUP; LPA = 7, ARROW_PARAMS; LB = 8, ARRAY; LC = 9, OBJECT; TH = 10, TPL_HEAD; CASE = 11, CASE; QUES = 12, COND_Q;
    SEMI = 13, SEMI; TM = 14, TPL_MID; COMMA = 15, SEP;
    DOT = 16, DOT; ID = 17, REF; IDC = 18, REF; IDA = 19, BIND; IDP = 20, REF; SN = 21, LIT; EQ = 22, ASSIGN; LIT = 23, LIT;
    THIS = 24, THIS; UNOP = 25, UNARY; FN = 26, FN_EXPR; ANDAND = 27, BIN; OROR = 28, BIN; EQL = 29, BIN; ADD = 30, BIN; NEW = 31, NEW;
    REL = 32, BIN; VAR = 33, VAR; IF = 34, IF; COLON = 35, PROP_COLON; QDOT = 36, QDOT; TPL = 37, LIT; NULLISH = 38, BIN; SPREAD = 39, SPREAD;
    // Looked at one at a time: line breaks matter to these, or they are names in most places.
    RETURN = 40, RETURN; THROW = 41, THROW; ARROW = 42, ARROW; INCDEC = 43, POSTFIX; YIELD = 44, YIELD; BREAK = 45, BREAK;
    CONTINUE = 46, CONTINUE; ASYNC = 47, ASYNC; OF = 48, REF; FROM = 49, FROM;
    RET0 = 50, RETURN; INC0 = 51, PREFIX; YIELD0 = 52, YIELD; LBL = 53, LABEL;
    ASOP = 54, ASSIGN; MUL = 55, BIN; STAR = 56, STAR; KWOP = 57, UNARY; INSTOF = 58, BIN; IN = 59, BIN; SHIFT = 60, BIN; BOR = 61, BIN;
    XOR = 62, BIN; BAND = 63, BIN; POW = 64, BIN; AWAIT = 65, AWAIT;
    PRIV = 66, NAME; SUPER = 67, SUPER; CLASS = 68, CLASS_EXPR; EXTENDS = 69, EXTENDS; STATIC = 70, STATIC;
    ELSE = 71, ELSE; FOR = 72, FOR; WHILE = 73, WHILE; WITH = 74, WITH; DO = 75, DO; DEBUGGER = 76, DEBUGGER; TRY = 77, TRY;
    CATCH = 78, CATCH; FINALLY = 79, FINALLY; SWITCH = 80, SWITCH; DEFAULT = 81, DEFAULT_CASE; IMPORT = 82, IMPORT;
    EXPORT = 83, EXPORT; REGEX = 84, LIT; ENUM = 85, ERROR; BAD = 86, ERROR;
    LET = 87, VAR; CONST = 88, VAR;
}
/// A multiple of 8, so that a state fits a `u16` as its row's distance divided by 64.
pub const COLS: usize = 96;

/// How tightly a token holds to what stands before it: 0 closes its frame, 1 ends a statement, 2 is a comma, 3 to 14
/// are operators, 15 is everything else.
pub fn level(class: u8, role: u8) -> u8 {
    match class {
        RP..=COLC | EOF => 0,
        SEMI | TM => 1,
        COMMA => 2,
        QUES => 3,
        _ if role == roles::FOR_IN || role == roles::FOR_OF => 1,
        _ if role != roles::BIN => 15,
        OROR | NULLISH => 4,
        ANDAND => 5,
        BOR => 6,
        XOR => 7,
        BAND => 8,
        EQL => 9,
        REL | INSTOF | IN => 10,
        SHIFT => 11,
        ADD => 12,
        MUL | STAR => 13,
        POW => 14,
        _ => unreachable!(),
    }
}
/// The highest level that ends the right side of a token.
pub fn bound(class: u8, role: u8) -> u8 {
    use roles::*;
    match class {
        LP..=QUES => 0,
        POW => 13,
        _ if role == BIN => level(class, role),
        _ => match role {
            ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C | YIELD | YIELD_STAR | SPREAD | REST | roles::SEP | DSEP | SEQ | PROP_COLON => 2,
            roles::SEMI | EMPTY | FOR_SEMI | TPL_MID | roles::VAR | roles::RETURN | roles::THROW | roles::BREAK | roles::CONTINUE
            | roles::DEBUGGER | roles::IMPORT | roles::EXPORT | EXPORT_DEFAULT | FOR_IN | FOR_OF | LABEL_COLON | CASE_COLON => 1,
            _ => 14,
        },
    }
}

/// The class of a kind before its neighbours are looked at.
pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [BAD; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = self::$c;)+)+ } }
    m! {
        Eof => EOF, Hashbang => SEMI, Ident | IdentEscaped | KwAs | KwAccessor | KwUsing => ID, KwOf => OF, KwFrom => FROM,
        String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex => SN,
        PrivateIdent | PrivateIdentEscaped => PRIV, RegExp => REGEX, KwNull | KwTrue | KwFalse => LIT, KwEnum => ENUM,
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
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwVar => VAR, KwLet => LET, KwConst => CONST, KwContinue => CONTINUE,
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
