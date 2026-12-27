//! What a token means in the tree, a byte per token.
//!
//! The numbers follow each other without gaps, so that what is left of a byte can say "look at this one again" (see
//! `SPECIAL` in vpa/gen.rs). Roles of JavaScript first, then types and declarations, then JSX.

macro_rules! roles {
    ($($name:ident)+) => {
        #[allow(clippy::upper_case_acronyms, non_camel_case_types)]
        #[repr(u8)]
        enum R { $($name),+ }
        $(pub const $name: u8 = R::$name as u8;)+
        const LIST: &[&str] = &[$(stringify!($name)),+];
    };
}
roles! {
    NONE CLOSE TPL_TAIL SEMI TPL_MID ASSIGN ARROW COND_Q COND_C BIN UNARY STATIC REF LIT THIS SUPER ASYNC NEW ELSE VAR RETURN THROW
    BREAK CONTINUE DEBUGGER IF FOR IMPORT WITH TRY CATCH FINALLY SWITCH SPREAD EXTENDS POSTFIX DOT QDOT NAME LABEL BIND KEY SHORT
    SHORT_BIND TAGGED SEP DSEP SEQ FOR_SEMI EMPTY PROP_COLON LABEL_COLON CASE_COLON REST INIT DEFAULT FIELD METHOD_STAR YIELD_STAR
    FN_STAR IMPORT_CALL IMPORTED EXPORTED FROM AS STAR SOURCE DO_WHILE
    // brackets and functions
    CALL NEWARGS INDEX GROUP ARRAY OBJECT ARRAY_BIND OBJECT_BIND TPL_HEAD TAG_HEAD COMPUTED PARAMS ARROW_PARAMS HEAD FOR_HEAD
    CATCH_HEAD BLOCK FNBODY CLASS_BODY SWITCH_BODY STATIC_BLOCK IMPORT_SPECS EXPORT_SPECS ATTRS FN_DECL FN_EXPR CLASS_DECL
    CLASS_EXPR DECORATOR
    // From here to `TCONSTRAINT_X` only in TypeScript: types and declarations
    TREF TTHIS TUNION TINTER TOP TQUERY TINFER TCOND_Q TDEFAULT ANNOT OPT DEFINITE NONNULL TIMPORT MOD TASSIGN IMPORT_EQ EXPORT_EQ TYPE_ONLY TYPE_DECL INTERFACE ENUM NAMESPACE IMPLEMENTS MAP_IN MAP_AS
    TARGS TPARAMS TASSERT TOBJECT IFACE_BODY ENUM_BODY NS_BODY TTUPLE TGROUP TFNPARAMS INDEXSIG MAPKEY TINDEX
    TARROW TNEW TLEAD TIS TASSERTS TCOND_C TCONSTRAINT
    // The same in front of the `?` of a conditional type, which ends them
    TARROW_X TNEW_X TLEAD_X TIS_X TASSERTS_X TCOND_C_X TCONSTRAINT_X
    // An element is a bracket from its first `<` to its last `>`.
    JSX_ELEM JSX_GT JSX_SLASH JSX_CLOSE_LT JSX_NAME JSX_ATTR JSX_EQ JSX_TEXT JSX_EXPR JSX_COLON
    // The table never writes these without a mark, or does not write them at all.
    CASE AWAIT EXPORT DO WHILE YIELD PREFIX GET SET META FOR_AWAIT FOR_IN FOR_OF EXPORT_DEFAULT DEFAULT_CASE HASHBANG ARRAY_TGT
    OBJECT_TGT TEXTENDS TAS
}
pub const COUNT: u8 = LIST.len() as u8;
/// The first role the table does not write as it is.
pub const RAW: u8 = CASE;
pub const ERROR: u8 = 255;

pub static NAMES: [&str; 256] = {
    let mut t = ["?"; 256];
    let mut i = 0;
    while i < LIST.len() {
        t[i] = LIST[i];
        i += 1;
    }
    t[ERROR as usize] = "ERROR";
    t
};

const fn set<const N: usize>(on: [u8; N]) -> [bool; 256] {
    let mut t = [false; 256];
    let mut i = 0;
    while i < N {
        t[on[i] as usize] = true;
        i += 1;
    }
    t
}

/// Roles whose `link` is part of the tree. The others leave it unspecified.
pub static HAS_LINK: [bool; 256] = set([
    CALL, NEWARGS, INDEX, GROUP, ARRAY, OBJECT, ARRAY_BIND, OBJECT_BIND, ARRAY_TGT, OBJECT_TGT, TPL_HEAD, TAG_HEAD, TPL_MID, TPL_TAIL,
    COMPUTED, PARAMS, ARROW_PARAMS, HEAD, FOR_HEAD, CATCH_HEAD, BLOCK, FNBODY, CLASS_BODY, SWITCH_BODY, STATIC_BLOCK, IMPORT_SPECS,
    EXPORT_SPECS, ATTRS, CLOSE, SEP, DSEP, PROP_COLON, LABEL_COLON, UNARY, PREFIX, NEW, AWAIT, YIELD, SPREAD, REST, BIN, ASSIGN, COND_Q,
    COND_C, SEQ, ARROW, INIT, DEFAULT, FIELD, FN_DECL, FN_EXPR, CLASS_DECL, CLASS_EXPR, EXTENDS, VAR, IF, ELSE, FOR, FOR_IN, FOR_OF, WHILE,
    DO, DO_WHILE, RETURN, THROW, BREAK, CONTINUE, TRY, CATCH, FINALLY, SWITCH, CASE, DEFAULT_CASE, WITH, DEBUGGER, IMPORT, EXPORT, TUNION,
    TINTER, TOP, TARROW, TEXTENDS, TCOND_Q, TCOND_C, TCONSTRAINT, TARROW_X, TIS_X, TCOND_C_X, TCONSTRAINT_X, TDEFAULT, ANNOT, TAS, TIS, TASSIGN, DECORATOR, TYPE_DECL, INTERFACE, ENUM,
    NAMESPACE, IMPLEMENTS, MAP_IN, MAP_AS, TARGS, TPARAMS, TASSERT, TOBJECT, IFACE_BODY, ENUM_BODY, NS_BODY, TTUPLE, TINDEX,
    TGROUP, TFNPARAMS, INDEXSIG, MAPKEY, JSX_ELEM, JSX_EXPR,
]);

/// Without the difference that the `?` behind a type makes, which recursive descent does not write down.
pub fn norm(r: u8) -> u8 {
    match r {
        TCONSTRAINT_X => TCONSTRAINT,
        TARROW_X => TARROW,
        TIS_X => TIS,
        TCOND_C_X => TCOND_C,
        TNEW_X => TNEW,
        TLEAD_X => TLEAD,
        TASSERTS_X => TASSERTS,
        r => r,
    }
}
