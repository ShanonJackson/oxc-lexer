// The tables: for every place in the grammar what to do about each class of event.

/// What all places in an expression have in common; `other` is for events that do not continue it, `other_behind` for the same directly behind an
/// operand that took several steps, where a simple operand or a template can follow.
const fn expression(other: F, other_behind: F) -> T {
    let mut t = [other; SIZE];
    let mut i = 0;
    while i < 128 {
        t[B + i] = F(primary);
        t[C + i] = other_behind;
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { B; LP => group, LB => array, LC => object, UNOP => unary, ADD => unary, BANG => unary, FN => function::<false>, TH => template, AWAIT => await_,
        CLASS => class_expr, NEW => new, INCDEC => prefix, ASYNC => async_, ODD => odd, IMPORT => import_operand, LET => name, TW => name, AS => name,
        MARK => mark, KNOWN => arrow_params, LT => generic, JSX => jsx }
    // A comment that marks something can also stand where no operand is due.
    m! { D; MARK => marked::<D> }
    m! { E; MARK => marked::<E> }
    let mut from = A;
    loop {
        m! { from;
            NULLISH => infix::<NULLISH, { t::LOGICAL }>, OROR => infix::<OROR, { t::LOGICAL }>, ANDAND => infix::<ANDAND, { t::LOGICAL }>,
            BOR => infix::<BOR, { t::BINARY }>, XOR => infix::<XOR, { t::BINARY }>, BAND => infix::<BAND, { t::BINARY }>, EQL => infix::<EQL, { t::BINARY }>,
            REL => infix::<REL, { t::BINARY }>, GT => infix::<REL, { t::BINARY }>, SHIFT => infix::<SHIFT, { t::BINARY }>, ADD => infix::<ADD, { t::BINARY }>,
            MUL => infix::<MUL, { t::BINARY }>, POW => power, QUES => question, AS => as_type,
        }
        if from == E {
            m! { E; LT => infix::<REL, { t::BINARY }>, EQ => wrong, ASOP => wrong, ARROW => wrong }
            break;
        }
        m! { from; LP => call_open::<false>, LB => index_open::<false>, DOT => dot, QDOT => optional, TPL => tagged::<false>, TH => tagged_long::<false>, INCDEC => postfix,
            LT => less, BANG => non_null }
        if from == A {
            m! { A; EQ => assign, ASOP => assign, ARROW => arrow_name }
            from = D;
        } else {
            m! { D; EQ => assign, ASOP => assign, ARROW => arrow_group }
            from = E;
        }
    }
    t
}
/// The same with an entry for one class behind any operand.
const fn with(mut t: T, x: u8, f: F) -> T {
    t[A + x as usize] = f;
    t[D + x as usize] = f;
    t[E + x as usize] = f;
    t
}
const fn starting(mut t: T, x: u8, f: F) -> T {
    t[B + x as usize] = f;
    t
}
const fn statements<const KIND: u8>(comma: F) -> T {
    let t = expression(F(new_line::<KIND>), F(new_line_or_tagged::<KIND>));
    let t = with(t, c::SEMI, F(semicolon::<KIND>));
    let t = with(t, c::RC, F(end_here::<KIND>));
    let t = with(t, c::EOF, F(end_here::<KIND>));
    with(t, c::COMMA, comma)
}
const STMT: T = {
    let mut t = statements::<PLAINLY>(F(comma_seq));
    let mut i = 0;
    while i < 128 {
        t[S + i] = t[A + i];
        t[R + i] = F(statement_rare);
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = $f;)+ } }
    // What can follow a contextual keyword that starts a declaration
    m! { S; ID => F(word), LIT => F(word), LC => F(word), VAR => F(word), LET => F(word),
        FN => F(word), CLASS => F(word), ASYNC => F(word), AWAIT => F(word), ODD => F(word),
        IMPORT => F(word), RARE => F(word), TW => F(word), AS => F(word), COLON => F(label) }
    m! { R; LP => F(group), KNOWN => F(arrow_params), LB => F(array), UNOP => F(unary), ADD => F(unary), BANG => F(unary), TH => F(template), INCDEC => F(prefix), NEW => F(new),
        CLASS => F(class_decl), LC => F(block_open), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(if_), WHILE => F(while_),
        RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), JUMP => F(jump), EOF => F(end_of_file), CLAUSE => F(clause),
        SWITCH => F(switch_), TRY => F(try_), DO => F(do_), ASYNC => F(async_statement), AWAIT => F(await_statement), ODD => F(odd_statement),
        SEMI => F(empty), RARE => F(rare_word), IMPORT => F(import), EXPORT => F(export), MARK => F(mark_statement), LT => F(generic), JSX => F(jsx) }
    t
};
/// A statement in a list of them.
static T_STMT: T = STMT;
const fn alone(function: F) -> T {
    let mut t = STMT;
    t[R + c::VAR as usize] = F(var_alone);
    t[R + c::LET as usize] = F(let_alone);
    t[R + c::FN as usize] = function;
    t[R + c::CLASS as usize] = F(wrong);
    t[R + c::IMPORT as usize] = F(import_alone);
    t[R + c::EXPORT as usize] = F(wrong);
    t
}
/// The body of a loop or `with`, where no declaration can stand.
static T_ALONE: T = alone(F(wrong));
/// Behind `if (..)`, `else` and a label.
static T_ALONE_FN: T = alone(F(function_alone));
static T_DECL: T = statements::<DECLARED_>(F(comma_declaration));
/// Behind `return` and `throw`.
static T_GIVEN: T = statements::<GIVEN>(F(comma_seq));
/// Behind `export default`.
static T_DEFAULT: T = statements::<GIVEN>(F(wrong));

