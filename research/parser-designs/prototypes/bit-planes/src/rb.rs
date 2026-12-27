//! Role codes of the bit plane parser: the token's kind where that says it all, so that most planes of the
//! kinds pass through unchanged; free kind codes for what the tokens around decide; and for brackets
//! `1ttt cccc`, where `cccc` is the context the bracket opens (`cb`).
//!
//! `NORMB` maps a code to the role number of `roles.rs`, which `cmp` compares.
use crate::roles as r;

/// Frame contexts, laid out so that the questions `planes2` asks are one or two bits.
pub mod cb {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        // no separators; bit 2: `=` behind a name initialises a variable
        GROUP = 0, COND = 1, CASE = 2, TPL = 3, STMT = 4, SWITCH = 5, FORHEAD = 6,
        // commas separate; bit 2: `...` is a rest, bit 1: has keys, bits 2 and 0: binds names
        LIST = 8, CLASS = 9, OBJECT = 10, SPECS = 11, ARRTGT = 12, PARAMS = 13, OBJTGT = 14, OBJBIND = 15,
    }
}

macro_rules! codes {
    ($($name:ident = $v:expr),+ $(,)?) => {
        $(pub const $name: u8 = $v;)+
        const NAMED: &[(u8, u8)] = &[$(($v, r::$name)),+];
    };
}

codes! {
    // kinds; where several kinds share a role this is the one recursive descent writes
    NONE = 0x00, REF = 0x01, LIT = 0x05, TPL_MID = 0x09, TPL_TAIL = 0x0A, CLOSE = 0x21, DOT = 0x26, SPREAD = 0x27, SEMI = 0x28, SEQ = 0x29,
    PROP_COLON = 0x2A, COND_C = 0x2B, QDOT = 0x2C, ARROW = 0x2F, ASSIGN = 0x34, UNARY = 0x37, POSTFIX = 0x3B, BIN = 0x48,
    BREAK = 0x80, CATCH = 0x82, CONTINUE = 0x85, DEBUGGER = 0x86, DO = 0x89, ELSE = 0x8A, EXPORT = 0x8C,
    EXTENDS = 0x8D, FINALLY = 0x8F, FOR = 0x90, FN_EXPR = 0x91, IF = 0x92, IMPORT = 0x93, NEW = 0x96, RETURN = 0x98, SUPER = 0x99,
    SWITCH = 0x9A, THIS = 0x9B, THROW = 0x9C, TRY = 0x9E, VAR = 0xA0, WHILE = 0xA2, WITH = 0xA3, YIELD = 0xA4, STATIC = 0xA6, ASYNC = 0xA7,
    AWAIT = 0xA8,
    // decided by the tokens around
    NAME = 0x60, KEY = 0x61, BIND = 0x62, SHORT = 0x63, SHORT_BIND = 0x64, TAGGED = 0x65, LABEL = 0x66,
    REST = 0x67, EMPTY = 0x68, SEP = 0x69, LABEL_COLON = 0x6A, CASE_COLON = 0x6B,
    INIT = 0x74, DEFAULT = 0x75, FIELD = 0x76, PREFIX = 0x7B,
    DSEP = 0x5A, GET = 0x5B, SET = 0x5C, METHOD_STAR = 0x5D, YIELD_STAR = 0x5E, FN_STAR = 0x5F, META = 0x6C, IMPORT_CALL = 0x6D, FOR_SEMI = 0x6E,
    FOR_AWAIT = 0x6F, FOR_IN = 0x70, FOR_OF = 0x71, DO_WHILE = 0x72, EXPORT_DEFAULT = 0x73, DEFAULT_CASE = 0x77, HASHBANG = 0x78, FN_DECL = 0x79,
    CLASS_DECL = 0x7C, CLASS_EXPR = 0x7F, IMPORTED = 0x0B, EXPORTED = 0x0C, FROM = 0x0D, AS = 0x0E, STAR = 0x0F, SOURCE = 0x1C, ERROR = 0x1D,
    // openers
    CASE = 0xB2, COND_Q = 0xB1, CALL = 0xB8, NEWARGS = 0xC8, ARRAY = 0xD8, CLASS_BODY = 0xB9, OBJECT = 0xBA, ATTRS = 0xCA, IMPORT_SPECS = 0xBB,
    EXPORT_SPECS = 0xCB, ARRAY_TGT = 0xBC, PARAMS = 0xBD, ARROW_PARAMS = 0xCD, CATCH_HEAD = 0xDD, ARRAY_BIND = 0xED, OBJECT_TGT = 0xBE,
    OBJECT_BIND = 0xBF, BLOCK = 0xB4, FNBODY = 0xC4, STATIC_BLOCK = 0xD4, SWITCH_BODY = 0xB5, FOR_HEAD = 0xB6, GROUP = 0xB0, INDEX = 0xC0,
    COMPUTED = 0xD0, HEAD = 0xE0, TPL_HEAD = 0xB3, TAG_HEAD = 0xC3,
}
/// Unary plus and minus, and `--` in front of its operand.
pub const PLUS: u8 = 0x7A;
pub const MINUS: u8 = 0x7D;
pub const DECREMENT: u8 = 0x7E;

pub static NORMB: [u8; 256] = {
    use crate::kinds as k;
    let mut t = [r::ERROR; 256];
    let mut i = 0;
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[k::$n as usize] = r::$c;)+)+ } }
    m! {
        IdentEscaped => REF, PrivateIdent | PrivateIdentEscaped => NAME,
        Number | BigInt | String | StringCooked | RegExp | TemplateNoSub | TemplateNoSubCooked | Decimal | Float | Binary | Octal | Hex
            | KwNull | KwTrue | KwFalse => LIT,
        TemplateMiddleCooked => TPL_MID, TemplateTailCooked => TPL_TAIL,
        Nullish | Lt | Le | Gt | Ge | EqEq | EqEqEq | BangEq | BangEqEq | Plus | Minus | Star | StarStar | Slash | Percent | Amp | AmpAmp
            | Pipe | PipePipe | Caret | LShift | RShift | URShift | KwIn | KwInstanceof => BIN,
        NullishEq | PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq => ASSIGN,
        RParen | RBracket => CLOSE, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNARY, PlusPlus | MinusMinus => POSTFIX, KwConst | KwVar | KwLet => VAR,
    }
    while i < NAMED.len() {
        t[NAMED[i].0 as usize] = NAMED[i].1;
        i += 1;
    }
    t[PLUS as usize] = r::UNARY;
    t[MINUS as usize] = r::UNARY;
    t[DECREMENT as usize] = r::PREFIX;
    t
};
// No code stands for two roles.
const _: () = {
    let mut i = 0;
    while i < NAMED.len() {
        let mut j = 0;
        while j < i {
            assert!(NAMED[i].0 != NAMED[j].0);
            j += 1;
        }
        i += 1;
    }
};
