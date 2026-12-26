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
    NONE            // in no tree
    CLOSE           // `)`, `]`, `}`, and the `>` around types
    TPL_TAIL        // }` of a template
    SEMI            // `;`, and `,` between the members of a type
    TPL_MID         // }..${ of a template
    ASSIGN          // `=`, `+=`, ..
    ARROW           // `=>`
    COND_Q COND_C   // `a ? b : c`
    BIN             // every operator between two values, `&&`, `in` and `instanceof` too
    UNARY           // `!`, `-`, `typeof`, `void`, `delete`, ..
    STATIC
    REF             // a name used as a value
    LIT             // a string, a number, a regular expression, `null`, `true`, `false`, a template without `${`; also as a type
    THIS SUPER ASYNC NEW ELSE
    VAR             // `var`, `let`, `const`, `using`
    RETURN THROW BREAK CONTINUE DEBUGGER IF FOR
    IMPORT          // the declaration
    WITH            // the statement, and in front of import attributes
    TRY CATCH FINALLY SWITCH
    SPREAD          // `...` in a value
    EXTENDS         // of a class
    POSTFIX         // `a++`
    DOT QDOT NAME   // `.`, `?.` and the name behind them
    LABEL           // where it is set and behind `break` and `continue`
    BIND            // a name that is declared: variable, parameter, function, class, type, import
    KEY             // the name of a property, method or field
    SHORT           // `a` in `x = {a}` and in `export {a}`
    SHORT_BIND      // `a` in `var {a} = x` and in `import {a} from ..`
    TAGGED          // a template without `${` behind its tag
    SEP             // `,` between elements, properties, arguments, parameters, members of an enum
    DSEP            // `,` between variables
    SEQ             // the operator `,`
    FOR_SEMI        // `;` in the head of `for`
    EMPTY           // `;` as a statement
    PROP_COLON LABEL_COLON CASE_COLON
    REST            // `...` in a pattern or in parameters
    INIT            // `=` behind a variable
    DEFAULT         // `=` behind a parameter or a part of a pattern
    FIELD           // `=` behind a field
    METHOD_STAR YIELD_STAR FN_STAR
    IMPORT_CALL     // `import` of `import(a)`
    IMPORTED        // `a` in `import {a as b}`
    EXPORTED        // `b` in `export {a as b}`
    FROM AS
    STAR            // `*` in imports and exports
    SOURCE          // the name of a module
    DO_WHILE        // `while` behind the body of `do`
    // Brackets and functions; the role stands on the opening token.
    CALL            // `a(`
    NEWARGS         // `new a(`
    INDEX           // `a[`
    GROUP           // `(` that only groups
    ARRAY OBJECT
    ARRAY_BIND OBJECT_BIND  // patterns that declare, see `ARRAY_TGT`
    TPL_HEAD TAG_HEAD       // `..${ without and with a tag
    COMPUTED        // `[` of a key
    PARAMS ARROW_PARAMS     // `(` behind a function, a method or a signature, and in front of `=>`
    HEAD            // `(` behind `if`, `while`, `switch`, `with`
    FOR_HEAD CATCH_HEAD
    BLOCK FNBODY CLASS_BODY SWITCH_BODY STATIC_BLOCK IMPORT_SPECS EXPORT_SPECS
    ATTRS           // import attributes
    FN_DECL FN_EXPR CLASS_DECL CLASS_EXPR   // `function`, `class`
    DECORATOR       // `@`
    // From here to `TCOND_C_X` only in TypeScript: types and declarations
    TREF            // a name used as a type
    TTHIS TUNION TINTER
    TOP             // `keyof`, `unique`, `readonly` in front of a type
    TQUERY          // `typeof`
    TINFER TCOND_Q
    TDEFAULT        // `=` of a type parameter
    ANNOT           // `:` in front of a type
    OPT             // `?` of something optional
    DEFINITE        // `!` in `let a!: b`
    NONNULL         // `a!`
    TIMPORT         // `import("a")` as a type
    MOD             // `readonly`, `declare`, `private`, `abstract`, ..
    TASSIGN         // `=` of `type a = b`
    IMPORT_EQ       // `=` of `import a = b`
    TYPE_ONLY       // `type` in imports and exports
    TYPE_DECL INTERFACE ENUM
    NAMESPACE       // `namespace`, `module`, `global`
    IMPLEMENTS
    HSEP            // `,` in the head of a class or interface
    MAP_IN MAP_AS   // of a mapped type
    TBOUND          // `extends` behind `infer a`
    TARGS TPARAMS   // `<`
    TASSERT         // `<` of `<a>b`
    TOBJECT IFACE_BODY ENUM_BODY NS_BODY TTUPLE
    TGROUP          // `(` that only groups types
    TFNPARAMS       // `(` of `(a: b) => c` as a type
    INDEXSIG        // `[` of `[a: string]: b`
    MAPKEY          // `[` of a mapped type
    TINDEX          // `[` of `a[]` and `a["b"]`
    TARROW TNEW
    TLEAD           // `|` or `&` in front of the first type
    TIS TASSERTS TCOND_C
    TCONSTRAINT     // `extends` of a type parameter
    // The same in front of the `?` of a conditional type, which ends them
    TARROW_X TNEW_X TLEAD_X TIS_X TASSERTS_X TCOND_C_X
    // An element is a bracket from its first `<` to its last `>`.
    JSX_ELEM        // the first `<`
    JSX_GT          // `>` in front of the children
    JSX_SLASH
    JSX_CLOSE_LT    // `<` of the closing tag
    JSX_NAME JSX_ATTR JSX_EQ JSX_TEXT
    JSX_EXPR        // `{`
    JSX_COLON
    // The table never writes these without a mark, or does not write them at all.
    CASE AWAIT EXPORT DO WHILE YIELD
    PREFIX          // `++a`
    GET SET
    META            // `import` of `import.meta`, `new` of `new.target`
    FOR_AWAIT FOR_IN FOR_OF
    EXPORT_DEFAULT  // `default` behind `export`
    DEFAULT_CASE HASHBANG
    ARRAY_TGT OBJECT_TGT    // patterns that assign: `[a, b] = c`
    TEXTENDS        // of a conditional type
    TAS             // `as`, `satisfies`
    EXPORT_EQ       // `=` of `export = a`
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
    TINTER, TOP, TARROW, TEXTENDS, TCOND_Q, TCOND_C, TCONSTRAINT, TARROW_X, TIS_X, TCOND_C_X, TBOUND, HSEP, TDEFAULT, ANNOT, TAS, TIS, TASSIGN, DECORATOR, TYPE_DECL, INTERFACE, ENUM,
    NAMESPACE, IMPLEMENTS, MAP_IN, MAP_AS, TARGS, TPARAMS, TASSERT, TOBJECT, IFACE_BODY, ENUM_BODY, NS_BODY, TTUPLE, TINDEX,
    TGROUP, TFNPARAMS, INDEXSIG, MAPKEY, JSX_ELEM, JSX_EXPR,
]);

/// Without the difference that the `?` behind a type makes, which recursive descent does not write down.
pub fn norm(r: u8) -> u8 {
    match r {
        TARROW_X => TARROW,
        TIS_X => TIS,
        TCOND_C_X => TCOND_C,
        TNEW_X => TNEW,
        TLEAD_X => TLEAD,
        TASSERTS_X => TASSERTS,
        r => r,
    }
}
