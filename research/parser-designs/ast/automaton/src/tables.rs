//! What to do about an event in each place of the grammar: a table with a step for every role. The state holds the one for the place at hand, so that
//! no step has to find out where it is.
//!
//! The automaton has checked the program. A role that a place does not know cannot come, and if it does the program is refused.
use crate::events::*;
use crate::expressions::*;
use crate::functions::*;
use crate::machine::*;
use crate::modules::*;
use crate::nodes::*;
use crate::patterns::*;
use crate::statements::*;
use ast_common::raw::Val;
use lanes::roles::*;

type Table = [F; 256];

const fn table(mut t: Table, rows: &[(u8, Step)]) -> Table {
    let mut i = 0;
    while i < rows.len() {
        t[rows[i].0 as usize] = F(rows[i].1);
        i += 1;
    }
    t
}
macro_rules! tables { ($($(#[$m:meta])* $name:ident = $base:ident { $($role:ident $step:expr),* $(,)? })+) => {
    $($(#[$m])* pub static $name: Table = const { table($base, &[$(($role, $step as Step)),*]) };)+
}; }

/// Places where only a few tokens can stand
const FEW: Table = table([F(odd); 256], &[(WINDOW, window as Step)]);
/// All that an expression can consist of without ending
const EXPRESSION: Table = table(
    FEW,
    &[
        (BIN, binary),
        (ASSIGN, assign),
        (COND_Q, question),
        (COND_C, otherwise),
        (UNARY, unary),
        (AWAIT, await_),
        (YIELD, yield_),
        (PREFIX, prefix),
        (POSTFIX, postfix),
        (GROUP, group),
        (CALL, call),
        (OPTIONAL_CALL, optional_call),
        (NEW, new),
        (NEWARGS, new_arguments),
        (IMPORT_CALL, import_call),
        (INDEX, index),
        (OPTIONAL_INDEX, optional_index),
        (DOT, member),
        (META, meta),
        (CHAIN_END, chain_end),
        (ARRAY, array),
        (OBJECT, object),
        (ARRAY_TGT, array_pattern::<true>),
        (OBJECT_TGT, object_pattern::<true>),
        (TPL_HEAD, template),
        (TAG_HEAD, tagged_template),
        (TAGGED, tagged),
        (FN_EXPR, function_expression),
        (CLASS_EXPR, class_expression),
        (ARROW_PARAMS, arrow_parameters),
        (ARROW, arrow),
        (FNBODY, arrow_body),
    ],
);
/// Where a statement can start or goes on as an expression
const STATEMENT: Table = table(
    EXPRESSION,
    &[
        (SEMI, expression_semicolon),
        (ASI, expression_end),
        (SEQ, comma::<false, 16>),
        (EMPTY, empty_statement),
        (BLOCK, block),
        (VAR, variables),
        (IF, if_),
        (ELSE, else_),
        (FOR, for_),
        (WHILE, while_),
        (WITH, with),
        (DO, do_),
        (DO_WHILE, do_while),
        (RETURN, return_),
        (THROW, throw),
        (BREAK, jump::<BREAK_STATEMENT>),
        (CONTINUE, jump::<CONTINUE_STATEMENT>),
        (DEBUGGER, debugger),
        (TRY, try_),
        (CATCH, catch),
        (FINALLY, finally),
        (SWITCH, switch),
        (LABEL_COLON, label),
        (FN_DECL, function_declaration),
        (CLASS_DECL, class_declaration),
        (IMPORT, import),
        (EXPORT, export),
    ],
);
/// Where a pattern can start
const PATTERN: Table = table(FEW, &[(ARRAY_BIND, array_pattern::<false> as Step), (OBJECT_BIND, object_pattern::<false>)]);
/// For a pattern: a table for its elements, one for their default values and one for what follows `...`, in this order behind each other
const fn pattern(tables: [Table; 3]) -> [F; 768] {
    let mut t = [F(odd); 768];
    let mut i = 0;
    while i < 768 {
        t[i] = tables[i / 256][i % 256];
        i += 1;
    }
    t
}
pub static ARRAY_PATTERN_TABLE: [F; 768] = const {
    pattern([
        table(
            PATTERN,
            &[
                (SEP, array_pattern_separator::<false, false> as Step),
                (DEFAULT, default_value::<false>),
                (REST, rest_element),
                (CLOSE, array_pattern_close::<false, false>),
            ],
        ),
        table(EXPRESSION, &[(SEP, array_pattern_separator::<false, true> as Step), (CLOSE, array_pattern_close::<false, true>)]),
        table(PATTERN, &[(CLOSE, rest_close::<false, true> as Step)]),
    ])
};
pub static ARRAY_TARGET_TABLE: [F; 768] = const {
    pattern([
        table(
            EXPRESSION,
            &[
                (SEP, array_pattern_separator::<true, false> as Step),
                (DEFAULT, default_value::<true>),
                (REST, rest_element),
                (CLOSE, array_pattern_close::<true, false>),
            ],
        ),
        table(EXPRESSION, &[(SEP, array_pattern_separator::<true, true> as Step), (CLOSE, array_pattern_close::<true, true>)]),
        table(EXPRESSION, &[(CLOSE, rest_close::<true, true> as Step)]),
    ])
};
pub static OBJECT_PATTERN_TABLE: [F; 768] = const {
    pattern([
        table(
            PATTERN,
            &[
                (SHORT_BIND, pattern_shorthand as Step),
                (PROP_COLON, pattern_property::<false>),
                (COMPUTED, pattern_key::<false>),
                (SEP, object_pattern_separator::<false, false>),
                (DEFAULT, default_value::<false>),
                (REST, rest_element),
                (CLOSE, object_pattern_close::<false, false>),
            ],
        ),
        table(EXPRESSION, &[(SEP, object_pattern_separator::<false, true> as Step), (CLOSE, object_pattern_close::<false, true>)]),
        table(PATTERN, &[(CLOSE, rest_close::<false, false> as Step)]),
    ])
};
pub static OBJECT_TARGET_TABLE: [F; 768] = const {
    pattern([
        table(
            EXPRESSION,
            &[
                (SHORT, target_shorthand as Step),
                (PROP_COLON, pattern_property::<true>),
                (COMPUTED, pattern_key::<true>),
                (SEP, object_pattern_separator::<true, false>),
                (DEFAULT, default_value::<true>),
                (REST, rest_element),
                (CLOSE, object_pattern_close::<true, false>),
            ],
        ),
        table(EXPRESSION, &[(SEP, object_pattern_separator::<true, true> as Step), (CLOSE, object_pattern_close::<true, true>)]),
        table(EXPRESSION, &[(CLOSE, rest_close::<true, false> as Step)]),
    ])
};

tables! {
    // Expressions in brackets
    GROUP_TABLE = EXPRESSION { CLOSE group_close, SEQ comma::<true, 16> }
    INDEX_TABLE = EXPRESSION { CLOSE index_close, SEQ comma::<true, 32> }
    ARGUMENTS = EXPRESSION { SEP arguments_separator, CLOSE arguments_close::<CALL_EXPRESSION>, SPREAD spread }
    NEW_ARGUMENTS = EXPRESSION { SEP arguments_separator, CLOSE arguments_close::<NEW_EXPRESSION>, SPREAD spread }
    IMPORT_OPEN = FEW { CALL import_open }
    IMPORT_ARGUMENTS = EXPRESSION { SEP import_separator, CLOSE import_close }
    ARRAY_TABLE = EXPRESSION { SEP array_separator, CLOSE array_close, SPREAD spread }
    OBJECT_TABLE = EXPRESSION { PROP_COLON property_value, SHORT shorthand, SEP object_separator, CLOSE object_close, SPREAD object_spread,
        PARAMS object_method, COMPUTED computed_key }
    KEY_TABLE = EXPRESSION { CLOSE key_close }
    TEMPLATE_TABLE = EXPRESSION { TPL_MID template_middle, TPL_TAIL template_close::<false>, SEQ comma_in_template }
    TAGGED_TABLE = EXPRESSION { TPL_MID template_middle, TPL_TAIL template_close::<true>, SEQ comma_in_template }

    // Functions and classes
    PARAMETERS_OPEN = FEW { PARAMS parameters_open }
    FUNCTION_PARAMETERS = PATTERN { SEP parameters_separator, DEFAULT parameter_default, REST parameters_rest, CLOSE function_parameters_close::<true>,
        DONE function_parameters_close::<false> }
    ARROW_PARAMETERS = PATTERN { SEP parameters_separator, DEFAULT parameter_default, REST parameters_rest, CLOSE arrow_parameters_close::<true>,
        DONE arrow_parameters_close::<false> }
    PARAMETER_VALUE = EXPRESSION { SEP parameter_value_separator, CLOSE parameter_value_close }
    PARAMETER_REST = PATTERN { CLOSE parameters_rest_close }
    BODY_OPEN = FEW { FNBODY body_open }
    STATEMENT_BODY = STATEMENT { CLOSE body_close::<DECLARED, true>, DONE body_close::<DECLARED, false> }
    EXPRESSION_BODY = STATEMENT { CLOSE body_close::<EXPRESSED, true>, DONE body_close::<EXPRESSED, false> }
    METHOD_BODY = STATEMENT { CLOSE body_close::<METHOD, true>, DONE body_close::<METHOD, false> }
    CLASS_HEAD = EXPRESSION { CLASS_BODY class_body }
    DECLARED_CLASS = FEW { PARAMS class_method, FIELD field_value, SEMI field_semicolon, ASI field_end, EMPTY pass, COMPUTED class_key,
        STATIC_BLOCK static_block, CLOSE class_close::<true, true>, DONE class_close::<true, false> }
    EXPRESSED_CLASS = FEW { PARAMS class_method, FIELD field_value, SEMI field_semicolon, ASI field_end, EMPTY pass, COMPUTED class_key,
        STATIC_BLOCK static_block, CLOSE class_close::<false, true>, DONE class_close::<false, false> }
    FIELD_VALUE = EXPRESSION { SEMI field_value_semicolon, ASI field_value_end, CLOSE field_value_close }
    STATIC_STATEMENTS = STATEMENT { CLOSE static_block_close::<true>, DONE static_block_close::<false> }

    // Statements
    PROGRAM = STATEMENT { CLOSE program_close::<true>, DONE program_close::<false> }
    BLOCK_STATEMENTS = STATEMENT { CLOSE block_close::<true>, DONE block_close::<false> }
    HEAD_TABLE = EXPRESSION { HEAD pass, CLOSE head_close, SEQ comma::<false, 16> }
    DO_HEAD = EXPRESSION { HEAD pass, CLOSE do_head_close, SEQ comma::<false, 32> }
    DO_END = FEW { SEMI do_semicolon }
    SWITCH_HEAD = EXPRESSION { HEAD pass, CLOSE switch_head_close, SEQ comma::<false, 16>, SWITCH_BODY switch_body }
    CLAUSES = FEW { CASE case, DEFAULT_CASE default_case, CLOSE switch_close }
    CASE_TEST = EXPRESSION { CASE_COLON case_colon, SEQ comma_in_case }
    CLAUSE = STATEMENT { CASE next_clause, DEFAULT_CASE next_clause, CLOSE clause_close::<true>, DONE clause_close::<false> }
    /// Behind a keyword that a value may follow until the statement ends
    VALUE = EXPRESSION { SEMI value_semicolon, ASI value_end, CLOSE value_close, SEQ comma::<false, 16> }
    TRY_OPEN = FEW { BLOCK try_block }
    CATCH_OPEN = PATTERN { CATCH_HEAD pass, CLOSE catch_head_close, BLOCK catch_block }
    FINALLY_OPEN = FEW { BLOCK finally_block }

    // Declarations: behind a name or pattern, then behind its value. The third and fourth table are for more than one.
    DECLARATION = PATTERN { INIT initializer::<false>, DSEP declarators::<false, false>, SEMI declaration_semicolon::<false, false>,
        ASI declaration_end::<false, false>, CLOSE declaration_close::<false, false> }
    DECLARATION_VALUE = EXPRESSION { DSEP declarators::<true, false>, SEMI declaration_semicolon::<true, false>, ASI declaration_end::<true, false>,
        CLOSE declaration_close::<true, false> }
    DECLARATIONS = PATTERN { INIT initializer::<true>, DSEP declarators::<false, true>, SEMI declaration_semicolon::<false, true>,
        ASI declaration_end::<false, true>, CLOSE declaration_close::<false, true> }
    DECLARATIONS_VALUE = EXPRESSION { DSEP declarators::<true, true>, SEMI declaration_semicolon::<true, true>, ASI declaration_end::<true, true>,
        CLOSE declaration_close::<true, true> }

    // The head of a `for`
    FOR_INIT = EXPRESSION { FOR_HEAD pass, VAR for_variables, FOR_SEMI for_test, FOR_IN for_each::<FOR_IN_STATEMENT>, FOR_OF for_each::<FOR_OF_STATEMENT>,
        SEQ comma::<false, 16> }
    FOR_TEST = EXPRESSION { FOR_SEMI for_update, SEQ comma::<false, 32> }
    FOR_UPDATE = EXPRESSION { CLOSE for_close, SEQ comma::<false, 48> }
    FOR_RIGHT = EXPRESSION { CLOSE for_each_close, SEQ comma::<false, 32> }
    FOR_DECLARATION = PATTERN { INIT for_initializer::<false>, DSEP for_declarators::<false, false>, FOR_SEMI for_declaration_test::<false, false>,
        FOR_IN for_each_variable::<FOR_IN_STATEMENT>, FOR_OF for_each_variable::<FOR_OF_STATEMENT> }
    FOR_DECLARATION_VALUE = EXPRESSION { DSEP for_declarators::<true, false>, FOR_SEMI for_declaration_test::<true, false> }
    FOR_DECLARATIONS = PATTERN { INIT for_initializer::<true>, DSEP for_declarators::<false, true>, FOR_SEMI for_declaration_test::<false, true> }
    FOR_DECLARATIONS_VALUE = EXPRESSION { DSEP for_declarators::<true, true>, FOR_SEMI for_declaration_test::<true, true> }
}

step!(
/// Nothing but the jump to the next step, to see what that takes. The store keeps the compiler from making one function out of all of them.
nothing_to_do<const ROLE: u8>(z) {
    let then = ahead!(z, z.tab);
    *scratch!(z) = ROLE;
    if ROLE == CLOSE && z.i == rest!(z).input.n {
        return DONE_WELL;
    }
    next!(z, then)
});
macro_rules! jumps { ($($role:ident)+) => { table(FEW, &[$(($role, nothing_to_do::<$role> as Step)),+]) }; }
/// Such a step for every event
pub static JUMPS: Table = const {
    jumps!(
        CASE CLOSE TPL_TAIL SEMI TPL_MID ASSIGN ARROW COND_Q BIN UNARY AWAIT NEW ELSE EXPORT DO VAR RETURN THROW BREAK CONTINUE DEBUGGER IF FOR WHILE YIELD
        IMPORT WITH TRY CATCH FINALLY SWITCH SPREAD POSTFIX DOT SHORT SHORT_BIND TAGGED PREFIX SEP DSEP SEQ FOR_SEMI EMPTY PROP_COLON LABEL_COLON CASE_COLON
        COND_C REST INIT DEFAULT FIELD META IMPORT_CALL FOR_IN FOR_OF DO_WHILE DEFAULT_CASE CALL NEWARGS INDEX GROUP ARRAY OBJECT ARRAY_BIND OBJECT_BIND
        ARRAY_TGT OBJECT_TGT TPL_HEAD TAG_HEAD COMPUTED PARAMS ARROW_PARAMS HEAD FOR_HEAD CATCH_HEAD BLOCK FNBODY CLASS_BODY SWITCH_BODY STATIC_BLOCK
        IMPORT_SPECS EXPORT_SPECS ATTRS FN_DECL FN_EXPR CLASS_DECL CLASS_EXPR ASI OPTIONAL_CALL OPTIONAL_INDEX CHAIN_END
    )
};
