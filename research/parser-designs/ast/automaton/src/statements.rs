//! Statements and declarations.
//!
//! When a statement ends, the next one gets a place in the list and 32 bytes for its node before anything is known about it. Mostly it is an expression, whose
//! operand has a place to go to then. A keyword takes the 32 bytes as the beginning of its own node, which it can because nothing has been allocated
//! since. A statement that is a part of another one goes straight to its place in that node, and what comes after it begins as the next one of the list;
//! `else`, `catch`, `finally` and the `while` of a `do` take that back.
use crate::events::*;
use crate::expressions::target;
use crate::functions::last_statement;
use crate::machine::*;
use crate::nodes::*;
use crate::tables::*;
use ast_common::raw::Val;
use lanes::roles::*;
use oxc_ast::ast::Directive;
use oxc_str::Str;

step!(
/// `a;`
expression_semicolon(z) {
    let then = ahead!(z, frame!(z).list);
    operand!(z);
    let n = frame!(z).stmt;
    set_end_and_id(n, end_of!(z, z.i), id(z.i, 2));
    put_new(frame!(z).slot, EXPRESSION_STATEMENT, n);
    next_statement!(z, z.i + 1, then)
});
step!(
/// `a` at the end of a line. Behind `do a; while (b)` and what modules import no statement is open, although one could end there.
expression_end(z) {
    let then = ahead!(z, frame!(z).list);
    let x = x!(z);
    if nothing!(z, x) {
        next!(z)
    }
    put(z.hole, x);
    let n = frame!(z).stmt;
    let i = z.i;
    // The parts of a template use this id themselves.
    let which = if matches!(kind!(z, i - 1), kinds::TemplateNoSub | kinds::TemplateTail) { 1 } else { 3 };
    set_end_and_id(n, end_of!(z, i - 1), id(i - 1, which));
    put_new(frame!(z).slot, EXPRESSION_STATEMENT, n);
    next_statement!(z, i, then)
});
step!(empty_statement(z) {
    let then = ahead!(z, frame!(z).list);
    let n = frame!(z).stmt;
    set_end_and_id(n, end_of!(z, z.i), id(z.i, 2));
    put_new(frame!(z).slot, EMPTY_STATEMENT, n);
    next_statement!(z, z.i + 1, then)
});

/// Opens the list of statements of block `$n`.
macro_rules! statements_of { ($z:ident, $n:expr) => {{
    let then = ahead!($z, BLOCK_STATEMENTS.as_ptr());
    let f = $z.fp.add(1);
    (*f).node = $n;
    (*f).base = $z.top;
    (*f).list = BLOCK_STATEMENTS.as_ptr();
    $z.fp = f;
    next_statement!($z, $z.i + 1, then)
}}; }
step!(block(z) {
    let n = frame!(z).stmt;
    alloc!(z, 8);
    set_id_scope(n, id(z.i, 2));
    put_new(frame!(z).slot, BLOCK_STATEMENT, n);
    statements_of!(z, n)
});
step!(block_close<const MORE: bool>(z) {
    let then = ahead!(z, (*z.fp.sub(1)).list);
    let bytes = if MORE { last_statement!(z) } else { listed!(z) };
    let n = frame!(z).node;
    let base = frame!(z).base;
    list!(z, n.add(16), base, bytes, block_close::<false>);
    set_end(n, end_of!(z, z.i));
    z.top = base;
    z.fp = z.fp.sub(1);
    next_statement!(z, z.i + 1, then)
});

// Statements with something in parentheses and a statement behind it