const WRONG: T = expression(F(wrong), F(wrong_or_tagged));
static T_ARGS: T = starting(
    starting(with(with(WRONG, c::COMMA, F(comma_list)), c::RP, F(close_list::<40>)), c::RP, F(close_empty::<40>)),
    c::SPREAD,
    F(spread_element::<{ t::SPREAD }>),
);
static T_IMPORT: T = starting(with(with(WRONG, c::COMMA, F(comma_list)), c::RP, F(import_close)), c::RP, F(import_end));
static T_ARRAY: T = starting(
    starting(
        starting(with(with(WRONG, c::COMMA, F(comma_list)), c::RB, F(close_list::<16>)), c::RB, F(close_empty::<16>)),
        c::SPREAD,
        F(spread_element::<{ t::SPREAD }>),
    ),
    c::COMMA,
    F(hole),
);
static T_INDEX: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RB, F(index_close));
static T_GROUP: T = starting(
    starting(with(with(with(WRONG, c::COMMA, F(comma_group)), c::RP, F(close_group)), c::COLON, F(group_mark)), c::RP, F(only_parameters)),
    c::SPREAD,
    F(only_parameters),
);
static T_IF: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(head_end::<IF_THEN>));
static T_HEAD: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(head_end::<PLAIN>));
static T_COND: T = starting(starting(starting(with(WRONG, c::COLON, F(cond_colon)), c::COLON, F(cond_empty)), c::COMMA, F(cond_empty)), c::RP, F(cond_empty));
/// Between the parts of a template.
static T_TPL: T = with(with(with(WRONG, c::COMMA, F(comma_seq)), c::TM, F(template_middle)), c::TT, F(template_close));
static T_KEY: T = with(WRONG, c::RB, F(computed_close));
/// The body of an arrow function that has another context than the code around it.
const APART: T = expression(F(apart_end::<false>), F(apart_end::<true>));
static T_APART: T = APART;
static T_APART_NO_IN: T = with(APART, c::REL, F(apart_relation));
const SEQ: T = starting(
    starting(with(expression(F(seq_end::<false>), F(seq_end::<true>)), c::COMMA, F(comma_list)), c::RP, F(only_parameters)),
    c::SPREAD,
    F(only_parameters),
);
static T_SEQ: T = SEQ;
static T_SEQ_NO_IN: T = with(SEQ, c::REL, F(seq_relation));

/// An operand and what is attached to it, but no operator.
const fn unit(other: F, other_behind: F) -> T {
    let mut t = expression(other, other_behind);
    let all = [
        c::NULLISH, c::OROR, c::ANDAND, c::BOR, c::XOR, c::BAND, c::EQL, c::REL, c::GT, c::SHIFT, c::ADD, c::MUL, c::POW, c::QUES, c::AS, c::EQ, c::ASOP, c::INCDEC,
        c::ARROW,
    ];
    let mut i = 0;
    while i < all.len() {
        t = with(t, all[i], other);
        i += 1;
    }
    t[E + c::LT as usize] = other;
    t
}
/// Behind `?.`.
static T_CHAIN: T = {
    let mut t = unit(F(chain_end::<false>), F(chain_end::<true>));
    t[A + c::LP as usize] = F(call_open::<true>);
    t[D + c::LP as usize] = F(call_open::<true>);
    t[A + c::LB as usize] = F(index_open::<true>);
    t[D + c::LB as usize] = F(index_open::<true>);
    t
};
/// Behind `++` or `--`.
static T_PREFIX: T = unit(F(prefix_end::<false>), F(prefix_end::<true>));
/// Behind a comment `/* @__PURE__ */`.
const T_PURE_: T = unit(F(mark_end::<false>), F(mark_end::<true>));
static T_PURE: T = T_PURE_;
/// The same in a decorator, which `[` does not belong to.
static T_PURE_DECORATOR: T = with(T_PURE_, c::LB, F(mark_end::<false>));
/// Behind `new`.
static T_NEW: T = {
    let mut t = with(unit(F(new_end::<false>), F(new_end::<true>)), c::LP, F(new_arguments));
    t[A + c::QDOT as usize] = F(wrong);
    t[D + c::QDOT as usize] = F(wrong);
    t
};

