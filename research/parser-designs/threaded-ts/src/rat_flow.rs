// `switch`, `for`, `try` and `do`: steps of rat.rs.

// ------------------------------------------------------------------------------------------ switch

step!(switch_, z => {
    if unlikely(z.c as u8 != c::LP | SELF) {
        bad!(z, z.p + 1)
    }
    role!(z, z.p) = SWITCH;
    head!(z, PLAIN, T_SWITCH)
});
/// `)` behind `switch (a`. In the braces there are clauses and nothing else. Their entry stands on one for the brace, which also
/// knows whether there was a `default`.
step!(switch_open, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    let i = z.p + 1;
    if unlikely(z.c as u8 != c::LC | SELF) {
        bad!(z, i)
    }
    role!(z, i) = SWITCH_BODY;
    from_token!(z, i + 1);
    if unlikely(!matches!(z.c as u8 ^ SELF, c::CLAUSE | c::RC)) {
        bad!(z, i + 1)
    }
    at!(z.fp, 0, i);
    z.fp = z.fp.add(1);
    z.top = z.fp;
    at!(z.top, L_CLAUSE, (*z.s()).n + 60);
    statement!(z)
});
/// `case` or `default`, the end of the clause in front.
step!(clause, z => {
    let t = z.top;
    if unlikely(lv!(t) != L_CLAUSE) {
        bad!(z, z.p)
    }
    put!(z, pos!(t), z.p);
    at!(t, L_CLAUSE, z.p);
    if unlikely(kind!(z, z.p) == KwDefault) {
        if lv!(t.sub(1)) != 0 || z.c as u8 != c::COLON | SELF {
            bad!(z, z.p)
        }
        at!(t.sub(1), 1, pos!(t.sub(1)));
        role!(z, z.p) = DEFAULT_CASE;
        z.c = c::COLON as usize;
    }
    if likely(z.c == c::COLON as usize) {
        role!(z, z.q) = CASE_COLON;
        from_token!(z, z.q + 1);
        statement!(z)
    }
    *t.add(1) = z.p as u64;
    *t.add(2) = z.p as u64;
    z.fp = t.add(1);
    z.top = t.add(2);
    z.tab = T_CASE.as_ptr();
    operand!(z)
});
step!(case_colon, z => {
    settle!(z);
    role!(z, z.p) = CASE_COLON;
    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z)
});
step!(switch_end, z => {
    let t = z.top;
    put!(z, pos!(t), z.p);
    let open = pos!(t.sub(1));
    put!(z, open, z.p);
    put!(z, z.p, open);
    let i = z.p + 1;
    put!(z, pos!(t.sub(2)), i);
    z.top = t.sub(3);
    next_statement!(z, i)
});
static T_SWITCH: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(switch_open));
static T_CASE: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::COLON, F(case_colon));

// ------------------------------------------------------------------------------------------ for

