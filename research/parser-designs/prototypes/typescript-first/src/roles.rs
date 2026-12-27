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
    CALL = 128, NEWARGS = 129, INDEX = 130, GROUP = 131, ARRAY = 132, OBJECT = 133, ARRAY_BIND = 134, OBJECT_BIND = 135,
    ARRAY_TGT = 136, OBJECT_TGT = 137, TPL_HEAD = 138, TAG_HEAD = 139, COMPUTED = 140, PARAMS = 141, ARROW_PARAMS = 142, HEAD = 143,
    FOR_HEAD = 144, CATCH_HEAD = 145, BLOCK = 146, FNBODY = 147, CLASS_BODY = 148, SWITCH_BODY = 149, STATIC_BLOCK = 150,
    IMPORT_SPECS = 151, EXPORT_SPECS = 152, ATTRS = 153, FN_DECL = 154, FN_EXPR = 155, CLASS_DECL = 156, CLASS_EXPR = 157,
    // TypeScript. A type is entered through ANNOT, TAS, TASSIGN, TIS, TCONSTRAINT, TDEFAULT or a bracket, so what a
    // token means does not depend on anything but its own role; literals, names behind dots, separators
    // and conditional types share the roles of expressions.
    // The nine that are 160 more than the class they come from (vt_tables.rs): ANNOT, TARROW, TUNION, TINTER, MAP_IN, TREF,
    // TNEW, TOP, TCONSTRAINT.
    ANNOT = 170, TARROW = 176, TUNION = 181, TINTER = 183, MAP_IN = 186, TREF = 196, TNEW = 207, TOP = 232, TCONSTRAINT = 234,
    TLEAD = 158, TQUERY = 159, TINFER = 160, TEXTENDS = 161, TDEFAULT = 162, OPT = 163, DEFINITE = 164, NONNULL = 165, TAS = 166,
    TIS = 169, TASSERTS = 172, TIMPORT = 174, MOD = 175, TASSIGN = 177, IMPORT_EQ = 178, EXPORT_EQ = 179, TYPE_ONLY = 180,
    DECORATOR = 182, TYPE_DECL = 184, INTERFACE = 185, ENUM = 187, NAMESPACE = 188, IMPLEMENTS = 189, MAP_AS = 190,
    TARGS = 201, TPARAMS = 202, TASSERT = 203, TOBJECT = 204, TMAPPED = 205, IFACE_BODY = 206, ENUM_BODY = 211, NS_BODY = 212,
    TTUPLE = 213, TARRAY = 214, TINDEX = 215, TGROUP = 216, TFNPARAMS = 217, INDEXSIG = 218, MAPKEY = 219,
    // JSX. An element is a bracket from its first `<` to its last `>`.
    JSX_ELEM = 220, JSX_GT = 221, JSX_SLASH = 222, JSX_CLOSE_LT = 223, JSX_NAME = 227, JSX_ATTR = 228, JSX_EQ = 229, JSX_TEXT = 230,
    JSX_EXPR = 231, JSX_COLON = 233,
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
    // Classes and aliases of the parser for TypeScript (vt_tables.rs)
    t[1] = SPREAD;
    t[10] = PROP_COLON;
    t[13] = SEQ;
    t[43] = IMPORT;
    t[62] = VAR;
    t[65] = WHILE;
    t[66] = TINFER;
    t[72] = REF;
    t[78] = OPT;
    t[79] = TLEAD;
    t[103] = SOURCE;
    t[124] = FROM;
    t[125] = AS;
    t[126] = TYPE_ONLY;
    t[127] = TYPE_ONLY;
    // 160 more than a class whose meaning depends on its place
    t[167] = CLOSE;
    t[168] = CLOSE;
    t[171] = EMPTY;
    t[173] = SEP;
    t[192] = UNARY;
    t[195] = TAGGED;
    t[197] = LIT;
    t[199] = NAME;
    t[200] = LIT;
    t[235] = PREFIX;
    t[239] = TLEAD;
    t[193] = COND_C;
    // Names by place, `=` by frame
    t[208] = KEY;
    t[224] = SHORT;
    t[240] = SHORT_BIND;
    t[209] = BIND;
    t[225] = BIND;
    t[241] = BIND;
    t[194] = INIT;
    t[210] = DEFAULT;
    t[226] = FIELD;
    t[242] = TDEFAULT;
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
        TUNION, TINTER, TOP, TARROW, TEXTENDS, TCONSTRAINT, TDEFAULT, ANNOT, TAS, TIS, TASSIGN, DECORATOR, TYPE_DECL, INTERFACE,
        ENUM, NAMESPACE, IMPLEMENTS, MAP_IN, MAP_AS, TARGS, TPARAMS, TASSERT, TOBJECT, TMAPPED, IFACE_BODY, ENUM_BODY, NS_BODY,
        TTUPLE, TARRAY, TINDEX, TGROUP, TFNPARAMS, INDEXSIG, MAPKEY, JSX_ELEM, JSX_EXPR,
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
        TUNION, TINTER, TARROW, TEXTENDS, TCONSTRAINT, TDEFAULT, ANNOT, TAS, TIS, TASSIGN, MAP_IN, MAP_AS, TARGS, TPARAMS, TASSERT,
        TOBJECT, TMAPPED, IFACE_BODY, ENUM_BODY, NS_BODY, TTUPLE, TARRAY, TINDEX, TGROUP, TFNPARAMS, INDEXSIG, MAPKEY, JSX_ELEM,
        JSX_EXPR,
    ];
    let mut i = 0;
    while i < on.len() {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
};
