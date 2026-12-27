//! Expressions. `binary` reads an operand and all that follows it as long as it binds tighter than the operator in front, which the lower half of the
//! context tells: this is precedence climbing, from the comma up to `**`.
//!
//! Most operands are simple, a name or a literal, perhaps with members, and one comparison with the look-ahead (`ahead.rs`) says whether the expression ends
//! behind them. If not, a table has the rule for what follows, or for the operand that starts here (`RULES`). Everything that can follow has a rule of its own,
//! which gets what has been read so far, makes a node around it, and then looks in the same way for the next thing that follows (`behind`). So nobody has to
//! find out from a result what to do with it. These calls are the last thing that a rule does, and an optimizing compiler makes jumps of them, so that the
//! stack does not grow with the length of `a.b.c.d` or of `a + b + c`. Rust does not promise that: without optimization, `follow` looks at the stack each time.
//!
//! A node takes its memory as soon as it is clear what it is, and what stands on its left is written at once: then there is nothing to keep in registers while
//! its right side is read, and nothing to save.
//!
//! Parentheses may turn out to be the parameters of an arrow function, which is known only behind them. They are read as expressions, and `targets.rs` changes
//! the finished nodes into patterns.
use crate::ahead::{CLASSES, LATER_ENTRY, MARKED_ENTRY, OWN, OWN_ENTRY, class, start};
use crate::nodes::*;
use crate::parser::*;
use crate::targets::token;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, set_end, vector};
use ast_common::tag;
use oxc_ast::ast::*;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator};
use std::ptr::null;

/// What `operation` has to know of an operator: its level, as in a context, and above that its number and the variant of the node. 0 for the odd ones.
static BINARIES: [u32; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($tag:ident $of:ident: $($k:ident $op:ident)+) => {
        $(t[$k as usize] = level(CLASSES[0][$k as usize]) | ($of::$op as u32) << 24 | ($tag as u32) << 16;)+
    }; }
    all!(BINARY BinaryOperator: EqEq Equality BangEq Inequality EqEqEq StrictEquality BangEqEq StrictInequality Lt LessThan Le LessEqualThan Gt GreaterThan
        Ge GreaterEqualThan Plus Addition Minus Subtraction Star Multiplication Slash Division Percent Remainder LShift ShiftLeft RShift ShiftRight
        URShift ShiftRightZeroFill Pipe BitwiseOR Caret BitwiseXOR Amp BitwiseAnd KwInstanceof Instanceof);
    all!(LOGICAL LogicalOperator: PipePipe Or AmpAmp And);
    t
};
/// The number of an assignment or prefix operator.
static OTHERS: [u8; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($of:ident: $($k:ident $op:ident)+) => { $(t[$k as usize] = $of::$op as u8;)+ }; }
    all!(AssignmentOperator: PlusEq Addition MinusEq Subtraction StarEq Multiplication SlashEq Division PercentEq Remainder StarStarEq Exponential
        LShiftEq ShiftLeft RShiftEq ShiftRight URShiftEq ShiftRightZeroFill PipeEq BitwiseOR CaretEq BitwiseXOR AmpEq BitwiseAnd PipePipeEq LogicalOr
        AmpAmpEq LogicalAnd NullishEq LogicalNullish);
    all!(UnaryOperator: Bang LogicalNot Tilde BitwiseNot Plus UnaryPlus Minus UnaryNegation KwTypeof Typeof KwVoid Void KwDelete Delete);
    t
};
const _: () = assert!(AssignmentOperator::Assign as u32 == 0);

/// A rule for something that follows an operand, or for something that one starts with. It gets the operand in front of its first token and gives back the
/// expression and the token behind it, which is as much as the context allows. In front of the rules of the second kind there is nothing.
type Rule<'a, 't> = unsafe fn(&mut Parser<'a, 't>, Val, usize, u32) -> (Val, usize);