// Expressions that a function asks for
const ONE: T = expression(F(leave::<false>), F(leave::<true>));
pub(crate) static T_ONE: T = ONE;
/// In the middle of a conditional. No class is 127: tables with the same entries could end up at the same address.
pub(crate) static T_ONE_TERN: T = starting(ONE, 127, F(wrong));
pub(crate) static T_ONE_NO_IN: T = with(ONE, c::REL, F(leave_relation));
const UNIT: T = unit(F(leave_unit::<false>), F(leave_unit::<true>));
pub(crate) static T_UNIT: T = UNIT;
/// `@a [b]` is a decorator and a name in brackets.
pub(crate) static T_DECORATOR: T = with(UNIT, c::LB, F(leave_unit::<false>));
/// Outside of a class that a function has asked for.
static T_DONE: T = {
    let mut t = [F(done::<false>); SIZE];
    let mut i = 0;
    while i < 128 {
        t[C + i] = F(done::<true>);
        i += 1;
    }
    t
};

/// A value, and in the parts `S` and `R` the start of a member that is not `a: b`.
static T_OBJ: T = {
    let mut t = with(with(WRONG, c::COMMA, F(comma_object)), c::RC, F(object_close));
    let mut i = 0;
    while i < 128 {
        t[S + i] = F(member_rare::<true>);
        t[R + i] = F(object_word);
        i += 1;
    }
    macro_rules! m { ($part:expr; $($x:ident => $f:expr),+ $(,)?) => { $(t[$part + c::$x as usize] = F($f);)+ } }
    m! { S; COMMA => short_comma, RC => short_close, LP => object_call }
    m! { R; RC => object_empty, SPREAD => spread_element::<{ t::OBJECT_SPREAD }>, LB => object_computed, MARK => marked_start }
    t
};
/// Between the members of a class.
static T_CLASS: T = {
    let mut t = [F(class_rare::<true>); SIZE];
    let mut i = 0;
    while i < 128 {
        t[R + i] = F(class_rare::<false>);
        i += 1;
    }
    t[S + c::LP as usize] = F(class_call);
    t[R + c::RC as usize] = F(class_end);
    t[R + c::SEMI as usize] = F(class_empty);
    t[R + c::ODD as usize] = F(class_private);
    t[R + c::MARK as usize] = F(marked_start);
    t
};
/// The value of a field.
static T_FIELD: T = {
    let t = expression(F(field_line::<false>), F(field_line::<true>));
    with(with(t, c::SEMI, F(field_semicolon)), c::RC, F(field_close))
};

static T_SWITCH: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(switch_open));
static T_SWITCH_BODY: T = {
    let mut t = [F(wrong); SIZE];
    t[R + c::LC as usize] = F(switch_body);
    t[R + c::MARK as usize] = F(marked_start);
    t
};
static T_CASE: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::COLON, F(case_colon));
/// The first part of the head: a declaration, or an expression. `in` ends both.
static T_FOR_DECL: T = {
    let t = expression(F(for_each_declared), F(for_each_declared_behind));
    with(with(with(t, c::SEMI, F(for_declared)), c::COMMA, F(comma_declaration)), c::REL, F(for_relation::<true>))
};
static T_FOR_INIT: T = {
    let t = expression(F(for_target), F(for_target_behind));
    with(with(with(t, c::SEMI, F(for_first)), c::COMMA, F(comma_seq)), c::REL, F(for_relation::<false>))
};
static T_FOR_TEST: T = starting(with(with(WRONG, c::COMMA, F(comma_seq)), c::SEMI, F(for_second)), c::SEMI, F(for_second_empty));
static T_FOR_STEP: T = starting(with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(for_end)), c::RP, F(for_end_empty));
static T_FOR_OF: T = with(WRONG, c::RP, F(for_each_end));
static T_FOR_IN: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(for_each_end));
static T_WHILE: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(while_end));