/// The node of a statement with a keyword: `$size` bytes, of which 32 are there already.
macro_rules! keyword { ($z:ident, $tag:expr, $size:literal) => {{
    let n = frame!($z).stmt;
    alloc!($z, $size - 32);
    set_id(n, id($z.i, 2), 0);
    put_new(frame!($z).slot, $tag, n);
    n
}}; }
step!(if_(z) {
    let ev = behind_bracket!(z);
    let then = ahead!(z, HEAD_TABLE.as_ptr(), ev);
    let n = keyword!(z, IF_STATEMENT, 64);
    *n.add(48).cast::<u64>() = NONE_STATEMENT as u64;
    set8(n.add(56), frame!(z).ifs as u64);
    frame!(z).ifs = n;
    ends_with!(z, n, 40);
    skip!(z, ev, HEAD_TABLE.as_ptr(), HEAD_TABLE);
    next!(z, then)
});
step!(else_(z) {
    let then = ahead!(z, frame!(z).list);
    let n = frame!(z).ifs;
    frame!(z).ifs = node_at(n.add(48));
    ends_with!(z, n, 56);
    unbegin!(z);
    begin!(z, n.add(48), z.i + 1);
    next!(z, then)
});
step!(while_(z) {
    let ev = behind_bracket!(z);
    let then = ahead!(z, HEAD_TABLE.as_ptr(), ev);
    let n = keyword!(z, WHILE_STATEMENT, 48);
    ends_with!(z, n, 40);
    skip!(z, ev, HEAD_TABLE.as_ptr(), HEAD_TABLE);
    next!(z, then)
});
step!(with(z) {
    let n = keyword!(z, WITH_STATEMENT, 48);
    set_id_scope(n, id(z.i, 2));
    ends_with!(z, n, 40);
    z.tab = HEAD_TABLE.as_ptr();
    next!(z)
});
step!(
/// The `)` of the head of `if`, `while` or `with`
head_close(z) {
    let then = ahead!(z, frame!(z).list);
    operand!(z);
    begin!(z, frame!(z).stmt.add(32), z.i + 1);
    next!(z, then)
});
step!(do_(z) {
    let then = ahead!(z, frame!(z).list);
    let n = keyword!(z, DO_WHILE_STATEMENT, 48);
    // What is an `if` without `else` in the body is none for an `else` behind it.
    set8(n.add(32), frame!(z).ifs as u64);
    set8(n.add(40), frame!(z).dos as u64);
    frame!(z).dos = n;
    begin!(z, n.add(16), z.i + 1);
    next!(z, then)
});
step!(do_while(z) {
    unbegin!(z);
    let n = frame!(z).dos;
    frame!(z).ifs = *n.add(32).cast::<*mut u8>();
    frame!(z).dos = node_at(n.add(32));
    frame!(z).stmt = n;
    z.hole = n.add(32);
    z.pending = 0;
    z.tab = DO_HEAD.as_ptr();
    next!(z)
});
step!(do_head_close(z) {
    let then = ahead!(z, frame!(z).list);
    operand!(z);
    let i = z.i;
    let n = frame!(z).stmt;
    if role!(z, i + 1) == SEMI {
        set_end(n, end_of!(z, i + 1));
        z.tab = DO_END.as_ptr();
        next!(z)
    }
    set_end(n, end_of!(z, i));
    next_statement!(z, i + 1, then)
});
step!(do_semicolon(z) {
    let then = ahead!(z, frame!(z).list);
    next_statement!(z, z.i + 1, then)
});
step!(label(z) {
    let then = ahead!(z, frame!(z).list);
    let x = x!(z);
    let n = keyword!(z, LABELED_STATEMENT, 64);
    copy32(n.add(16), x.node());
    ends_with!(z, n, 56);
    begin!(z, n.add(48), z.i + 1);
    next!(z, then)
});

// Statements that end like an expression. The table `VALUE` sees to that.

step!(return_(z) {
    let then = ahead!(z, VALUE.as_ptr());
    keyword!(z, RETURN_STATEMENT, 32);
    z.tab = VALUE.as_ptr();
    next!(z, then)
});
step!(throw(z) {
    let then = ahead!(z, VALUE.as_ptr());
    keyword!(z, THROW_STATEMENT, 32);
    z.tab = VALUE.as_ptr();
    next!(z, then)
});
step!(
/// `break`, `continue`. What stands in front of the end of the statement is no value then, whatever it is.
jump<const TAG: u8>(z) {
    let i = z.i;
    let n = keyword!(z, TAG, 48);
    // The label of a statement that begins in the next line is none of this one.
    let labeled = role!(z, i + 1) == LABEL && role!(z, i + 2) != LABEL_COLON;
    copy32(n.add(16), if labeled { val!(z, i + 1).node() } else { (&raw const cx!(z).blank.label).cast() });
    z.hole = scratch!(z);
    z.tab = VALUE.as_ptr();
    next!(z)
});
step!(debugger(z) {
    keyword!(z, DEBUGGER_STATEMENT, 32);
    z.hole = scratch!(z);
    z.tab = VALUE.as_ptr();
    next!(z)
});
step!(value_semicolon(z) {
    let then = ahead!(z, frame!(z).list);
    operand_or_none!(z);
    set_end(frame!(z).stmt, end_of!(z, z.i));
    next_statement!(z, z.i + 1, then)
});
step!(value_end(z) {
    let then = ahead!(z, frame!(z).list);
    operand_or_none!(z);
    set_end(frame!(z).stmt, end_of!(z, z.i - 1));
    next_statement!(z, z.i, then)
});
step!(value_close(z) {
    operand_or_none!(z);
    set_end(frame!(z).stmt, end_of!(z, z.i - 1));
    z.tab = frame!(z).list;
    as_if!(z, DONE)
});

