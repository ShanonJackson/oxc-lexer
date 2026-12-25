//! Token classes, the columns of the automaton. Brackets come first, in pairs with the same effect on the depth.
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
    EOF = 0, NONE; SEMI = 1, SEMI;
    // The first ones are those of JavaScript, so that one shuffle tells their effect on the depth.
    RP = 2, CLOSE; RB = 3, CLOSE; RC = 4, CLOSE; TT = 5, TPL_TAIL; JE = 6, CLOSE; COLC = 7, COND_C; GTC = 8, CLOSE;
    LP = 9, GROUP; LB = 10, ARRAY; LC = 11, OBJECT; TH = 12, TPL_HEAD; JX = 13, JSX_ELEM; CASE = 14, CASE; QUES = 15, COND_Q;
    LPA = 16, ARROW_PARAMS; LBI = 17, ARRAY; LBM = 18, ARRAY; LBN = 19, ARRAY; LT = 20, TARGS; LTP = 21, TPARAMS; LTN = 22, TARGS;
    RTO = 23, ANNOT; ASOF = 24, TAS; BOUND = 25, TBOUND;
    DOT = 26, DOT; ID = 27, REF; IDC = 28, REF; IDA = 29, BIND; IDP = 30, REF; SN = 31, LIT; EQ = 32, ASSIGN; LIT = 33, LIT;
    THIS = 34, THIS; UNOP = 35, UNARY; FN = 36, FN_EXPR; ANDAND = 37, BIN; OROR = 38, BIN; EQL = 39, BIN; ADD = 40, BIN; NEW = 41, NEW;
    REL = 42, BIN; GT = 43, BIN; VAR = 44, VAR; IF = 45, IF; COLON = 46, PROP_COLON; QDOT = 47, QDOT; TPL = 48, LIT; NULLISH = 49, BIN;
    SPREAD = 50, SPREAD;
    RETURN = 51, RETURN; THROW = 52, THROW; ARROW = 53, ARROW; INCDEC = 54, POSTFIX; YIELD = 55, YIELD; BREAK = 56, BREAK;
    CONTINUE = 57, CONTINUE; ASYNC = 58, ASYNC; OF = 59, REF; FROM = 60, FROM;
    RET0 = 61, RETURN; INC0 = 62, PREFIX; YIELD0 = 63, YIELD; LBL = 64, LABEL;
    ASOP = 65, ASSIGN; MUL = 66, BIN; STAR = 67, STAR; DELETE = 68, UNARY; TYPEOF = 69, UNARY; VOID = 70, UNARY; INSTOF = 71, BIN;
    IN = 72, BIN; SHIFT = 73, BIN; BOR = 74, BIN; XOR = 75, BIN; BAND = 76, BIN; POW = 77, BIN; AWAIT = 78, AWAIT;
    PRIV = 79, NAME; SUPER = 80, SUPER; CLASS = 81, CLASS_EXPR; EXTENDS = 82, EXTENDS; STATIC = 83, STATIC;
    ELSE = 84, ELSE; FOR = 85, FOR; WHILE = 86, WHILE; WITH = 87, WITH; DO = 88, DO; DEBUGGER = 89, DEBUGGER; TRY = 90, TRY;
    CATCH = 91, CATCH; FINALLY = 92, FINALLY; SWITCH = 93, SWITCH; DEFAULT = 94, DEFAULT_CASE; IMPORT = 95, IMPORT;
    EXPORT = 96, EXPORT; REGEX = 97, LIT; ENUM = 98, ENUM; BAD = 99, NONE; LET = 100, VAR; CONST = 101, VAR;
    // Words that are names unless something stands behind them that says otherwise
    TYPE = 102, TYPE_DECL; TYPEB = 103, TYPE_ONLY; IFACE = 104, INTERFACE; NS = 105, NAMESPACE; DECL = 106, MOD; MOD = 107, MOD;
    READONLY = 108, MOD; IS = 110, TIS; ASSERTS = 111, TASSERTS; INFER = 112, TINFER; KEYOF = 113, TOP;
    IMPLS = 114, IMPLEMENTS;
    OPT = 115, OPT; BANG = 116, NONNULL; AT = 117, DECORATOR;
    JT = 118, JSX_TEXT; JCL = 119, JSX_CLOSE_LT; JSL = 120, JSX_SLASH; COMMA = 121, SEP; TM = 122, TPL_MID;
    NUM = 123, LIT;
}
/// A multiple of 8, so that a state fits a `u16` as its row's distance divided by 64.
pub const COLS: usize = 128;
pub const CLOSERS: std::ops::RangeInclusive<u8> = RP..=GTC;
pub const OPENERS: std::ops::RangeInclusive<u8> = LP..=BOUND;

