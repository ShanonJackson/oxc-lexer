//! Expressions. `binary` reads an operand and all that follows it as long as it binds tighter than the operator in front, which the upper half of the
//! context tells: this is precedence climbing, from the assignment down to `**`.
//!
//! One jump finds out what an operand starts with (`unusual`; names come first, since they are the most frequent), one what follows it (`next`). Everything
//! that can follow has a rule of its own, which gets what has been read so far, makes a node around it, and then looks for the next thing that follows in the
//! same way. So nobody has to find out from a result what to do with it. These calls are the last thing that a rule does, and the compiler makes jumps of
//! them: the stack does not grow with the length of `a.b.c.d` or of `a + b + c`.
//!
//! Parentheses may turn out to be the parameters of an arrow function, which is known only behind them. They are read as expressions, and `targets.rs` changes
//! the finished nodes into patterns.
use crate::leaves::USUAL;
use crate::nodes::*;
use crate::parser::*;
use crate::targets::token;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val, vector};
use ast_common::tag;
use oxc_ast::ast::*;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator};
use std::ptr::null;

/// How tight the token behind an operand binds to it, 0 if it belongs to something else. `=>` is like an assignment, since it can follow an operand in the same
/// places.
///
/// The second table is for TypeScript, where `<` may start type arguments, which are a part of the operand.
pub(crate) static POWERS: [[u32; 256]; 2] = [powers(false), powers(true)];
const fn powers(ts: bool) -> [u32; 256] {
    let mut t = [0; 256];
    macro_rules! all { ($power:expr, $($k:ident)+) => { $(t[$k as usize] = $power;)+ }; }
    all!(ASSIGN, Arrow Eq PlusEq MinusEq StarEq StarStarEq SlashEq PercentEq AmpEq AmpAmpEq PipeEq PipePipeEq CaretEq LShiftEq RShiftEq URShiftEq NullishEq);
    all!(CONDITION, Question);
    all!(COALESCE, Nullish);
    all!(OR, PipePipe);
    all!(5 << 16, AmpAmp);
    all!(6 << 16, Pipe);
    all!(7 << 16, Caret);
    all!(8 << 16, Amp);
    all!(9 << 16, EqEq EqEqEq BangEq BangEqEq);
    all!(RELATION, Lt Le Gt Ge KwIn KwInstanceof KwAs KwSatisfies);
    all!(11 << 16, LShift RShift URShift);
    all!(12 << 16, Plus Minus);
    all!(13 << 16, Star Slash Percent);
    all!(POWER, StarStar);
    all!(SUFFIX, Dot LParen LBracket OptionalChain TemplateNoSub TemplateHead PlusPlus MinusMinus Bang);
    if ts {
        all!(SUFFIX, Lt);
    }
    t
}