// `try`

/// The block that opens here
macro_rules! block_node { ($z:ident) => {{
    let b = alloc!($z, 40);
    set_start(b, start_of!($z, $z.i));
    set_id_scope(b, id($z.i, 2));
    b
}}; }
step!(try_(z) {
    let n = keyword!(z, TRY_STATEMENT, 40);
    zero16(n.add(24));
    frame!(z).attempt = n;
    z.tab = TRY_OPEN.as_ptr();
    next!(z)
});
step!(try_block(z) {
    let b = block_node!(z);
    set8(frame!(z).attempt.add(16), b as u64);
    statements_of!(z, b)
});
step!(catch(z) {
    unbegin!(z);
    let n = frame!(z).attempt;
    let c = alloc!(z, 64);
    set_start(c, start_of!(z, z.i));
    set_id_scope(c, id(z.i, 2));
    let none = (&raw const cx!(z).blank.catch).cast::<u8>();
    copy32(c.add(16), none);
    set8(c.add(48), *none.add(32).cast::<u64>());
    set8(n.add(24), c as u64);
    ends_with!(z, n, 24);
    ends_with!(z, c, 56);
    frame!(z).decl = c;
    z.tab = CATCH_OPEN.as_ptr();
    next!(z)
});
step!(catch_head_close(z) {
    let x = x!(z);
    let p = frame!(z).decl.add(16);
    set8(p, x.start() as u64 | (end_of!(z, z.i - 1) as u64) << 32);
    set_id(p, id(z.i - 1, 3), 0);
    put(p.add(16), target(x));
    set8(p.add(32), 0);
    next!(z)
});
step!(catch_block(z) {
    let b = block_node!(z);
    set8(frame!(z).decl.add(56), b as u64);
    statements_of!(z, b)
});
step!(finally(z) {
    unbegin!(z);
    ends_with!(z, frame!(z).attempt, 32);
    z.tab = FINALLY_OPEN.as_ptr();
    next!(z)
});
step!(finally_block(z) {
    let b = block_node!(z);
    set8(frame!(z).attempt.add(32), b as u64);
    statements_of!(z, b)
});

// `switch`: its clauses lie on the stack, and the statements of the last one behind them.