/// How tightly a token holds to what stands before it: 0 closes its frame, 1 ends a statement, 2 is a comma, 3 is `?`
/// and `=`, 4 to 14 are operators, 15 is everything else. Types have their own operators at the same levels: they never
/// share a frame with those of expressions, only with a `=` behind them.
pub fn level(class: u8, role: u8) -> u8 {
    use roles::*;
    match class {
        // `a = class implements b, c {}` goes on.
        self::COMMA if role == HSEP => 14,
        self::RP..=self::GTC | self::EOF => 0,
        self::SEMI | self::TM => 1,
        self::COMMA => 2,
        _ => match role {
            FOR_IN | FOR_OF => 1,
            // Behind a type in a tuple; elsewhere nothing ends there.
            OPT => 3,
            COND_Q | ASSIGN | INIT | DEFAULT | FIELD | TDEFAULT | MAP_AS => 3,
            TEXTENDS | TCOND_Q => 4,
            TUNION => 6,
            TINTER => 8,
            TAS => 10,
            // A body ends the names in front of it.
            FNBODY | CLASS_BODY | IFACE_BODY => 14,
            BIN => match class {
                self::OROR | self::NULLISH => 4,
                self::ANDAND => 5,
                self::BOR => 6,
                self::XOR => 7,
                self::BAND => 8,
                self::EQL => 9,
                self::REL | self::GT | self::INSTOF | self::IN => 10,
                self::SHIFT => 11,
                self::ADD => 12,
                self::MUL | self::STAR => 13,
                self::POW => 14,
                _ => unreachable!(),
            },
            _ => 15,
        },
    }
}
/// The highest level that ends the right side of a token.
pub fn bound(class: u8, role: u8) -> u8 {
    use roles::*;
    if OPENERS.contains(&class) {
        return 0;
    }
    match role {
        BIN => level(class, role).min(13),
        TUNION | TINTER | TEXTENDS => level(class, role),
        ASSIGN | INIT | DEFAULT | FIELD | ARROW | COND_C | YIELD | YIELD_STAR | SPREAD | REST | SEP | DSEP | SEQ | PROP_COLON | TASSIGN | TDEFAULT => 2,
        ANNOT | TLEAD | TARROW | TNEW | TIS | TASSERTS | TCOND_C | TCONSTRAINT | MAP_IN => 3,
        SEMI | EMPTY | FOR_SEMI | TPL_MID | VAR | RETURN | THROW | BREAK | CONTINUE | DEBUGGER | IMPORT | EXPORT | EXPORT_DEFAULT | FOR_IN | FOR_OF
        | LABEL_COLON | CASE_COLON | TYPE_DECL | EXPORT_EQ | IMPORT_EQ => 1,
        TARROW_X | TNEW_X | TLEAD_X | TIS_X | TASSERTS_X | TCOND_C_X => 4,
        UNARY | PREFIX | AWAIT | TOP => 13,
        _ => 14,
    }
}

/// The class of a kind before its neighbours are looked at.
pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [BAD; 256];
    let mut i = KwAbstract as usize;
    while i <= KwUnknown as usize {
        t[i] = ID;
        i += 1;
    }
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = self::$c;)+)+ } }
    m! {
        Eof => EOF, Hashbang => SEMI, Ident | IdentEscaped | KwAs | KwAccessor | KwUsing => ID, KwOf => OF, KwFrom => FROM,
        String | StringCooked => SN, Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM,
        PrivateIdent | PrivateIdentEscaped => PRIV, RegExp => REGEX, KwNull | KwTrue | KwFalse => LIT, KwEnum => ENUM,
        TemplateNoSub | TemplateNoSubCooked => TPL, TemplateHead | TemplateHeadCooked => TH,
        TemplateMiddle | TemplateMiddleCooked => TM, TemplateTail | TemplateTailCooked => TT,
        LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB, RBracket => RB, Dot => DOT, Ellipsis => SPREAD,
        Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES, OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW,
        Lt | Le | Ge => REL, Gt => GT, KwInstanceof => INSTOF, KwIn => IN, Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL,
        Bang | Tilde => UNOP, KwTypeof => TYPEOF, KwVoid => VOID, KwDelete => DELETE, Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC,
        Star => STAR, StarStar => POW, Slash | Percent => MUL, Amp => BAND, AmpAmp => ANDAND, Pipe => BOR, PipePipe => OROR, Caret => XOR,
        LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwVar => VAR, KwLet => LET, KwConst => CONST, KwContinue => CONTINUE,
        KwDebugger => DEBUGGER, KwDefault => DEFAULT, KwDo => DO, KwElse => ELSE, KwExport => EXPORT, KwExtends => EXTENDS,
        KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwImport => IMPORT, KwNew => NEW, KwReturn => RETURN,
        KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE, KwWith => WITH,
        KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC, KwAwait => AWAIT, At => AT, JsxText => JT, JsxTagEnd => JE, JsxLt => JX,
    }
    t
};

/// Tokens in the grammar's spelling.
pub static SPELLED: &[(&str, u8)] = &[
    ("(", LP), (")", RP), ("[", LB), ("]", RB), ("{", LC), ("}", RC), (";", SEMI), (",", COMMA), (":", COLON), ("?", QUES), ("=", EQ),
    ("=>", ARROW), (".", DOT), ("?.", QDOT), ("...", SPREAD),
];
