//! Expressions. `binary` reads an operand and then, as long as they bind tighter than what stands in front of it, operators with their right sides: this
//! is precedence climbing, from the assignment down to `**` in one function. Most operands are a name or a literal with nothing behind them that belongs to the
//! expression, which is why this case comes first and costs two lookups in a table.
//!
//! Parentheses may turn out to be the parameters of an arrow function, which is known only behind them. They are read as expressions, and `targets.rs` changes the
//! finished nodes into patterns.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, vector};
use ast_common::tag;
use oxc_ast::ast::*;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator};

/// How tight the token behind an operand binds to it, 0 if it belongs to something else. `=>` is like an assignment, since it can follow an operand in the same
/// places.
///
/// The second table is for TypeScript, where `<` may start type arguments, which are a part of the operand, however tight the operator in front of it binds.
pub(crate) static POWERS: [[u8; 256]; 2] = [powers(false), powers(true)];
const fn powers(ts: bool) -> [u8; 256] {
    let mut t = [0; 256];
    macro_rules! all { ($power:expr, $($k:ident)+) => { $(t[$k as usize] = $power as u8;)+ }; }
    all!(ASSIGN, Arrow Eq PlusEq MinusEq StarEq StarStarEq SlashEq PercentEq AmpEq AmpAmpEq PipeEq PipePipeEq CaretEq LShiftEq RShiftEq URShiftEq NullishEq);
    all!(CONDITION, Question);
    all!(COALESCE, Nullish);
    all!(OR, PipePipe);
    all!(6, AmpAmp);
    all!(7, Pipe);
    all!(8, Caret);
    all!(9, Amp);
    all!(10, EqEq EqEqEq BangEq BangEqEq);
    all!(RELATION, Lt Le Gt Ge KwIn KwInstanceof KwAs KwSatisfies);
    all!(12, LShift RShift URShift);
    all!(13, Plus Minus);
    all!(14, Star Slash Percent);
    all!(POWER, StarStar);
    all!(SUFFIX, Dot LParen LBracket OptionalChain TemplateNoSub TemplateHead PlusPlus MinusMinus Bang);
    if ts {
        all!(SUFFIX + 1, Lt);
    }
    t
}

/// The variant of the node for an operator between two operands and, above it, the number of the operator.
static OPERATORS: [u16; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($tag:ident $of:ident: $($k:ident $op:ident)+) => { $(t[$k as usize] = $tag as u16 | ($of::$op as u16) << 8;)+ }; }
    all!(BINARY BinaryOperator: EqEq Equality BangEq Inequality EqEqEq StrictEquality BangEqEq StrictInequality Lt LessThan Le LessEqualThan Gt GreaterThan
        Ge GreaterEqualThan Plus Addition Minus Subtraction Star Multiplication Slash Division Percent Remainder StarStar Exponential LShift ShiftLeft
        RShift ShiftRight URShift ShiftRightZeroFill Pipe BitwiseOR Caret BitwiseXOR Amp BitwiseAnd KwIn In KwInstanceof Instanceof);
    all!(LOGICAL LogicalOperator: PipePipe Or AmpAmp And Nullish Coalesce);
    all!(ASSIGNMENT AssignmentOperator: Eq Assign PlusEq Addition MinusEq Subtraction StarEq Multiplication SlashEq Division PercentEq Remainder
        StarStarEq Exponential LShiftEq ShiftLeft RShiftEq ShiftRight URShiftEq ShiftRightZeroFill PipeEq BitwiseOR CaretEq BitwiseXOR AmpEq BitwiseAnd
        PipePipeEq LogicalOr AmpAmpEq LogicalAnd NullishEq LogicalNullish);
    t
};
const _: () = assert!(AssignmentOperator::Assign as u32 == 0);

fn unary_operator(k: u8) -> UnaryOperator {
    match k {
        Bang => UnaryOperator::LogicalNot,
        Tilde => UnaryOperator::BitwiseNot,
        Plus => UnaryOperator::UnaryPlus,
        Minus => UnaryOperator::UnaryNegation,
        KwTypeof => UnaryOperator::Typeof,
        KwVoid => UnaryOperator::Void,
        _ => UnaryOperator::Delete,
    }
}