/// The bytes of a clause
const CASE_SIZE: usize = 56;
step!(switch(z) {
    let n = keyword!(z, SWITCH_STATEMENT, 56);
    set_id_scope(n, id(z.i, 2));
    z.tab = SWITCH_HEAD.as_ptr();
    next!(z)
});
step!(switch_head_close(z) {
    operand!(z);
    next!(z)
});
step!(switch_body(z) {
    let n = frame!(z).stmt;
    z.fp = z.fp.add(1);
    frame!(z).node = n;
    frame!(z).base = z.top;
    frame!(z).list = CLAUSE.as_ptr();
    z.tab = CLAUSES.as_ptr();
    next!(z)
});
macro_rules! clause { ($z:ident) => {{
    let c = $z.top;
    $z.top = c.add(CASE_SIZE);
    set_start(c, start_of!($z, $z.i));
    set_id(c, id($z.i, 2), 0);
    frame!($z).owner = c;
    $z.pending = 0;
    $z.tab = CASE_TEST.as_ptr();
    c
}}; }
step!(case(z) {
    let c = clause!(z);
    z.hole = c.add(16);
    next!(z)
});
step!(default_case(z) {
    let c = clause!(z);
    *c.add(16).cast::<u64>() = NONE_EXPRESSION as u64;
    z.hole = scratch!(z);
    next!(z)
});
step!(comma_in_case(z) {
    operand!(z);
    if z.pending & SEQUENCE == 0 {
        frame!(z).root = frame!(z).owner.add(16);
        go!(z, crate::expressions::first_comma)
    }
    go!(z, crate::expressions::next_comma)
});
step!(case_colon(z) {
    let then = ahead!(z, frame!(z).list);
    operand!(z);
    next_statement!(z, z.i + 1, then)
});
/// The statements of a clause are complete. It ends in front of the event.
macro_rules! clause_done { ($z:ident, $again:expr) => {{
    let c = frame!($z).owner;
    let statements = c.add(CASE_SIZE);
    list!($z, c.add(32), statements, $z.top.offset_from_unsigned(statements), $again);
    set_end(c, end_of!($z, $z.i - 1));
    $z.top = statements;
}}; }
step!(next_clause(z) {
    unbegin!(z);
    go!(z, next_clause_done)
});
step!(next_clause_done(z) {
    clause_done!(z, next_clause_done);
    z.tab = CLAUSES.as_ptr();
    as_if!(z, role!(z, z.i))
});
step!(clause_close<const MORE: bool>(z) {
    if MORE {
        last_statement!(z);
    }
    clause_done!(z, clause_close::<false>);
    go!(z, switch_close)
});
step!(switch_close(z) {
    let then = ahead!(z, (*z.fp.sub(1)).list);
    let n = frame!(z).node;
    let base = frame!(z).base;
    let bytes = listed!(z);
    records!(z, n.add(32), base, bytes, 56, switch_close);
    set_end(n, end_of!(z, z.i));
    z.top = base;
    z.fp = z.fp.sub(1);
    next_statement!(z, z.i + 1, then)
});

// Declarations. The first declarator lies behind the node of the declaration. If there are more, all of them go to the stack until the last one is
// complete.

/// The bytes of a declarator
const DECLARATOR: usize = 56;
/// Declaration `$n` with its keyword at `$i`, all but its start, and its first declarator
macro_rules! declaration { ($z:ident, $n:expr, $i:expr) => {{
    let (n, i): (*mut u8, usize) = ($n, $i);
    let kind = kind!($z, i);
    set_id(n, id(i, 2), if kind == kinds::KwVar { 0 } else if kind == kinds::KwLet { 1 } else { 2 });
    vector(n.add(16), n.add(40), 1, cx!($z).arena);
    frame!($z).var = n;
    declarator!($z, n.add(40), i + 1);
}}; }
macro_rules! declarator { ($z:ident, $d:expr, $first:expr) => {{
    let (d, first): (*mut u8, usize) = ($d, $first);
    set_start(d, start_of!($z, first));
    set_id(d, id(first, 3), 0);
    set8(d.add(32), 0);
    set8(d.add(40), NONE_EXPRESSION as u64);
    frame!($z).decl = d;
}}; }
/// A declarator ends in front of the event, with its value or behind its name or pattern.
macro_rules! declared { ($z:ident, $value:expr) => {{
    if $value {
        operand!($z);
    } else {
        put(frame!($z).decl.add(16), target(x!($z)));
    }
    set_end(frame!($z).decl, end_of!($z, $z.i - 1));
}}; }
/// `const a` without a value is only allowed in `for (const a of b)`; the automaton lets it through.
macro_rules! constant { ($z:ident, $value:expr) => {{
    if !$value && unlikely(*frame!($z).var.add(12) == 2) {
        go!($z, odd)
    }
}}; }
/// The whole declaration ends with token `$last`.
macro_rules! declaration_done { ($z:ident, $value:expr, $several:expr, $last:expr, $again:expr) => {{
    declared!($z, $value);
    let n = frame!($z).var;
    if $several {
        let first = frame!($z).decls;
        records!($z, n.add(16), first, $z.top.offset_from_unsigned(first), 56, $again);
        $z.top = first;
    }
    set_end(n, end_of!($z, $last));
}}; }
step!(variables(z) {
    let then = ahead!(z, DECLARATION.as_ptr());
    let n = frame!(z).stmt;
    alloc!(z, 40 + DECLARATOR - 32);
    put_new(frame!(z).slot, VARIABLE_DECLARATION, n);
    declaration!(z, n, z.i);
    z.tab = DECLARATION.as_ptr();
    next!(z, then)
});
/// `a = ..`
macro_rules! initializer { ($z:ident, $table:expr) => {{
    let then = ahead!($z, $table.as_ptr());
    let d = frame!($z).decl;
    put(d.add(16), target(x!($z)));
    $z.hole = d.add(40);
    $z.pending = 0;
    $z.tab = $table.as_ptr();
    next!($z, then)
}}; }
step!(initializer<const SEVERAL: bool>(z) { initializer!(z, if SEVERAL { &DECLARATIONS_VALUE } else { &DECLARATION_VALUE }) });
/// The comma in front of one more declarator
macro_rules! declarators { ($z:ident, $value:expr, $several:expr, $table:expr) => {{
    let then = ahead!($z, $table.as_ptr());
    constant!($z, $value);
    declared!($z, $value);
    if !$several {
        let d = frame!($z).decl;
        frame!($z).decls = $z.top;
        copy32($z.top, d);
        copy32($z.top.add(DECLARATOR - 32), d.add(DECLARATOR - 32));
        $z.top = $z.top.add(DECLARATOR);
    }
    let d = $z.top;
    $z.top = d.add(DECLARATOR);
    declarator!($z, d, $z.i + 1);
    $z.tab = $table.as_ptr();
    next!($z, then)
}}; }
step!(declarators<const VALUE: bool, const SEVERAL: bool>(z) { declarators!(z, VALUE, SEVERAL, DECLARATIONS) });
step!(declaration_semicolon<const VALUE: bool, const SEVERAL: bool>(z) {
    let then = ahead!(z, frame!(z).list);
    constant!(z, VALUE);
    declaration_done!(z, VALUE, SEVERAL, z.i, declaration_semicolon::<VALUE, SEVERAL>);
    next_statement!(z, z.i + 1, then)
});
step!(declaration_end<const VALUE: bool, const SEVERAL: bool>(z) {
    let then = ahead!(z, frame!(z).list);
    constant!(z, VALUE);
    declaration_done!(z, VALUE, SEVERAL, z.i - 1, declaration_end::<VALUE, SEVERAL>);
    next_statement!(z, z.i, then)
});
step!(declaration_close<const VALUE: bool, const SEVERAL: bool>(z) {
    constant!(z, VALUE);
    declaration_done!(z, VALUE, SEVERAL, z.i - 1, declaration_close::<VALUE, SEVERAL>);
    z.tab = frame!(z).list;
    as_if!(z, DONE)
});

