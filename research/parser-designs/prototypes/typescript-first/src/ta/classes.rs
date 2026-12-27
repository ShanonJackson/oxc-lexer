//! What the automaton for TypeScript and JSX reads: a class per token, which is at the same time the column of its table.
//! The order matters: closers, then openers, then the openers whose brackets only the pre-pass can see.
use crate::kinds as k;
use crate::roles;

macro_rules! classes {
    ($($n:ident $r:ident,)+) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u8)]
        enum Number { $($n),+ }
        $(pub const $n: u8 = Number::$n as u8;)+
        /// Name, value and the role a class has when the grammar gives none.
        pub static CLASSES: &[(&str, u8, u8)] = &[$((stringify!($n), $n, roles::$r)),+];
    };
}
classes! {
    EOF NONE,
    // Closers. RA is the `>` of a type list, JTE the end of a JSX element, COLC the `:` of a conditional or `case`.
    RP CLOSE, RB CLOSE, RC CLOSE, TT TPL_TAIL, RA CLOSE, JTE CLOSE, COLC COND_C,
    // Openers. LPA: a `(` with `) =>` or the like at its end. LB0 at the start of a line, LBE `[]`, LBI `[a:`, LBM `[a in`.
    // LA0: `<` at the start of a line. LAG: a `<` whose list stands in front of an LPA.
    LP GROUP, LPA ARROW_PARAMS, LB ARRAY, LB0 ARRAY, LBE ARRAY, LBI ARRAY, LBM ARRAY, LC OBJECT, TH TPL_HEAD, LA TARGS, LA0 TPARAMS, LAG TPARAMS,
    JLT JSX_ELEM,
    // From here to CASE, openers of frames that the pre-pass finds: it raises the depth inside of them. QUES, QUEX and CASE
    // end with their colon, the others in front of a token. QUEX: `?` of a conditional type. COLF: the `:` in front of the
    // return type of an arrow function. ASTYPE: `as` and `satisfies`. CEXT: `extends` of a conditional type. FN and CLASS:
    // up to the body.
    QUES COND_Q, QUEX COND_Q, COLF ANNOT, ASTYPE TAS, CEXT TEXTENDS, FN FN_EXPR, CLASS CLASS_EXPR, CASE CASE,
    // From FN to EXTENDS: words that are names if nothing that belongs to them follows.
    STATIC STATIC, ASYNC ASYNC, NEW NEW, EXTENDS EXTENDS,
    // Names: any, in front of `:`, `=>`, `(` or `<`, `is`, `as`
    ID REF, OF REF, FROM FROM, IDC REF, IDA BIND, IDP REF, IDIS REF, IDAS IMPORTED, AS AS,
    PRIV NAME, STR LIT, NUM LIT, LIT LIT, TPL LIT, THIS THIS,
    SEMI SEMI, TM TPL_MID, COMMA SEP, DOT DOT, EQ ASSIGN, UNOP UNARY, BANG UNARY,
    ANDAND BIN, OROR BIN, EQL BIN, ADD BIN, REL BIN, VAR VAR, IF IF, COLON PROP_COLON, QDOT QDOT, NULLISH BIN,
    SPREAD SPREAD, RETURN RETURN, RET0 RETURN, THROW THROW, ARROW ARROW, YIELD YIELD, YIELD0 YIELD, INCDEC POSTFIX, INC0 PREFIX,
    BREAK BREAK, CONTINUE CONTINUE, LBL LABEL, ASOP ASSIGN, SLASH BIN, STAR STAR, KWOP UNARY, TYPEOF UNARY, INSTOF BIN, IN BIN,
    SHIFT BIN, BOR BIN, XOR BIN, BAND BIN, POW BIN, AWAIT AWAIT, SUPER SUPER,
    ELSE ELSE, FOR FOR, WHILE WHILE, WITH WITH, DO DO, DEBUGGER DEBUGGER, TRY TRY, CATCH CATCH, FINALLY FINALLY,
    SWITCH SWITCH, DEFAULT DEFAULT_CASE, IMPORT IMPORT, EXPORT EXPORT,
    // TypeScript: `?` as a mark, modifiers, `keyof` and the like, the words that start a declaration, `type` in imports
    QM OPT, MOD MOD, TOPW TOP, INFER TINFER, IS TIS, ASSERTS TASSERTS, IMPL IMPLEMENTS, DTYPE TYPE_DECL, DIFACE INTERFACE, DNS NAMESPACE,
    DENUM ENUM, TONLY TYPE_ONLY, AT DECORATOR,
    // JSX: `<` of a closing tag, text
    JCL JSX_CLOSE_LT, JTXT JSX_TEXT,
    BAD ERROR,
}
pub const COLS: usize = 120;
const _: () = assert!(BAD as usize + 1 <= COLS);
/// In the grammar, the closer of a bracket that ends in front of some token instead of with one.
pub const NIL: u8 = 255;

