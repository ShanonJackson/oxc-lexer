//! The token-indexed AST: one role byte and one link per token.
//!
//! A node is named by its anchor token. `role[i]` says what the token means, `link[i]` closes the
//! node: openers and closers link to each other, everything with a right side links to the first
//! token after that side.
//!
//! Values below 80 and `DEFAULT_CASE` coincide with the skeleton parser's token classes, so a token
//! whose role follows from its kind alone needs no lookup. Where several classes share a role the
//! skeleton parser keeps the class (`+` and `*` differ); `NORM` folds them.

macro_rules! roles {
    ($($name:ident = $v:expr),+ $(,)?) => {
        $(pub const $name: u8 = $v;)+
        pub static NAMES: [&str; 256] = { let mut t = ["?"; 256]; $(t[$v as usize] = stringify!($name);)+ t };
    };
}

roles! {
    // same value as the token class
    CASE = 4, NONE = 5, CLOSE = 6, TPL_TAIL = 9, SEMI = 11, TPL_MID = 12, ASSIGN = 14, ARROW = 16, COND_Q = 17, BIN = 28,
    UNARY = 32, AWAIT = 33, STATIC = 34, REF = 36, LIT = 40, THIS = 41, SUPER = 42, ASYNC = 46, NEW = 47, ELSE = 48, EXPORT = 49,
    DO = 50, VAR = 51, RETURN = 52, THROW = 53, BREAK = 54, CONTINUE = 55, DEBUGGER = 56, IF = 57, FOR = 58, WHILE = 59,
    YIELD = 60, IMPORT = 61, WITH = 63, TRY = 64, CATCH = 67, FINALLY = 68, SWITCH = 69, SPREAD = 71, EXTENDS = 74, POSTFIX = 75,
    DOT = 76, QDOT = 77,
    // decided by the tokens around, in SIMD
    NAME = 80, LABEL = 81, BIND = 82, KEY = 83, SHORT = 84, SHORT_BIND = 85, TAGGED = 86, PREFIX = 87, SEP = 88, DSEP = 89, SEQ = 90,
    FOR_SEMI = 91, EMPTY = 92, PROP_COLON = 93, LABEL_COLON = 94, CASE_COLON = 95, COND_C = 96, REST = 97, INIT = 98, DEFAULT = 99,
    FIELD = 100,
    // rare
    GET = 104, SET = 105, METHOD_STAR = 106, YIELD_STAR = 107, FN_STAR = 108, META = 109, IMPORT_CALL = 110, IMPORTED = 111,
    EXPORTED = 112, FROM = 113, AS = 114, STAR = 115, SOURCE = 116, FOR_AWAIT = 117, FOR_IN = 118, FOR_OF = 119, DO_WHILE = 120,
    EXPORT_DEFAULT = 121, DEFAULT_CASE = 122, HASHBANG = 123,
    // brackets and functions
    CALL = 128, INDEX = 129, NEWARGS = 130, GROUP = 131, ARRAY = 132, OBJECT = 133, ARRAY_BIND = 134, OBJECT_BIND = 135,
    ARRAY_TGT = 136, OBJECT_TGT = 137, TPL_HEAD = 138, TAG_HEAD = 139, COMPUTED = 140, PARAMS = 141, ARROW_PARAMS = 142, HEAD = 143,
    FOR_HEAD = 144, CATCH_HEAD = 145, BLOCK = 146, FNBODY = 147, CLASS_BODY = 148, SWITCH_BODY = 149, STATIC_BLOCK = 150,
    IMPORT_SPECS = 151, EXPORT_SPECS = 152, ATTRS = 153, FN_DECL = 154, FN_EXPR = 155, CLASS_DECL = 156, CLASS_EXPR = 157,
    ERROR = 255,
}

/// Folds token classes that share a role.
pub static NORM: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = i as u8;
        i += 1;
    }
    t[7] = CLOSE;
    t[8] = CLOSE;
    t[15] = ASSIGN;
    let mut i = 18;
    while i < 32 {
        t[i] = BIN;
        i += 1;
    }
    t[35] = LIT;
    t[37] = LIT;
    t[38] = LIT;
    t[39] = NAME;
    t[70] = FOR;
    // classes of ri.rs
    t[0] = GROUP;
    t[1] = ARRAY;
    t[10] = SEP;
    t[13] = UNARY;
    t[45] = CASE;
    t[65] = AWAIT;
    t[66] = STATIC;
    // classes of rz.rs
    t[2] = BLOCK;
    t[44] = NAME;
    t[101] = CALL;
    t[102] = INDEX;
    t[103] = NAME;
    t
};

/// Roles whose `link` is part of the tree. The others leave it unspecified.
pub static HAS_LINK: [bool; 256] = {
    let mut t = [false; 256];
    let on = [
        CALL, NEWARGS, INDEX, GROUP, ARRAY, OBJECT, ARRAY_BIND, OBJECT_BIND, ARRAY_TGT, OBJECT_TGT, TPL_HEAD,
        TAG_HEAD, TPL_MID, TPL_TAIL, COMPUTED, PARAMS, ARROW_PARAMS, HEAD, FOR_HEAD, CATCH_HEAD, BLOCK, FNBODY,
        CLASS_BODY, SWITCH_BODY, STATIC_BLOCK, IMPORT_SPECS, EXPORT_SPECS, ATTRS, CLOSE, SEP, DSEP, PROP_COLON,
        LABEL_COLON, UNARY, PREFIX, NEW, AWAIT, YIELD, SPREAD, REST, BIN, ASSIGN, COND_Q, COND_C, SEQ, ARROW,
        INIT, DEFAULT, FIELD, FN_DECL, FN_EXPR, CLASS_DECL, CLASS_EXPR, EXTENDS, VAR, IF, ELSE, FOR, FOR_IN,
        FOR_OF, WHILE, DO, DO_WHILE, RETURN, THROW, BREAK, CONTINUE, TRY, CATCH, FINALLY, SWITCH, CASE,
        DEFAULT_CASE, WITH, DEBUGGER, IMPORT, EXPORT,
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
};

/// The links the lean tape stores. `lean::Tree::full_link` derives the others.
pub static LEAN_LINK: [bool; 256] = {
    let mut t = [false; 256];
    let on = [
        CALL, NEWARGS, INDEX, GROUP, ARRAY, OBJECT, ARRAY_BIND, OBJECT_BIND, ARRAY_TGT, OBJECT_TGT, TPL_HEAD, TAG_HEAD, TPL_TAIL,
        COMPUTED, PARAMS, ARROW_PARAMS, HEAD, FOR_HEAD, CATCH_HEAD, BLOCK, FNBODY, CLASS_BODY, SWITCH_BODY, STATIC_BLOCK,
        IMPORT_SPECS, EXPORT_SPECS, ATTRS, CLOSE, COND_Q, UNARY, PREFIX, AWAIT, YIELD, BIN, ASSIGN, COND_C, ARROW, INIT, DEFAULT,
        FIELD, EXTENDS, CLASS_DECL, CLASS_EXPR, FOR_IN, FOR_OF,
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
};