// `for`: all three kinds have their first child at the same place, so that it does not matter that nobody knows at first which one it is.

/// `for (;;)` has the pointer to its body here. The others end in front of it, so that it can hold whether there is an `await` until that is known.
const FOR_AWAIT_AT: usize = 72;
step!(for_(z) {
    let then = ahead!(z, FOR_INIT.as_ptr());
    let n = keyword!(z, FOR_STATEMENT, 80);
    set_id_scope(n, id(z.i, 2));
    set8(n.add(16), NO_FOR_INIT as u64);
    set8(n.add(32), NONE_EXPRESSION as u64);
    set8(n.add(48), NONE_EXPRESSION as u64);
    set8(n.add(FOR_AWAIT_AT), (role!(z, z.i + 1) == FOR_AWAIT) as u64);
    z.tab = FOR_INIT.as_ptr();
    next!(z, then)
});
/// The next part of the head goes to `$at` of the node.
macro_rules! part_of_for { ($z:ident, $at:literal, $table:expr) => {{
    let then = ahead!($z, $table.as_ptr());
    $z.hole = frame!($z).stmt.add($at);
    $z.pending = 0;
    $z.tab = $table.as_ptr();
    next!($z, then)
}}; }
macro_rules! operand_if_any { ($z:ident) => {{
    let x = x!($z);
    if !nothing!($z, x) {
        put($z.hole, x);
    }
}}; }
step!(for_test(z) {
    operand_if_any!(z);
    part_of_for!(z, 32, FOR_TEST)
});
step!(for_update(z) {
    operand_if_any!(z);
    part_of_for!(z, 48, FOR_UPDATE)
});
step!(for_close(z) {
    let then = ahead!(z, frame!(z).list);
    operand_if_any!(z);
    let n = frame!(z).stmt;
    ends_with!(z, n, 72);
    begin!(z, n.add(64), z.i + 1);
    next!(z, then)
});
step!(for_variables(z) {
    let then = ahead!(z, FOR_DECLARATION.as_ptr());
    let v = alloc!(z, 40 + DECLARATOR);
    put_new(z.hole, FOR_INIT_DECLARATION, v);
    set_start(v, start_of!(z, z.i));
    declaration!(z, v, z.i);
    z.tab = FOR_DECLARATION.as_ptr();
    next!(z, then)
});
step!(for_initializer<const SEVERAL: bool>(z) { initializer!(z, if SEVERAL { &FOR_DECLARATIONS_VALUE } else { &FOR_DECLARATION_VALUE }) });
step!(for_declarators<const VALUE: bool, const SEVERAL: bool>(z) { declarators!(z, VALUE, SEVERAL, FOR_DECLARATIONS) });
step!(for_declaration_test<const VALUE: bool, const SEVERAL: bool>(z) {
    constant!(z, VALUE);
    declaration_done!(z, VALUE, SEVERAL, z.i - 1, for_declaration_test::<VALUE, SEVERAL>);
    part_of_for!(z, 32, FOR_TEST)
});
/// `in` or `of`: the node is one of the other kinds.
macro_rules! for_each { ($z:ident, $tag:expr) => {{
    *frame!($z).slot = $tag;
    let n = frame!($z).stmt;
    set8(n.add(64), *n.add(FOR_AWAIT_AT).cast::<u64>());
    part_of_for!($z, 32, FOR_RIGHT)
}}; }
step!(for_each<const TAG: u8>(z) {
    put(frame!(z).stmt.add(16), target(crate::expressions::strip(x!(z))));
    for_each!(z, TAG)
});
step!(for_each_variable<const TAG: u8>(z) {
    declaration_done!(z, false, false, z.i - 1, odd);
    *frame!(z).stmt.add(16) = FOR_LEFT_DECLARATION;
    for_each!(z, TAG)
});
step!(for_each_close(z) {
    let then = ahead!(z, frame!(z).list);
    operand!(z);
    let n = frame!(z).stmt;
    ends_with!(z, n, 56);
    begin!(z, n.add(48), z.i + 1);
    next!(z, then)
});