/// `for (`. `fp` is the parenthesis, `fp[1]` the declaration or whatever waits first, below is `for` itself.
step!(for_, z => {
    let open = z.p + 1;
    let i = open + 1;
    let k = kind!(z, i);
    if unlikely(z.c as u8 != c::LP | SELF) {
        go!(z, for_rare)
    }
    let t = z.top;
    let first = z.p;
    macro_rules! enter { () => {{
        role!(z, open) = FOR_HEAD;
        at!(t.add(1), PLAIN, first);
        *t.add(2) = open as u64;
        *t.add(3) = open as u64;
        z.fp = t.add(2);
        z.top = t.add(3);
    }}; }
    if likely(matches!(k, KwVar | KwConst | KwLet)) {
        let mut e = 0;
        if likely(role!(z, i + 1) == REF) {
            if *z.info.add(i + 1) == c::EQ as u16 | 2 << 8 {
                enter!();
                at!(z.top, LOW, i);
                role_pair!(z, i + 1, BIND, INIT);
                wait!(z, LOW, i + 2);
                z.tab = T_FOR_DECL.as_ptr();
                from_token!(z, i + 3);
                operand!(z)
            }
            if matches!(kind!(z, i + 2), KwOf | KwIn) {
                role!(z, i + 1) = BIND;
                e = i + 2;
            }
        } else if k != KwLet || matches!(kind!(z, i + 1), LBrace | LBracket) {
            e = match kind!(z, i + 1) {
                LBrace => (*z.s()).names(i + 1, SHORT_BIND, RBrace),
                LBracket => (*z.s()).names(i + 1, BIND, RBracket),
                _ => 0,
            };
            if e != 0 {
                role!(z, i + 1) = if kind!(z, i + 1) == LBrace { OBJECT_BIND } else { ARRAY_BIND };
                e = if matches!(kind!(z, e + 1), KwOf | KwIn) { e + 1 } else { 0 };
            }
        }
        if unlikely(e == 0) {
            go!(z, for_rare)
        }
        enter!();
        put!(z, i, e);
        z.p = e;
        from_token!(z, e + 1);
        go!(z, for_each)
    }
    if unlikely(matches!(k, KwUsing | KwAwait) || k == Ident && is!(kind!(z, i + 1), IDENT) && (*z.s()).is_using(i)) {
        go!(z, for_rare)
    }
    enter!();
    if k == Semi {
        z.p = i;
        from_token!(z, i + 1);
        go!(z, for_first)
    }
    z.tab = T_FOR_INIT.as_ptr();
    from_token!(z, i);
    operand!(z)
});
/// The next part of the head starts behind the semicolon at `p`; nothing waits for its end.
macro_rules! for_part { ($z:ident, $tab:expr) => {{
    settle!($z);
    role!($z, $z.p) = FOR_SEMI;
    $z.top = $z.fp.add(1);
    at!($z.top, LOW, pos!($z.fp));
    $z.tab = $tab.as_ptr();
    operand!($z)
}}; }
step!(for_first, z => { for_part!(z, T_FOR_TEST) });
step!(for_second, z => { for_part!(z, T_FOR_STEP) });
step!(for_second_empty, z => {
    if role!(z, z.p - 1) != FOR_SEMI {
        bad!(z, z.p)
    }
    go!(z, for_second)
});
step!(for_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z, T_ALONE)
});
step!(for_end_empty, z => {
    if role!(z, z.p - 1) != FOR_SEMI {
        bad!(z, z.p)
    }
    go!(z, for_end)
});
/// `of` or `in` at `p`; what is in front of it is done with.
step!(for_each, z => {
    let of = kind!(z, z.p) == KwOf;
    role!(z, z.p) = if of { FOR_OF } else { FOR_IN };
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    z.tab = if of { T_FOR_OF.as_ptr() } else { T_FOR_IN.as_ptr() };
    operand!(z)
});
/// The same behind an expression, which has to be a target. Everything else is wrong here.
step!(for_target, z => {
    let s = z.s();
    let k = kind!(z, z.p);
    if k != KwOf && k != KwIn {
        bad!(z, z.p)
    }
    settle!(z);
    let start = pos!(z.fp) + 1;
    // `for (let.a of b)` and `for (async of b)` are excluded, they look too much like others.
    let first = kind!(z, start);
    if k == KwOf && (first == KwLet || first == KwAsync && z.p == start + 1) {
        bad!(z, start)
    }
    let ctx = (*s).ctx | IN;
    call!(z, to_target_slow(start, z.p, ctx));
    if (*s).err != NO {
        bad!(z, start)
    }
    go!(z, for_each)
});
step!(for_target_behind, z => {
    z.p = behind!(z);
    from_token!(z, z.p + 1);
    go!(z, for_target)
});
step!(for_relation, z => {
    if kind!(z, z.p) == KwIn {
        go!(z, for_target)
    }
    go!(z, infix::<LV_REL>)
});
/// Annex B: `for (var a = 1 in b)`
step!(for_late, z => {
    if kind!(z, z.p) != KwIn {
        go!(z, infix::<LV_REL>)
    }
    settle!(z);
    if !(*z.s()).one_binding(pos!(z.fp) + 1, z.p) {
        bad!(z, z.p)
    }
    go!(z, for_each)
});
/// The same behind an arrow function, which nothing else could follow.
step!(for_late_whole, z => {
    if kind!(z, z.p) != KwIn {
        bad!(z, z.p)
    }
    go!(z, for_late)
});
/// `,` in a declaration, which itself waits below for the end of all of it.
step!(for_comma, z => {
    role!(z, z.p) = DSEP;
    let mut t = z.fp.add(2);
    while t <= z.top {
        put!(z, pos!(t), z.p);
        t = t.add(1);
    }
    z.top = z.fp.add(2);
    at!(z.top, LOW, z.p);
    declarator!(z)
});
/// Every other head: `for await`, types, `using`, declarations without a value.
step!(for_rare, z => {
    let ctx = (*z.s()).ctx | IN;
    let i = call!(z, for_head(z.p, ctx));
    wait!(z, PLAIN, z.p);
    z.fp = z.top;
    from_token!(z, i);
    statement!(z, T_ALONE)
});
/// The first part of the head: a declaration, or an expression. `in` ends both.
static T_FOR_DECL: T = {
    let mut t = with(with(with(WRONG, c::SEMI, F(for_first)), c::COMMA, F(for_comma)), c::REL, F(for_late));
    t[A] = F(for_late_whole); // `other!`
    t
};
static T_FOR_INIT: T = {
    let t = expression(F(for_target), F(for_target_behind));
    with(with(with(t, c::SEMI, F(for_first)), c::COMMA, F(comma_seq)), c::REL, F(for_relation))
};
static T_FOR_TEST: T = starting(with(with(WRONG, c::COMMA, F(comma_seq)), c::SEMI, F(for_second)), c::SEMI, F(for_second_empty));
static T_FOR_STEP: T = starting(with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(for_end)), c::RP, F(for_end_empty));
static T_FOR_OF: T = with(WRONG, c::RP, F(for_end));
static T_FOR_IN: T = with(with(WRONG, c::COMMA, F(comma_part)), c::RP, F(for_end));