/// Not a class: from here on, words that `words` settles. The lower bits tell which, see `words::TABLE`.
pub const LOOK: u8 = 128;

pub const fn opens(class: u8) -> bool {
    class >= LP && class <= CASE
}
pub const fn closes(class: u8) -> bool {
    class >= RP && class <= COLC
}
/// Openers of frames that end in front of a token.
pub const fn unclosed(class: u8) -> bool {
    class >= COLF && class <= CLASS
}

/// How a role written with a suffix differs from the role itself.
pub const PLAIN: u8 = 0;
/// `_T`: behind a type, which it ends.
pub const T: u8 = 1;


/// How tightly a token holds to what stands before it: 0 closes its frame, 1 ends a statement, 2 is a comma, 3 to 14
/// are operators, 15 is everything else.
pub fn level(class: u8, role: u8, variant: u8) -> u8 {
    use roles::*;
    match class {
        RP..=COLC | EOF => 0,
        self::SEMI | TM => 1,
        COMMA => 2,
        QUES | QUEX => 3,
        _ if variant == T => 2,
        _ => match role {
            FOR_IN | FOR_OF => 1,
            MAP_AS => 2,
            TEXTENDS => 4,
            TUNION => 6,
            TINTER => 8,
            TAS => 10,
            BIN => match class {
                OROR | NULLISH => 4,
                ANDAND => 5,
                BOR => 6,
                XOR => 7,
                BAND => 8,
                EQL => 9,
                REL | INSTOF | IN => 10,
                SHIFT => 11,
                ADD => 12,
                SLASH | self::STAR => 13,
                POW => 14,
                _ => unreachable!(),
            },
            _ => 15,
        },
    }
}
/// The highest level that ends the right side of a token.
pub fn bound(class: u8, role: u8) -> u8 {
    use roles::*;
    match class {
        self::LP..=self::CASE => 0,
        POW => 13,
        _ => match role {
            BIN | TUNION | TINTER => level(class, role, PLAIN),
            ANNOT | TASSIGN | TDEFAULT | TCONSTRAINT | TIS | TARROW | MAP_IN | MAP_AS | COND_C | ASSIGN | INIT | roles::DEFAULT | FIELD | roles::ARROW | roles::YIELD | YIELD_STAR | roles::SPREAD | REST | SEP | DSEP | SEQ
            | PROP_COLON => 2,
            roles::SEMI | EMPTY | FOR_SEMI | TPL_MID | roles::VAR | roles::RETURN | roles::THROW | roles::BREAK | roles::CONTINUE
            | roles::DEBUGGER | roles::IMPORT | roles::EXPORT | EXPORT_DEFAULT | FOR_IN | FOR_OF | LABEL_COLON | CASE_COLON => 1,
            _ => 14,
        },
    }
}

/// Tokens in the grammar's spelling.
pub static SPELLED: &[(&str, u8)] = &[
    ("(", LP), (")", RP), ("[", LB), ("]", RB), ("{", LC), ("}", RC), (";", SEMI), (",", COMMA), (":", COLON), ("?", QUES), ("=", EQ),
    ("=>", ARROW), (".", DOT), ("?.", QDOT), ("...", SPREAD), ("<", LA), (">", RA), ("|", BOR), ("&", BAND), ("!", BANG), ("/", SLASH),
    ("@", AT), ("*", STAR),
];