/// The strings at the beginning of the list on the stack that are statements of their own become directives. Their vector goes to `to`.
#[cold]
#[inline(never)]
pub unsafe fn directives(z: &mut St, to: *mut u8) {
    let base = frame!(z).base;
    let all = listed!(z) / 16;
    let node = |k: usize| node_at(base.add(16 * k));
    let mut count = 0;
    while count < all && *base.add(16 * count) == EXPRESSION_STATEMENT && *node(count).add(16) == STRING {
        count += 1;
    }
    if count == 0 {
        return;
    }
    const SIZE: usize = size_of::<Directive>();
    if z.bump.wrapping_add(count * SIZE) > cx!(z).limit {
        new_block(z, count * SIZE);
    }
    let items = alloc!(z, count * SIZE);
    for k in 0..count {
        let (n, d) = (node(k), items.add(k * SIZE));
        let string = node_at(n.add(16));
        std::ptr::copy_nonoverlapping(n, d, 16);
        std::ptr::copy_nonoverlapping(string, d.add(16), 48);
        // Its text without the quotes, as it is written
        let (from, to) = (start(string) + 1, *string.cast::<u32>().add(1) - 1);
        d.add(64).cast::<Str>().write(Str::from(rest!(z).text(from, to)));
    }
    vector(to, items, count, cx!(z).arena);
    std::ptr::copy(base.add(16 * count), base, 16 * (all - count));
    z.top = z.top.sub(16 * count);
}

step!(
/// Behind the last token
program_close<const MORE: bool>(z) {
    if MORE && unlikely(z.i == 0) {
        // There is no token at all, and so no end of a last statement either.
        unbegin!(z);
        go!(z, program_close::<false>)
    }
    let bytes = if MORE { last_statement!(z) } else { listed!(z) };
    if unlikely(kind!(z, frame!(z).token) == kinds::String) {
        go!(z, program_directives)
    }
    list!(z, (&raw mut rest!(z).body).cast(), frame!(z).base, bytes, program_close::<false>);
    settle!(z, frame!(z).ends);
    DONE_WELL
});
step!(#[cold]
program_directives(z) {
    let mut t = z;
    directives(&mut t, (&raw mut rest!(z).directives).cast());
    z = t;
    // An empty span and no string
    frame!(z).token = rest!(z).input.n;
    go!(z, program_close::<false>)
});