// ------------------------------------------------------------------------------------------ try and do

/// The block at token `$i` is a part of the statement on top of the stack.
macro_rules! part_block { ($z:ident, $i:expr) => {{
    let i = $i;
    wait!($z, OPEN, i);
    $z.fp = $z.top;
    from_token!($z, i + 1);
    statement!($z)
}}; }
step!(try_, z => {
    if unlikely(z.c as u8 != c::LC | SELF) {
        bad!(z, z.p + 1)
    }
    role!(z, z.p) = TRY;
    wait!(z, L_PART, z.p);
    part_block!(z, z.p + 1)
});
step!(do_, z => {
    role!(z, z.p) = DO;
    wait!(z, L_PART, z.p);
    z.fp = z.top;
    statement!(z, T_ALONE)
});
/// A block of `try`, or the statement of `do`, ended in front of token `p`.
step!(part_end, z => {
    let (s, word) = (z.s(), pos!(z.top));
    let (part, next) = (kind!(z, word), kind!(z, z.p));
    if part == KwDo {
        if next != KwWhile || kind!(z, z.p + 1) != LParen {
            bad!(z, z.p)
        }
        role!(z, z.p) = DO_WHILE;
        from_token!(z, z.p + 1);
        head!(z, LOW, T_WHILE)
    }
    if part == KwTry {
        if next == KwCatch {
            role!(z, z.p) = CATCH;
            let mut i = z.p + 1;
            if likely(kind!(z, i) == LParen) {
                if likely(role!(z, i + 1) == REF && kind!(z, i + 2) == RParen) {
                    role_pair!(z, i, CATCH_HEAD, BIND);
                    put!(z, i, i + 2);
                    put!(z, i + 2, i);
                    i += 3;
                } else {
                    let ctx = (*s).ctx | IN;
                    i = call!(z, catch_head(i, ctx));
                }
            }
            if kind!(z, i) != LBrace {
                bad!(z, i)
            }
            wait!(z, L_PART, z.p);
            part_block!(z, i)
        }
        if next != KwFinally {
            bad!(z, z.p)
        }
    } else {
        put!(z, word, z.p);
        z.top = z.top.sub(1);
    }
    if next == KwFinally && part != KwFinally {
        role!(z, z.p) = FINALLY;
        if kind!(z, z.p + 1) != LBrace {
            bad!(z, z.p + 1)
        }
        wait!(z, L_PART, z.p);
        part_block!(z, z.p + 1)
    }
    put!(z, pos!(z.top), z.p);
    z.top = z.top.sub(1);
    next_statement!(z, z.p)
});
/// `)` behind `do a while (b`.
step!(while_end, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    let t = z.fp;
    let i = z.p + 1 + (kind!(z, z.p + 1) == Semi) as usize;
    put!(z, pos!(t.sub(1)), i);
    put!(z, pos!(t.sub(2)), i);
    z.top = t.sub(3);
    from_token!(z, i);
    next_statement!(z, i)
});
static T_WHILE: T = with(with(WRONG, c::COMMA, F(comma_seq)), c::RP, F(while_end));

impl Rat {
    /// `(a)` behind `catch`
    #[inline(never)]
    fn catch_head(&mut self, p: usize, ctx: u32) -> usize {
        set!(self, p, CATCH_HEAD);
        let mut e = self.binding(p + 1, ctx);
        if self.ts && k!(self, e) == Colon {
            e = self.annot(e, ctx);
        }
        self.close(p, e, RParen)
    }
}
