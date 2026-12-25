//! Classes, states and lookup tables of the skeleton parser.
//!
//! One byte alphabet serves three purposes: the class of a token, the state it leaves for the token
//! to its right (only names and closers need more than their class), and its default role.
use crate::kinds as k;
use crate::roles::*;
use crate::skel_tables::{cx, op, st};

macro_rules! consts { ($($(#[$m:meta])* $n:ident = $v:expr),+ $(,)?) => { $($(#[$m])* pub const $n: u8 = $v;)+ } }

/// Token classes. Openers come first, then everything that ends an assignment expression, then the
/// operators by ascending precedence, so "binds no tighter than" is one unsigned compare of
/// `class - EOF`. The rest is laid out so that each set the parser asks for is a range or a
/// rectangle over (high nibble, low nibble).
pub mod cls {
    consts! {
        LP = 0, LB = 1, LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, COLON = 10, SEMI = 11, TM = 12, COMMA = 13,
        EQ = 14, ASOP = 15,
        ARROW = 16, QUES = 17, OROR = 18, NULLISH = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25, IN = 26,
        SHIFT = 27, ADD = 28, STAR = 29, MUL = 30, POW = 31,
        UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38, PRIV = 39, LIT = 40, THIS = 41, SUPER = 42,
        CLASS = 43, FN = 44, FNG = 45, ASYNC = 46, NEW = 47,
        ELSE = 48, EXPORT = 49, DO = 50, VAR = 51, RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57,
        FOR = 58, WHILE = 59, YIELD = 60, IMPORT = 61, WITH = 63,
        TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, EXTENDS = 74, INCDEC = 75, DOT = 76, QDOT = 77, ERR = 79,
        DEFAULT = 93,
        // Written by the parser: the `while` of a `do`, a `for await`, the name of a label.
        DWHILE = 62, FORAWAIT = 70, LBL = 72,
    }
}

/// States beyond the class of the token itself.
pub mod sx {
    consts! {
        /// Statement or member start, the state behind `;`.
        STMT = 11,
        /// Expression start, the state behind `=`.
        EXPR = 14,
        MSTAR = 65,
        NSTAR = 80, BODYD = 81, BODYE = 82, BODYM = 83, SWBODY = 84, ARROWEND = 85, BINDEND = 86, KEYEND = 87,
        VALUE = 88, N1 = 89, N1B = 90, FND = 91, N2 = 92, FNE = 94, TGTHEAD = 95,
    }
}

pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [cls::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = cls::$c;)+)+ } }
    m! {
        Eof => EOF, Hashbang => SEMI, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwAccessor | KwUsing => ID, String | StringCooked => STR,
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

/// Properties of a class as `COL[low nibble] & ROW[high nibble]`.
pub mod prop {
    /// Ends an operand: closers (1), names, literals and the like (2).
    pub const ENDER: u8 = 3;
    /// Starts a list or statement, so a name behind it with a colon is a key or label.
    pub const LISTER: u8 = 4;
    pub const STAR: u8 = 8;
    /// Visited by the opener loop.
    pub const EVENT: u8 = 0x70;
    pub const INCDEC: u8 = 0x80;
    /// State behind a name given the properties of the token before it.
    pub const NAME_STATE: u8 = super::sx::VALUE;
}
pub static COL: [u8; 16] = {
    let mut t = [0u8; 16];
    let sets: [(&[u8], u8); 8] = [
        (&[6, 7, 8, 9], 1),
        (&[2, 3, 4, 5, 6, 7, 8, 9, 10, 14], 2),
        (&[0, 2, 5, 11, 13], 4),
        (&[13], 8),
        (&[0, 1, 2, 3, 4], 0x10),
        (&[1, 2, 12, 13, 14], 0x20),
        (&[1], 0x40),
        (&[11], 0x80),
    ];
    let mut i = 0;
    while i < 8 {
        let mut j = 0;
        while j < sets[i].0.len() {
            t[sets[i].0[j] as usize] |= sets[i].1;
            j += 1;
        }
        i += 1;
    }
    t
};
pub static ROW: [u8; 16] = {
    let mut t = [0u8; 16];
    t[0] = 1 | 4 | 0x10;
    t[1] = 8 | 0x40;
    t[2] = 2 | 0x20;
    t[3] = 4 | 0x20;
    t[4] = 0x80;
    t[5] = 0x20;
    t
};
pub const fn props(c: u8) -> u8 {
    COL[(c & 15) as usize] & ROW[(c >> 4) as usize]
}

/// Depth change of the first sixteen classes. `?` and closing colons are added separately.
pub static DELTA: [i8; 16] = [1, 1, 1, 1, 1, 0, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0];

/// The abstract state behind a raw one.
pub const fn canon(p: u8) -> u8 {
    use cls::*;
    match p {
        LP | LB | LC | TH | EOF => st::OPEN,
        COMMA => st::COMMA,
        SEMI | ELSE | DO | TRY | FINALLY => st::STMT,
        EQ | ASOP | QUES | CASE | RETURN | THROW | TM => st::EXPR,
        COLON => st::COLON,
        ARROW => st::ARROW,
        LIT | THIS | SUPER | TPL => st::VALUE,
        OROR | NULLISH | ANDAND | BOR | XOR | BAND | EQL | REL | IN | SHIFT | ADD | MUL | POW | UNOP | AWAIT => st::BIN,
        STAR => st::STAR,
        SPREAD => st::SPREAD,
        FN | FNG => st::FNX,
        YIELD => st::YIELD,
        ASYNC => st::ASYNC,
        STATIC => st::STATIC,
        IMPORT => st::IMPORT,
        EXPORT => st::EXPORT,
        DOT | QDOT => st::DOT,
        INCDEC => st::INCDEC,
        VAR => st::VAR,
        IF | WHILE | WITH | DWHILE => st::HEADKW,
        FOR | FORAWAIT => st::FORKW,
        BREAK | CONTINUE | DEBUGGER => st::BRK,
        CATCH => st::CATCH,
        SWITCH => st::SWKW,
        DEFAULT => st::EXPDEF,
        NEW => st::NEW,
        CLASS => st::CLASSKW,
        EXTENDS => st::EXTENDS,
        sx::MSTAR => st::MSTAR,
        sx::NSTAR => st::NSTAR,
        sx::BODYD => st::BODYD,
        sx::BODYE => st::BODYE,
        sx::BODYM => st::BODYM,
        sx::SWBODY => st::SWBODY,
        sx::ARROWEND => st::ARROWEND,
        sx::BINDEND => st::BINDEND,
        sx::KEYEND => st::KEYEND,
        sx::VALUE => st::VALUE,
        sx::N1 | sx::N1B => st::N1,
        sx::N2 => st::N2,
        sx::FND => st::FND,
        sx::FNE => st::FNE,
        sx::TGTHEAD => st::TGTHEAD,
        _ => st::ERR,
    }
}

const fn raw(s: u8) -> u8 {
    match s {
        st::VALUE => sx::VALUE,
        st::STMT | st::MEMBER | st::DWEND => sx::STMT,
        st::EXPR => sx::EXPR,
        st::BODYD => sx::BODYD,
        st::BODYE => sx::BODYE,
        st::BODYM => sx::BODYM,
        st::SWBODY => sx::SWBODY,
        st::ARROWEND => sx::ARROWEND,
        st::BINDEND => sx::BINDEND,
        st::KEYEND => sx::KEYEND,
        st::FND => sx::FND,
        st::FNE => sx::FNE,
        _ => cls::ERR,
    }
}

/// Opener groups, shifted into place for the opener table.
pub static KI: [u16; 96] = {
    let mut t = [7 << 13; 96];
    t[cls::LP as usize] = 0;
    t[cls::LB as usize] = 1 << 13;
    t[cls::LC as usize] = 2 << 13;
    t[cls::TH as usize] = 3 << 13;
    t[cls::QUES as usize] = 4 << 13;
    t[cls::CASE as usize] = 5 << 13;
    t[cls::FN as usize] = 6 << 13;
    t
};

/// Lookahead behind the matching closer: 1 `=>`, 2 `=`, 3 `in`.
pub static LA: [u16; 256] = {
    let mut t = [0; 256];
    t[cls::ARROW as usize] = 1 << 11;
    t[cls::EQ as usize] = 2 << 11;
    t[cls::IN as usize] = 3 << 11;
    t
};

/// Where a class may close an opener class (bit = class of the closer).
pub static CLOSES: [u64; 96] = {
    let mut t = [!0u64; 96];
    t[cls::LP as usize] = 1 << cls::RP;
    t[cls::LB as usize] = 1 << cls::RB;
    t[cls::LC as usize] = 1 << cls::RC;
    t[cls::TH as usize] = 1 << cls::TT;
    t[cls::CASE as usize] = 1 << cls::COLON;
    t[cls::QUES as usize] = 1 << cls::COLON;
    t[cls::FN as usize] = 1 << cls::FN | 1 << cls::ID | 1 << cls::ASYNC;
    t
};

/// More opener results: `function` keeps the context it stands in, `case` has a frame of its own.
pub mod op2 {
    pub const FND: u8 = 64;
    pub const FNE: u8 = 80;
    pub const R_CASE: u8 = 58;
}
pub const CASE_FRAME: u8 = 14;

pub const T_LEN: usize = 1 << 16;

/// `[group][lookahead][context][state]`
pub static T: std::sync::LazyLock<Box<[u8; T_LEN]>> = std::sync::LazyLock::new(|| {
    let mut t = Box::new([0u8; T_LEN]);
    for (i, e) in t.iter_mut().enumerate() {
        let (ki, la, ctx, p) = ((i >> 13) as u8, (i >> 11 & 3) as u8, (i >> 7 & 15) as u8, (i & 127) as u8);
        let p = canon(p);
        let o = crate::skel_tables::open_role(ki, la, ctx, p);
        *e = match (ki, o) {
            (6, op::FND) => op2::FND + ctx,
            (6, op::FNE) => op2::FNE + ctx,
            (5, _) if !matches!(p, st::OPEN | st::STMT) => op2::R_CASE,
            _ => o,
        };
    }
    t
});

/// `role | state behind the closer << 8 | context of the new frame << 23`
pub static OPEN: [u32; 256] = {
    use crate::skel_tables::OPEN as OLD;
    let mut t = [ERROR as u32 | (cls::ERR as u32) << 8 | (cx::GROUP as u32) << 23; 256];
    let mut i = 0;
    while i < 64 {
        let ctx = if i == op::CASE as usize { CASE_FRAME } else { OLD[i][1] };
        t[i] = OLD[i][0] as u32 | (raw(OLD[i][2]) as u32) << 8 | (ctx as u32) << 23;
        i += 1;
    }
    let mut c = 0;
    while c < 16 {
        t[op2::FND as usize + c] = FN_DECL as u32 | (sx::FND as u32) << 8 | (c as u32) << 23;
        t[op2::FNE as usize + c] = FN_EXPR as u32 | (sx::FNE as u32) << 8 | (c as u32) << 23;
        c += 1;
    }
    t
};

/// What a state allows to its right, half of the answer; `FRAME` has the other half.
pub mod pos {
    pub const KEYP: u8 = 1; // property key or shorthand
    pub const KEYC: u8 = 2; // class member name
    pub const KEYM: u8 = 4; // object member name behind a modifier
    pub const KEYS: u8 = 7;
    pub const BND1: u8 = 8; // parameter or array pattern element
    pub const BND2: u8 = 16; // object pattern value
    pub const BND3: u8 = 32; // after var, function, class
    pub const BINDS: u8 = 56;
    pub const DONE: u8 = 64; // an operand is complete
    pub const FRESH: u8 = 128; // a statement or member may start
}
pub static SIDE: [u8; 96] = {
    use pos::*;
    let mut t = [0; 96];
    let mut i = 0;
    while i < 96 {
        let p = canon(i as u8);
        let mut v = 0;
        if matches!(p, st::OPEN | st::COMMA) {
            v |= KEYP | BND1;
        }
        if matches!(p, st::SPREAD) {
            v |= BND1 | BND2;
        }
        if matches!(p, st::COLON) {
            v |= BND2;
        }
        if matches!(
            p,
            st::OPEN | st::STMT | st::VALUE | st::N1 | st::N2 | st::NSTAR | st::KEYEND | st::STATIC | st::ASYNC | st::MSTAR | st::BINDEND | st::ARROWEND
        ) {
            v |= KEYC;
        }
        if matches!(p, st::N1 | st::N2 | st::ASYNC | st::MSTAR) {
            v |= KEYM;
        }
        if matches!(p, st::VAR | st::FND | st::FNE | st::FNX | st::CLASSKW) {
            v |= BND3;
        }
        if matches!(p, st::VALUE | st::N1 | st::N2 | st::NSTAR | st::KEYEND | st::BINDEND | st::ARROWEND | st::BRK) {
            v |= DONE;
        }
        let c = i as u8;
        if matches!(c, cls::LC | cls::EOF | cls::SEMI | cls::ELSE | cls::DO | cls::COLON) {
            v |= FRESH;
        }
        t[i] = v;
        i += 1;
    }
    t
};
pub static FRAME: [u8; 16] = {
    use pos::*;
    let mut t = [BND3; 16];
    t[cx::OBJECT as usize] |= KEYP | KEYM;
    t[cx::OBJBIND as usize] |= KEYP | BND2;
    t[cx::OBJTGT as usize] |= KEYP;
    t[cx::CLASS as usize] |= KEYC;
    t[cx::PARAMS as usize] |= BND1;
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
    t[cx::COND as usize] = COND_C;
    t[CASE_FRAME as usize] = CASE_COLON;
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
/// Next token of a name in key position that makes it a shorthand property.
pub static ALONE: [u8; 16] = {
    let mut t = [0; 16];
    t[cls::RC as usize] = pos::KEYP;
    t[cls::COMMA as usize] = pos::KEYP;
    t[cls::EQ as usize] = pos::KEYP;
    t
};

/// Highest class (less `EOF`) that ends the right operand of an infix or prefix operator.
pub static BOUND: [u8; 96] = {
    use cls::*;
    let mut t = [POW - EOF; 96];
    let v = [
        (EQ, COMMA), (ASOP, COMMA), (ARROW, COMMA), (COLON, COMMA), (OROR, NULLISH), (NULLISH, NULLISH), (ANDAND, ANDAND), (BOR, BOR), (XOR, XOR), (BAND, BAND), (EQL, EQL), (REL, IN), (IN, IN),
        (SHIFT, SHIFT), (ADD, ADD), (STAR, MUL), (MUL, MUL), (POW, MUL),
    ];
    let mut i = 0;
    while i < v.len() {
        t[v[i].0 as usize] = v[i].1 - EOF;
        i += 1;
    }
    t
};

/// Statement keywords by how their end is found.
pub mod how {
    pub const SIMPLE: u8 = 0; // next boundary, with its semicolon
    pub const HEADED: u8 = 1; // keyword ( head ) statement
    pub const BODY: u8 = 2; // keyword statement
    pub const RARE: u8 = 4;
}
pub static HOW: [u8; 96] = {
    use cls::*;
    let mut t = [how::RARE; 96];
    macro_rules! m { ($($n:ident)+ => $h:ident) => { $(t[$n as usize] = how::$h;)+ } }
    m!(VAR RETURN THROW BREAK CONTINUE DEBUGGER => SIMPLE);
    m!(IF FOR WHILE WITH => HEADED);
    m!(ELSE FINALLY => BODY);
    t
};
/// How the end of a statement follows from its first token: 0 next boundary, 1 its link, 2 one past its link.
pub static ENDS: [u8; 96] = {
    use cls::*;
    let mut t = [0; 96];
    macro_rules! m { ($($n:ident)+) => { $(t[$n as usize] = 1;)+ } }
    m!(VAR RETURN THROW BREAK CONTINUE DEBUGGER IF FOR FORAWAIT WHILE WITH TRY SWITCH DO FN FNG CLASS LBL);
    t[LC as usize] = 2;
    t
};