impl<'a, 't> Parser<'a, 't> {
    /// `a, b`
    #[inline(always)]
    pub unsafe fn expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        self.binary(p, with_comma(ctx))
    }
    /// The comma at `comma` and all behind it.
    #[inline(never)]
    unsafe fn sequence(&mut self, first: Val, comma: usize, ctx: u32) -> (Val, usize) {
        let base = self.top;
        self.push(first);
        let mut q = comma;
        while self.k(q) == Comma {
            let (v, e) = self.binary(q + 1, without_comma(ctx));
            self.push(v);
            q = e;
        }
        let node = self.node_from(40, first, q, id(comma, 2), 0);
        self.list(base, node.add(16));
        (Val::new(SEQUENCE_NODE, node), q)
    }
    /// What can stand in front of `=`, behind `extends` and behind `new`, but also `-a` and `a++`, which the caller has to refuse.
    #[inline(always)]
    pub(crate) unsafe fn operand(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        self.binary(p, PREFIXED | ctx & FLAGS)
    }

    /// An operand and all operators behind it that bind tighter than the context says.
    //
    // This is called for every third token. Like most rules here it calls others only as the last thing it does, so that it has no registers to save.
    #[inline(always)]
    pub unsafe fn binary(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        debug_assert!(ctx as u16 as u32 >= SEQUENCE);
        let entry = self.entry(p);
        if entry <= ctx as u16 { self.simple(p, entry) } else { self.beginning(p, entry, ctx) }
    }
    /// The simple operand at `p`.
    #[inline(always)]
    pub(crate) unsafe fn simple(&mut self, p: usize, entry: u16) -> (Val, usize) {
        let q = p + (entry & 0xFF) as usize;
        (self.leaf_before(q), q)
    }
    /// An operand that is not simple, or a simple one that something follows. One jump tells which.
    #[inline(never)]
    pub(crate) unsafe fn beginning(&mut self, p: usize, entry: u16, ctx: u32) -> (Val, usize) {
        if self.is_full() {
            return self.exhausted(p);
        }
        if entry == LATER_ENTRY {
            return self.later(p, ctx);
        }
        let q = p + (entry & 0xFF) as usize;
        (Self::RULES[(entry >> 8) as usize])(self, self.leaf_before(q), q, ctx)
    }
    /// The rules by the class of an entry: in the first half for what follows an operand, in the second one for what starts one.
    const RULES: [Rule<'a, 't>; 256] = {
        let mut t: [Rule<'a, 't>; 256] = [Self::nothing_behind; 256];
        let mut i = 128;
        while i < 256 {
            t[i] = Self::rarer_operand;
            i += 1;
        }
        macro_rules! rules { ($of:ident: $($rule:ident: $($class:ident)+;)+) => { $($(t[$of::$class as usize] = Self::$rule;)+)+ }; }
        rules! { class:
            call: PAREN; assign: ASSIGN; member: DOT; index: BRACKET; conditional: QUESTION; sequence: COMMA; arrow_behind: ARROW; postfix: POSTFIX;
            operation: OR AND BIT_OR BIT_XOR BIT_AND EQUALITY RELATION SHIFT SUM PRODUCT; odd_operation: COALESCE POWER ODD_RELATION;
            compute_and_assign: COMPUTE; rarer_suffix: BANG TEMPLATE CHAIN ANGLE; look_again: MARKED LATER;
        }
        rules! { start:
            parentheses: PAREN; object: BRACE; array: BRACKET; unary: PREFIX SUM BANG; function: FUNCTION; new_expression: NEW; template_literal: TEMPLATE;
            marked: MARKED;
        }
        t
    };
    unsafe fn nothing_behind(&mut self, v: Val, q: usize, _: u32) -> (Val, usize) {
        (v, q)
    }
    /// The look-ahead has not got to `p` yet.
    #[cold]
    #[inline(never)]
    unsafe fn later(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.failed() {
            return self.refuse(p);
        }
        self.prepare(p);
        self.binary(p, ctx)
    }
    #[inline(never)]
    unsafe fn rarer_operand(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        let flags = ctx & FLAGS;
        let (v, q) = match self.k(p) {
            k @ (PlusPlus | MinusMinus) => {
                let (v, q) = self.binary(p + 1, PREFIXED | flags);
                let v = self.simple_target(v);
                let v = self.one(UPDATE, p, q, id(p, 2), (k == MinusMinus) as u32 | 1 << 8, v);
                return self.operators(v, q, ctx);
            }
            KwAwait if ctx & AWAIT != 0 || ctx & UNDECIDED != 0 && self.surely_awaits(p, ctx) => {
                if ctx & UNDECIDED != 0 {
                    self.found |= if self.surely_awaits(p, ctx) { SURELY_AWAITS } else { AWAITS };
                }
                let (v, q) = self.binary(p + 1, PREFIXED | flags | AWAIT);
                let v = self.one(AWAITED, p, q, id(p, 2), 0, v);
                return self.operators(v, q, ctx);
            }
            KwAwait => {
                if self.surely_awaits(p, ctx) {
                    return self.refuse(p + 1);
                }
                self.awaited = p;
                (self.name(p), p + 1)
            }
            KwYield if ctx & YIELD != 0 => return if is_bound(ctx) { self.refuse(p) } else { self.yielding(p, ctx) },
            // Names that mean something else in most places
            KwYield | KwLet | KwAs | KwSatisfies => (self.name(p), p + 1),
            KwAsync => return self.asynchronous(p, ctx),
            PrivateIdent | PrivateIdentEscaped => return self.private_in(p, ctx),
            Lt if self.ts => {
                if !is_bound(ctx) {
                    let (v, q) = self.generic_arrow(p, p, 0, ctx);
                    if q != 0 {
                        return self.comma_behind(v, q, ctx);
                    }
                }
                let (v, q) = self.assertion(p, flags);
                if self.is_marked(p) {
                    self.apply_pure(p, v);
                }
                return self.operators(v, q, ctx);
            }
            JsxLt => {
                let (v, q) = self.jsx(p, flags);
                if self.ts {
                    // There an element ends with its last `>`.
                    return self.operators(v, q, ctx);
                }
                (v, q)
            }
            KwClass | At => self.class_expression(p, flags),
            KwSuper => {
                // `super()`, `super.a`, `super[a]`
                let fine = match self.k(p + 1) {
                    LParen | LBracket => true,
                    Dot => !matches!(self.k(p + 2), PrivateIdent | PrivateIdentEscaped),
                    _ => false,
                };
                if !fine {
                    return self.refuse(p + 1);
                }
                (self.leaf(p), p + 1)
            }
            KwImport => self.import_operand(p, flags),
            _ => return self.refuse(p),
        };
        self.after(p, v, q, ctx)
    }

    // What follows an operand. Everywhere `v` is what has been read so far, and ends in front of `q`.

    /// What follows an operand, which is no simple one: whoever makes a node around `v` goes on here.
    #[inline(always)]
    unsafe fn behind(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let entry = self.entry(q);
        // A token without `OWN` starts another operand.
        if entry <= ctx as u16 | OWN_ENTRY { (v, q) } else { self.follow(v, q, entry, ctx) }
    }
    /// The same behind an operand that starts with the token `p` and may have a comment in front of it.
    #[inline(always)]
    unsafe fn after(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.is_marked(p) { self.behind_marked(p, v, q, ctx) } else { self.behind(v, q, ctx) }
    }
    /// One jump finds out what follows, and each thing that can do so looks in the same way for the next one.
    #[inline(always)]
    unsafe fn follow(&mut self, v: Val, q: usize, entry: u16, ctx: u32) -> (Val, usize) {
        // Without optimization the compiler makes calls of these calls.
        if cfg!(debug_assertions) && self.is_full() {
            return self.exhausted(q);
        }
        (Self::RULES[(entry >> 8) as usize & !(OWN as usize)])(self, v, q, ctx)
    }
    /// The same if the look-ahead has not got to `q` yet, or has only seen a comment there. That is about what starts with `q`, if anything does.
    #[cold]
    #[inline(never)]
    unsafe fn look_again(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.failed() {
            return (v, q);
        }
        if self.entry(q) != MARKED_ENTRY {
            self.prepare(q);
            return self.behind(v, q, ctx);
        }
        let entry = self.unmarked(q);
        if entry <= ctx as u16 | OWN_ENTRY { (v, q) } else { self.follow(v, q, entry, ctx) }
    }

    /// The entry of a token that has `MARKED` in its place.
    #[cold]
    pub(crate) unsafe fn unmarked(&self, p: usize) -> u16 {
        let class = |i: usize| CLASSES[self.ts as usize][self.k(i) as usize];
        let own = class(p);
        if own & OWN == 0 {
            return ((own | OWN) as u16) << 8;
        }
        let mut q = p + 1;
        while self.k(q) == Dot && self.is(q + 1, PROPERTY) {
            q += 2;
        }
        let next = class(q);
        (if next & OWN == 0 { next as u16 } else { 0 }) << 8 | (q - p) as u16
    }
    /// An operand with a comment in front of it that says something about the code.
    #[inline(never)]
    unsafe fn marked(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        let entry = self.unmarked(p);
        if entry >= OWN_ENTRY {
            // Its rule looks at the comment itself.
            debug_assert!(entry != MARKED_ENTRY);
            return self.beginning(p, entry, ctx);
        }
        let (v, q) = (self.leaf(p + (entry & 0xFF) as usize - 1), p + (entry & 0xFF) as usize);
        if entry <= ctx as u16 { (v, q) } else { self.behind_marked(p, v, q, ctx) }
    }
    /// What follows it: the comment is about the first call.
    #[inline(never)]
    unsafe fn behind_marked(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if ctx as u16 as u32 >= OPERAND {
            return (v, q);
        }
        let (v, q) = self.suffixes(v, q, ctx & FLAGS);
        self.apply_pure(p, v);
        let (v, q) = self.behind_suffixes(v, q, ctx);
        if !is_bound(ctx) && v.tag() == FUNCTION {
            self.apply_no_side_effects(p, v);
        }
        (v, q)
    }

    /// Operators behind something that nothing else can become a part of.
    #[inline(always)]
    unsafe fn operators(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let entry = self.entry(q);
        if entry <= ctx as u16 | OWN_ENTRY {
            (v, q)
        } else if entry <= level(class::POWER) as u16 | OWN_ENTRY {
            self.follow(v, q, entry, ctx)
        } else {
            self.rarer_operators(v, q, ctx)
        }
    }
    /// The same if the look-ahead does not say it: for `<` in TypeScript, behind a comment, where it has not got to yet, and for what is no operator at all.
    #[inline(never)]
    unsafe fn rarer_operators(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let k = self.k(q);
        if self.ts && matches!(k, KwAs | KwSatisfies) {
            return if class::ODD_RELATION > (ctx >> 8) as u8 { self.odd_operation(v, q, ctx) } else { (v, q) };
        }
        let entry = self.operator_entry(q);
        if entry <= ctx as u16 || entry > level(class::POWER) as u16 {
            return (v, q);
        }
        if k == Lt { self.operation(v, q, ctx) } else { self.follow(v, q, entry, ctx) }
    }
    /// The class of the token at `q` as an entry, where `<` can only be an operator.
    #[inline(always)]
    unsafe fn operator_entry(&self, q: usize) -> u16 {
        (CLASSES[0][self.k(q) as usize] as u16) << 8
    }
    /// `a + b` with any of the usual operators
    #[inline(never)]
    unsafe fn operation(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let operator = *BINARIES.get_unchecked(self.k(q) as usize);
        let node = self.open_node(48, v.start(), id(q, 2), operator >> 24);
        v.write(node.add(16));
        let result = Val::new((operator >> 16) as u8, node);
        let entry = self.entry(q + 1);
        if entry > operator as u16 {
            return self.operation_with(result, q + 1, entry, operator & !FLAGS | ctx & FLAGS, ctx);
        }
        let (r, q) = self.simple(q + 1, entry);
        r.write(node.add(32));
        set_end(node, self.end(q - 1));
        // `a + b + c`, `a * b + c`
        if entry <= ctx as u16 { (result, q) } else { self.follow(result, q, entry, ctx) }
    }
    /// The rest of it if the right side is not just a simple operand: it starts with the token `right` and has the context `inner`.
    #[inline(never)]
    unsafe fn operation_with(&mut self, result: Val, right: usize, entry: u16, inner: u32, ctx: u32) -> (Val, usize) {
        let (r, q) = self.beginning(right, entry, inner);
        let node = result.node();
        r.write(node.add(32));
        set_end(node, self.end(q - 1));
        self.operators(result, q, ctx)
    }
    /// The operators about which there is something special.
    #[inline(never)]
    unsafe fn odd_operation(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let flags = ctx & FLAGS;
        let (v, q) = match self.k(q) {
            KwIn => {
                if ctx & IN == 0 {
                    return (v, q);
                }
                let (r, e) = self.binary(q + 1, level(class::RELATION) | flags);
                (self.two_from(BINARY, v, e, id(q, 2), BinaryOperator::In as u32, r), e)
            }
            StarStar => {
                if self.is_prefixed(v) {
                    return self.refuse(q);
                }
                // It starts with its right side.
                let (r, e) = self.binary(q + 1, level(class::POWER - 1) | flags);
                (self.two_from(BINARY, v, e, id(q, 2), BinaryOperator::Exponential as u32, r), e)
            }
            Nullish => {
                let (r, e) = self.binary(q + 1, level(class::COALESCE) | flags);
                if self.is_and_or(v) || self.is_and_or(r) {
                    return self.refuse(q);
                }
                (self.two_from(LOGICAL, v, e, id(q, 2), LogicalOperator::Coalesce as u32, r), e)
            }
            k => {
                if !self.ts || self.nl(q) {
                    return (v, q);
                }
                let (t, e) = self.ty(q + 1, flags);
                let typed = self.two_from(if k == KwAs { AS } else { SATISFIES }, v, e, id(q, 2), 0, t);
                // Without the types everything should bind as it does with them: behind `a + b as c` an operator that binds tighter than `+` ends all of this.
                // Unless this is itself behind an operator nobody can go on there. What is on the left binds at least as tight as `as`.
                let next = (self.operator_entry(e) >> 8) as u8;
                if next > class::RELATION && next <= class::POWER {
                    let last = self.last_class(v);
                    if last != 0 && (next > last || next == class::POWER && last == class::POWER) {
                        return (typed, e);
                    }
                }
                (typed, e)
            }
        };
        self.operators(v, q, ctx)
    }
    /// The class of the operator that has made `v`, with or without a type behind it. 0 if none has, and for `#a in b`, which counts as an operand here.
    unsafe fn last_class(&self, mut v: Val) -> u8 {
        while matches!(v.tag(), AS | SATISFIES) && !self.failed() {
            v = Val::read(v.node().add(16));
        }
        if matches!(v.tag(), BINARY | LOGICAL) { (self.operator_entry(token(v)) >> 8) as u8 } else { 0 }
    }
    /// Whether this is an `a && b` or `a || b`, which cannot be an operand of `??` without parentheses.
    unsafe fn is_and_or(&self, v: Val) -> bool {
        v.tag() == LOGICAL && *v.node().add(12) != LogicalOperator::Coalesce as u8
    }
    /// Whether this is `-a`, `await a` or `<T>a`, which cannot stand in front of `**`, with or without a type behind it.
    unsafe fn is_prefixed(&self, mut v: Val) -> bool {
        while matches!(v.tag(), AS | SATISFIES) && !self.failed() {
            v = Val::read(v.node().add(16));
        }
        matches!(v.tag(), UNARY | AWAITED | ASSERTION)
    }

    /// `a = b`
    #[inline(never)]
    pub(crate) unsafe fn assign(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        self.assign_with(0, v, q, ctx)
    }
    /// `a += b`
    #[inline(never)]
    unsafe fn compute_and_assign(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        self.assign_with(OTHERS[self.k(q) as usize] as u32, v, q, ctx)
    }
    #[inline(always)]
    unsafe fn assign_with(&mut self, operator: u32, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        match v.tag() {
            NAME => self.assign_to(v.with_tag(BOUND), v.start(), operator, q, ctx),
            COMPUTED | STATIC | PRIVATE => self.assign_to(v, v.start(), operator, q, ctx),
            _ => self.assign_to_other(operator, v, q, ctx),
        }
    }
    #[inline(never)]
    unsafe fn assign_to_other(&mut self, operator: u32, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if matches!(v.tag(), AS | SATISFIES) {
            // They need parentheses.
            return self.refuse(q);
        }
        let left = self.other_target(v, operator == 0);
        self.assign_to(left, v.start(), operator, q, ctx)
    }
    #[inline(always)]
    unsafe fn assign_to(&mut self, left: Val, start: u32, operator: u32, q: usize, ctx: u32) -> (Val, usize) {
        let node = self.open_node(48, start, id(q, 2), operator);
        left.write(node.add(16));
        let entry = self.entry(q + 1);
        if entry > ELEMENT as u16 {
            return self.assign_more(node, q + 1, entry, ctx);
        }
        let (r, e) = self.simple(q + 1, entry);
        r.write(node.add(32));
        set_end(node, self.end(e - 1));
        let v = Val::new(ASSIGNMENT, node);
        // If this does not end here, a comma follows.
        if entry <= ctx as u16 { (v, e) } else { self.sequence(v, e, ctx) }
    }
    /// The rest of it if the right side is not just a simple operand.
    #[inline(never)]
    unsafe fn assign_more(&mut self, node: *mut u8, right: usize, entry: u16, ctx: u32) -> (Val, usize) {
        let (r, e) = self.beginning(right, entry, without_comma(ctx));
        r.write(node.add(32));
        set_end(node, self.end(e - 1));
        self.comma_behind(Val::new(ASSIGNMENT, node), e, ctx)
    }
    /// Behind an expression that takes everything but the comma: there may be one.
    #[inline(always)]
    unsafe fn comma_behind(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if ctx as u16 as u32 == SEQUENCE && self.k(q) == Comma { self.sequence(v, q, ctx) } else { (v, q) }
    }
    /// `a => b`
    #[inline(never)]
    unsafe fn arrow_behind(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if v.tag() != NAME {
            return (v, q);
        }
        let (v, q) = self.arrow_of_name(q - 1, v, q - 1, 0, ctx);
        self.comma_behind(v, q, ctx)
    }
    /// `a ? b : c`
    #[inline(never)]
    unsafe fn conditional(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        // `(a?: T)`, `(a?, b)`: parameters.
        if self.ts && matches!(self.k(q + 1), Colon | Comma | RParen) {
            return (v, q);
        }
        let node = self.open_node(64, v.start(), id(q, 2), 0);
        v.write(node.add(16));
        let (a, c) = self.binary(q + 1, fresh(ctx) | BRANCH);
        if self.k(c) != Colon {
            return self.refuse(c);
        }
        a.write(node.add(32));
        let (b, e) = self.binary(c + 1, without_comma(ctx));
        b.write(node.add(48));
        set_end(node, self.end(e - 1));
        self.comma_behind(Val::new(tag!(Expression::ConditionalExpression), node), e, ctx)
    }

    // ---- what is part of an operand

    /// `a.b`, `a.b.c`, if `a` is not a simple operand. The nodes of the members exist, but nobody could know what stands in front of the first dot, or
    /// where that starts.
    #[inline(never)]
    unsafe fn member(&mut self, v: Val, dot: usize, ctx: u32) -> (Val, usize) {
        let entry = self.entry(dot + 1);
        if entry >= OWN_ENTRY {
            return self.rarer_member(v, dot, ctx);
        }
        let start = v.start();
        let mut name = dot + 1;
        v.write(self.made_leaf(name).node().add(16));
        let q = name + (entry & 0xFF) as usize;
        let mut member;
        loop {
            member = self.made_leaf(name);
            *member.node().cast::<u32>() = start;
            name += 2;
            if name > q {
                break;
            }
        }
        if entry <= ctx as u16 { (member, q) } else { self.follow(member, q, entry, ctx) }
    }
    /// The same where the look-ahead does not say what comes.
    #[inline(never)]
    unsafe fn rarer_member(&mut self, v: Val, dot: usize, ctx: u32) -> (Val, usize) {
        if !self.is(dot + 1, PROPERTY) {
            return self.refuse(dot + 1);
        }
        let v = self.member_of(v, dot + 1);
        self.behind(v, dot + 2, ctx)
    }
    /// `a(b)`
    #[inline(never)]
    pub(crate) unsafe fn call(&mut self, v: Val, open: usize, ctx: u32) -> (Val, usize) {
        let entry = self.entry(open + 1);
        if !Self::are_short(entry) {
            return self.call_with_arguments(v, open, ctx);
        }
        let node = self.open_call(v, open, null(), 0, 16);
        let close = self.short_arguments(node, open + 1, entry);
        set_end(node, self.end(close));
        self.behind(Val::new(CALL, node), close + 1, ctx)
    }
    /// The same with more arguments, or with one that is not simple.
    #[inline(never)]
    unsafe fn call_with_arguments(&mut self, v: Val, open: usize, ctx: u32) -> (Val, usize) {
        let node = self.open_call(v, open, null(), 0, 0);
        let q = self.more_arguments(node, open + 1, fresh(ctx));
        set_end(node, self.end(q - 1));
        self.behind(Val::new(CALL, node), q, ctx)
    }
    /// `a[b]`
    #[inline(never)]
    unsafe fn index(&mut self, v: Val, open: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.element_of(v, open, 0, ctx);
        self.behind(v, q, ctx)
    }
    /// `a++`
    #[inline(never)]
    unsafe fn postfix(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.nl(q) {
            return (v, q);
        }
        let node = self.node_from(32, v, q + 1, id(q, 2), (self.k(q) == MinusMinus) as u32);
        self.simple_target(v).write(node.add(16));
        self.operators(Val::new(UPDATE, node), q + 1, ctx)
    }
    /// Everything else that can be a part of an operand.
    #[inline(never)]
    unsafe fn rarer_suffix(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.suffixes(v, q, ctx & FLAGS);
        self.behind_suffixes(v, q, ctx)
    }
    #[inline(always)]
    unsafe fn behind_suffixes(&mut self, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if matches!(self.k(q), PlusPlus | MinusMinus) { self.postfix(v, q, ctx) } else { self.operators(v, q, ctx) }
    }

    /// What follows the word `await` at `p` cannot continue an expression that starts with a name. Behind a decorator it need not do so.
    #[cold]
    unsafe fn surely_awaits(&self, p: usize, ctx: u32) -> bool {
        let k = self.k(p + 1);
        let clear = match k {
            KwOf | KwIn | KwInstanceof => false,
            Tilde => true,
            Bang => !self.ts,
            Number | BigInt | String | StringCooked | IdentEscaped | Decimal | Float | Binary | Octal | Hex | Ident => true,
            _ => k >= KwBreak && k != Invalid,
        };
        clear && !self.nl(p + 1) && ctx & DECORATOR == 0
    }

    /// All of them behind the operand `v`, which ends in front of `q`, and nothing else. For chains with `?.`, which have to know where they end, for what
    /// `new` and decorators can have, and for all operands with something rare behind them.
    pub(crate) unsafe fn suffixes(&mut self, mut v: Val, mut q: usize, ctx: u32) -> (Val, usize) {
        // The last `?.`, 0 as long as there is none.
        let mut chain = 0;
        loop {
            match self.k(q) {
                Dot => {
                    if !self.is(q + 1, PROPERTY) {
                        return self.refuse(q + 1);
                    }
                    v = self.member_of(v, q + 1);
                    q += 2;
                }
                LParen => {
                    if ctx & CALLEE != 0 {
                        return (v, q);
                    }
                    (v, q) = self.call_of(v, q, null(), 0, ctx);
                }
                LBracket => {
                    if ctx & DECORATOR != 0 {
                        break;
                    }
                    (v, q) = self.element_of(v, q, 0, ctx);
                }
                TemplateNoSub | TemplateHead => {
                    if chain != 0 {
                        return self.refuse(q);
                    }
                    (v, q) = self.tagged(v, q, null(), ctx);
                }
                OptionalChain => {
                    if ctx & (CALLEE | DECORATOR) != 0 {
                        return self.refuse(q);
                    }
                    chain = q;
                    match self.k(q + 1) {
                        LParen => (v, q) = self.call_of(v, q + 1, null(), 1, ctx),
                        LBracket => (v, q) = self.element_of(v, q + 1, 1, ctx),
                        // Here they can only be the types of a call.
                        Lt if self.ts => {
                            let (types, e) = self.type_arguments_of_operand(q + 1, ctx);
                            if self.k(e) != LParen {
                                return self.refuse(e);
                            }
                            (v, q) = self.call_of(v, e, types, 1, ctx);
                        }
                        _ if self.is(q + 1, PROPERTY) => {
                            v = self.member_of(v, q + 1);
                            q += 2;
                        }
                        _ => return self.refuse(q + 1),
                    }
                }
                Bang if self.ts && !self.nl(q) => {
                    q += 1;
                    v = self.one_from(NON_NULL, v, q, id(q - 1, 2), 0);
                }
                Lt if self.ts => {
                    let (types, e) = self.try_type_arguments(q, ctx);
                    if e == 0 {
                        break;
                    }
                    match self.k(e) {
                        LParen if ctx & CALLEE != 0 => {
                            // The caller finds the types in the expression, as in `new a<b>`.
                            return (self.instantiation(v, types, e), e);
                        }
                        LParen => (v, q) = self.call_of(v, e, types, 0, ctx),
                        TemplateNoSub | TemplateHead => {
                            if chain != 0 {
                                return self.refuse(e);
                            }
                            (v, q) = self.tagged(v, e, types, ctx);
                        }
                        _ => {
                            // `a?.b<c>` ends the chain.
                            if chain != 0 {
                                v = self.chain(v, q, chain);
                                chain = 0;
                            }
                            v = self.instantiation(v, types, e);
                            q = e;
                        }
                    }
                }
                _ => break,
            }
        }
        if chain != 0 {
            v = self.chain(v, q, chain);
        }
        (v, q)
    }

    /// `v.b` and `v?.b` with the name at `name`, for which `PROPERTY` holds.
    unsafe fn member_of(&mut self, v: Val, name: usize) -> Val {
        // The node is there, but nobody could know what stands in front of the dot, or where that starts.
        let m = self.leaf(name);
        *m.node().cast::<u32>() = v.start();
        v.write(m.node().add(16));
        m
    }
    /// `v[b]` with the bracket at `open`.
    #[inline(always)]
    unsafe fn element_of(&mut self, v: Val, open: usize, optional: u32, ctx: u32) -> (Val, usize) {
        let node = self.open_node(48, v.start(), id(open, 2), optional);
        v.write(node.add(16));
        let (i, q) = self.expression(open + 1, fresh(ctx));
        i.write(node.add(32));
        let q = self.expect(q, RBracket);
        set_end(node, self.end(q - 1));
        (Val::new(COMPUTED, node), q)
    }
    /// `v(b, c)` with the parenthesis at `open`.
    unsafe fn call_of(&mut self, v: Val, open: usize, types: *const u8, optional: u32, ctx: u32) -> (Val, usize) {
        let node = self.open_call(v, open, types, optional, 0);
        let q = self.arguments(node, open, ctx);
        set_end(node, self.end(q - 1));
        (Val::new(CALL, node), q)
    }
    /// The `CallExpression` up to its arguments, with so much free room in front of it.
    #[inline(always)]
    unsafe fn open_call(&mut self, v: Val, open: usize, types: *const u8, optional: u32, room: usize) -> *mut u8 {
        let node = self.take(room + 64).add(room);
        begin(node, v.start(), id(open, 2), optional);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        node
    }
    /// Reads the arguments behind the parenthesis at `open` into the `CallExpression` or `NewExpression` at `node`. Returns the token behind `)`.
    unsafe fn arguments(&mut self, node: *mut u8, open: usize, ctx: u32) -> usize {
        let entry = self.entry(open + 1);
        if !Self::are_short(entry) {
            return self.more_arguments(node, open + 1, fresh(ctx));
        }
        debug_assert!(node == self.bump);
        self.take(16);
        self.short_arguments(node, open + 1, entry) + 1
    }
    /// Whether there is no argument, or a simple one and no other, if this is the entry of the token behind the parenthesis.
    #[inline(always)]
    fn are_short(entry: u16) -> bool {
        (entry >> 8) as u8 & !OWN == class::CLOSE_PAREN
    }
    /// Reads such arguments and gives back the closing parenthesis. The 16 bytes in front of `node` are for the argument. If there is none they stay free,
    /// whatever has been written there.
    #[inline(always)]
    unsafe fn short_arguments(&mut self, node: *mut u8, p: usize, entry: u16) -> usize {
        let (v, close) = self.simple(p, entry);
        let place = node.sub(16);
        v.write(place);
        // The length of an operand is odd.
        vector(node.add(40), place, (entry & 1) as usize, self.arena);
        close
    }
    #[inline(always)]
    unsafe fn more_arguments(&mut self, node: *mut u8, mut q: usize, ctx: u32) -> usize {
        let base = self.top;
        loop {
            let entry = self.entry(q);
            let (v, e) = if entry <= ELEMENT as u16 {
                self.simple(q, entry)
            } else {
                match self.k(q) {
                    RParen => break,
                    Ellipsis => self.spread(q, ctx),
                    _ => self.beginning(q, entry, ctx),
                }
            };
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RParen);
        self.list(base, node.add(40));
        q
    }
    /// An element of a list, with `...` or without.
    #[inline(always)]
    unsafe fn element(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let entry = self.entry(p);
        if entry <= ELEMENT as u16 {
            self.simple(p, entry)
        } else if self.k(p) == Ellipsis {
            self.spread(p, ctx)
        } else {
            self.beginning(p, entry, ctx)
        }
    }
    /// `...a`
    pub(crate) unsafe fn spread(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(p + 1, ctx);
        (self.one(SPREAD, p, q, id(p, 2), 0, v), q)
    }
    /// The `ChainExpression` around `v`, of which `at` is the last `?.`.
    unsafe fn chain(&mut self, v: Val, q: usize, at: usize) -> Val {
        let element = match v.tag() {
            CALL => v.with_tag(tag!(ChainElement::CallExpression)),
            NON_NULL => v.with_tag(tag!(ChainElement::TSNonNullExpression)),
            _ => v,
        };
        self.one_from(CHAIN, element, q, id(at, 2), 0)
    }
    unsafe fn instantiation(&mut self, v: Val, types: *const u8, q: usize) -> Val {
        let node = self.node_from(40, v, q, *types.add(8).cast::<u32>() | 3, 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        Val::new(INSTANTIATION, node)
    }
    /// `v` in front of a template at `q`.
    unsafe fn tagged(&mut self, v: Val, q: usize, types: *const u8, ctx: u32) -> (Val, usize) {
        let node = self.open_node(104, v.start(), id(q, 2), 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        let e = if self.k(q) == TemplateHead {
            self.template::<false>(node.add(40), q, ctx, true)
        } else {
            copy(self.leaf(q).node(), node.add(40), 8);
            self.legalize(q);
            q + 1
        };
        set_end(node, self.end(e - 1));
        (Val::new(TAGGED, node), e)
    }
    /// The part of a template at `p` belongs to one with a tag: it may have any escape.
    #[inline(always)]
    unsafe fn legalize(&mut self, p: usize) {
        // They are in order, so that it is the first one, unless something is wrong in front of it.
        if let Some(i) = self.leaves.illegal.iter().position(|&t| t as usize >= p)
            && self.leaves.illegal[i] as usize == p
        {
            self.leaves.illegal.remove(i);
        }
    }

    /// A template with substitutions, whose `TemplateLiteral` goes to `node`, or with `TYPE` the `TSTemplateLiteralType`, which looks the same. Returns the
    /// token behind it.
    pub(crate) unsafe fn template<const TYPE: bool>(&mut self, node: *mut u8, head: usize, ctx: u32, tagged: bool) -> usize {
        let base = self.top;
        let mut part = head;
        // Parts and expressions take turns on the stack.
        loop {
            let element = self.template_element(part);
            if tagged {
                self.legalize(part);
            }
            *self.top = element as u64;
            self.top = self.top.add(1);
            if self.k(part) == TemplateTail {
                break;
            }
            let (v, q) = if TYPE { self.ty(part + 1, ctx) } else { self.expression(part + 1, fresh(ctx)) };
            self.push(v);
            if !matches!(self.k(q), TemplateMiddle | TemplateTail) {
                self.top = base;
                return self.fail(q);
            }
            part = q;
        }
        let holes = self.top.offset_from_unsigned(base) / 2;
        let (elements, expressions) = (self.take(48 * (holes + 1)), self.take(16 * holes));
        for i in 0..=holes {
            copy(*base.add(2 * i) as *const u8, elements.add(48 * i), 6);
        }
        for i in 0..holes {
            Val(*base.add(2 * i + 1)).write(expressions.add(16 * i));
        }
        self.top = base;
        self.head(node, head, part + 1, id(head, 0), 0);
        vector(node.add(16), elements, holes + 1, self.arena);
        vector(node.add(40), expressions, holes, self.arena);
        part + 1
    }

    // ---- other operands

    /// `-a`, `typeof a`
    #[inline(never)]
    unsafe fn unary(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        let node = self.open_node(32, self.start(p), id(p, 2), OTHERS[self.k(p) as usize] as u32);
        let (v, q) = self.binary(p + 1, PREFIXED | ctx & FLAGS);
        v.write(node.add(16));
        set_end(node, self.end(q - 1));
        self.operators(Val::new(UNARY, node), q, ctx)
    }
    #[inline(never)]
    unsafe fn function(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.function_expression(p, p, 0, ctx & FLAGS);
        self.after(p, v, q, ctx)
    }
    #[inline(never)]
    unsafe fn template_literal(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) == TemplateNoSub {
            let v = self.leaf(p);
            return self.after(p, v, p + 1, ctx);
        }
        let node = self.take(64);
        let q = self.template::<false>(node, p, ctx & FLAGS, false);
        self.after(p, Val::new(TEMPLATE, node), q, ctx)
    }

    /// `new a.b(c)`, `new.target`
    #[inline(never)]
    unsafe fn new_expression(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        let flags = ctx & FLAGS;
        let c = p + 1;
        let fine = match self.k(c) {
            Dot => {
                if !self.is_word(p + 2, "target") {
                    return self.refuse(p + 2);
                }
                let v = self.bare(tag!(Expression::NewTarget), p, p + 3, id(p, 2));
                return self.after(p, v, p + 3, ctx);
            }
            Bang | Tilde | Plus | Minus | KwTypeof | KwVoid | KwDelete | PlusPlus | MinusMinus | Lt => false,
            KwAwait => flags & AWAIT == 0,
            KwSuper => self.k(c + 1) != LParen,
            KwImport => self.k(c + 1) == Dot && self.is_word(c + 2, "meta"),
            _ => true,
        };
        if !fine {
            return self.refuse(c);
        }
        let (v, q) = self.binary(c, OPERAND | flags);
        let (mut v, q) = self.suffixes(v, q, flags | CALLEE);
        // `new a++` has nothing to assign to.
        if self.k(q) == OptionalChain || matches!(self.k(q), PlusPlus | MinusMinus) && !self.nl(q) {
            return self.refuse(q);
        }
        let mut types = null();
        if v.tag() == INSTANTIATION {
            types = *v.node().add(32).cast::<*const u8>();
            v = Val::read(v.node().add(16));
        }
        let node = self.open_node(64, self.start(p), id(p, 2), 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        let q = if self.k(q) == LParen {
            self.arguments(node, q, ctx)
        } else {
            self.empty(node.add(40));
            q
        };
        set_end(node, self.end(q - 1));
        self.after(p, Val::new(NEW, node), q, ctx)
    }
    /// `import(a, b)`, `import.source(a)`, `import.defer(a)`, `import.meta`
    unsafe fn import_operand(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut open = p + 1;
        // SAFETY: one byte.
        let mut phase = std::mem::transmute::<Option<ImportPhase>, u8>(None);
        if self.k(open) == Dot {
            if self.is_word(p + 2, "meta") {
                self.found |= MODULE;
                return (self.bare(tag!(Expression::ImportMeta), p, p + 3, id(p, 2)), p + 3);
            }
            phase = match self.text(p + 2) {
                "source" => ImportPhase::Source as u8,
                "defer" => ImportPhase::Defer as u8,
                _ => return self.refuse(p + 2),
            };
            open = p + 3;
        }
        if self.k(open) != LParen {
            return self.refuse(open);
        }
        let (a, mut q) = self.binary(open + 1, fresh(ctx));
        let mut b = Val(NONE_EXPRESSION as u64);
        if self.k(q) == Comma && self.k(q + 1) != RParen {
            (b, q) = self.binary(q + 1, fresh(ctx));
        }
        q += (self.k(q) == Comma) as usize;
        let q = self.expect(q, RParen);
        (self.two(tag!(Expression::ImportExpression), p, q, id(p, 2), phase as u32, a, b), q)
    }

    /// `#a in b`, which can stand wherever a comparison can.
    unsafe fn private_in(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if (ctx >> 8) as u8 >= class::ODD_RELATION || self.k(p + 1) != KwIn || ctx & IN == 0 {
            return self.refuse(p + 1);
        }
        let node = self.take(64);
        self.name_at(node.add(16), p, 0);
        let (v, q) = self.binary(p + 2, level(class::RELATION) | ctx & FLAGS);
        self.head(node, p, q, id(p + 1, 2), 0);
        v.write(node.add(48));
        self.operators(Val::new(PRIVATE_IN, node), q, ctx)
    }

    /// `yield`, `yield a`, `yield* a`
    unsafe fn yielding(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let mut v = Val(NONE_EXPRESSION as u64);
        let mut all = false;
        if !self.nl(q) {
            all = self.k(q) == Star;
            if all || !matches!(self.k(q), RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail) {
                (v, q) = self.binary(q + all as usize, without_comma(ctx));
            }
        }
        let v = self.one(YIELDED, p, q, id(p, 2), all as u32, v);
        self.comma_behind(v, q, ctx)
    }

    // ---- arrays and objects

    #[inline(never)]
    unsafe fn array(&mut self, _: Val, open: usize, ctx: u32) -> (Val, usize) {
        let node = self.open_node(40, self.start(open), id(open, 2), 0);
        let inner = fresh(ctx);
        let base = self.top;
        let mut q = open + 1;
        // Whether a comma follows `...a` at the end, which is not allowed in a pattern.
        let mut spread_comma = false;
        loop {
            let k = self.k(q);
            if k == RBracket {
                break;
            }
            if k == Comma {
                let hole = self.bare(HOLE, q, q + 1, id(q, 2));
                self.push(hole);
                q += 1;
                continue;
            }
            let (v, e) = self.element(q, inner);
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
            spread_comma = k == Ellipsis;
        }
        let q = self.expect(q, RBracket);
        *node.add(12) = spread_comma as u8;
        set_end(node, self.end(q - 1));
        self.list(base, node.add(16));
        self.after(open, Val::new(ARRAY, node), q, ctx)
    }

    #[inline(never)]
    pub(crate) unsafe fn object(&mut self, _: Val, open: usize, ctx: u32) -> (Val, usize) {
        let node = self.open_node(40, self.start(open), id(open, 2), 0);
        let inner = fresh(ctx);
        let base = self.top;
        let mut q = open + 1;
        loop {
            let entry = self.entry(q);
            let (v, e) = if entry == (class::COLON as u16) << 8 | 1 {
                // A name or a literal, and a colon behind it
                let property = self.open_node(48, self.start(q), id(q + 1, 2), 0);
                let key = self.made_leaf(q);
                let key = if key.tag() == NAME { key.with_tag(KEY_NAME) } else { self.other_key(q) };
                key.write(property.add(16));
                let (v, e) = self.binary(q + 2, inner);
                v.write(property.add(32));
                set_end(property, self.end(e - 1));
                (Val::new(PROPERTY_NODE, property), e)
            } else {
                if self.k(q) == RBrace {
                    break;
                }
                self.property(q, inner)
            };
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        // A comma behind `...a` at the end is not allowed in a pattern.
        if self.k(q - 1) == Comma && self.top > base && Val(*self.top.sub(1)).tag() == SPREAD_PROPERTY {
            *node.add(12) = 1;
        }
        let q = self.expect(q, RBrace);
        set_end(node, self.end(q - 1));
        self.list(base, node.add(16));
        self.after(open, Val::new(OBJECT, node), q, ctx)
    }
    /// The key at `p` that is no usual name.
    #[inline(never)]
    unsafe fn other_key(&mut self, p: usize) -> Val {
        if self.is(p, KEY) { self.key(p) } else { self.refuse(p).0 }
    }
    /// The key at `p`, a token for which `KEY` holds.
    #[inline(always)]
    pub(crate) unsafe fn key(&mut self, p: usize) -> Val {
        if self.is(p, NAMEISH) { Val::new(KEY_NAME, self.key_name(p)) } else { self.literal_key(p) }
    }
    unsafe fn literal_key(&mut self, p: usize) -> Val {
        let tag = match self.k(p) {
            String => KEY_STRING,
            BigInt => KEY_BIGINT,
            _ => KEY_NUMBER,
        };
        self.leaf(p).with_tag(tag)
    }
    /// `[a]`
    pub(crate) unsafe fn computed_key(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(open + 1, fresh(ctx));
        (v, self.expect(q, RBracket))
    }

    /// Every property that is not `key: value` with a usual key.
    #[inline(never)]
    unsafe fn property(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) == Ellipsis {
            let (v, q) = self.spread(p, ctx);
            return (v.with_tag(SPREAD_PROPERTY), q);
        }
        if self.is_name(p, ctx) && matches!(self.k(p + 1), Comma | RBrace | Eq) {
            return self.shorthand(p, ctx);
        }
        let mut q = p;
        let mut inner = BODY;
        let mut kind = ObjectMethodKind::Method;
        if self.k(p) == KwAsync && !self.is(p + 1, ENDS_NAME) && !self.nl(p + 1) {
            inner |= AWAIT;
            q += 1;
        }
        if self.k(q) == Star {
            inner |= YIELD;
            q += 1;
        } else if q == p && self.k(q) == Ident && !self.is(q + 1, ENDS_NAME) {
            match self.text(q) {
                "get" => (kind, q) = (ObjectMethodKind::Get, q + 1),
                "set" => (kind, q) = (ObjectMethodKind::Set, q + 1),
                _ => {}
            }
        }
        let at = q;
        let (key, q) = match self.k(q) {
            LBracket => self.computed_key(q, ctx),
            _ if self.is(q, KEY) => (self.key(q), q + 1),
            _ => return self.refuse(q),
        };
        if self.k(q) == Colon && at == p {
            let (v, e) = self.binary(q + 1, ctx);
            return (self.two(PROPERTY_NODE, p, e, id(q, 2), 0, key, v), e);
        }
        let accessor = match kind {
            ObjectMethodKind::Method => Accessor::None,
            ObjectMethodKind::Get => Accessor::Get,
            ObjectMethodKind::Set => Accessor::Set,
        };
        let (function, e) = self.method(q, accessor, inner, ctx, false);
        let node = self.node(40, p, e, id(p, 3), kind as u32);
        key.write(node.add(16));
        *node.cast::<*mut u8>().add(4) = function;
        (Val::new(tag!(ObjectPropertyKind::MethodProperty), node), e)
    }
    /// `{ a }`, and `{ a = b }`, which is legal only if the object turns out to be a pattern.
    unsafe fn shorthand(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) == KwAwait {
            self.awaited = p;
        }
        let key = self.name(p);
        // Two nodes for one name
        let name = self.take(32);
        copy(key.node(), name, 4);
        *name.cast::<u32>().add(2) = id(p, 1);
        let mut value = Val::new(NAME, name);
        let mut q = p + 1;
        if self.k(q) == Eq {
            self.covers += 1;
            self.cover = q;
            let (v, e) = self.binary(q + 1, ctx);
            value = self.two(ASSIGNMENT, p, e, id(q, 2), 0, value.with_tag(BOUND), v);
            q = e;
        }
        (self.two(PROPERTY_NODE, p, q, id(p, 3), 1, key.with_tag(KEY_NAME), value), q)
    }

    // ---- parentheses and arrow functions

    /// `(a)`, `(a, b)`, or an arrow function if the context allows one.
    #[inline(never)]
    unsafe fn parentheses(&mut self, _: Val, p: usize, ctx: u32) -> (Val, usize) {
        if !matches!(self.k(p + 1), RParen | Ellipsis) {
            let (v, q) = self.binary(p + 1, fresh(ctx));
            if self.k(q) == RParen && self.k(q + 1) != Arrow && !(self.ts && self.k(q + 1) == Colon) {
                let (v, q) = self.parenthesized(p, v, q + 1);
                return self.after(p, v, q, ctx);
            }
            let base = self.top;
            self.push(v);
            return self.cover(p, base, q, ctx);
        }
        let base = self.top;
        self.cover(p, base, p + 1, ctx)
    }
    #[inline(always)]
    pub(crate) unsafe fn parenthesized(&mut self, p: usize, v: Val, q: usize) -> (Val, usize) {
        if matches!(v.tag(), FUNCTION | ARROW) {
            self.in_parentheses(p, v);
        }
        (self.one(PAREN, p, q, id(p, 2), 0, v), q)
    }
    /// A function that is probably called at once.
    unsafe fn in_parentheses(&mut self, p: usize, v: Val) {
        let pife = if v.tag() == ARROW { 58 } else { 93 };
        *v.node().add(pife) = 1;
        if self.is_marked(p) {
            self.apply_no_side_effects(p, v);
        }
    }

    /// The rest of `(a, b`, of which the elements up to `q` lie on the stack from `base` on: a sequence, or the parameters of an arrow function.
    #[inline(never)]
    unsafe fn cover(&mut self, p: usize, base: *mut u64, mut q: usize, ctx: u32) -> (Val, usize) {
        let inner = fresh(ctx);
        let comma = q;
        let mut rest = null();
        let mut only_parameters = self.k(q) == RParen && q == p + 1;
        loop {
            match self.k(q) {
                Comma if q > p + 1 => q += 1,
                Ellipsis if q == p + 1 => {}
                _ => break,
            }
            match self.k(q) {
                RParen => {
                    only_parameters = true;
                    break;
                }
                Ellipsis => {
                    (rest, q) = self.rest_parameter(q, q, inner);
                    only_parameters = true;
                    break;
                }
                _ => {}
            }
            let (v, e) = self.binary(q, inner);
            self.push(v);
            q = e;
        }
        if self.ts && matches!(self.k(q), Colon | Question) && !is_bound(ctx) && rest.is_null() {
            let params = self.typed_parameters(p, base, q, FormalParameterKind::ArrowFormalParameters, inner);
            let (v, q) = self.arrow_of(p, params.node, null(), params.end, 0, ctx);
            return self.comma_behind(v, q, ctx);
        }
        let close = q;
        let q = self.expect(q, RParen);
        if self.k(q) == Arrow && !is_bound(ctx) {
            let params = self.plain_parameters(p, base, q, rest, FormalParameterKind::ArrowFormalParameters);
            let (v, q) = self.arrow(p, params, null(), null(), q, 0, ctx);
            return self.comma_behind(v, q, ctx);
        }
        if self.ts && self.k(q) == Colon && !is_bound(ctx) {
            let (v, e) = if only_parameters && ctx & BRANCH == 0 {
                let params = self.plain_parameters(p, base, q, rest, FormalParameterKind::ArrowFormalParameters);
                self.arrow_of(p, params, null(), q, 0, ctx)
            } else {
                self.try_return_type(p, p, base, q, rest, 0, ctx)
            };
            if e != 0 {
                return self.comma_behind(v, e, ctx);
            }
        }
        if only_parameters || self.failed() {
            return self.refuse(q);
        }
        let v = if self.top.offset_from_unsigned(base) == 1 {
            self.top = base;
            self.parenthesized(p, Val(*base), q).0
        } else {
            let node = self.node(40, p + 1, close, id(comma, 2), 0);
            self.list(base, node.add(16));
            self.one(PAREN, p, q, id(p, 2), 0, Val::new(SEQUENCE_NODE, node))
        };
        self.after(p, v, q, ctx)
    }

    /// What starts with `async`.
    unsafe fn asynchronous(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let k = self.k(p + 1);
        if k != Arrow && !self.nl(p + 1) {
            if k == KwFunction {
                let (v, q) = self.function_expression(p, p + 1, AWAIT, ctx & FLAGS);
                return self.after(p, v, q, ctx);
            }
            if !is_bound(ctx) {
                if self.k(p + 2) == Arrow && self.is_name(p + 1, ctx | AWAIT) {
                    let v = self.name(p + 1);
                    let (v, q) = self.arrow_of_name(p, v, p + 1, AWAIT, ctx);
                    return self.comma_behind(v, q, ctx);
                }
                let found = self.found;
                let (v, q) = match k {
                    LParen => self.async_parentheses(p, ctx),
                    Lt if self.ts => self.generic_arrow(p + 1, p, AWAIT, ctx),
                    _ => (self.nothing(), 0),
                };
                if v.tag() == ARROW {
                    // An `await` in its parameters says nothing about the code around it.
                    self.found = found | self.found & MODULE;
                    return self.comma_behind(v, q, ctx);
                }
                if q != 0 {
                    return (v, q);
                }
            }
        }
        let v = self.name(p);
        self.after(p, v, p + 1, ctx)
    }
    /// `async(a, b)` or `async (a, b) => c`
    unsafe fn async_parentheses(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (open, inner) = (p + 1, fresh(ctx));
        let callee = self.name(p);
        let base = self.top;
        let mut q = open + 1;
        let mut spread_comma = false;
        while self.k(q) != RParen {
            let spread = self.k(q) == Ellipsis;
            let (v, e) = self.element(q, inner);
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
            spread_comma = spread;
        }
        // `await` can be a name in arguments, but not in these parameters.
        let awaited = ctx & AWAIT == 0 && self.awaited > open && self.awaited < q;
        if self.ts && matches!(self.k(q), Colon | Question) {
            if awaited {
                return self.refuse(self.awaited);
            }
            let params = self.typed_parameters(open, base, q, FormalParameterKind::ArrowFormalParameters, inner | AWAIT);
            return self.arrow_of(p, params.node, null(), params.end, AWAIT, ctx);
        }
        let q = self.expect(q, RParen);
        if self.k(q) == Arrow && !self.nl(q) || self.ts && self.k(q) == Colon && !awaited && !spread_comma {
            if self.k(q) == Colon {
                let (v, e) = self.try_return_type(p, open, base, q, null(), AWAIT, ctx);
                if e != 0 {
                    return (v, e);
                }
            } else {
                if awaited || spread_comma {
                    return self.refuse(q);
                }
                let params = self.plain_parameters(open, base, q, null(), FormalParameterKind::ArrowFormalParameters);
                return self.arrow(p, params, null(), null(), q, AWAIT, ctx);
            }
        }
        let node = self.node(64, p, q, id(open, 2), 0);
        callee.write(node.add(16));
        *node.cast::<u64>().add(4) = 0;
        self.list(base, node.add(40));
        self.after(p, Val::new(CALL, node), q, ctx)
    }

    /// `a => b` with the name `v` at `name`.
    #[inline(never)]
    unsafe fn arrow_of_name(&mut self, p: usize, v: Val, name: usize, asynchronous: u32, ctx: u32) -> (Val, usize) {
        let params = self.take(48 + 72);
        self.head(params, name, name + 1, id(name + 1, 3), FormalParameterKind::ArrowFormalParameters as u32);
        vector(params.add(16), params.add(48), 1, self.arena);
        *params.cast::<u64>().add(5) = 0;
        self.plain_parameter(params.add(48).cast(), v.with_tag(BOUND));
        self.arrow(p, params, null(), null(), name + 1, asynchronous, ctx)
    }
    /// `: T => b` or `=> b` behind parameters that cannot be anything else.
    pub(crate) unsafe fn arrow_of(&mut self, p: usize, params: *const u8, types: *const u8, q: usize, asynchronous: u32, ctx: u32) -> (Val, usize) {
        let (mut returns, mut q) = (std::ptr::null::<u8>(), q);
        if self.ts && self.k(q) == Colon {
            (returns, q) = self.return_annotation(q, ctx);
        }
        self.arrow(p, params, types, returns, q, asynchronous, ctx)
    }
    /// The arrow function that starts at `p`, with its parameters read and the arrow at `at`.
    pub(crate) unsafe fn arrow(
        &mut self,
        p: usize,
        params: *const u8,
        types: *const u8,
        returns: *const u8,
        at: usize,
        asynchronous: u32,
        ctx: u32,
    ) -> (Val, usize) {
        if self.k(at) != Arrow || self.nl(at) {
            return self.refuse(at);
        }
        // `yield` and, unless the arrow is async, `await` of the code around it end here.
        let awaited = self.awaited;
        let (body, q) = if self.k(at + 1) == LBrace {
            let (body, q) = self.function_body(at + 1, BODY | asynchronous);
            (Val::new(tag!(ArrowFunctionBody::FunctionBody), body), q)
        } else {
            self.binary(at + 1, ctx & (IN | BRANCH) | ANY | asynchronous | ELEMENT)
        };
        self.awaited = awaited;
        let node = self.node(64, p, q, id(at, 2), NO_SCOPE);
        *node.cast::<*const u8>().add(2) = types;
        *node.cast::<*const u8>().add(3) = params;
        *node.cast::<*const u8>().add(4) = returns;
        body.write(node.add(40));
        *node.cast::<u64>().add(7) = (asynchronous != 0) as u64;
        let v = Val::new(ARROW, node);
        if self.is_marked(p) {
            self.apply_no_side_effects(p, v);
        }
        (v, q)
    }

    // ---- comments with a meaning

    /// `/* @__PURE__ */` in front of token `p` applies to the first call in the operand `v` that starts there.
    #[inline(never)]
    pub(crate) unsafe fn apply_pure(&mut self, p: usize, mut v: Val) {
        let Some(comments) = self.pure(p) else { return };
        // Without an error `v` is a real node.
        while !self.failed() {
            let node = v.node();
            v = match v.tag() {
                CALL => {
                    *node.add(13) = 1;
                    return self.applied(comments, CommentContent::Pure);
                }
                NEW => {
                    *node.add(12) = 1;
                    return self.applied(comments, CommentContent::Pure);
                }
                PAREN | AS | SATISFIES | NON_NULL | INSTANTIATION | COMPUTED | STATIC | PRIVATE => Val::read(node.add(16)),
                ASSERTION => Val::read(node.add(32)),
                CHAIN => {
                    let element = Val::read(node.add(16));
                    match element.tag() {
                        CHAIN_CALL => element.with_tag(CALL),
                        CHAIN_NON_NULL => element.with_tag(NON_NULL),
                        _ => element,
                    }
                }
                _ => return,
            };
        }
    }
    /// `/* @__NO_SIDE_EFFECTS__ */` in front of token `p` applies to the function `v`.
    #[inline(never)]
    pub(crate) unsafe fn apply_no_side_effects(&mut self, p: usize, v: Val) {
        let Some(comments) = self.no_side_effects(p) else { return };
        if !self.failed() {
            *v.node().add(if v.tag() == ARROW { 57 } else { 92 }) = 1;
            self.applied(comments, CommentContent::NoSideEffects);
        }
    }
}
const PROPERTY_NODE: u8 = tag!(ObjectPropertyKind::ObjectProperty);
const SPREAD_PROPERTY: u8 = tag!(ObjectPropertyKind::SpreadProperty);
const CHAIN_CALL: u8 = tag!(ChainElement::CallExpression);
const CHAIN_NON_NULL: u8 = tag!(ChainElement::TSNonNullExpression);

/// What a method can be besides an ordinary one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accessor {
    None,
    Get,
    Set,
}
