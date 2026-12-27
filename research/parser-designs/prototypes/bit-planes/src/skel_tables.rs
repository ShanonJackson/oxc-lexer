//! Classes, states and lookup tables of the skeleton parser.
use crate::kinds as k;
use crate::roles::*;

macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }

/// Token classes. The order carries meaning: everything up to `COMMA` ends an assignment
/// expression, and `EQ..=POW` ascend by precedence, so "binds no tighter than" is one byte compare.
pub mod cls {
    consts! {
        EOF = 0, RP = 1, RB = 2, RC = 3, TT = 4, SEMI = 5, COLON = 6, TM = 7, COMMA = 8, EQ = 9, ASOP = 10, ARROW = 11, QUES = 12,
        OROR = 13, NULLISH = 14, ANDAND = 15, BOR = 16, XOR = 17, BAND = 18, EQL = 19, REL = 20, IN = 21, SHIFT = 22, ADD = 23,
        STAR = 24, MUL = 25, POW = 26, SPREAD = 27, UNOP = 28,
        LP = 32, LB = 33, LC = 34, TH = 35, CASE = 36, FN = 37, FNG = 38, DO = 39, YIELD = 40, AWAIT = 41, ASYNC = 42, STATIC = 43,
        IMPORT = 44, EXPORT = 45,
        ID = 48, STR = 49, NUM = 50, PRIV = 51, LIT = 52, THIS = 53, SUPER = 54, TPL = 55, DOT = 56, QDOT = 57, INCDEC = 58,
        VAR = 64, IF = 65, ELSE = 66, FOR = 67, WHILE = 68, RETURN = 69, THROW = 70, BREAK = 71, CONTINUE = 72, TRY = 73, CATCH = 74,
        FINALLY = 75, SWITCH = 76, DEFAULT = 77, WITH = 78, DEBUGGER = 79, NEW = 80, CLASS = 81, EXTENDS = 82, ERR = 95,
    }
}

/// What the parser may assume after a token, as the token to its right sees it.
pub mod st {
    consts! {
        OPEN = 0, COMMA = 1, SEMI = 2, STMT = 3, EXPR = 4, COLON = 5, ARROW = 6, VALUE = 7,
        // A name whose left neighbour ends something (`N1`) or starts a list or statement (`N2`):
        // in objects and classes that makes it a key.
        N1 = 8, N2 = 9, NSTAR = 10, DOT = 11, FND = 12, FNE = 13, CLASSKW = 14, CLSNAME = 15, HEADKW = 16, SWKW = 17,
        FORKW = 18, CATCH = 19, VAR = 20, ASYNC = 21, STATIC = 22, IMPORT = 23, EXPORT = 24, KEYEND = 25, BODYD = 26, BODYE = 27,
        BODYM = 28, SWBODY = 29, BINDEND = 30, SPREAD = 31, EXPDEF = 32, INCDEC = 33, BIN = 34, STAR = 35, BRK = 36, DWEND = 37,
        DWKW = 38, NEW = 39, EXTENDS = 40, FNX = 41, MSTAR = 42, YIELD = 43, MEMBER = 44, ARROWEND = 45, TGTHEAD = 46, ERR = 63,
    }
}

/// Frame contexts.
pub mod cx {
    consts! {
        STMT = 1, SWITCH = 2, CLASS = 3, OBJECT = 4, OBJBIND = 5, OBJTGT = 6, LIST = 7, ARRTGT = 8, PARAMS = 9, GROUP = 10,
        FORHEAD = 11, SPECS = 12, COND = 13,
    }
}

