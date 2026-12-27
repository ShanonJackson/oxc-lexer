//! What the automaton reads. The columns of its table are the lexer's kinds themselves, so that most tokens need no
//! translation; a token whose meaning depends on its neighbours gets one of the numbers the lexer leaves free. The
//! grammar is written over classes, which are sets of columns.
use crate::kinds as k;
use crate::roles;

/// Columns that are no kinds. Refined tokens differ from their kind in few bits.
pub mod col {
    pub const COLON: u8 = 11;
    pub const IDC: u8 = 12;
    pub const LPA: u8 = 13;
    pub const IDP: u8 = 14;
    pub const IDA: u8 = 15;
    pub const YIELD0: u8 = 28;
    pub const LBL: u8 = 29;
    pub const IDAS: u8 = 30;
    pub const HASHBANG: u8 = 31;
    pub const RET0: u8 = 90;
    /// `++` and `--` behind a line break.
    pub const INC0: u8 = 91;
    pub const THROW0: u8 = 92;
    pub const DEC0: u8 = 94;
}
/// Columns per state, a multiple of 8 and an odd number of cache lines. Only 128 are used.
pub const COLUMNS: usize = 136;
pub const LAST: u8 = COLUMNS as u8 - 1;
const _: () = assert!(COLUMNS.is_multiple_of(8) && (COLUMNS / 8) % 2 == 1);

/// The column of a kind: below 128 its number, variants with what they are a variant of; keywords go to 96 and up and,
/// from `var` on, to 16 and up; `case` and `break` change places, so that the low four bits tell openers from closers.
pub const fn code(kind: u8) -> u8 {
    match kind {
        k::StringCooked => k::String,
        k::IdentEscaped => k::Ident,
        k::PrivateIdentEscaped => k::PrivateIdent,
        k::TemplateNoSubCooked..=k::TemplateTailCooked => kind - k::TemplateNoSubCooked + k::TemplateNoSub,
        k::Decimal..=k::Hex => k::Number,
        k::KwBreak => 97,
        k::KwCase => 96,
        130..=159 => kind - 32,
        160..=171 => kind - 144,
        _ => kind,
    }
}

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
    SEMI = 13, SEMI; TM = 14, TPL_MID; COMMA = 15, SEP; DOT = 16, DOT; ID = 17, REF; IDC = 18, REF; IDA = 19, BIND; IDP = 20, REF;
    STR = 21, LIT; EQ = 22, ASSIGN; LIT = 23, LIT; THIS = 24, THIS; UNOP = 25, UNARY; FN = 26, FN_EXPR; ANDAND = 27, BIN;
    OROR = 28, BIN; EQL = 29, BIN; ADD = 30, BIN; NEW = 31, NEW; REL = 32, BIN; VAR = 33, VAR; IF = 34, IF; COLON = 35, PROP_COLON;
    QDOT = 36, QDOT; TPL = 37, LIT; NULLISH = 38, BIN; SPREAD = 39, SPREAD; RETURN = 40, RETURN; THROW = 41, THROW;
    ARROW = 42, ARROW; INCDEC = 43, POSTFIX; YIELD = 44, YIELD; BREAK = 45, BREAK; CONTINUE = 46, CONTINUE; ASYNC = 47, ASYNC;
    OF = 48, REF; FROM = 49, FROM; AS = 50, AS; RET0 = 51, RETURN; INC0 = 52, PREFIX; YIELD0 = 53, YIELD; LBL = 54, LABEL;
    ASOP = 55, ASSIGN; MUL = 56, BIN; STAR = 57, STAR; KWOP = 58, UNARY; INSTOF = 59, BIN; IN = 60, BIN; SHIFT = 61, BIN;
    BOR = 62, BIN; XOR = 63, BIN; BAND = 64, BIN; POW = 65, BIN; AWAIT = 66, AWAIT; PRIV = 67, NAME; SUPER = 68, SUPER;
    CLASS = 69, CLASS_EXPR; EXTENDS = 70, EXTENDS; STATIC = 71, STATIC; ELSE = 72, ELSE; FOR = 73, FOR; WHILE = 74, WHILE;
    WITH = 75, WITH; DO = 76, DO; DEBUGGER = 77, DEBUGGER; TRY = 78, TRY; CATCH = 79, CATCH; FINALLY = 80, FINALLY;
    SWITCH = 81, SWITCH; DEFAULT = 82, DEFAULT_CASE; IMPORT = 83, IMPORT; EXPORT = 84, EXPORT; REGEX = 85, LIT; KWN = 86, NAME;
    CWC = 87, REF; THROW0 = 88, THROW; HASHBANG = 89, HASHBANG; NUM = 90, LIT; IDAS = 91, IMPORTED; LEX = 92, VAR; BAD = 93, ERROR;
}
pub const COLS: usize = 94;
pub fn opens(class: u8) -> bool {
    (LP..=QUES).contains(&class)
}
pub fn closes(class: u8) -> bool {
    (RP..=COLC).contains(&class)
}

/// The class of a kind.
const BY_KIND: [u8; 256] = {
    use k::*;
    let mut t = [BAD; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = self::$c;)+)+ } }
    m! {
        Eof => EOF, Hashbang => HASHBANG, Ident | IdentEscaped | KwAccessor | KwUsing => ID, KwOf => OF, KwFrom => FROM, KwAs => AS,
        String | StringCooked => STR, Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM,
        PrivateIdent | PrivateIdentEscaped => PRIV, RegExp => REGEX, KwNull | KwTrue | KwFalse => LIT, KwEnum => KWN,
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
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwVar => VAR, KwConst | KwLet => LEX, KwContinue => CONTINUE,
        KwDebugger => DEBUGGER, KwDefault => DEFAULT, KwDo => DO, KwElse => ELSE, KwExport => EXPORT, KwExtends => EXTENDS,
        KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwImport => IMPORT, KwNew => NEW, KwReturn => RETURN,
        KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE, KwWith => WITH,
        KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC, KwAwait => AWAIT,
    }
    t
};
/// The class of a column.
pub static CLASS_OF: [u8; 256] = {
    let mut t = [BAD; 256];
    let mut x = 0;
    while x <= k::KwAs {
        if !(x > 10 && x < 16 || x > 27 && x < 32 || x > 88 && x < 128) {
            let old = t[code(x) as usize];
            assert!(old == BAD || old == BY_KIND[x as usize]);
            t[code(x) as usize] = BY_KIND[x as usize];
        }
        x += 1;
    }
    macro_rules! c { ($($n:ident)+) => { $(t[col::$n as usize] = self::$n;)+ } }
    c! { IDC IDA IDP COLON LPA RET0 YIELD0 THROW0 INC0 LBL IDAS HASHBANG }
    t[col::DEC0 as usize] = INC0;
    t
};

/// How tightly a token holds to what stands before it: 0 closes its frame, 1 ends a statement, 2 is a comma, 3 to 14
/// are operators, 15 is everything else.
pub fn level(class: u8, role: u8) -> u8 {
    match class {
        RP..=COLC | EOF => 0,
        SEMI | HASHBANG | TM => 1,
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

/// Tokens in the grammar's spelling.
pub static SPELLED: &[(&str, u8)] = &[
    ("(", LP), (")", RP), ("[", LB), ("]", RB), ("{", LC), ("}", RC), (";", SEMI), (",", COMMA), (":", COLON), ("?", QUES), ("=", EQ),
    ("=>", ARROW), (".", DOT), ("?.", QDOT), ("...", SPREAD),
];