impl<'a, const LEAVES: bool> Parser<'a, '_, LEAVES> {
    /// `a, b`
    #[inline(always)]
    pub unsafe fn expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(p, COMMA, ctx);
        if self.k(q) == Comma { self.sequence(p, v, q, ctx) } else { (v, q) }
    }
    #[inline(never)]
    unsafe fn sequence(&mut self, p: usize, first: Val, comma: usize, ctx: u32) -> (Val, usize) {
        let base = self.top;
        self.push(first);
        let mut q = comma;
        while self.k(q) == Comma {
            let (v, e) = self.binary(q + 1, COMMA, ctx);
            self.push(v);
            q = e;
        }
        let node = self.node(40, p, q, id(comma, 2), 0);
        self.list(base, node.add(16));
        (Val::new(tag!(Expression::SequenceExpression), node), q)
    }
    /// An expression without a comma that belongs to it.
    #[inline(always)]
    pub unsafe fn assignment(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        self.binary(p, COMMA, ctx)
    }
    /// What can stand in front of `=`, behind `extends` and behind `new`, but also `-a` and `a++`, which the caller has to refuse.
    #[inline(always)]
    pub(crate) unsafe fn operand(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        self.binary(p, POWER, ctx)
    }

    /// An operand and all operators behind it that bind tighter than `min`.
    pub unsafe fn binary(&mut self, p: usize, min: u32, ctx: u32) -> (Val, usize) {
        if !self.is(p, PLAIN) {
            return self.complex(p, min, ctx);
        }
        let (v, q) = self.simple(p);
        if self.power(q) <= min { (v, q) } else { self.rest(p, v, q, min, ctx) }
    }
    /// How tight the token at `q` can bind to an operand in front of it.
    #[inline(always)]
    unsafe fn power(&self, q: usize) -> u32 {
        *self.powers.add(self.k(q) as usize) as u32
    }
    /// A name or a literal. When all leaves exist, `.b.c` behind it belongs to the leaf at `c`.
    #[inline(always)]
    unsafe fn simple(&mut self, p: usize) -> (Val, usize) {
        let mut q = p + 1;
        if LEAVES {
            while self.k(q) == Dot && self.is(q + 1, PROPERTY) {
                q += 2;
            }
        }
        (self.leaf(q - 1), q)
    }

    /// `binary` for what does not start with a name or a literal.
    #[inline(never)]
    unsafe fn complex(&mut self, p: usize, min: u32, ctx: u32) -> (Val, usize) {
        if self.full() {
            return self.refuse(p);
        }
        let k = self.k(p);
        let (v, q) = match k {
            LParen => self.parentheses(p, min, ctx),
            Bang | Tilde | Plus | Minus | KwTypeof | KwVoid | KwDelete => {
                let (v, q) = self.binary(p + 1, POWER, ctx);
                let v = self.one(UNARY, p, q, id(p, 2), unary_operator(k) as u32, v);
                return self.operators(p, v, q, min, ctx);
            }
            PlusPlus | MinusMinus => {
                let (v, q) = self.binary(p + 1, POWER, ctx);
                let v = self.simple_target(v);
                let v = self.one(UPDATE, p, q, id(p, 2), (k == MinusMinus) as u32 | 1 << 8, v);
                return self.operators(p, v, q, min, ctx);
            }
            KwAwait if ctx & AWAIT != 0 => {
                if ctx & UNDECIDED != 0 {
                    self.awaits(p);
                }
                let (v, q) = self.binary(p + 1, POWER, ctx);
                let v = self.one(AWAITED, p, q, id(p, 2), 0, v);
                return self.operators(p, v, q, min, ctx);
            }
            KwYield if ctx & YIELD != 0 => return if min < ASSIGN { self.yielding(p, ctx) } else { self.refuse(p) },
            KwAsync => self.asynchronous(p, min, ctx),
            PrivateIdent | PrivateIdentEscaped => return self.private_in(p, min, ctx),
            Lt if self.ts => {
                if min < ASSIGN {
                    let (v, q) = self.generic_arrow(p, p, 0, ctx);
                    if q != 0 {
                        return (v, q);
                    }
                }
                let (v, q) = self.assertion(p, ctx);
                if self.marked {
                    self.apply_pure(p, v);
                }
                return self.operators(p, v, q, min, ctx);
            }
            // For TypeScript an element ends with its last `>`.
            JsxLt if self.ts => {
                let v = self.jsx(p, ctx);
                return self.operators(p, v.0, v.1, min, ctx);
            }
            _ => self.primary(p, ctx),
        };
        if v.tag() == ARROW || self.power(q) <= min && !self.marked {
            return (v, q);
        }
        let (v, q) = self.rest(p, v, q, min, ctx);
        if self.marked && min == COMMA && v.tag() == FUNCTION {
            self.apply_no_side_effects(p, v);
        }
        (v, q)
    }

    /// Notes an `await` outside of functions. If what follows cannot continue an expression that starts with the name `await`, this is a module.
    #[cold]
    unsafe fn awaits(&mut self, p: usize) {
        let k = self.k(p + 1);
        let clear = match k {
            KwOf | KwIn | KwInstanceof => false,
            Tilde => true,
            Bang => !self.ts,
            Number | BigInt | String | StringCooked | IdentEscaped | Decimal | Float | Binary | Octal | Hex | Ident => true,
            _ => k >= KwBreak && k != Invalid,
        };
        self.found |= if clear && !self.nl(p + 1) { MODULE } else { AWAITS };
    }

    /// The operands that start with something else than a name or a literal, but without what can only stand in some places: arrow functions and prefix operators.
    pub(crate) unsafe fn primary(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        match self.k(p) {
            LParen => self.parentheses(p, SUFFIX, ctx),
            LBracket => self.array(p, ctx),
            LBrace => self.object(p, ctx),
            KwFunction => self.function_expression(p, p, 0, ctx),
            KwNew => self.new_expression(p, ctx),
            TemplateHead => {
                let node = self.take(64);
                let q = self.template::<false>(node, p, ctx, false);
                (Val::new(TEMPLATE, node), q)
            }
            KwClass => self.class_expression(p, ctx),
            At => self.class_expression(p, ctx),
            KwSuper => {
                // `super()`, `super.a`, `super[a]`
                let fine = match self.k(p + 1) {
                    LParen | LBracket => true,
                    Dot => !matches!(self.k(p + 2), PrivateIdent | PrivateIdentEscaped),
                    _ => false,
                };
                if fine { (self.leaf(p), p + 1) } else { self.refuse(p + 1) }
            }
            KwImport => self.import_operand(p, ctx),
            JsxLt => self.jsx(p, ctx),
            KwAsync if self.k(p + 1) == KwFunction && !self.nl(p + 1) => self.function_expression(p, p + 1, AWAIT, ctx),
            KwAwait if ctx & AWAIT == 0 => {
                self.awaited = p;
                (self.name(p), p + 1)
            }
            _ if self.is(p, PLAIN) || self.is_name(p, ctx) => (self.leaf(p), p + 1),
            _ => self.refuse(p),
        }
    }

    /// What follows an operand: first what is part of it, then operators.
    #[inline(never)]
    unsafe fn rest(&mut self, p: usize, mut v: Val, mut q: usize, min: u32, ctx: u32) -> (Val, usize) {
        if self.power(q) >= SUFFIX {
            (v, q) = self.suffixes(p, v, q, ctx);
        }
        if self.marked {
            self.apply_pure(p, v);
        }
        let k = self.k(q);
        if matches!(k, PlusPlus | MinusMinus) && !self.nl(q) && ctx & DECORATOR == 0 {
            v = self.simple_target(v);
            q += 1;
            v = self.one(UPDATE, p, q, id(q - 1, 2), (k == MinusMinus) as u32, v);
        }
        self.operators(p, v, q, min, ctx)
    }

    /// Operators that bind tighter than `min`, with `v` as their left side.
    #[inline(always)]
    unsafe fn operators(&mut self, p: usize, v: Val, q: usize, min: u32, ctx: u32) -> (Val, usize) {
        if self.power(q) <= min { (v, q) } else { self.climb(p, v, q, min, ctx) }
    }
    unsafe fn climb(&mut self, p: usize, mut v: Val, mut q: usize, min: u32, ctx: u32) -> (Val, usize) {
        if self.full() {
            return self.refuse(q);
        }
        // How tight the operator binds that has made `v`, if one has.
        let mut last = 0;
        // What is part of the operand has been read, so that `<` is an operator.
        let power_of = |k: u8| *POWERS[0].get_unchecked(k as usize) as u32;
        loop {
            let k = self.k(q);
            let power = power_of(k);
            if power <= min || power == SUFFIX {
                return (v, q);
            }
            let (kind, operator) = (*OPERATORS.get_unchecked(k as usize) as u8, (*OPERATORS.get_unchecked(k as usize) >> 8) as u32);
            if power > COALESCE {
                if k == KwIn && ctx & IN == 0 {
                    return (v, q);
                }
                if matches!(k, KwAs | KwSatisfies) {
                    if !self.ts || self.nl(q) {
                        return (v, q);
                    }
                    let (t, e) = self.ty(q + 1, ctx);
                    v = self.two(if k == KwAs { AS } else { SATISFIES }, p, e, id(q, 2), 0, v, t);
                    q = e;
                    if self.k(q) == Question && !self.nl(q) && !self.may_be_type(q + 1) {
                        return self.refuse(q);
                    }
                    // Without the types everything has to bind as it does with them: `a + b as c * d` is an error.
                    let next = power_of(self.k(q));
                    if last != 0 && next < SUFFIX && (next > last || next == POWER && last == POWER) {
                        return self.refuse(q);
                    }
                    continue;
                }
                if power == POWER && self.is_prefixed(v) {
                    return self.refuse(q);
                }
                // `**` starts with its right side.
                let (r, e) = self.binary(q + 1, power - (power == POWER) as u32, ctx);
                v = self.two(kind, p, e, id(q, 2), operator, v, r);
                q = e;
                last = power;
            } else if power == ASSIGN {
                if k == Arrow {
                    let name = v.tag() == NAME && q == p + 1;
                    return if name { self.arrow_of_name(p, v, p, 0, ctx) } else { (v, q) };
                }
                if matches!(v.tag(), AS | SATISFIES) {
                    // It needs parentheses.
                    return self.refuse(q);
                }
                let left = if k == Eq { self.target(v) } else { self.simple_target(v) };
                let (r, e) = self.binary(q + 1, COMMA, ctx);
                return (self.two(ASSIGNMENT, p, e, id(q, 2), operator, left, r), e);
            } else if power == CONDITION {
                // `(a?: T)`, `(a?, b)`: parameters.
                if self.ts && matches!(self.k(q + 1), Colon | Comma | RParen) {
                    return (v, q);
                }
                let (a, c) = self.binary(q + 1, COMMA, fresh(ctx) | BRANCH);
                if self.k(c) != Colon {
                    return self.refuse(c);
                }
                let (b, e) = self.binary(c + 1, COMMA, ctx);
                return (self.three(tag!(Expression::ConditionalExpression), p, e, id(q, 2), v, a, b), e);
            } else {
                let (r, e) = self.binary(q + 1, COALESCE, ctx);
                if self.is_and_or(v) || self.is_and_or(r) {
                    return self.refuse(q);
                }
                v = self.two(LOGICAL, p, e, id(q, 2), operator, v, r);
                q = e;
                last = power;
            }
        }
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

    // ---- what is part of an operand

    /// Member access, calls and so on behind the operand `v`, which ends in front of `q`.
    pub(crate) unsafe fn suffixes(&mut self, p: usize, mut v: Val, mut q: usize, ctx: u32) -> (Val, usize) {
        // The last `?.`, 0 as long as there is none.
        let mut chain = 0;
        loop {
            match self.k(q) {
                Dot => {
                    if !self.is(q + 1, PROPERTY) {
                        return self.refuse(q + 1);
                    }
                    v = self.member(p, v, q + 1, 0);
                    q += 2;
                }
                LParen => {
                    if ctx & CALLEE != 0 {
                        return (v, q);
                    }
                    (v, q) = self.call(p, v, q, std::ptr::null(), 0, ctx);
                }
                LBracket => {
                    if ctx & DECORATOR != 0 {
                        break;
                    }
                    (v, q) = self.index(p, v, q, 0, ctx);
                }
                TemplateNoSub | TemplateHead => {
                    if chain != 0 {
                        return self.refuse(q);
                    }
                    (v, q) = self.tagged(p, v, q, std::ptr::null(), ctx);
                }
                OptionalChain => {
                    if ctx & (CALLEE | DECORATOR) != 0 {
                        return self.refuse(q);
                    }
                    chain = q;
                    match self.k(q + 1) {
                        LParen => (v, q) = self.call(p, v, q + 1, std::ptr::null(), 1, ctx),
                        LBracket => (v, q) = self.index(p, v, q + 1, 1, ctx),
                        // Here they can only be the types of a call.
                        Lt if self.ts => {
                            let (types, e) = self.type_arguments_of_operand(q + 1, ctx);
                            if self.k(e) != LParen {
                                return self.refuse(e);
                            }
                            (v, q) = self.call(p, v, e, types, 1, ctx);
                        }
                        _ if self.is(q + 1, PROPERTY) => {
                            v = self.member(p, v, q + 1, 1);
                            q += 2;
                        }
                        _ => return self.refuse(q + 1),
                    }
                }
                Bang if self.ts && !self.nl(q) => {
                    q += 1;
                    v = self.one(NON_NULL, p, q, id(q - 1, 2), 0, v);
                }
                Lt if self.ts => {
                    let (types, e) = self.try_type_arguments(q, ctx);
                    if e == 0 {
                        break;
                    }
                    match self.k(e) {
                        LParen if ctx & CALLEE != 0 => {
                            // The caller finds the types in the expression, as in `new a<b>`.
                            return (self.instantiation(p, v, types, e), e);
                        }
                        LParen => (v, q) = self.call(p, v, e, types, 0, ctx),
                        TemplateNoSub | TemplateHead => {
                            if chain != 0 {
                                return self.refuse(e);
                            }
                            (v, q) = self.tagged(p, v, e, types, ctx);
                        }
                        _ => {
                            // `a?.b<c>` ends the chain.
                            if chain != 0 {
                                v = self.chain(p, v, q, chain);
                                chain = 0;
                            }
                            v = self.instantiation(p, v, types, e);
                            q = e;
                        }
                    }
                }
                _ => break,
            }
        }
        if chain != 0 {
            v = self.chain(p, v, q, chain);
        }
        (v, q)
    }

    /// `v.b` with the name at `name`.
    #[inline(always)]
    unsafe fn member(&mut self, p: usize, v: Val, name: usize, optional: u32) -> Val {
        if LEAVES {
            // The node is there, but nobody could know what stands in front of the dot, or where that starts.
            let m = *self.val.add(name);
            *m.node().cast::<u32>() = self.start(p);
            v.write(m.node().add(16));
            return m;
        }
        let node = self.node(64, p, name + 1, id(name, 1), optional);
        v.write(node.add(16));
        self.make_name(node.add(32), name);
        Val::new(STATIC + matches!(self.k(name), PrivateIdent | PrivateIdentEscaped) as u8, node)
    }
    /// `v[b]` with the bracket at `open`.
    unsafe fn index(&mut self, p: usize, v: Val, open: usize, optional: u32, ctx: u32) -> (Val, usize) {
        let (i, q) = self.expression(open + 1, fresh(ctx));
        let q = self.expect(q, RBracket);
        (self.two(COMPUTED, p, q, id(open, 2), optional, v, i), q)
    }
    /// `v(b, c)` with the parenthesis at `open`.
    unsafe fn call(&mut self, p: usize, v: Val, open: usize, types: *const u8, optional: u32, ctx: u32) -> (Val, usize) {
        let base = self.top;
        let q = self.arguments(open, ctx);
        (self.finish_call(p, v, open, q, types, optional, base), q)
    }
    /// The node of a call whose arguments are on the stack.
    #[inline(always)]
    unsafe fn finish_call(&mut self, p: usize, v: Val, open: usize, q: usize, types: *const u8, optional: u32, base: *mut u64) -> Val {
        let node = self.node(64, p, q, id(open, 2), optional);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        self.list(base, node.add(40));
        Val::new(CALL, node)
    }
    /// Pushes the arguments. Returns the token behind the parenthesis.
    pub(crate) unsafe fn arguments(&mut self, open: usize, ctx: u32) -> usize {
        let ctx = fresh(ctx);
        let mut q = open + 1;
        while self.k(q) != RParen {
            let (v, e) = if self.k(q) == Ellipsis { self.spread(q, ctx) } else { self.binary(q, COMMA, ctx) };
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        self.expect(q, RParen)
    }
    /// `...a`
    pub(crate) unsafe fn spread(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(p + 1, COMMA, ctx);
        (self.one(SPREAD, p, q, id(p, 2), 0, v), q)
    }
    /// The `ChainExpression` around `v`, of which `at` is the last `?.`.
    unsafe fn chain(&mut self, p: usize, v: Val, q: usize, at: usize) -> Val {
        let element = match v.tag() {
            CALL => v.with_tag(tag!(ChainElement::CallExpression)),
            NON_NULL => v.with_tag(tag!(ChainElement::TSNonNullExpression)),
            _ => v,
        };
        self.one(CHAIN, p, q, id(at, 2), 0, element)
    }
    unsafe fn instantiation(&mut self, p: usize, v: Val, types: *const u8, q: usize) -> Val {
        let node = self.node(40, p, q, *types.add(8).cast::<u32>() | 3, 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        Val::new(INSTANTIATION, node)
    }
    /// `v` in front of a template at `q`.
    unsafe fn tagged(&mut self, p: usize, v: Val, q: usize, types: *const u8, ctx: u32) -> (Val, usize) {
        let node = self.take(104);
        let e = if self.k(q) == TemplateHead {
            self.template::<false>(node.add(40), q, ctx, true)
        } else {
            copy(self.leaf(q).node(), node.add(40), 8);
            self.legalize(q);
            q + 1
        };
        self.head(node, p, e, id(q, 2), 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        (Val::new(TAGGED, node), e)
    }
    /// The part of a template at `p` belongs to one with a tag: it may have any escape.
    #[inline(always)]
    unsafe fn legalize(&mut self, p: usize) {
        if !self.illegal.is_empty() {
            self.illegal.retain(|&t| t as usize != p);
        }
    }

    /// A template with substitutions, whose `TemplateLiteral` goes to `node`, or with `TYPE` the `TSTemplateLiteralType`, which looks the same. Returns the token
    /// behind it.
    pub(crate) unsafe fn template<const TYPE: bool>(&mut self, node: *mut u8, head: usize, ctx: u32, tagged: bool) -> usize {
        let base = self.top;
        let mut part = head;
        // Parts and expressions take turns on the stack.
        loop {
            let element = self.element(part);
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

    /// `new a.b(c)`, `new.target`
    unsafe fn new_expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.full() {
            return self.refuse(p);
        }
        let c = p + 1;
        if self.k(c) == Dot {
            let fine = self.is_word(p + 2, "target");
            return if fine { (self.bare(tag!(Expression::NewTarget), p, p + 3, id(p, 2)), p + 3) } else { self.refuse(p + 2) };
        }
        let (v, q) = match self.k(c) {
            KwSuper if self.k(c + 1) == LParen => return self.refuse(c),
            KwImport if self.k(c + 1) != Dot || !self.is_word(c + 2, "meta") => return self.refuse(c),
            _ if self.is(c, PLAIN) => self.simple(c),
            _ => self.primary(c, ctx),
        };
        let (mut v, q) = self.suffixes(c, v, q, ctx & !DECORATOR | CALLEE);
        // `new a++` has nothing to assign to.
        if self.k(q) == OptionalChain || matches!(self.k(q), PlusPlus | MinusMinus) && !self.nl(q) {
            return self.refuse(q);
        }
        let mut types = std::ptr::null();
        if v.tag() == INSTANTIATION {
            types = *v.node().add(32).cast::<*const u8>();
            v = Val::read(v.node().add(16));
        }
        let base = self.top;
        let q = if self.k(q) == LParen { self.arguments(q, ctx) } else { q };
        let node = self.node(64, p, q, id(p, 2), 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        self.list(base, node.add(40));
        (Val::new(NEW, node), q)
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
        let (a, mut q) = self.binary(open + 1, COMMA, fresh(ctx));
        let mut b = Val(NONE_EXPRESSION as u64);
        if self.k(q) == Comma && self.k(q + 1) != RParen {
            (b, q) = self.binary(q + 1, COMMA, fresh(ctx));
        }
        q += (self.k(q) == Comma) as usize;
        let q = self.expect(q, RParen);
        (self.two(tag!(Expression::ImportExpression), p, q, id(p, 2), phase as u32, a, b), q)
    }

    /// `#a in b`, which can stand wherever a comparison can.
    unsafe fn private_in(&mut self, p: usize, min: u32, ctx: u32) -> (Val, usize) {
        if min >= RELATION || self.k(p + 1) != KwIn || ctx & IN == 0 {
            return self.refuse(p + 1);
        }
        let node = self.take(64);
        self.name_at(node.add(16), p, 0);
        let (v, q) = self.binary(p + 2, RELATION, ctx);
        self.head(node, p, q, id(p + 1, 2), 0);
        v.write(node.add(48));
        self.operators(p, Val::new(tag!(Expression::PrivateInExpression), node), q, min, ctx)
    }

    /// `yield`, `yield a`, `yield* a`
    unsafe fn yielding(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let mut v = Val(NONE_EXPRESSION as u64);
        let mut all = false;
        if !self.nl(q) {
            all = self.k(q) == Star;
            if all || !matches!(self.k(q), RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail) {
                (v, q) = self.binary(q + all as usize, COMMA, ctx);
            }
        }
        (self.one(YIELDED, p, q, id(p, 2), all as u32, v), q)
    }

    // ---- arrays and objects

    unsafe fn array(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let ctx = fresh(ctx);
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
            let (v, e) = if k == Ellipsis { self.spread(q, ctx) } else { self.binary(q, COMMA, ctx) };
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
            spread_comma = k == Ellipsis;
        }
        let q = self.expect(q, RBracket);
        let node = self.node(40, open, q, id(open, 2), spread_comma as u32);
        self.list(base, node.add(16));
        (Val::new(ARRAY, node), q)
    }

    pub(crate) unsafe fn object(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let ctx = fresh(ctx);
        let base = self.top;
        let mut q = open + 1;
        let mut spread_comma = false;
        loop {
            let k = self.k(q);
            if k == RBrace {
                break;
            }
            let (v, e) = if self.k(q + 1) == Colon && self.is(q, KEY) {
                let key = self.key(q);
                let (v, e) = self.binary(q + 2, COMMA, ctx);
                (self.two(tag!(ObjectPropertyKind::ObjectProperty), q, e, id(q + 1, 2), 0, key, v), e)
            } else {
                self.property(q, ctx)
            };
            self.push(v);
            q = e;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
            spread_comma = k == Ellipsis;
        }
        let q = self.expect(q, RBrace);
        let node = self.node(40, open, q, id(open, 2), spread_comma as u32);
        self.list(base, node.add(16));
        (Val::new(OBJECT, node), q)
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
        let (v, q) = self.binary(open + 1, COMMA, fresh(ctx));
        (v, self.expect(q, RBracket))
    }

    /// Every property that is not `key: value`.
    unsafe fn property(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) == Ellipsis {
            let (v, q) = self.spread(p, ctx);
            return (v.with_tag(tag!(ObjectPropertyKind::SpreadProperty)), q);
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
            let (v, e) = self.binary(q + 1, COMMA, ctx);
            return (self.two(tag!(ObjectPropertyKind::ObjectProperty), p, e, id(q, 2), 0, key, v), e);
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
            let (v, e) = self.binary(q + 1, COMMA, ctx);
            value = self.two(ASSIGNMENT, p, e, id(q, 2), 0, value.with_tag(BOUND), v);
            q = e;
        }
        (self.two(tag!(ObjectPropertyKind::ObjectProperty), p, q, id(p, 3), 1, key.with_tag(KEY_NAME), value), q)
    }

    // ---- parentheses and arrow functions

    /// `(a)`, `(a, b)`, or an arrow function if `min` allows one.
    unsafe fn parentheses(&mut self, p: usize, min: u32, ctx: u32) -> (Val, usize) {
        if !matches!(self.k(p + 1), RParen | Ellipsis) {
            let (v, q) = self.binary(p + 1, COMMA, fresh(ctx));
            if self.k(q) == RParen && self.k(q + 1) != Arrow && !(self.ts && self.k(q + 1) == Colon) {
                return self.parenthesized(p, v, q + 1);
            }
            let base = self.top;
            self.push(v);
            return self.cover(p, base, q, min, ctx);
        }
        let base = self.top;
        self.cover(p, base, p + 1, min, ctx)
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
        if self.marked {
            self.apply_no_side_effects(p, v);
        }
    }

    /// The rest of `(a, b`, of which the elements up to `q` lie on the stack from `base` on: a sequence, or the parameters of an arrow function.
    #[inline(never)]
    unsafe fn cover(&mut self, p: usize, base: *mut u64, mut q: usize, min: u32, ctx: u32) -> (Val, usize) {
        let inner = fresh(ctx);
        let comma = q;
        let mut rest = std::ptr::null();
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
            let (v, e) = self.binary(q, COMMA, inner);
            self.push(v);
            q = e;
        }
        if self.ts && matches!(self.k(q), Colon | Question) && min < ASSIGN && rest.is_null() {
            let params = self.typed_parameters(p, base, q, FormalParameterKind::ArrowFormalParameters, inner);
            return self.arrow_of(p, params.node, std::ptr::null(), params.end, 0, ctx);
        }
        let close = q;
        let q = self.expect(q, RParen);
        if self.k(q) == Arrow && min < ASSIGN {
            let params = self.plain_parameters(p, base, q, rest, FormalParameterKind::ArrowFormalParameters);
            return self.arrow(p, params, std::ptr::null(), std::ptr::null(), q, 0, ctx);
        }
        if self.ts && self.k(q) == Colon && min < ASSIGN {
            if only_parameters && ctx & BRANCH == 0 {
                let params = self.plain_parameters(p, base, q, rest, FormalParameterKind::ArrowFormalParameters);
                return self.arrow_of(p, params, std::ptr::null(), q, 0, ctx);
            }
            let (v, e) = self.try_return_type(p, p, base, q, rest, 0, ctx);
            if e != 0 {
                return (v, e);
            }
        }
        if only_parameters || self.failed() {
            return self.refuse(q);
        }
        if self.top.offset_from_unsigned(base) == 1 {
            self.top = base;
            return self.parenthesized(p, Val(*base), q);
        }
        let node = self.node(40, p + 1, close, id(comma, 2), 0);
        self.list(base, node.add(16));
        (self.one(PAREN, p, q, id(p, 2), 0, Val::new(tag!(Expression::SequenceExpression), node)), q)
    }

    /// What starts with `async`.
    unsafe fn asynchronous(&mut self, p: usize, min: u32, ctx: u32) -> (Val, usize) {
        let k = self.k(p + 1);
        if k == Arrow || self.nl(p + 1) {
            return (self.name(p), p + 1);
        }
        if k == KwFunction {
            return self.function_expression(p, p + 1, AWAIT, ctx);
        }
        if min < ASSIGN {
            if self.k(p + 2) == Arrow && self.is_name(p + 1, ctx | AWAIT) {
                let v = self.name(p + 1);
                return self.arrow_of_name(p, v, p + 1, AWAIT, ctx);
            }
            if k == Lt && self.ts {
                let (v, q) = self.generic_arrow(p + 1, p, AWAIT, ctx);
                if q != 0 {
                    return (v, q);
                }
            }
            if k == LParen {
                return self.async_parentheses(p, ctx);
            }
        }
        (self.name(p), p + 1)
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
            let (v, e) = if spread { self.spread(q, inner) } else { self.binary(q, COMMA, inner) };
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
            return self.arrow_of(p, params.node, std::ptr::null(), params.end, AWAIT, ctx);
        }
        let q = self.expect(q, RParen);
        if self.k(q) == Arrow && !self.nl(q) || self.ts && self.k(q) == Colon && !awaited && !spread_comma {
            if self.k(q) == Colon {
                let (v, e) = self.try_return_type(p, open, base, q, std::ptr::null(), AWAIT, ctx);
                if e != 0 {
                    return (v, e);
                }
            } else {
                if awaited || spread_comma {
                    return self.refuse(q);
                }
                let params = self.plain_parameters(open, base, q, std::ptr::null(), FormalParameterKind::ArrowFormalParameters);
                return self.arrow(p, params, std::ptr::null(), std::ptr::null(), q, AWAIT, ctx);
            }
        }
        (self.finish_call(p, callee, open, q, std::ptr::null(), 0, base), q)
    }

    /// `a => b` with the name `v` at `name`.
    #[inline(never)]
    unsafe fn arrow_of_name(&mut self, p: usize, v: Val, name: usize, asynchronous: u32, ctx: u32) -> (Val, usize) {
        let params = self.take(48 + 72);
        self.head(params, name, name + 1, id(name + 1, 3), FormalParameterKind::ArrowFormalParameters as u32);
        vector(params.add(16), params.add(48), 1, self.arena);
        *params.cast::<u64>().add(5) = 0;
        self.plain_parameter(params.add(48).cast(), v.with_tag(BOUND));
        self.arrow(p, params, std::ptr::null(), std::ptr::null(), name + 1, asynchronous, ctx)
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
            self.binary(at + 1, COMMA, ctx & (IN | BRANCH) | ANY | asynchronous)
        };
        self.awaited = awaited;
        let node = self.node(64, p, q, id(at, 2), NO_SCOPE);
        *node.cast::<*const u8>().add(2) = types;
        *node.cast::<*const u8>().add(3) = params;
        *node.cast::<*const u8>().add(4) = returns;
        body.write(node.add(40));
        *node.cast::<u64>().add(7) = (asynchronous != 0) as u64;
        let v = Val::new(ARROW, node);
        if self.marked {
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
const CHAIN_CALL: u8 = tag!(ChainElement::CallExpression);
const CHAIN_NON_NULL: u8 = tag!(ChainElement::TSNonNullExpression);

/// What a method can be besides an ordinary one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accessor {
    None,
    Get,
    Set,
}