/// Results of the opener table.
pub mod op {
    consts! {
        ERR = 0, GROUP = 1, CALL = 2, PARAMS_D = 3, PARAMS_E = 4, PARAMS_M = 5, ARROWP = 6, HEAD = 7, SWHEAD = 8, FORHEAD = 9,
        CATCHH = 10, DWHEAD = 11, ARRAY = 12, INDEX = 13, COMPUTED = 14, ARRBIND = 15, ARRTGT = 16, OBJECT = 17, OBJBIND = 18,
        OBJTGT = 19, BLOCK = 20, FNB_D = 21, FNB_E = 22, FNB_M = 23, FNB_A = 24, CLASS_D = 25, CLASS_E = 26, SWBODY = 27,
        STATICB = 28, TPL = 29, TAG = 30, ISPECS = 31, ESPECS = 32, ATTRS = 33, CONDQ = 34, CASE = 35, FND = 36, FNE = 37,
        // From here on the loop leaves the straight path.
        RARE = 48, R_CLASS = 48, R_COMMA = 49, R_NSTAR = 50, R_STAR = 51, R_KW = 52, R_TGT_ARR = 53, R_TGT_OBJ = 54, R_FORHEAD = 55, R_KWNAME = 56, R_GETSET = 57,
    }
}

pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [cls::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = cls::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwAccessor | KwUsing => ID, String | StringCooked => STR,
        Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM, PrivateIdent | PrivateIdentEscaped => PRIV,
        RegExp | KwNull | KwTrue | KwFalse => LIT, TemplateNoSub | TemplateNoSubCooked => TPL,
        TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof => REL, KwIn => IN, Eq => EQ,
        EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP, Plus | Minus => ADD,
        PlusPlus | MinusMinus => INCDEC, Star => STAR, StarStar => POW, Slash | Percent => MUL, Amp => BAND, AmpAmp => ANDAND,
        Pipe => BOR, PipePipe => OROR, Caret => XOR, LShift | RShift | URShift => SHIFT,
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

/// State after a token of a class that is not a name.
pub static VALC: [u8; 96] = {
    let mut t = [st::ERR; 96];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[cls::$n as usize] = st::$c;)+)+ } }
    m! {
        EOF | RP | RB | RC | TT => OPEN, SEMI => SEMI, COLON => COLON, TM | EQ | ASOP | QUES | CASE | RETURN | THROW => EXPR,
        COMMA => COMMA, ARROW => ARROW,
        OROR | NULLISH | ANDAND | BOR | XOR | BAND | EQL | REL | IN | SHIFT | ADD | MUL | POW | UNOP | AWAIT => BIN, STAR => STAR,
        SPREAD => SPREAD, LP | LB | LC | TH => OPEN, FN | FNG => FNX, DO | ELSE | TRY | FINALLY => STMT, YIELD => YIELD,
        ASYNC => ASYNC, STATIC => STATIC, IMPORT => IMPORT, EXPORT => EXPORT, LIT | THIS | SUPER | TPL => VALUE,
        DOT | QDOT => DOT, INCDEC => INCDEC, VAR => VAR, IF | WHILE | WITH => HEADKW, FOR => FORKW,
        BREAK | CONTINUE | DEBUGGER => BRK, CATCH => CATCH, SWITCH => SWKW, DEFAULT => EXPDEF, NEW => NEW, CLASS => CLASSKW,
        EXTENDS => EXTENDS,
    }
    t
};

/// State after a name, by the class of the token before it.
pub static VALN: [u8; 96] = {
    let mut t = [st::VALUE; 96];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[cls::$n as usize] = st::$c;)+)+ } }
    m! {
        ID | STR | NUM | PRIV | LIT | THIS | SUPER | TPL | RP | RB | RC | TT | ASYNC | STATIC => N1,
        LC | COMMA | SEMI | ELSE | DO | EOF => N2, STAR => NSTAR, CLASS => CLSNAME,
    }
    t
};

/// Lookahead behind the matching closer: 1 `=>`, 2 `=`, 3 `in`. (`of` is an identifier here.)
pub static LA: [u8; 96] = {
    let mut t = [0; 96];
    t[cls::ARROW as usize] = 1;
    t[cls::EQ as usize] = 2;
    t[cls::IN as usize] = 3;
    t
};

/// Opener group of a class for the opener table.
pub static KI: [u8; 96] = {
    let mut t = [7; 96];
    t[cls::LP as usize] = 0;
    t[cls::LB as usize] = 1;
    t[cls::LC as usize] = 2;
    t[cls::TH as usize] = 3;
    t[cls::QUES as usize] = 4;
    t[cls::CASE as usize] = 5;
    t[cls::FN as usize] = 6;
    t
};

