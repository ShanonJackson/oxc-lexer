//! Classes, states, contexts and tables of the skeleton parser for TypeScript and JSX.
//!
//! The numbering is that of skel2_tables.rs wherever a class exists there, so that a token whose role
//! follows from its class still needs no lookup.
use crate::kinds as k;
use crate::roles::*;
use crate::skel_tables::{op, st};

macro_rules! consts { ($($(#[$m:meta])* $n:ident = $v:expr),+ $(,)?) => { $($(#[$m])* pub const $n: u8 = $v;)+ } }

pub mod cls {
    consts! {
        LP = 0, LB = 1, LC = 2, TH = 3,
        /// `<` of a type list or of a JSX element.
        LA = 4,
        /// Also a colon that a conditional, `case` or `default` has claimed.
        EOF = 5,
        RP = 6,
        /// Also `>` where it closes something.
        RB = 7,
        RC = 8, TT = 9, COLON = 10, SEMI = 11, TM = 12, COMMA = 13, EQ = 14, ASOP = 15,
        ARROW = 16, QUES = 17, OROR = 18, NULLISH = 19, ANDAND = 20, BOR = 21, XOR = 22, BAND = 23, EQL = 24, REL = 25, IN = 26,
        SHIFT = 27, ADD = 28, STAR = 29, MUL = 30, POW = 31,
        UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38, PRIV = 39, LIT = 40, THIS = 41, SUPER = 42,
        /// Not visited by the opener loop, unless `prepare` asks for it.
        IMPORT = 43,
        FN = 44, FNG = 45, ASYNC = 46, NEW = 47,
        ELSE = 48, EXPORT = 49, DO = 50, VAR = 62, RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57,
        FOR = 58,
        /// `private`, `readonly`, `declare` and the like in front of a name.
        MODC = 59,
        YIELD = 60, CLASS = 61,
        /// `type`, `interface`, `namespace`, `enum` in front of a name.
        DECL = 51,
        WITH = 63, TRY = 64, WHILE = 65, CATCH = 67, FINALLY = 68, SWITCH = 69, CASE = 70, DEFAULT = 71,
        /// `infer` in front of a name.
        INFER = 66,
        /// `keyof` and other prefix operators of types.
        TOPC = 72,
        AT = 73, EXTENDS = 74, INCDEC = 75, DOT = 76, QDOT = 77,
        /// `?` in front of something that ends an operand: a mark, not a conditional.
        OPTQ = 78,
        /// `|` or `&` in front of the first of several types.
        LEAD = 79,
        ERR = 93,
        /// `!` behind an operand.
        BANGP = 90,
        SPREAD = 97,
        DWHILE = 96, IMPL = 98, ISC = 80, ASSERTC = 81, JCL = 101, JTEXT = 102,
        /// The string behind `from` or `import`. A statement ends there whatever follows.
        SRC = 103,
        /// `from` in front of a string.
        FROMC = 124,
        /// `as` in a list of imports or exports, or behind `*`.
        ASC = 125,
        /// `type` in front of what an import or export names; `export type`.
        TONLY = 126, TONLYE = 127,
        /// Kinds that the first pass has to look at. The first are names unless something that can stand behind the
        /// word they might be follows.
        LOOK = 120, OTHER = 121,
    }
}

/// States beyond the class of the token itself. Their numbers are chosen so that every question of the role pass is a
/// rectangle of low and high nibbles (`SIDE_COL`, `SIDE_ROW`): complete operands stand in columns 3 to 10.
pub mod sx {
    consts! {
        STMT = 11, EXPR = 14,
        VALUE = 83, N1 = 84, N1B = 85, N2 = 86, NSTAR = 87, BINDEND = 88, KEYEND = 89, FND = 91, FNE = 92, MSTAR = 94, TGTHEAD = 95,
        BODYD = 99, BODYE = 100, BODYM = 104, ARROWEND = 105,
        /// Name of a type, class or interface.
        TNAME = 106,
        SWBODY = 107,
        // Set in advance on the last token before something, by whoever knows what follows. They are the
        // highest codes: a closer keeps the larger of this and the state its opener asks for.
        /// Behind a decorator, by where it stands: not at the start of a statement, member or parameter, or there.
        PDECX = 113, PDECO = 114,
        PBODYD = 115, PBODYE = 116, PBODYM = 117, PCLSD = 118, PCLSE = 119, PIFACE = 120, PENUM = 121, PNS = 122,
    }
}

/// Frame contexts. Bits 3 and 4 say what a colon announces: 0 a type, 8 none, 16 the frame is a type itself, 24 a type,
/// and the frame belongs to a type.
pub mod cx {
    use crate::skel_tables::cx as was;
    consts! {
        GROUP = 0, STMT = 1, SWITCH = 2, CLASS = 3, LIST = 4, ARRTGT = 5, PARAMS = 6, FORHEAD = 7,
        /// `SPECS`: the names of an export, `IMPORTS`: those of an import.
        OBJECT = 8, OBJBIND = 9, OBJTGT = 10, SPECS = 11, IMPORTS = 12, JSX = 13, ENUM = 14,
        /// Types and nothing else: type arguments, parentheses, the region of an annotation.
        TYPE = 16, TPARAMS = 17, TUPLE = 18, MAPKEY = 19, INDEXSIG = 20,
        /// How openers inside a type region of any frame look themselves up. No frame has it.
        REGION = 21,
        /// Object types and interfaces.
        MEMBERS = 24, MAPPED = 25,
        /// Added inside a region that is a type if its frame says so (behind a colon) or in any case.
        MAY = 32, SURE = 64, FRAME = 31,
    }
    /// Frames in which a colon does not announce a type.
    pub const fn plain_colons(c: u8) -> bool {
        c & 0x18 == 8
    }
    /// The number skel_tables.rs has for a frame. Contexts it does not know take expressions.
    pub const fn old(c: u8) -> u8 {
        match c {
            GROUP => was::GROUP,
            STMT => was::STMT,
            SWITCH => was::SWITCH,
            CLASS => was::CLASS,
            ARRTGT => was::ARRTGT,
            PARAMS => was::PARAMS,
            FORHEAD => was::FORHEAD,
            OBJECT => was::OBJECT,
            OBJBIND => was::OBJBIND,
            OBJTGT => was::OBJTGT,
            SPECS => was::SPECS,
            IMPORTS => was::COND,
            _ => was::LIST,
        }
    }
    pub const fn new(c: u8) -> u8 {
        match c {
            was::STMT => STMT,
            was::SWITCH => SWITCH,
            was::CLASS => CLASS,
            was::ARRTGT => ARRTGT,
            was::PARAMS => PARAMS,
            was::FORHEAD => FORHEAD,
            was::OBJECT => OBJECT,
            was::OBJBIND => OBJBIND,
            was::OBJTGT => OBJTGT,
            was::SPECS => SPECS,
            was::LIST => LIST,
            _ => GROUP,
        }
    }
}

pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [cls::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = cls::$c;)+)+ } }
    m! {
        Eof => EOF, Hashbang => SEMI, Ident | IdentEscaped | KwOf | KwFrom => ID, String | StringCooked => STR,
        KwAny | KwBigInt | KwBoolean | KwIntrinsic | KwNever | KwNumber | KwObject | KwPackage | KwRequire | KwString | KwSymbol | KwUndefined
            | KwUnknown => ID,
        Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM, PrivateIdent | PrivateIdentEscaped => PRIV,
        RegExp | KwNull | KwTrue | KwFalse => LIT, TemplateNoSub | TemplateNoSubCooked => TPL,
        TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof => REL, KwIn => IN, Eq => EQ,
        EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwDelete => UNOP, Plus | Minus => ADD,
        PlusPlus | MinusMinus => INCDEC, Star => STAR, StarStar => POW, Slash | Percent => MUL, Amp => BAND, AmpAmp => ANDAND,
        Pipe => BOR, PipePipe => OROR, Caret => XOR, LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwCatch => CATCH, KwConst | KwVar => VAR,
        KwDo => DO, KwElse => ELSE, KwExport => EXPORT, KwExtends => EXTENDS,
        KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwNew => NEW, KwReturn => RETURN,
        KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE,
        KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC,
        JsxLt => LA, JsxTagEnd => RB, JsxText => JTEXT,
        KwVoid | KwKeyof | KwUnique | KwInfer | KwAsserts | KwImplements | KwOut | KwAbstract | KwDeclare | KwAccessor | KwOverride
            | KwPrivate | KwProtected | KwPublic | KwReadonly | KwType | KwInterface | KwNamespace | KwModule | KwGlobal | KwEnum
            | KwUsing | KwLet => LOOK,
        KwCase | KwClass | KwAs | KwSatisfies | KwIs | KwBreak | KwContinue | KwDebugger | KwDefault | KwWith | KwAwait | KwImport | At => OTHER,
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
    /// `++`, and the enders that take a name to their right: `static`, `async`.
    pub const OPEN_END: u8 = 0x80;
}
/// State behind a name by the low bits of the properties of the token before it.
pub static NAME_STATE: [u8; 16] = {
    let mut t = [sx::VALUE; 16];
    t[1] = sx::N1;
    t[2] = sx::N1B;
    t[4] = sx::N2;
    t[8] = sx::NSTAR;
    t
};
pub const fn name_state(before: u8) -> u8 {
    NAME_STATE[(props(before) & 15) as usize]
}
pub static COL: [u8; 16] = {
    let mut t = [0u8; 16];
    let sets: [(&[u8], u8); 8] = [
        (&[6, 7, 8, 9], 1),
        (&[2, 3, 4, 5, 6, 7, 8, 9, 10, 14], 2),
        (&[0, 2, 5, 11, 13], 4),
        (&[13], 8),
        (&[0, 1, 2, 3, 4], 0x10),
        (&[2, 12, 13], 0x20),
        (&[14], 0x40),
        (&[2, 11, 14], 0x80),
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
    t[1] = 8;
    t[2] = 2 | 0x20 | 0x40 | 0x80;
    t[3] = 4 | 0x20;
    t[4] = 0x80;
    t[5] = 2 | 0x20;
    t
};
pub const fn props(c: u8) -> u8 {
    COL[(c & 15) as usize] & ROW[(c >> 4) as usize]
}

/// Classes that show that a `?` in front of them is a mark: `: , ) ] } ; =` and the `>` of a list.
pub static MARKED: [u8; 16] = {
    let mut t = [0u8; 16];
    let set = [cls::RP, cls::RB, cls::RC, cls::COLON, cls::SEMI, cls::COMMA, cls::EQ];
    let mut i = 0;
    while i < set.len() {
        t[set[i] as usize] = 0xFF;
        i += 1;
    }
    t
};

pub static DELTA: [i8; 16] = [1, 1, 1, 1, 1, 0, -1, -1, -1, -1, 0, 0, 0, 0, 0, 0];

/// Levels: where a search for the end of a right side stops. Operators of expressions keep their class
/// less `EOF`; above them comes what only ends types.
pub mod lev {
    use super::cls;
    consts! {
        COLON = cls::COLON - cls::EOF, COMMA = cls::COMMA - cls::EOF, POW = cls::POW - cls::EOF,
        /// Something that starts right behind something complete: the body behind a return type, the next
        /// member or statement without a semicolon.
        GAP = 27,
        /// `extends` and `=>` inside types.
        TARROW = 28,
        /// 32 more than as operators of expressions
        TBOR = 48, TBAND = 50,
        /// Added to every class behind `POW`.
        FAR = 64,
        NONE = 255,
    }
}
/// What the scan adds to the level of `|` and `&`, which are operators of types until proven otherwise.
pub const BAR: u8 = lev::TBOR - (cls::BOR - cls::EOF);

/// Aliases of roles; `NORM` folds them.
pub mod alias {
    consts! {
        TCOND_C = 193, TNEG = 192,
        /// Names at the place of a key or binding; 16 more if nothing follows a key of an object, 32 more in a pattern.
        KEY = 208, BIND = 209,
        /// `=` behind what is declared, plus 16 times the kind in `FRAME2`.
        INIT = 194, DEFAULT = 210, FIELD = 226, TDEFAULT = 242,
    }
}

/// More abstract states.
pub mod st2 {
    consts! {
        TNAME = 47, MOD = 51, AT = 52, BANG = 53, OPT = 54, IMPT = 55,
        PBODYD = 57, PBODYE = 58, PBODYM = 59, PCLSD = 60, PCLSE = 61, PIFACE = 62, PENUM = 64, PNS = 65,
    }
}

pub const fn canon(p: u8) -> u8 {
    use cls::*;
    match p {
        LP | LB | LC | TH | LA | EOF => st::OPEN,
        COMMA => st::COMMA,
        SEMI | ELSE | DO | TRY | FINALLY => st::STMT,
        EQ | ASOP | QUES | CASE | RETURN | THROW | TM => st::EXPR,
        COLON => st::COLON,
        ARROW => st::ARROW,
        LIT | THIS | SUPER | TPL => st::VALUE,
        BANGP => st2::BANG,
        OPTQ => st2::OPT,
        OROR | NULLISH | ANDAND | BOR | XOR | BAND | EQL | REL | IN | SHIFT | ADD | MUL | POW | UNOP | AWAIT | TOPC | ISC | IMPL | ASSERTC => st::BIN,
        STAR => st::STAR,
        SPREAD => st::SPREAD,
        FN | FNG | DECL | INFER => st::FNX,
        YIELD => st::YIELD,
        ASYNC => st::ASYNC,
        STATIC => st::STATIC,
        IMPORT | TONLY => st::IMPORT,
        EXPORT | TONLYE => st::EXPORT,
        SRC => st2::MOD,
        FROMC | ASC => st::EXPR,
        DOT | QDOT => st::DOT,
        INCDEC => st::INCDEC,
        VAR => st::VAR,
        IF | WHILE | WITH | DWHILE => st::HEADKW,
        FOR => st::FORKW,
        BREAK | CONTINUE | DEBUGGER => st::BRK,
        CATCH => st::CATCH,
        SWITCH => st::SWKW,
        DEFAULT => st::EXPDEF,
        NEW => st::NEW,
        CLASS => st::CLASSKW,
        EXTENDS => st::EXTENDS,
        MODC => st2::MOD,
        AT => st2::AT,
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
        sx::TNAME => st2::TNAME,
        sx::PBODYD => st2::PBODYD,
        sx::PBODYE => st2::PBODYE,
        sx::PBODYM => st2::PBODYM,
        sx::PCLSD => st2::PCLSD,
        sx::PCLSE => st2::PCLSE,
        sx::PIFACE => st2::PIFACE,
        sx::PENUM => st2::PENUM,
        sx::PNS => st2::PNS,
        sx::PDECO => st2::MOD,
        sx::PDECX => st::EXPR,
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

/// Opener groups by kind, shifted into place for the opener table.
pub static KI: [u32; 256] = {
    let mut t = [7 << 14; 256];
    t[k::LParen as usize] = 0;
    t[k::LBracket as usize] = 1 << 14;
    t[k::LBrace as usize] = 2 << 14;
    t[k::TemplateHead as usize] = 3 << 14;
    t[k::TemplateHeadCooked as usize] = 3 << 14;
    t[k::Lt as usize] = 4 << 14;
    t[k::JsxLt as usize] = 5 << 14;
    t[k::KwFunction as usize] = 6 << 14;
    t
};
/// Lookahead behind the matching closer: 1 `=>` or a `:` that no conditional claimed, 2 `=`, 3 `in`.
pub static LA: [u32; 256] = {
    let mut t = [0; 256];
    t[cls::ARROW as usize] = 1 << 12;
    t[cls::COLON as usize] = 1 << 12;
    t[cls::EQ as usize] = 2 << 12;
    t[cls::IN as usize] = 3 << 12;
    t
};
pub static CLOSES: [u64; 128] = {
    let mut t = [!0u64; 128];
    t[cls::LP as usize] = 1 << cls::RP;
    t[cls::LB as usize] = 1 << cls::RB;
    t[cls::LC as usize] = 1 << cls::RC;
    t[cls::TH as usize] = 1 << cls::TT;
    t[cls::LA as usize] = 1 << cls::RB;
    t
};

/// Results of the opener table beyond those of skel_tables.rs.
pub mod op3 {
    pub const FND: u8 = 64;
    pub const FNE: u8 = 80;
    consts! {
        TGROUP = 96, TTUPLE = 97, TARGS = 98,
        /// Type parameters by what follows: `(` of a declaration, of an expression, of a method, of a function type or
        /// arrow function, the rest of a class, interface or alias.
        TPAR_D = 99, TPAR_E = 100, TPAR_K = 101, TPAR_T = 102, TPAR_C = 103,
        IFACEB = 105, ENUMBD = 106, NSBD = 107, SIGNATURE = 108, TASSERT = 109, TOBJ = 110, MAPK = 112, INDEXSIG = 113,
        TARR = 114, TIDX = 115, TFN = 116, JSXE = 117, JSXX = 118, TTPL = 119, TCALL = 120, FNKEY = 121,
        // From here on the loop leaves the straight path. The first ten are those of skel_tables.rs.
        RARE = 192, R_TBR = 203, R_CUT = 204, R_INDEX = 205, R_TFN = 206, R_LA = 207, R_LABEL = 208, R_TUPLE = 209, R_LATE = 210, R_FNKEY = 211,
        R_KW = 255,
    }
}

const fn type_ctx(ctx: u8) -> bool {
    ctx & 0xF8 == 16
}

/// What a state set in advance means to everybody who does not wait for it.
const fn plain(p: u8) -> u8 {
    match p {
        st2::PCLSD | st2::PCLSE | st2::PIFACE | st2::PENUM | st2::PNS | st2::TNAME | st2::BANG | st2::OPT => st::VALUE,
        st2::PBODYD => st::BODYD,
        st2::PBODYE => st::BODYE,
        st2::PBODYM => st::BODYM,
        p => p,
    }
}

const fn open_ts(ki: u8, la: u8, ctx: u8, c: u8) -> u8 {
    use st::*;
    let p0 = canon(c);
    if ki == 2 {
        match p0 {
            st2::PBODYD => return op::FNB_D,
            st2::PBODYE => return op::FNB_E,
            st2::PBODYM => return op::FNB_M,
            st2::PCLSD => return op::CLASS_D,
            st2::PCLSE => return op::CLASS_E,
            st2::PIFACE => return op3::IFACEB,
            st2::PENUM => return op3::ENUMBD,
            st2::PNS => return op3::NSBD,
            _ => {}
        }
    }
    // Behind `name?` where that is no member: a conditional after all.
    if (ki == 0 || ki == 4) && c == sx::KEYEND && !matches!(ctx, cx::CLASS | cx::OBJECT | cx::MEMBERS) {
        return op3::R_LATE;
    }
    let p = plain(p0);
    // The state behind parameters has served once there is a return type.
    let done = matches!(p, VALUE | N1 | N2 | NSTAR | KEYEND | BINDEND | ARROWEND | BODYD | BODYE | BODYM);
    if type_ctx(ctx) {
        return match ki {
            // The word `import` leaves the state of a dot.
            0 => {
                if p == DOT {
                    op3::TCALL
                } else if done {
                    op3::R_CUT
                } else if la != 1 {
                    op3::TGROUP
                } else if ctx == cx::REGION {
                    op3::R_TFN
                } else {
                    op3::TFN
                }
            }
            1 => if done { op3::R_TBR } else { op3::R_TUPLE },
            2 => if done { op3::R_CUT } else { op3::TOBJ },
            3 => op3::TTPL,
            4 => if p0 == st2::TNAME { op3::TPAR_C } else if done { op3::TARGS } else { op3::TPAR_T },
            _ => op::ERR,
        };
    }
    // `null(`, `delete(`, `delete<`: names of methods, or not.
    let word = matches!(c, cls::LIT | cls::THIS | cls::SUPER | cls::UNOP | cls::VAR | cls::IN | cls::REL | cls::EXTENDS | cls::DEFAULT)
        || matches!(p, HEADKW | FORKW | BRK | CATCH | SWKW | NEW | CLASSKW | FNX | EXPORT | IMPORT | YIELD)
        || matches!(c, cls::ELSE | cls::DO | cls::TRY | cls::FINALLY | cls::RETURN | cls::THROW | cls::CASE | cls::AWAIT);
    if ctx == cx::MEMBERS {
        return match ki {
            0 | 4 if word && p != NEW => op3::RARE + (op::R_KWNAME - op::RARE),
            0 => op3::SIGNATURE,
            1 => op3::R_INDEX,
            4 => op3::TPAR_K,
            6 => op3::R_FNKEY,
            _ => op::ERR,
        };
    }
    if ctx == cx::MAPPED {
        return op::ERR;
    }
    if ctx == cx::JSX {
        return match ki {
            2 => op3::JSXX,
            4 => op3::TARGS,
            _ => op::ERR,
        };
    }
    let members = ctx == cx::OBJECT || ctx == cx::CLASS;
    if ki == 6 && members && matches!(p, OPEN | COMMA | STMT | VALUE | KEYEND | st2::MOD) {
        return op3::R_FNKEY;
    }
    // `readonly(a)`: a function of that name
    let p = if c == cls::TOPC { VALUE } else { p };
    if members && word && (ki == 0 || ki == 4) {
        return op3::RARE + (op::R_KWNAME - op::RARE);
    }
    // Parameters without a body end a declaration.
    let p = if ki != 2 && matches!(p, BODYD | BODYE | BODYM) { VALUE } else { p };
    if ki == 4 {
        return match p0 {
            _ if c == cls::TOPC => op3::TARGS,
            FND => op3::TPAR_D,
            FNE | FNX => op3::TPAR_E,
            st2::TNAME | CLASSKW => op3::TPAR_C,
            NSTAR if members => op3::RARE + (op::R_NSTAR - op::RARE),
            N1 | N2 | KEYEND if members => op3::TPAR_K,
            VALUE | N1 | N2 | NSTAR | DOT | st2::BANG => op3::TARGS,
            _ => op3::R_LA,
        };
    }
    if ctx == cx::ENUM && ki == 1 && matches!(p, OPEN | COMMA) {
        return op::COMPUTED;
    }
    // Decorators take operands, modifiers are the start of what they modify.
    let p = match p {
        st2::AT => BIN,
        st2::MOD => if members { STATIC } else { STMT },
        p => p,
    };
    if ctx == cx::PARAMS && ki != 0 && ki != 3 && p == STMT {
        // `private {a}` is an error; `@A() [a]`
        return if ki == 1 { op::ARRBIND } else { op::OBJBIND };
    }
    if ki == 0 && ctx == cx::CLASS && p == VALUE && p0 == st2::OPT {
        return op::PARAMS_M;
    }
    if ki == 2 && c == cls::COMMA && ctx == cx::STMT && la == 0 {
        // `import a, { b }` or an object
        return op3::RARE + (op::R_COMMA - op::RARE);
    }
    let o = crate::skel_tables::open_role(ki, la, cx::old(ctx), p);
    if ctx == cx::CLASS && o == op::COMPUTED {
        return op3::R_INDEX;
    }
    if o >= op::RARE && o < op::RARE + 16 { op3::RARE + (o - op::RARE) } else { o }
}

/// The same in a region behind a colon, which is a type if the frame says so.
const fn open_may(ki: u8, la: u8, ctx: u8, c: u8) -> u8 {
    if cx::plain_colons(ctx) {
        return open_ts(ki, la, ctx, c);
    }
    if ctx == cx::STMT || ctx == cx::SWITCH {
        // `a: {` is a label or an annotation; `a: for (` is a label.
        if ki == 2 && c == cls::COLON || matches!(canon(c), st::HEADKW | st::FORKW | st::SWKW | st::STMT) {
            return op3::R_LABEL;
        }
    }
    open_ts(ki, la, cx::REGION, c)
}

pub const T_LEN: usize = 1 << 19;
/// `[marks of the regions around][group][lookahead][context][state]`
pub static T: std::sync::LazyLock<Box<[u8; T_LEN]>> = std::sync::LazyLock::new(|| {
    let mut t: Box<[u8; T_LEN]> = vec![0u8; T_LEN].into_boxed_slice().try_into().unwrap();
    for (i, e) in t.iter_mut().enumerate() {
        let (marks, ki, la, ctx, p) = (i >> 17, (i >> 14 & 7) as u8, (i >> 12 & 3) as u8, (i >> 7 & 31) as u8, (i & 127) as u8);
        if ki == 7 {
            *e = op3::R_KW;
            continue;
        }
        if ki == 5 {
            *e = op3::JSXE;
            continue;
        }
        let o = match marks {
            0 => open_ts(ki, la, ctx, p),
            3 => open_may(ki, la, ctx, p),
            _ => open_ts(ki, la, cx::REGION, p),
        };
        *e = match (ki, o) {
            (6, op::FND) => op3::FND + (ctx & 15),
            (6, op::FNE) => op3::FNE + (ctx & 15),
            _ => o,
        };
    }
    t
});

/// Bits of an opener's row beyond its fields.
pub mod rowbit {
    /// Opens nothing.
    pub const FLAT: u32 = 1 << 30;
}
/// `role | state behind the closer << 8 | context of the new frame << 23 | rowbit`
pub static OPEN: [u32; 256] = {
    use crate::skel_tables::OPEN as OLD;
    let mut t = [ERROR as u32 | (cls::ERR as u32) << 8 | (cx::GROUP as u32) << 23; 256];
    let mut i = 0;
    while i < 64 {
        t[i] = OLD[i][0] as u32 | (raw(OLD[i][2]) as u32) << 8 | (cx::new(OLD[i][1]) as u32) << 23;
        i += 1;
    }
    let mut c = 0;
    while c < 16 {
        t[op3::FND as usize + c] = FN_DECL as u32 | (sx::FND as u32) << 8 | rowbit::FLAT;
        t[op3::FNE as usize + c] = FN_EXPR as u32 | (sx::FNE as u32) << 8 | rowbit::FLAT;
        c += 1;
    }
    macro_rules! m { ($($o:ident => $r:ident $c:ident $a:expr,)+) => { $(t[op3::$o as usize] = $r as u32 | ($a as u32) << 8 | (cx::$c as u32) << 23;)+ } }
    m! {
        TGROUP => TGROUP TYPE sx::VALUE, TTUPLE => TTUPLE TUPLE sx::VALUE, TARGS => TARGS TYPE sx::VALUE,
        TPAR_D => TPARAMS TPARAMS sx::FND, TPAR_E => TPARAMS TPARAMS sx::FNE, TPAR_K => TPARAMS TPARAMS sx::KEYEND,
        TPAR_T => TPARAMS TPARAMS sx::EXPR, TPAR_C => TPARAMS TPARAMS sx::VALUE,
        IFACEB => IFACE_BODY MEMBERS sx::STMT, ENUMBD => ENUM_BODY ENUM sx::STMT, NSBD => NS_BODY STMT sx::STMT,
        SIGNATURE => PARAMS PARAMS sx::VALUE, TASSERT => TASSERT TYPE cls::UNOP, TOBJ => TOBJECT MEMBERS sx::VALUE,
        MAPK => MAPKEY MAPKEY sx::VALUE, INDEXSIG => INDEXSIG INDEXSIG sx::VALUE,
        TARR => TARRAY TYPE sx::VALUE, TIDX => TINDEX TYPE sx::VALUE, TFN => TFNPARAMS PARAMS sx::VALUE,
        JSXE => JSX_ELEM JSX sx::VALUE, JSXX => JSX_EXPR GROUP sx::EXPR, TTPL => TPL_HEAD TYPE sx::VALUE, TCALL => CALL LIST sx::VALUE,
    }
    t[op3::FNKEY as usize] = KEY as u32 | rowbit::FLAT;
    t[op::ISPECS as usize] = IMPORT_SPECS as u32 | (sx::VALUE as u32) << 8 | (cx::IMPORTS as u32) << 23;
    t
};

/// A table of 16 columns and one of 16 rows whose product answers eight questions about a byte below 128. Each question is
/// a set of low nibbles times a set of high ones.
pub const fn rects(sets: &[(u8, &[u8], &[u8])]) -> ([u8; 16], [u8; 16]) {
    let (mut cols, mut rows) = ([0u8; 16], [0u8; 16]);
    let mut i = 0;
    while i < sets.len() {
        let (bits, c, r) = sets[i];
        let mut j = 0;
        while j < c.len() {
            cols[c[j] as usize] |= bits;
            j += 1;
        }
        let mut j = 0;
        while j < r.len() {
            rows[r[j] as usize] |= bits;
            j += 1;
        }
        i += 1;
    }
    (cols, rows)
}

/// What the state in front of a token says.
pub mod side {
    consts! {
        /// A name here is a key if the frame has keys (two halves), or bound if it is a list of bindings, or bound anywhere.
        KEYA = 1, KEYB = 2, BIND = 4, ANY = 8,
        /// Nothing complete stands before it; it does not stand behind `typeof`, so that a type may start or go on here.
        OPEN = 16, TYPE = 32,
        /// An operand is complete; a statement or member may start.
        DONE = 64, FRESH = 128,
        /// Stored the other way round
        FLIP = 48,
        PLACES = 15,
    }
}
const SIDE: ([u8; 16], [u8; 16]) = rects(&[
    // Names, literals, `static`, `async`, closers and what is set in advance
    (side::KEYA, &[2, 3, 4, 5, 6, 7, 8, 9, 10, 14], &[2, 5, 6, 7]),
    // `{ ; ,` and modifiers
    (side::KEYB, &[2, 11, 13], &[0, 3]),
    // Openers, `: , ...`, modifiers
    (side::BIND, &[0, 1, 2, 3, 4, 5, 10, 11, 13], &[0, 3, 6, 7]),
    // `class function async import const let var type`
    (side::ANY, &[11, 12, 13, 14], &[2, 3, 5, 6, 7]),
    (side::OPEN | side::DONE, &[3, 4, 5, 6, 7, 8, 9, 10], &[2, 5, 6, 7]),
    (side::TYPE, &[0], &[2]),
    // `( { ; : else do`
    (side::FRESH, &[0, 2, 5, 10, 11], &[0, 3]),
]);
pub static SIDE_COL: [u8; 16] = SIDE.0;
pub static SIDE_ROW: [u8; 16] = SIDE.1;
pub const fn side_of(state: u8) -> u8 {
    SIDE.0[(state & 15) as usize] & SIDE.1[(state >> 4) as usize] ^ side::FLIP
}

/// Under which condition a class means something else: `side::OPEN`, `TYPE`, `DONE` and `FRESH`, or one of the frame.
pub mod when {
    consts! {
        /// Commas separate elements, `...` spreads, colons announce types.
        COMMA = 1, SPREAD = 2, COLON = 4,
        FRAMES = 7,
        /// An operator, if it means something else.
        OPERATOR = 8,
        /// What is added to the class then.
        MORE = 160,
    }
}
const WHEN: ([u8; 16], [u8; 16]) = rects(&[
    (when::COMMA, &[13], &[0]),
    (when::SPREAD, &[1], &[6]),
    (when::COLON, &[10], &[0]),
    // `, => | & in typeof`, names, `new keyof extends`. Closers and literals are in it because it has to be a rectangle.
    (side::TYPE, &[0, 4, 5, 7, 8, 10, 13, 15], &[0, 1, 2, 4]),
    (side::OPEN, &[11], &[4]),
    (side::DONE, &[3], &[2]),
    (side::FRESH, &[11], &[0]),
    (when::OPERATOR, &[10, 11], &[4]),
]);
pub static WHEN_COL: [u8; 16] = WHEN.0;
pub static WHEN_ROW: [u8; 16] = WHEN.1;

/// What there is to do about a class.
pub mod work {
    use super::side;
    consts! {
        /// `new`, `,`: a look at what follows, if they mean what they usually do.
        USUAL = 4,
        /// `return`, `throw`, `yield`: always.
        WORD = 8,
        /// `+` and `-` behind nothing complete are signs after all.
        SIGN = side::OPEN,
        /// `|` and `&` have the level they have in types.
        BARS = 32,
        /// Can start a statement or member. Classes behind `@` have to be excluded.
        STARTS = side::DONE,
        COLON = 128,
    }
}
const WORK: ([u8; 16], [u8; 16]) = rects(&[
    (work::USUAL, &[13, 15], &[0, 2]),
    (work::WORD, &[4, 5, 12], &[3]),
    (work::SIGN, &[12], &[1]),
    (work::BARS, &[5, 7], &[1]),
    (work::STARTS, &[0, 1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], &[2, 3, 4]),
    (work::COLON, &[10], &[0]),
]);
pub static WORK_COL: [u8; 16] = WORK.0;
pub static WORK_ROW: [u8; 16] = WORK.1;

/// What places of `side` a frame has, and what a key with nothing behind it is: 16 `SHORT`, 32 `SHORT_BIND`.
pub static FRAME: [u8; 32] = {
    use side::*;
    let mut t = [ANY; 32];
    let keys = [cx::OBJECT, cx::OBJBIND, cx::OBJTGT, cx::SPECS, cx::IMPORTS, cx::CLASS, cx::MEMBERS, cx::ENUM];
    let mut i = 0;
    while i < keys.len() {
        t[keys[i] as usize] |= KEYA | KEYB;
        i += 1;
    }
    let bind = [cx::OBJBIND, cx::PARAMS, cx::TPARAMS, cx::MAPKEY, cx::INDEXSIG];
    let mut i = 0;
    while i < bind.len() {
        t[bind[i] as usize] |= BIND;
        i += 1;
    }
    t[cx::OBJECT as usize] |= 16;
    t[cx::OBJTGT as usize] |= 16;
    t[cx::SPECS as usize] |= 16;
    t[cx::OBJBIND as usize] |= 32;
    t[cx::IMPORTS as usize] |= 32;
    t[cx::JSX as usize] = 0;
    t
};
/// `, } =`: a key in front of them stands alone.
pub static ALONE: [u8; 16] = {
    let mut t = [0; 16];
    t[cls::RC as usize] = 48;
    t[cls::COMMA as usize] = 48;
    t[cls::EQ as usize] = 48;
    t
};
/// The role of a name by its place. A key in a pattern stands where a binding might.
pub static PLACE: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = 1;
    while i < 16 {
        t[i] = if i as u8 & (side::KEYA | side::KEYB) != 0 { alias::KEY } else { alias::BIND };
        i += 1;
    }
    t
};
/// Facts about frames: conditions of `when`, the kind of `=` behind a declaration, whether a line break ends things.
pub mod frame {
    consts! {
        KIND = 48,
        /// The body of a class
        CLASS = 64,
        /// Statements
        LINES = 128,
    }
}
pub static FRAME2: [u8; 32] = {
    use when::*;
    let mut t = [SPREAD | COLON | 16; 32];
    let comma = [cx::OBJECT, cx::OBJBIND, cx::OBJTGT, cx::LIST, cx::ARRTGT, cx::PARAMS, cx::SPECS, cx::IMPORTS, cx::CLASS, cx::ENUM];
    let mut i = 0;
    while i < comma.len() {
        t[comma[i] as usize] |= COMMA;
        i += 1;
    }
    let rest = [cx::PARAMS, cx::OBJBIND, cx::OBJTGT, cx::ARRTGT, cx::TUPLE];
    let mut i = 0;
    while i < rest.len() {
        t[rest[i] as usize] &= !SPREAD;
        i += 1;
    }
    let plain = [cx::OBJECT, cx::OBJBIND, cx::OBJTGT, cx::JSX];
    let mut i = 0;
    while i < plain.len() {
        t[plain[i] as usize] &= !COLON;
        i += 1;
    }
    let init = [cx::STMT, cx::SWITCH, cx::FORHEAD, cx::ENUM];
    let mut i = 0;
    while i < init.len() {
        t[init[i] as usize] &= !frame::KIND;
        i += 1;
    }
    let mut i = 16;
    while i < 24 {
        t[i] |= 48;
        i += 1;
    }
    t[cx::CLASS as usize] = t[cx::CLASS as usize] & !frame::KIND | 32 | frame::CLASS;
    t[cx::STMT as usize] |= frame::LINES;
    t[cx::SWITCH as usize] |= frame::LINES;
    t
};
/// By bits 3 to 6 of a context: whether it is a type, all bits or none.
pub static TYPED: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = 0;
    while i < 16 {
        let (group, marks) = (i & 3, (i as u8 >> 2) * cx::MAY);
        if group >= 2 || marks & cx::SURE != 0 || marks != 0 && group == 0 {
            t[i] = 0xFF;
        }
        i += 1;
    }
    t
};
/// The same: which bits of `side` count. Names in the region of a type are neither keys nor bindings.
pub static PASS: [u8; 16] = {
    let mut t = [!side::TYPE; 16];
    let mut i = 0;
    while i < 16 {
        if TYPED[i] != 0 {
            t[i] = if i >> 2 != 0 { !side::PLACES } else { 0xFF };
        }
        i += 1;
    }
    t
};

/// What a list of plain types consists of, as columns and rows of the class: names, literals, `.`, `,`, `|`, `&`,
/// `=`, `extends`, `keyof`.
pub static PLAIN_COL: [u8; 16] = {
    let mut t = [0u8; 16];
    let sets: [(&[u8], u8); 4] = [
        (&[cls::COMMA, cls::EQ], 1),
        (&[cls::BOR, cls::BAND], 2),
        (&[cls::ID, cls::STR, cls::NUM, cls::LIT, cls::THIS], 4),
        (&[cls::DOT, cls::EXTENDS, cls::TOPC], 8),
    ];
    let mut i = 0;
    while i < 4 {
        let mut j = 0;
        while j < sets[i].0.len() {
            t[(sets[i].0[j] & 15) as usize] |= sets[i].1;
            j += 1;
        }
        i += 1;
    }
    t
};
pub static PLAIN_ROW: [u8; 16] = [1, 2, 4, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Highest level that ends a right side, by role.
pub static BOUND: [u8; 256] = {
    use cls::*;
    let mut t = [lev::POW; 256];
    macro_rules! m { ($($r:expr => $l:expr),+ $(,)?) => { $(t[$r as usize] = $l;)+ } }
    m! {
        EQ => lev::COMMA, ASOP => lev::COMMA, crate::roles::ARROW => lev::COMMA, COND_C => lev::COMMA, INIT => lev::COMMA,
        crate::roles::DEFAULT => lev::COMMA, FIELD => lev::COMMA,
        OROR => NULLISH - EOF, NULLISH => NULLISH - EOF, ANDAND => ANDAND - EOF, BOR => BOR - EOF, XOR => XOR - EOF, BAND => BAND - EOF,
        EQL => EQL - EOF, REL => IN - EOF, IN => IN - EOF, SHIFT => SHIFT - EOF, ADD => ADD - EOF, STAR => MUL - EOF, MUL => MUL - EOF,
        POW => MUL - EOF,
        TASSIGN => lev::GAP, crate::roles::TARROW => lev::GAP, TAS => lev::GAP, TIS => lev::GAP, alias::TCOND_C => lev::GAP,
        TCONSTRAINT => lev::GAP, TDEFAULT => lev::GAP, MAP_IN => lev::GAP, MAP_AS => lev::GAP,
        TUNION => lev::TBOR, TINTER => lev::TBAND, alias::TNEG => lev::TBAND,
        alias::INIT => lev::COMMA, alias::DEFAULT => lev::COMMA, alias::FIELD => lev::COMMA, alias::TDEFAULT => lev::GAP,
    }
    t
};
