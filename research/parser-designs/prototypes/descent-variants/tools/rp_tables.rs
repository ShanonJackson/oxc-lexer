/// Tables by token class first: a simple operand in front (`A`), a token where an operand is due (`B`), an operand or the event directly behind
/// a closer (`C`, `D`), an operand or a token that starts a statement (`S`, `R`).
mod by {
    pub const A: usize = 0;
    pub const B: usize = 128;
    pub const C: usize = 256;
    pub const D: usize = 384;
    pub const S: usize = 512;
    pub const R: usize = 640;
}
type ByClass = [F; 768];
/// What all places in an expression have in common; `other` is for events that do not continue it.
const fn expression(other: F, other_behind: F) -> ByClass {
    let mut t = [other; 768];
    let mut i = 0;
    while i < 128 {
        t[by::B + i] = F(primary);
        t[by::C + i] = other_behind;
        i += 1;
    }
    t[by::B + c::LP as usize] = F(group_any);
    t[by::B + c::LB as usize] = F(array);
    t[by::B + c::LC as usize] = F(object);
    t[by::B + c::UNOP as usize] = F(unary);
    t[by::B + c::ADD as usize] = F(unary);
    t[by::B + c::FN as usize] = F(function::<false>);
    let mut from = by::A;
    loop {
        macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[from + c::$x as usize] = F($f);)+ } }
        m! {
            OROR => infix::<{ c::OROR as u32 }>, ANDAND => infix::<{ c::ANDAND as u32 }>, BOR => infix::<{ c::BOR as u32 }>,
            XOR => infix::<{ c::XOR as u32 }>, BAND => infix::<{ c::BAND as u32 }>, EQL => infix::<{ c::EQL as u32 }>,
            REL => infix::<{ c::REL as u32 }>, SHIFT => infix::<{ c::SHIFT as u32 }>, ADD => infix::<{ c::ADD as u32 }>,
            MUL => infix::<{ c::MUL as u32 }>, POW => power, QUES => question, LP => call_open::<0>, LB => index_open, DOT => dot,
            QDOT => optional, TPL => tagged, TH => tagged_long, INCDEC => postfix,
        }
        t[from + c::EQ as usize] = if from == by::A { F(assign::<0>) } else { F(assign_rare) };
        t[from + c::ASOP as usize] = t[from + c::EQ as usize];
        t[from + c::ARROW as usize] = if from == by::A { F(arrow_name) } else { F(arrow_group) };
        if from == by::D {
            break;
        }
        from = by::D;
    }
    t
}
/// The same with an entry for one class behind an operand of either sort.
const fn with(mut t: ByClass, x: u8, f: F) -> ByClass {
    t[by::A + x as usize] = f;
    t[by::D + x as usize] = f;
    t
}
const fn starting(mut t: ByClass, x: u8, f: F) -> ByClass {
    t[by::B + x as usize] = f;
    t
}
const fn statements<const OWN: bool>(comma: F) -> ByClass {
    let t = expression(F(new_line::<OWN>), F(new_line_or_tagged::<OWN>));
    let t = with(t, c::SEMI, F(semicolon::<OWN, 0>));
    let t = with(t, c::RC, F(end_here::<OWN>));
    let t = with(t, c::EOF, F(end_here::<OWN>));
    with(t, c::CM, comma)
}
const STATEMENT: ByClass = {
    let mut t = statements::<false>(F(comma_all));
    let mut i = 0;
    while i < 128 {
        t[by::S + i] = t[by::A + i];
        t[by::R + i] = F(statement_rare);
        i += 1;
    }
    t[by::S + c::COLON as usize] = F(label);
    macro_rules! m { ($($x:ident => $f:expr),+ $(,)?) => { $(t[by::R + c::$x as usize] = $f;)+ } }
    m! {
        LP => t[by::B + c::LP as usize], LB => t[by::B + c::LB as usize], UNOP => t[by::B + c::UNOP as usize],
        ADD => t[by::B + c::ADD as usize],
        TH => F(primary), INCDEC => F(primary), NEW => F(primary), SUPER => F(primary),
        LC => F(block_open::<0>), RC => F(block_end), VAR => F(var), LET => F(let_), IF => F(head::<IF_THEN>), WHILE => F(head::<PLAIN>),
        WITH => F(head::<PLAIN>), RETURN => F(return_), THROW => F(throw), FN => F(function::<true>), FOR => F(for_), BREAK => F(jump_),
        CONTINUE => F(jump_), EOF => F(end_of_file), CASE => F(clause_end), DEFAULT => F(clause_end),
    }
    t
};
const WRONG: ByClass = expression(F(wrong), F(wrong_or_tagged));
const LEAVE: ByClass = expression(F(leave), F(leave_or_tagged));
const LEAVE_SEQ: ByClass = with(LEAVE, c::CM, F(comma_all));