const fn valueish(p: u8) -> bool {
    matches!(p, st::VALUE | st::N1 | st::N2 | st::NSTAR)
}

pub const fn open_role(ki: u8, la: u8, ctx: u8, p: u8) -> u8 {
    use st::*;
    let stmtctx = ctx == cx::STMT || ctx == cx::SWITCH;
    let members = ctx == cx::OBJECT || ctx == cx::CLASS;
    let bindpos = match ctx {
        cx::PARAMS => matches!(p, OPEN | COMMA | SPREAD),
        cx::OBJBIND => matches!(p, COLON | SPREAD),
        _ => p == VAR,
    };
    let tgtpos = match ctx {
        cx::ARRTGT => matches!(p, OPEN | COMMA | SPREAD),
        cx::OBJTGT => matches!(p, COLON | SPREAD),
        _ => false,
    };
    // An assignment expression may start here, so `[..] =` is a pattern.
    let assignpos = matches!(p, OPEN | COMMA | SEMI | STMT | EXPR | COLON | ARROW | EXPDEF | YIELD | DWEND | SPREAD);
    match ki {
        0 => match p {
            FND => op::PARAMS_D,
            FNE => op::PARAMS_E,
            KEYEND => op::PARAMS_M,
            N1 | N2 if members => op::PARAMS_M,
            STATIC if members => op::PARAMS_M,
            HEADKW | FORKW | SWKW | CATCH | VAR | BRK | BIN | EXPR | STMT | NEW | YIELD | EXTENDS | CLASSKW | EXPDEF | IMPORT | EXPORT if members => op::R_KWNAME,
            NSTAR if members => op::R_NSTAR,
            HEADKW => op::HEAD,
            SWKW => op::SWHEAD,
            FORKW => op::R_FORHEAD,
            CATCH => op::CATCHH,
            DWKW => op::DWHEAD,
            VALUE | N1 | N2 | NSTAR | DOT => {
                if la == 1 { op::ERR } else { op::CALL }
            }
            ASYNC => if la == 1 { op::ARROWP } else { op::CALL },
            STATIC => op::CALL,
            BIN | STAR | NEW | EXTENDS | INCDEC => if la == 1 { op::ERR } else { op::GROUP },
            OPEN | COMMA | SEMI | STMT | EXPR | COLON | ARROW | SPREAD | EXPDEF | DWEND | YIELD => {
                if la == 1 { op::ARROWP } else { op::GROUP }
            }
            _ => op::ERR,
        },
        1 => {
            if bindpos {
                return op::ARRBIND;
            }
            if tgtpos {
                return op::ARRTGT;
            }
            if members && matches!(p, N1 | N2) {
                return op::R_GETSET;
            }
            if members && matches!(p, ASYNC | STATIC | MSTAR) {
                return op::COMPUTED;
            }
            if matches!(ctx, cx::OBJECT | cx::OBJBIND | cx::OBJTGT) && matches!(p, OPEN | COMMA) {
                return op::COMPUTED;
            }
            if ctx == cx::CLASS && matches!(p, OPEN | SEMI | STMT | MEMBER) {
                return op::COMPUTED;
            }
            if members && p == STAR {
                return op::R_STAR;
            }
            if valueish(p) || matches!(p, DOT | ASYNC | STATIC) {
                return op::INDEX;
            }
            if p == TGTHEAD || ctx == cx::FORHEAD && p == OPEN && la == 3 {
                return op::R_TGT_ARR;
            }
            if la == 2 && assignpos {
                if (stmtctx || ctx == cx::FORHEAD) && p == COMMA {
                    return op::R_COMMA;
                }
                return op::R_TGT_ARR;
            }
            if assignpos || matches!(p, BIN | STAR | NEW | EXTENDS | INCDEC) { op::ARRAY } else { op::ERR }
        }
        2 => {
            match p {
                BODYD => return op::FNB_D,
                BODYE => return op::FNB_E,
                BODYM => return op::FNB_M,
                ARROW => return op::FNB_A,
                SWBODY => return op::SWBODY,
                CLASSKW | CLSNAME => return op::R_CLASS,
                VALUE | N1 | N2 | NSTAR | KEYEND => return op::R_CLASS,
                STATIC => return if ctx == cx::CLASS { op::STATICB } else { op::ERR },
                IMPORT => return op::ISPECS,
                EXPORT => return op::ESPECS,
                CATCH => return op::BLOCK,
                _ => {}
            }
            if bindpos {
                return op::OBJBIND;
            }
            if tgtpos {
                return op::OBJTGT;
            }
            if stmtctx && matches!(p, OPEN | SEMI | STMT | DWEND | COLON) {
                return op::BLOCK;
            }
            if p == TGTHEAD || ctx == cx::FORHEAD && p == OPEN && la == 3 {
                return op::R_TGT_OBJ;
            }
            if la == 2 && assignpos {
                if (stmtctx || ctx == cx::FORHEAD) && p == COMMA {
                    return op::R_COMMA;
                }
                return op::R_TGT_OBJ;
            }
            if assignpos || matches!(p, BIN | STAR | NEW) { op::OBJECT } else { op::ERR }
        }
        3 => if valueish(p) { op::TAG } else { op::TPL },
        4 => op::CONDQ,
        5 => op::CASE,
        6 => {
            if stmtctx && matches!(p, OPEN | SEMI | STMT | EXPORT | EXPDEF | VALUE | N1 | N2 | NSTAR | COLON | DWEND | ARROWEND | INCDEC) {
                op::FND
            } else {
                op::FNE
            }
        }
        _ => op::R_KW,
    }
}