/// What `operation` has to know of an operator: from above, how tight it binds, its number and the variant of the node. 0 for the odd ones.
static BINARIES: [u32; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($tag:ident $of:ident: $($k:ident $op:ident)+) => {
        $(t[$k as usize] = POWERS[0][$k as usize] | ($of::$op as u32) << 8 | $tag as u32;)+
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

impl<'a, const LEAVES: bool> Parser<'a, '_, LEAVES> {
    /// `a, b`
    #[inline(always)]
    pub unsafe fn expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(p, ctx);
        if self.k(q) == Comma { self.sequence(p, v, q, ctx) } else { (v, q) }
    }
    #[inline(never)]
    unsafe fn sequence(&mut self, p: usize, first: Val, comma: usize, ctx: u32) -> (Val, usize) {
        let base = self.top;
        self.push(first);
        let mut q = comma;
        while self.k(q) == Comma {
            let (v, e) = self.binary(q + 1, ctx);
            self.push(v);
            q = e;
        }
        let node = self.node(40, p, q, id(comma, 2), 0);
        self.list(base, node.add(16));
        (Val::new(tag!(Expression::SequenceExpression), node), q)
    }
    /// What can stand in front of `=`, behind `extends` and behind `new`, but also `-a` and `a++`, which the caller has to refuse.
    #[inline(always)]
    pub(crate) unsafe fn operand(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        self.binary(p, POWER | ctx)
    }

    /// An operand and all operators behind it that bind tighter than the context says. Usually that is an expression without a comma that belongs to it.
    //
    // This is called for every third token. Like most rules here it calls others only as the last thing it does, so that it has no registers to save.
    pub unsafe fn binary(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = if LEAVES {
            if !self.is(p, PLAIN) {
                return self.unusual(p, ctx);
            }
            self.simple(p)
        } else {
            let Some(v) = self.usual_name(p) else { return self.unusual(p, ctx) };
            (v, p + 1)
        };
        self.behind(p, v, q, ctx)
    }
    /// How tight the token at `q` can bind to an operand in front of it.
    #[inline(always)]
    unsafe fn power(&self, q: usize) -> u32 {
        *self.powers.add(self.k(q) as usize)
    }
    /// The same if the operand is complete, so that `<` is an operator.
    #[inline(always)]
    unsafe fn power_of_operator(&self, q: usize) -> u32 {
        *POWERS[0].get_unchecked(self.k(q) as usize)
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

    /// `binary` for an operand that does not start with a usual name.
    #[inline(never)]
    unsafe fn unusual(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.is_full() {
            return self.exhausted(p);
        }
        let k = self.k(p);
        let v = match k {
            String => self.string(p),
            Number | Decimal | Float | Binary | Octal | Hex => self.number(p),
            KwThis | KwNull | KwTrue | KwFalse => self.word_literal(p, k),
            LParen => return self.parentheses(p, ctx),
            LBrace => return self.object(p, ctx),
            LBracket => return self.array(p, ctx),
            Bang | Tilde | Plus | Minus | KwTypeof | KwVoid | KwDelete => return self.unary(p, ctx),
            KwFunction => return self.function(p, p, ctx),
            KwNew => return self.new_expression(p, ctx),
            TemplateHead => return self.template_literal(p, ctx),
            _ if self.is(p, PLAIN) => return self.unusual_leaf(p, ctx),
            _ => return self.rarer_operand(p, ctx),
        };
        self.behind(p, v, p + 1, ctx)
    }
    /// A long name, a regular expression and other rare leaves.
    #[inline(never)]
    unsafe fn unusual_leaf(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let v = self.other_leaf(p, self.k(p));
        self.behind(p, v, p + 1, ctx)
    }
    #[inline(never)]
    unsafe fn rarer_operand(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let flags = ctx & FLAGS;
        let (v, q) = match self.k(p) {
            k @ (PlusPlus | MinusMinus) => {
                let (v, q) = self.binary(p + 1, POWER | flags);
                let v = self.simple_target(v);
                let v = self.one(UPDATE, p, q, id(p, 2), (k == MinusMinus) as u32 | 1 << 8, v);
                return self.operators(p, v, q, ctx);
            }
            KwAwait if ctx & AWAIT != 0 || ctx & UNDECIDED != 0 && self.surely_awaits(p, ctx) => {
                if ctx & UNDECIDED != 0 {
                    self.found |= if self.surely_awaits(p, ctx) { SURELY_AWAITS } else { AWAITS };
                }
                let (v, q) = self.binary(p + 1, POWER | flags | AWAIT);
                let v = self.one(AWAITED, p, q, id(p, 2), 0, v);
                return self.operators(p, v, q, ctx);
            }
            KwAwait => {
                if self.surely_awaits(p, ctx) {
                    return self.refuse(p + 1);
                }
                self.awaited = p;
                (self.name(p), p + 1)
            }
            KwYield if ctx & YIELD != 0 => return if ctx < ASSIGN { self.yielding(p, ctx) } else { self.refuse(p) },
            KwYield => (self.name(p), p + 1),
            KwAsync => return self.asynchronous(p, ctx),
            PrivateIdent | PrivateIdentEscaped => return self.private_in(p, ctx),
            Lt if self.ts => {
                if ctx < ASSIGN {
                    let (v, q) = self.generic_arrow(p, p, 0, ctx);
                    if q != 0 {
                        return (v, q);
                    }
                }
                let (v, q) = self.assertion(p, flags);
                if self.is_marked(p) {
                    self.apply_pure(p, v);
                }
                return self.operators(p, v, q, ctx);
            }
            JsxLt => {
                let (v, q) = self.jsx(p, flags);
                if self.ts {
                    // There an element ends with its last `>`.
                    return self.operators(p, v, q, ctx);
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

    // What follows an operand. Everywhere `v` is what has been read since `p`, and ends in front of `q`.

    /// What follows a name or a literal.
    #[inline(always)]
    unsafe fn behind(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.power(q) <= ctx { (v, q) } else { self.first(p, v, q, ctx) }
    }
    /// What follows any other operand.
    #[inline(always)]
    unsafe fn after(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.power(q) <= ctx && !self.is_marked(p) { (v, q) } else { self.first(p, v, q, ctx) }
    }
    /// The first thing that follows an operand.
    #[inline(never)]
    unsafe fn first(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.is_full() {
            return self.exhausted(q);
        }
        if self.is_marked(p) {
            return self.marked(p, v, q, ctx);
        }
        self.next(p, v, q, ctx)
    }
    /// The next one.
    #[inline(never)]
    unsafe fn follow(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        // Without optimization the compiler makes calls of these calls.
        if cfg!(debug_assertions) && self.is_full() {
            return self.exhausted(q);
        }
        self.next(p, v, q, ctx)
    }
    /// One jump finds out what follows, and each thing that can do so looks in the same way for the next one.
    #[inline(always)]
    unsafe fn next(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        match self.k(q) {
            Dot => self.member(p, v, q, ctx),
            LParen => self.call(p, v, q, ctx),
            LBracket => self.index(p, v, q, ctx),
            Eq => self.assign(p, v, q, ctx),
            Question => self.conditional(p, v, q, ctx),
            EqEq | EqEqEq | BangEq | BangEqEq | Le | Gt | Ge | KwInstanceof | Plus | Minus | Star | Slash | Percent | LShift | RShift | URShift | Pipe
            | Caret | Amp | PipePipe | AmpAmp => self.operation(p, v, q, ctx),
            Lt if !self.ts => self.operation(p, v, q, ctx),
            Lt | OptionalChain | TemplateNoSub | TemplateHead | Bang => self.rarer_suffix(p, v, q, ctx),
            PlusPlus | MinusMinus => self.postfix(p, v, q, ctx),
            Nullish | StarStar | KwIn | KwAs | KwSatisfies => self.odd_operation(p, v, q, ctx),
            Arrow => self.arrow_behind(p, v, q, ctx),
            PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq | RShiftEq
            | URShiftEq | NullishEq => self.compute_and_assign(p, v, q, ctx),
            _ => (v, q),
        }
    }
    /// What follows an operand with a comment that says something about it.
    #[inline(never)]
    unsafe fn marked(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if ctx >= OPERAND {
            return (v, q);
        }
        let (v, q) = self.suffixes(p, v, q, ctx & FLAGS);
        self.apply_pure(p, v);
        let (v, q) = self.behind_suffixes(p, v, q, ctx);
        if ctx < ASSIGN && v.tag() == FUNCTION {
            self.apply_no_side_effects(p, v);
        }
        (v, q)
    }

    /// Operators behind something that nothing else can become a part of.
    #[inline(always)]
    unsafe fn operators(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let power = self.power_of_operator(q);
        if power <= ctx || power == SUFFIX { (v, q) } else { self.operator(p, v, q, ctx) }
    }
    #[inline(always)]
    unsafe fn operator(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.k(q) == Lt { self.operation(p, v, q, ctx) } else { self.follow(p, v, q, ctx) }
    }
    /// `a + b`, `a + b + c` and so on, with any of the usual operators.
    #[inline(never)]
    unsafe fn operation(&mut self, p: usize, mut v: Val, mut q: usize, ctx: u32) -> (Val, usize) {
        loop {
            let operator = *BINARIES.get_unchecked(self.k(q) as usize);
            if operator == 0 {
                return self.operators(p, v, q, ctx);
            }
            let power = operator & !FLAGS;
            if power <= ctx {
                return (v, q);
            }
            let (r, e) = self.binary(q + 1, power | ctx & FLAGS);
            v = self.two(operator as u8, p, e, id(q, 2), (operator >> 8) as u8 as u32, v, r);
            q = e;
        }
    }
    /// The operators about which there is something special.
    #[inline(never)]
    unsafe fn odd_operation(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let (power, flags) = (self.power_of_operator(q), ctx & FLAGS);
        if power <= ctx {
            return (v, q);
        }
        let (v, q) = match self.k(q) {
            KwIn => {
                if ctx & IN == 0 {
                    return (v, q);
                }
                let (r, e) = self.binary(q + 1, RELATION | flags);
                (self.two(BINARY, p, e, id(q, 2), BinaryOperator::In as u32, v, r), e)
            }
            StarStar => {
                if self.is_prefixed(v) {
                    return self.refuse(q);
                }
                // It starts with its right side.
                let (r, e) = self.binary(q + 1, (POWER - 1) & !FLAGS | flags);
                (self.two(BINARY, p, e, id(q, 2), BinaryOperator::Exponential as u32, v, r), e)
            }
            Nullish => {
                let (r, e) = self.binary(q + 1, COALESCE | flags);
                if self.is_and_or(v) || self.is_and_or(r) {
                    return self.refuse(q);
                }
                (self.two(LOGICAL, p, e, id(q, 2), LogicalOperator::Coalesce as u32, v, r), e)
            }
            k => {
                if !self.ts || self.nl(q) {
                    return (v, q);
                }
                let (t, e) = self.ty(q + 1, flags);
                let typed = self.two(if k == KwAs { AS } else { SATISFIES }, p, e, id(q, 2), 0, v, t);
                // Without the types everything should bind as it does with them: behind `a + b as c` an operator that binds tighter than `+` ends all of this.
                // Unless this is itself behind an operator nobody can go on there. What is on the left binds at least as tight as `as`.
                let next = self.power_of_operator(e);
                if next > RELATION && next < SUFFIX {
                    let last = self.last_power(v);
                    if last != 0 && (next > last || next == POWER && last == POWER) {
                        return (typed, e);
                    }
                }
                (typed, e)
            }
        };
        self.operators(p, v, q, ctx)
    }
    /// How tight the operator binds that has made `v`, with or without a type behind it. 0 if none has, and for `#a in b`, which counts as an operand here.
    unsafe fn last_power(&self, mut v: Val) -> u32 {
        while matches!(v.tag(), AS | SATISFIES) && !self.failed() {
            v = Val::read(v.node().add(16));
        }
        if matches!(v.tag(), BINARY | LOGICAL) { self.power_of_operator(token(v)) } else { 0 }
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
    unsafe fn assign(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if ctx >= ASSIGN {
            return (v, q);
        }
        if matches!(v.tag(), AS | SATISFIES) {
            // It needs parentheses.
            return self.refuse(q);
        }
        let left = self.target(v);
        let (r, e) = self.binary(q + 1, ctx);
        (self.two(ASSIGNMENT, p, e, id(q, 2), 0, left, r), e)
    }
    /// `a += b`
    #[inline(never)]
    unsafe fn compute_and_assign(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if ctx >= ASSIGN {
            return (v, q);
        }
        if matches!(v.tag(), AS | SATISFIES) {
            return self.refuse(q);
        }
        let left = self.simple_target(v);
        let (r, e) = self.binary(q + 1, ctx);
        (self.two(ASSIGNMENT, p, e, id(q, 2), OTHERS[self.k(q) as usize] as u32, left, r), e)
    }
    /// `a => b`
    #[inline(never)]
    unsafe fn arrow_behind(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if ctx >= ASSIGN || v.tag() != NAME || q != p + 1 { (v, q) } else { self.arrow_of_name(p, v, p, 0, ctx) }
    }
    /// `a ? b : c`
    #[inline(never)]
    unsafe fn conditional(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        // `(a?: T)`, `(a?, b)`: parameters.
        if ctx >= CONDITION || self.ts && matches!(self.k(q + 1), Colon | Comma | RParen) {
            return (v, q);
        }
        let (a, c) = self.binary(q + 1, fresh(ctx) | BRANCH);
        if self.k(c) != Colon {
            return self.refuse(c);
        }
        let (b, e) = self.binary(c + 1, ctx);
        (self.three(tag!(Expression::ConditionalExpression), p, e, id(q, 2), v, a, b), e)
    }

    // ---- what is part of an operand

    /// `a.b`
    #[inline(never)]
    unsafe fn member(&mut self, p: usize, v: Val, dot: usize, ctx: u32) -> (Val, usize) {
        let Some(member) = self.usual_member(p, v, dot + 1) else { return self.unusual_member(p, v, dot, ctx) };
        self.follow(p, member, dot + 2, ctx)
    }
    #[inline(never)]
    unsafe fn unusual_member(&mut self, p: usize, v: Val, dot: usize, ctx: u32) -> (Val, usize) {
        if !self.is(dot + 1, PROPERTY) {
            return self.refuse(dot + 1);
        }
        let v = self.member_of(p, v, dot + 1, 0);
        self.follow(p, v, dot + 2, ctx)
    }
    /// `a(b)`
    #[inline(never)]
    unsafe fn call(&mut self, p: usize, v: Val, open: usize, ctx: u32) -> (Val, usize) {
        let (node, q) = self.arguments(open, ctx);
        let v = self.finish_call(node, p, v, open, q, null(), 0);
        self.follow(p, v, q, ctx)
    }
    /// `a[b]`
    #[inline(never)]
    unsafe fn index(&mut self, p: usize, v: Val, open: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.element_of(p, v, open, 0, ctx);
        self.follow(p, v, q, ctx)
    }
    /// `a++`
    #[inline(never)]
    unsafe fn postfix(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if self.nl(q) {
            return (v, q);
        }
        let v = self.simple_target(v);
        let v = self.one(UPDATE, p, q + 1, id(q, 2), (self.k(q) == MinusMinus) as u32, v);
        self.operators(p, v, q + 1, ctx)
    }
    /// Everything else that can be a part of an operand.
    #[inline(never)]
    unsafe fn rarer_suffix(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.suffixes(p, v, q, ctx & FLAGS);
        self.behind_suffixes(p, v, q, ctx)
    }
    #[inline(always)]
    unsafe fn behind_suffixes(&mut self, p: usize, v: Val, q: usize, ctx: u32) -> (Val, usize) {
        if matches!(self.k(q), PlusPlus | MinusMinus) { self.postfix(p, v, q, ctx) } else { self.operators(p, v, q, ctx) }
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
    pub(crate) unsafe fn suffixes(&mut self, p: usize, mut v: Val, mut q: usize, ctx: u32) -> (Val, usize) {
        // The last `?.`, 0 as long as there is none.
        let mut chain = 0;
        loop {
            match self.k(q) {
                Dot => {
                    if !self.is(q + 1, PROPERTY) {
                        return self.refuse(q + 1);
                    }
                    v = self.member_of(p, v, q + 1, 0);
                    q += 2;
                }
                LParen => {
                    if ctx & CALLEE != 0 {
                        return (v, q);
                    }
                    (v, q) = self.call_of(p, v, q, null(), 0, ctx);
                }
                LBracket => {
                    if ctx & DECORATOR != 0 {
                        break;
                    }
                    (v, q) = self.element_of(p, v, q, 0, ctx);
                }
                TemplateNoSub | TemplateHead => {
                    if chain != 0 {
                        return self.refuse(q);
                    }
                    (v, q) = self.tagged(p, v, q, null(), ctx);
                }
                OptionalChain => {
                    if ctx & (CALLEE | DECORATOR) != 0 {
                        return self.refuse(q);
                    }
                    chain = q;
                    match self.k(q + 1) {
                        LParen => (v, q) = self.call_of(p, v, q + 1, null(), 1, ctx),
                        LBracket => (v, q) = self.element_of(p, v, q + 1, 1, ctx),
                        // Here they can only be the types of a call.
                        Lt if self.ts => {
                            let (types, e) = self.type_arguments_of_operand(q + 1, ctx);
                            if self.k(e) != LParen {
                                return self.refuse(e);
                            }
                            (v, q) = self.call_of(p, v, e, types, 1, ctx);
                        }
                        _ if self.is(q + 1, PROPERTY) => {
                            v = self.member_of(p, v, q + 1, 1);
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
                        LParen => (v, q) = self.call_of(p, v, e, types, 0, ctx),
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

    /// `v.b` with the name at `name` if that is nothing special.
    #[inline(always)]
    unsafe fn usual_member(&mut self, p: usize, v: Val, name: usize) -> Option<Val> {
        if LEAVES {
            return None;
        }
        let word = self.word(name);
        if !self.is(name, WRITTEN) || word.len > USUAL {
            return None;
        }
        let node = self.node(64, p, name + 1, id(name, 1), 0);
        v.write(node.add(16));
        self.fill_name(node.add(32), name, word, self.usual_hash(word));
        Some(Val::new(STATIC, node))
    }
    /// `v.b` and `v?.b` with the name at `name`, for which `PROPERTY` holds.
    unsafe fn member_of(&mut self, p: usize, v: Val, name: usize, optional: u32) -> Val {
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
    #[inline(always)]
    unsafe fn element_of(&mut self, p: usize, v: Val, open: usize, optional: u32, ctx: u32) -> (Val, usize) {
        let (i, q) = self.expression(open + 1, fresh(ctx));
        let q = self.expect(q, RBracket);
        (self.two(COMPUTED, p, q, id(open, 2), optional, v, i), q)
    }
    /// `v(b, c)` with the parenthesis at `open`.
    unsafe fn call_of(&mut self, p: usize, v: Val, open: usize, types: *const u8, optional: u32, ctx: u32) -> (Val, usize) {
        let (node, q) = self.arguments(open, ctx);
        (self.finish_call(node, p, v, open, q, types, optional), q)
    }
    #[inline(always)]
    unsafe fn finish_call(&mut self, node: *mut u8, p: usize, v: Val, open: usize, q: usize, types: *const u8, optional: u32) -> Val {
        self.head(node, p, q, id(open, 2), optional);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
        Val::new(CALL, node)
    }
    /// Reads arguments and makes the node that they belong to, a `CallExpression` or `NewExpression`. All but the arguments is left to the caller. Also returns
    /// the token behind the parenthesis.
    #[inline(always)]
    unsafe fn arguments(&mut self, open: usize, ctx: u32) -> (*mut u8, usize) {
        let q = open + 1;
        if self.k(q) == RParen {
            return (self.without_arguments(), q + 1);
        }
        let (v, q) = self.argument(q, fresh(ctx));
        if self.k(q) != RParen {
            return self.more_arguments(v, q, fresh(ctx));
        }
        let node = self.take(64 + 16);
        v.write(node.add(64));
        vector(node.add(40), node.add(64), 1, self.arena);
        (node, q + 1)
    }
    #[inline(always)]
    unsafe fn without_arguments(&mut self) -> *mut u8 {
        let node = self.take(64);
        self.empty(node.add(40));
        node
    }
    /// The same behind the first argument.
    #[inline(never)]
    unsafe fn more_arguments(&mut self, first: Val, mut q: usize, ctx: u32) -> (*mut u8, usize) {
        let base = self.top;
        self.push(first);
        while self.k(q) == Comma && self.k(q + 1) != RParen {
            let (v, e) = self.argument(q + 1, ctx);
            self.push(v);
            q = e;
        }
        q += (self.k(q) == Comma) as usize;
        let q = self.expect(q, RParen);
        let node = self.take(64);
        self.list(base, node.add(40));
        (node, q)
    }
    #[inline(always)]
    unsafe fn argument(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if self.k(p) == Ellipsis { self.spread(p, ctx) } else { self.binary(p, ctx) }
    }
    /// `...a`
    pub(crate) unsafe fn spread(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(p + 1, ctx);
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

    /// A template with substitutions, whose `TemplateLiteral` goes to `node`, or with `TYPE` the `TSTemplateLiteralType`, which looks the same. Returns the
    /// token behind it.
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

    // ---- other operands

    /// `-a`, `typeof a`
    #[inline(never)]
    unsafe fn unary(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.binary(p + 1, POWER | ctx & FLAGS);
        let v = self.one(UNARY, p, q, id(p, 2), OTHERS[self.k(p) as usize] as u32, v);
        self.operators(p, v, q, ctx)
    }
    /// The function whose first token is `p`, with `function` at `keyword`.
    #[inline(never)]
    unsafe fn function(&mut self, p: usize, keyword: usize, ctx: u32) -> (Val, usize) {
        let (v, q) = self.function_expression(p, keyword, if p < keyword { AWAIT } else { 0 }, ctx & FLAGS);
        self.after(p, v, q, ctx)
    }
    /// A template with substitutions.
    #[inline(never)]
    unsafe fn template_literal(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let node = self.take(64);
        let q = self.template::<false>(node, p, ctx & FLAGS, false);
        self.after(p, Val::new(TEMPLATE, node), q, ctx)
    }

    /// `new a.b(c)`, `new.target`
    #[inline(never)]
    unsafe fn new_expression(&mut self, p: usize, ctx: u32) -> (Val, usize) {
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
        let (mut v, q) = self.suffixes(c, v, q, flags | CALLEE);
        // `new a++` has nothing to assign to.
        if self.k(q) == OptionalChain || matches!(self.k(q), PlusPlus | MinusMinus) && !self.nl(q) {
            return self.refuse(q);
        }
        let mut types = null();
        if v.tag() == INSTANTIATION {
            types = *v.node().add(32).cast::<*const u8>();
            v = Val::read(v.node().add(16));
        }
        let (node, q) = if self.k(q) == LParen { self.arguments(q, ctx) } else { (self.without_arguments(), q) };
        self.head(node, p, q, id(p, 2), 0);
        v.write(node.add(16));
        *node.cast::<*const u8>().add(4) = types;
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
        if ctx >= RELATION || self.k(p + 1) != KwIn || ctx & IN == 0 {
            return self.refuse(p + 1);
        }
        let node = self.take(64);
        self.name_at(node.add(16), p, 0);
        let (v, q) = self.binary(p + 2, RELATION | ctx & FLAGS);
        self.head(node, p, q, id(p + 1, 2), 0);
        v.write(node.add(48));
        self.operators(p, Val::new(PRIVATE_IN, node), q, ctx)
    }

    /// `yield`, `yield a`, `yield* a`
    unsafe fn yielding(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let mut v = Val(NONE_EXPRESSION as u64);
        let mut all = false;
        if !self.nl(q) {
            all = self.k(q) == Star;
            if all || !matches!(self.k(q), RParen | RBracket | RBrace | Comma | Semi | Colon | Eof | KwIn | TemplateMiddle | TemplateTail) {
                (v, q) = self.binary(q + all as usize, ctx);
            }
        }
        (self.one(YIELDED, p, q, id(p, 2), all as u32, v), q)
    }

    // ---- arrays and objects

    #[inline(never)]
    unsafe fn array(&mut self, open: usize, ctx: u32) -> (Val, usize) {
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
            let (v, e) = if k == Ellipsis { self.spread(q, inner) } else { self.binary(q, inner) };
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
        self.after(open, Val::new(ARRAY, node), q, ctx)
    }

    #[inline(never)]
    pub(crate) unsafe fn object(&mut self, open: usize, ctx: u32) -> (Val, usize) {
        let inner = fresh(ctx);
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
                let (v, e) = self.binary(q + 2, inner);
                (self.two(tag!(ObjectPropertyKind::ObjectProperty), q, e, id(q + 1, 2), 0, key, v), e)
            } else {
                self.property(q, inner)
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
        self.after(open, Val::new(OBJECT, node), q, ctx)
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
            let (v, e) = self.binary(q + 1, ctx);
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
            let (v, e) = self.binary(q + 1, ctx);
            value = self.two(ASSIGNMENT, p, e, id(q, 2), 0, value.with_tag(BOUND), v);
            q = e;
        }
        (self.two(tag!(ObjectPropertyKind::ObjectProperty), p, q, id(p, 3), 1, key.with_tag(KEY_NAME), value), q)
    }

    // ---- parentheses and arrow functions

    /// `(a)`, `(a, b)`, or an arrow function if the context allows one.
    #[inline(never)]
    unsafe fn parentheses(&mut self, p: usize, ctx: u32) -> (Val, usize) {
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
        if self.ts && matches!(self.k(q), Colon | Question) && ctx < ASSIGN && rest.is_null() {
            let params = self.typed_parameters(p, base, q, FormalParameterKind::ArrowFormalParameters, inner);
            return self.arrow_of(p, params.node, null(), params.end, 0, ctx);
        }
        let close = q;
        let q = self.expect(q, RParen);
        if self.k(q) == Arrow && ctx < ASSIGN {
            let params = self.plain_parameters(p, base, q, rest, FormalParameterKind::ArrowFormalParameters);
            return self.arrow(p, params, null(), null(), q, 0, ctx);
        }
        if self.ts && self.k(q) == Colon && ctx < ASSIGN {
            if only_parameters && ctx & BRANCH == 0 {
                let params = self.plain_parameters(p, base, q, rest, FormalParameterKind::ArrowFormalParameters);
                return self.arrow_of(p, params, null(), q, 0, ctx);
            }
            let (v, e) = self.try_return_type(p, p, base, q, rest, 0, ctx);
            if e != 0 {
                return (v, e);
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
            self.one(PAREN, p, q, id(p, 2), 0, Val::new(tag!(Expression::SequenceExpression), node))
        };
        self.after(p, v, q, ctx)
    }

    /// What starts with `async`.
    unsafe fn asynchronous(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let k = self.k(p + 1);
        if k != Arrow && !self.nl(p + 1) {
            if k == KwFunction {
                return self.function(p, p + 1, ctx);
            }
            if ctx < ASSIGN {
                if self.k(p + 2) == Arrow && self.is_name(p + 1, ctx | AWAIT) {
                    let v = self.name(p + 1);
                    return self.arrow_of_name(p, v, p + 1, AWAIT, ctx);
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
                }
                if q != 0 {
                    return (v, q);
                }
            }
        }
        let v = self.name(p);
        self.behind(p, v, p + 1, ctx)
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
            let (v, e) = if spread { self.spread(q, inner) } else { self.binary(q, inner) };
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
        let node = self.take(64);
        self.list(base, node.add(40));
        let v = self.finish_call(node, p, callee, open, q, null(), 0);
        self.after(p, v, q, ctx)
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
            self.binary(at + 1, ctx & (IN | BRANCH) | ANY | asynchronous)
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
const CHAIN_CALL: u8 = tag!(ChainElement::CallExpression);
const CHAIN_NON_NULL: u8 = tag!(ChainElement::TSNonNullExpression);

/// What a method can be besides an ordinary one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accessor {
    None,
    Get,
    Set,
}