/// By the codes of events, all sixteen of a frequent one the same.
const fn by_code(o: ByClass) -> T {
    let mut t = [o[0]; 1536];
    let mut part = 0;
    while part < 6 {
        let mut k = 0;
        while k < 256 {
            let at = part * 256;
            let f = o[part * 128 + CODES.1[k] as usize % 128];
            if is_kind(k as u8) && k != KwUsing as usize {
                t[at + k] = f;
                let first = base(k as u8);
                let mut i = 0;
                while first != 0 && i < 16 {
                    t[at + first + i] = f;
                    i += 1;
                }
            }
            k += 1;
        }
        part += 1;
    }
    t
}
/// Steps for two events at once, `$row` and what comes next, in the parts `$at`.
macro_rules! pairs { ($t:ident, [$($at:expr),+], $row:ident: $($next:ident => $f:expr),+ $(,)?) => {
    if PAIRS { for_each!($t, [$($at),+], $row, {$($next => $f),+}) }
}; }
macro_rules! for_each {
    ($t:ident, [$at:expr $(, $more:expr)*], $row:ident, {$($next:ident => $f:expr),+}) => {{
        $($t[$at + base($row) + $next as usize] = F($f);)+
        for_each!($t, [$($more),*], $row, {$($next => $f),+})
    }};
    ($t:ident, [], $row:ident, {$($next:ident => $f:expr),+}) => {{}};
}
/// For experiments: without pairs.
const PAIRS: bool = VARIANT != 2;
/// Any place where an operand can start.
const fn place(o: ByClass) -> T {
    let mut t = by_code(o);
    for_each!(t, [A, C | SELF, S], LParen, { X_RPAREN => call_flat, RPAREN_ => call_flat });
    for_each!(t, [A | SELF], LBrace, { RBRACE_ => object_empty });
    // Only `(` in front of `)`, `,` or something unusual can start an arrow function.
    for_each!(t, [A | SELF], LParen, { X_SEMI => group::<0>, X_EQ => group::<0>, X_LPAREN => group::<0>, X_LBRACKET => group::<0>, LPAREN_ => group::<0> });
    pairs!(t, [A, C | SELF, S], LParen: X_COMMA => call_open::<COMMA_>, X_LPAREN => call_open::<CALL_>, X_LBRACKET => call_open::<INDEX_>,
        LBRACE_ => call_open::<OBJECT_>, LPAREN_ => call_open::<GROUP_>, LBRACKET_ => call_open::<ARRAY_>);
    pairs!(t, [A | SELF], LParen: X_EQ => group::<LET_BE_>, X_LPAREN => group::<CALL_>, X_LBRACKET => group::<INDEX_>, LPAREN_ => group::<GROUP_>);
    t
}
/// Lists of expressions.
const fn list(o: ByClass) -> T {
    let mut t = place(o);
    pairs!(t, [A, C | SELF], Comma: X_COMMA => comma_list::<COMMA_>, X_LPAREN => comma_list::<CALL_>, X_LBRACKET => comma_list::<INDEX_>,
        LBRACE_ => comma_list::<OBJECT_>, LPAREN_ => comma_list::<GROUP_>, LBRACKET_ => comma_list::<ARRAY_>);
    t
}
/// A bracket that `$row` closes.
macro_rules! closed { ($t:ident, $row:ident) => {
    pairs!($t, [A, C | SELF], $row: SEMI_ => close_semicolon, LPAREN_ => close::<CALL_>, RETURN_ => close_assign)
}; }
const fn statement_place<const OWN: bool>(o: ByClass) -> T {
    let mut t = place(o);
    pairs!(t, [A, C | SELF], Semi: RBRACE_ => semicolon::<OWN, BLOCK_END_>, VAR_ => semicolon::<OWN, VAR__>, IF_ => semicolon::<OWN, IF__>,
        RETURN_ => semicolon::<OWN, RETURN__>, X_EQ => semicolon::<OWN, LET_BE_>, X_LPAREN => semicolon::<OWN, CALL_>,
        X_LBRACKET => semicolon::<OWN, INDEX_>);
    t
}
/// The places in which a statement can end are next to each other: `close_semicolon` counts on it.
static STATEMENTS: [T; 3] = [
    {
        let mut t = statement_place::<false>(STATEMENT);
        // `(` starts a statement as it starts an operand
        let mut i = 0;
        while i < 16 {
            t[S + SELF + base(LParen) + i] = t[A + SELF + base(LParen) + i];
            i += 1;
        }
        pairs!(t, [A, S], Eq: X_SEMI => assign::<END_>, X_LPAREN => assign::<CALL_>, X_LBRACKET => assign::<INDEX_>, LPAREN_ => assign::<GROUP_>,
            LBRACE_ => assign::<OBJECT_>, LBRACKET_ => assign::<ARRAY_>);
        pairs!(t, [S | SELF], LBrace: RBRACE_ => block_open::<BLOCK_END_>, VAR_ => block_open::<VAR__>, IF_ => block_open::<IF__>,
            RETURN_ => block_open::<RETURN__>, X_EQ => block_open::<LET_BE_>, X_LPAREN => block_open::<CALL_>, X_LBRACKET => block_open::<INDEX_>);
        t
    },
    statement_place::<true>(statements::<true>(F(comma_declaration))),
    statement_place::<true>(statements::<true>(F(comma_all))),
];
const T_STMT: &T = &STATEMENTS[0];
const T_DECL: &T = &STATEMENTS[1];
const T_RETURN: &T = &STATEMENTS[2];
static T_ARGS: T = {
    let mut t = list(starting(starting(with(with(WRONG, c::CM, F(comma_list::<0>)), c::RP, F(close::<0>)), c::RP, F(close_empty)), c::SPREAD, F(spread)));
    pairs!(t, [A, C | SELF], Comma: X_RPAREN => comma_list::<CLOSE_>);
    closed!(t, RParen);
    t
};
static T_ARRAY: T = {
    let mut t = list(starting(
        starting(starting(with(with(WRONG, c::CM, F(comma_list::<0>)), c::RB, F(close::<0>)), c::RB, F(close_empty)), c::SPREAD, F(spread)),
        c::CM,
        F(hole),
    ));
    pairs!(t, [A, C | SELF], Comma: X_RBRACKET => comma_list::<CLOSE_BRACKET_>);
    closed!(t, RBracket);
    t
};
static T_INDEX: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_seq)), c::RB, F(close::<0>)));
    closed!(t, RBracket);
    t
};
static T_GROUP: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_group)), c::RP, F(close::<0>)));
    closed!(t, RParen);
    pairs!(t, [A], Eq: X_RPAREN => assign::<CLOSE_>);
    t
};
/// `(a)` where no arrow function can be.
static T_PAREN: T = place(with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(close::<0>)));
static T_HEAD: T = {
    let mut t = place(with(with(WRONG, c::CM, F(comma_seq)), c::RP, F(head_end::<0>)));
    pairs!(t, [A, C | SELF], RParen: LBRACE_ => head_end::<BLOCK_>, RETURN_ => head_end::<RETURN__>, X_EQ => head_end::<LET_BE_>,
        X_LPAREN => head_end::<CALL_>);
    t
};
static T_OBJ: T = place(with(with(WRONG, c::CM, F(comma_object)), c::RC, F(close::<0>)));
static T_COND: T = place(with(WRONG, c::COLON, F(cond_colon)));
static T_SEQ: T = place(LEAVE_SEQ);
static T_ONE: T = place(LEAVE);
static T_SEQ_NO_IN: T = place(with(LEAVE_SEQ, c::REL, F(relation_no_in)));
static T_ONE_NO_IN: T = place(with(LEAVE, c::REL, F(relation_no_in)));
/// Outside of a bracket that was read on its own.
static T_DONE: T = {
    let mut t = [F(done); 1536];
    let mut i = 0;
    while i < SELF {
        t[C + i] = F(done_behind);
        i += 1;
    }
    t
};