pub const T_LEN: usize = 8 * 4 * 16 * 64;

/// `[group][lookahead][context][state]`, one cache line per context.
pub static T: std::sync::LazyLock<Box<[u8; T_LEN]>> = std::sync::LazyLock::new(|| {
    let mut t = Box::new([0u8; T_LEN]);
    for (i, e) in t.iter_mut().enumerate() {
        *e = open_role((i >> 12) as u8, (i >> 10 & 3) as u8, (i >> 6 & 15) as u8, (i & 63) as u8);
    }
    t
});

/// Role, context of the new frame, and state behind the closer for each opener result.
pub static OPEN: [[u8; 4]; 64] = {
    let mut t = [[ERROR, cx::GROUP, st::ERR, 0]; 64];
    macro_rules! m { ($($o:ident => $r:ident $c:ident $a:ident,)+) => { $(t[op::$o as usize] = [$r, cx::$c, st::$a, 0];)+ } }
    m! {
        GROUP => GROUP GROUP VALUE, CALL => CALL LIST VALUE, PARAMS_D => PARAMS PARAMS BODYD, PARAMS_E => PARAMS PARAMS BODYE,
        PARAMS_M => PARAMS PARAMS BODYM, ARROWP => ARROW_PARAMS PARAMS VALUE, HEAD => HEAD GROUP STMT, SWHEAD => HEAD GROUP SWBODY,
        FORHEAD => FOR_HEAD FORHEAD STMT, CATCHH => CATCH_HEAD PARAMS STMT, DWHEAD => HEAD GROUP DWEND, ARRAY => ARRAY LIST VALUE,
        INDEX => INDEX GROUP VALUE, COMPUTED => COMPUTED GROUP KEYEND, ARRBIND => ARRAY_BIND PARAMS BINDEND,
        ARRTGT => ARRAY_TGT ARRTGT VALUE, OBJECT => OBJECT OBJECT VALUE, OBJBIND => OBJECT_BIND OBJBIND BINDEND,
        OBJTGT => OBJECT_TGT OBJTGT VALUE, BLOCK => BLOCK STMT STMT, FNB_D => FNBODY STMT STMT, FNB_E => FNBODY STMT VALUE,
        FNB_M => FNBODY STMT MEMBER, FNB_A => FNBODY STMT ARROWEND, CLASS_D => CLASS_BODY CLASS STMT, CLASS_E => CLASS_BODY CLASS VALUE,
        SWBODY => SWITCH_BODY SWITCH STMT, STATICB => STATIC_BLOCK STMT MEMBER, TPL => TPL_HEAD GROUP VALUE, TAG => TAG_HEAD GROUP VALUE,
        ISPECS => IMPORT_SPECS SPECS VALUE, ESPECS => EXPORT_SPECS SPECS VALUE, ATTRS => ATTRS OBJECT VALUE, CONDQ => COND_Q COND EXPR,
        CASE => CASE GROUP STMT, FND => FN_DECL STMT FND, FNE => FN_EXPR STMT FNE,
    }
    t
};