/// The class of a kind, before anything around it is looked at.
pub static KC: [u8; 256] = {
    use k::*;
    let mut t = [BAD; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = self::$c;)+)+ } }
    m! {
        // Names with escapes are left to recursive descent.
        Eof => EOF, Hashbang => TM, Ident => ID, IdentEscaped => BAD, KwOf => OF, KwFrom => FROM, String | StringCooked => STR,
        KwAny | KwBigInt | KwBoolean | KwIntrinsic | KwNever | KwNumber | KwObject | KwPackage | KwRequire | KwString | KwSymbol | KwUndefined
            | KwUnknown => ID,
        Number | BigInt | Decimal | Float | Binary | Octal | Hex => NUM, PrivateIdent | PrivateIdentEscaped => PRIV,
        RegExp | KwNull | KwTrue | KwFalse => LIT, TemplateNoSub | TemplateNoSubCooked => TPL,
        TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM, TemplateTail | TemplateTailCooked => TT,
        LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB, RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI,
        Comma => COMMA, Colon => COLON, Question => QUES, OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW, Lt | Le | Ge | Gt => REL,
        KwInstanceof => INSTOF, KwIn => IN, Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang => BANG, Tilde => UNOP,
        KwTypeof => TYPEOF, KwDelete => KWOP, Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star => STAR, StarStar => POW,
        Slash | Percent => SLASH, Amp => BAND, AmpAmp => ANDAND, Pipe => BOR, PipePipe => OROR, Caret => XOR,
        LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwConst | KwVar => VAR, KwContinue => CONTINUE,
        KwDebugger => DEBUGGER, KwDefault => DEFAULT, KwDo => DO, KwElse => ELSE, KwExport => EXPORT, KwExtends => EXTENDS,
        KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwImport => IMPORT, KwNew => NEW, KwReturn => RETURN,
        KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE, KwWith => WITH,
        KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC, KwAwait => AWAIT, At => AT,
        JsxLt => JLT, JsxTagEnd => JTE, JsxText => JTXT,
        KwVoid => KWOP,
    }
    let mut i = 0;
    while i < super::words::GROUPS.len() {
        let (k, g) = super::words::GROUPS[i];
        t[k as usize] = LOOK + g;
        i += 1;
    }
    t
};

/// A set of classes for `rect`: a column per low half, a bit in it per high half.
pub const fn set(v: &[u8]) -> [u8; 16] {
    let mut t = [0; 16];
    let mut i = 0;
    while i < v.len() {
        t[v[i] as usize & 15] |= 1 << (v[i] >> 4);
        i += 1;
    }
    t
}
pub static HALVES: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
pub const fn has(set: &[u8; 16], class: u8) -> bool {
    set[class as usize & 15] >> (class >> 4) & 1 != 0
}
/// What a type can end with, among other things.
pub static ENDERS: [u8; 16] =
    set(&[RP, RB, RC, TT, RA, JTE, ID, OF, FROM, IDC, IDA, IDP, IDIS, IDAS, PRIV, STR, NUM, LIT, TPL, THIS, SUPER, KWOP]);
/// What ends a type wherever it stands. A closer in the frame of the type is the one of the bracket around it.
pub static STOPS: [u8; 16] = set(&[
    EOF, RP, RB, RC, TT, RA, JTE, COLC, QUES, COLF, ASTYPE, AS, SEMI, TM, COMMA, COLON, EQ, ASOP, ARROW, OROR, NULLISH, ANDAND, EQL, REL, IN, INSTOF, SHIFT, STAR, SLASH,
    POW, XOR, QM,
]);
/// What goes on with a type behind something in `ENDERS`. All that is in no set ends it there: a brace, a name on the next line.
pub static GOES_ON: [u8; 16] = set(&[DOT, LA, LPA, LB, LBE, LBI, LBM, BOR, BAND, EXTENDS, CEXT, QUEX, IS]);
/// What can stand in a type list, outside of brackets inside of it.
pub static IN_LIST: [u8; 16] = set(&[
    COMMA, EQ, BOR, BAND, ID, OF, FROM, IDC, IDA, IDP, IDIS, AS, PRIV, STR, NUM, LIT, TPL, THIS, DOT, EXTENDS, TOPW, MOD, INFER, IS, ASSERTS, KWOP, TYPEOF,
    NEW, IMPORT, IN, VAR, TONLY, ARROW, LP, LPA, LB, LB0, LBE, LBI, LBM, LC, TH,
]);
/// Where a line break behind or in front of the token may matter.
pub static TURN: [u8; 16] = set(&[RETURN, YIELD, BREAK, CONTINUE, INCDEC, LB]);
/// What cannot stand between `extends` and the `?` of a conditional type, and `extends`.
pub static LEFT_STOPS: [u8; 16] = set(&[
    EOF, EXTENDS, SEMI, COMMA, EQ, ASOP, OROR, ANDAND, NULLISH, EQL, REL, COLON, QUES, RETURN, BANG, SLASH, STAR, UNOP, CASE, FN, CLASS, IF, WHILE,
    RC, INCDEC, SPREAD, COLC, COLF,
]);