/// Role of a class where nothing around it matters.
pub static R0: [u8; 96] = {
    let mut t = [ERROR; 96];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[cls::$n as usize] = $c;)+)+ } }
    m! {
        EOF => NONE, RP | RB | RC => CLOSE, TT => TPL_TAIL, SEMI => SEMI, COLON => COND_C, TM => TPL_MID, COMMA => SEQ, EQ | ASOP => ASSIGN,
        ARROW => ARROW, OROR | NULLISH | ANDAND | BOR | XOR | BAND | EQL | REL | IN | SHIFT | ADD | STAR | MUL | POW => BIN,
        SPREAD => SPREAD, UNOP => UNARY, YIELD => YIELD, AWAIT => AWAIT, ASYNC => ASYNC, STATIC => STATIC, IMPORT => IMPORT,
        EXPORT => EXPORT, DO => DO, ID => REF, STR | NUM | LIT | TPL => LIT, PRIV => NAME, THIS => THIS, SUPER => SUPER, DOT => DOT,
        QDOT => QDOT, INCDEC => POSTFIX, VAR => VAR, IF => IF, ELSE => ELSE, FOR => FOR, WHILE => WHILE, RETURN => RETURN,
        THROW => THROW, BREAK => BREAK, CONTINUE => CONTINUE, TRY => TRY, CATCH => CATCH, FINALLY => FINALLY, SWITCH => SWITCH,
        DEFAULT => DEFAULT_CASE, WITH => WITH, DEBUGGER => DEBUGGER, NEW => NEW, EXTENDS => EXTENDS,
    }
    t
};

/// Position kinds, as rectangles over (state on the left) x (frame context).
pub mod pos {
    pub const KEYP: u8 = 1; // property key or shorthand
    pub const KEYC: u8 = 2; // class member name
    pub const BND1: u8 = 4; // parameter or array pattern element
    pub const BND2: u8 = 8; // object pattern value
    pub const BND3: u8 = 16; // after var, function, class
    pub const NAM: u8 = 32; // after a dot
    pub const KEYM: u8 = 64; // object member name behind a modifier
    pub const LBL: u8 = 128; // statement start
}

pub static PS: [u8; 64] = {
    use pos::*;
    let mut t = [0; 64];
    macro_rules! m { ($($($n:ident)|+ => $c:expr,)+) => { $($(t[st::$n as usize] |= $c;)+)+ } }
    m! {
        OPEN | COMMA => KEYP | BND1, SPREAD => BND1 | BND2, COLON => BND2,
        OPEN | SEMI | STMT | MEMBER | VALUE | N1 | N2 | NSTAR | KEYEND | STATIC | ASYNC | MSTAR | BINDEND | ARROWEND | INCDEC => KEYC,
        VAR | FND | FNE | FNX | CLASSKW => BND3, DOT => NAM, N1 | N2 | ASYNC | MSTAR => KEYM,
        OPEN | SEMI | STMT | COLON | VALUE | N1 | N2 | NSTAR | KEYEND | BINDEND | ARROWEND | DWEND | INCDEC | BRK => LBL,
    }
    t
};

pub static PC: [u8; 16] = {
    use pos::*;
    let mut t = [BND3 | NAM; 16];
    t[cx::OBJECT as usize] |= KEYP | KEYM;
    t[cx::OBJBIND as usize] |= KEYP | BND2;
    t[cx::OBJTGT as usize] |= KEYP;
    t[cx::CLASS as usize] |= KEYC;
    t[cx::PARAMS as usize] |= BND1;
    t[cx::STMT as usize] |= LBL;
    t[cx::SWITCH as usize] |= LBL;
    t
};

/// Properties of a state: 1 an operand is complete, 2 a statement or member may start, 4 operand
/// complete for the purpose of a missing semicolon.
pub static PP: [u8; 64] = {
    let mut t = [0; 64];
    macro_rules! m { ($($($n:ident)|+ => $c:expr,)+) => { $($(t[st::$n as usize] |= $c;)+)+ } }
    m! {
        VALUE | N1 | N2 | NSTAR | INCDEC | KEYEND | BINDEND => 1, OPEN | SEMI | STMT | MEMBER => 2,
        VALUE | N1 | N2 | NSTAR | KEYEND | BINDEND | ARROWEND | BRK => 4,
    }
    t
};

/// Classes that cannot continue an expression, so an operand to their left ends a statement.
pub static START: [u8; 96] = {
    let mut t = [0; 96];
    macro_rules! m { ($($n:ident)+) => { $(t[cls::$n as usize] = 4;)+ } }
    m! {
        ID STR NUM PRIV LIT THIS SUPER VAR IF ELSE FOR WHILE RETURN THROW BREAK CONTINUE TRY SWITCH DEFAULT WITH DEBUGGER NEW
        CLASS CASE FN FNG DO YIELD AWAIT ASYNC STATIC IMPORT EXPORT UNOP LC
    }
    t
};

pub static COMMA_ROLE: [u8; 16] = {
    let mut t = [SEQ; 16];
    let sep = [cx::OBJECT, cx::OBJBIND, cx::OBJTGT, cx::LIST, cx::ARRTGT, cx::PARAMS, cx::SPECS, cx::CLASS];
    let mut i = 0;
    while i < sep.len() {
        t[sep[i] as usize] = SEP;
        i += 1;
    }
    t
};
pub static COLON_ROLE: [u8; 16] = {
    let mut t = [ERROR; 16];
    t[cx::OBJECT as usize] = PROP_COLON;
    t[cx::OBJBIND as usize] = PROP_COLON;
    t[cx::OBJTGT as usize] = PROP_COLON;
    t[cx::STMT as usize] = LABEL_COLON;
    t[cx::SWITCH as usize] = LABEL_COLON;
    t
};
pub static INIT_ROLE: [u8; 16] = {
    let mut t = [DEFAULT; 16];
    t[cx::STMT as usize] = INIT;
    t[cx::SWITCH as usize] = INIT;
    t[cx::FORHEAD as usize] = INIT;
    t[cx::CLASS as usize] = FIELD;
    t
};
pub static SPREAD_ROLE: [u8; 16] = {
    let mut t = [SPREAD; 16];
    t[cx::PARAMS as usize] = REST;
    t[cx::OBJBIND as usize] = REST;
    t[cx::OBJTGT as usize] = REST;
    t[cx::ARRTGT as usize] = REST;
    t
};
pub static SEMI_ROLE: [u8; 16] = {
    let mut t = [SEMI; 16];
    t[cx::FORHEAD as usize] = FOR_SEMI;
    t
};

/// Highest class that ends the right operand of an infix or prefix operator.
pub static BOUND: [u8; 96] = {
    use cls::*;
    let mut t = [POW; 96];
    let v = [
        (OROR, NULLISH), (NULLISH, NULLISH), (ANDAND, ANDAND), (BOR, BOR), (XOR, XOR), (BAND, BAND), (EQL, EQL), (REL, IN), (IN, IN),
        (SHIFT, SHIFT), (ADD, ADD), (STAR, MUL), (MUL, MUL), (POW, MUL),
    ];
    let mut i = 0;
    while i < v.len() {
        t[v[i].0 as usize] = v[i].1;
        i += 1;
    }
    t
};
