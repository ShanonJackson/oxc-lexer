//! Expressions whose nodes need more than the table in `right.rs` can say.
use super::builder::*;
use crate::nodes::*;
use ast_common::leaves::id;
use ast_common::raw::{Val, head};
use ast_common::kinds as k;
use joined::lean::Nodes;
use joined::roles::*;

const NOTHING: Val = Val(0);

impl Builder<'_, '_, '_> {
    /// Token `t`, whose turn comes among the operators, but whose role has no entry in the table.
    #[inline(never)]
    pub unsafe fn handle(&mut self, t: usize, role: u8) {
        match role {
            COND_Q => self.conditional(t),
            SEQ => self.sequence(t),
            TPL_HEAD => self.template_literal(t),
            ARROW_PARAMS => self.arrow_parameters(t),
            ARROW if self.is(t - 1, BIND) => self.arrow_of_name(t),
            NEW => self.new_expression(t),
            QDOT => self.optional(t),
            PREFIX => self.prefix(t),
            SPREAD => self.spread(t),
            YIELD => self.yields(t),
            CLASS_EXPR => self.class(t, false),
            TAGGED | TAG_HEAD => self.tagged(t),
            META => self.meta(t),
            IMPORT_CALL => self.import_call(t),
            PRIVATE_IN => self.private_in(t),
            _ => {}
        }
    }
    /// Token `t`, which is no operator, so that nobody has asked for its value yet.
    #[inline(always)]
    pub unsafe fn handle_other(&mut self, t: usize, role: u8) {
        match role {
            SHORT | SHORT_BIND => self.short(t),
            KEY => self.member(t, t + 1),
            COMPUTED => self.computed(t),
            CASE | DEFAULT_CASE => self.case(t),
            BREAK => self.jump(t, statement::BREAK),
            CONTINUE => self.jump(t, statement::CONTINUE),
            LABEL_COLON => self.label(t),
            FOR => self.for_statement(t),
            EMPTY => self.empty_statement(t),
            WHILE => self.while_or_with(t, statement::WHILE),
            WITH if self.behind(t, SOURCE) => *self.role.add(t) = ATTRIBUTES,
            WITH => self.while_or_with(t, statement::WITH),
            DO => self.do_statement(t),
            DO_WHILE => self.do_while(t),
            SWITCH => self.switch(t),
            TRY => self.attempt(t),
            CLASS_DECL => self.class(t, true),
            STATIC_BLOCK => self.static_block(t),
            DEBUGGER => self.debugger(t),
            IMPORT => self.import(t),
            EXPORT => self.export(t),
            _ => {}
        }
    }

    // ---- with something on the left ----

    /// `a ? b : c`
    #[inline(always)]
    unsafe fn conditional(&mut self, t: usize) {
        let c = self.closer(t);
        let e = self.end(c);
        let node = self.node(64);
        head(node, 0, self.to(e - 1), id(t, 2), 0);
        *self.ends(t) = node;
        self.want(c, node.add(32), How::Plain, NOTHING);
        self.want(e, node.add(48), How::Plain, Val::new(expression::CONDITIONAL, node));
    }
    /// `a, b, c`: the last comma makes the node, with a place for the last operand behind it. See `sequences` in `lists.rs`.
    #[inline(always)]
    unsafe fn sequence(&mut self, t: usize) {
        let e = self.end(t);
        if self.is(e, SEQ) {
            return;
        }
        let node = self.node(40 + 16);
        head(node, 0, self.to(e - 1), id(t, 2), 0);
        let v = Val::new(expression::SEQUENCE, node);
        let waits = e > self.to;
        self.set(t, Val(v.0 | if waits { STATEMENT } else { 0 }));
        self.want(e, node.add(40), How::Plain, v);
    }
    /// `?.`: the first of a chain makes the node around the chain. The leaf pass has made the member behind it if there is a name.
    unsafe fn optional(&mut self, t: usize) {
        let e = self.end(t);
        if self.is(t + 1, NAME) {
            *self.ends(t + 1) = self.value(t + 1).node();
        }
        let node = self.node(32);
        head(node, 0, self.to(e - 1), id(t, 2), 0);
        *self.ends(t) = node;
        self.want(e, node.add(16), How::Chain, Val::new(expression::CHAIN, node));
    }
    /// `#a in b`
    unsafe fn private_in(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.node(64);
        self.head(node, t - 1, self.to(e - 1), id(t, 2), 0);
        Self::copy::<4>(self.value(t - 1).node(), node.add(16));
        self.want(e, node.add(48), How::Plain, Val::new(expression::PRIVATE_IN, node));
    }
    /// `` a`b` ``
    unsafe fn tagged(&mut self, t: usize) {
        let node = self.node(104);
        *self.ends(t) = node;
        node.add(32).cast::<u64>().write(0);
        let (v, first) = (Val::new(expression::TAGGED, node), self.value(t));
        let c = if self.is(t, TAGGED) { t } else { self.closer(t) };
        head(node, 0, self.to(c), id(t, 2), 0);
        if c == t {
            Self::copy::<8>(first.node(), node.add(40));
            self.set(t, v);
        } else {
            self.head(node.add(40), t, self.to(c), id(t, 1), 0);
            self.template(t, node.add(40), first, v);
        }
    }

    // ---- without ----

    /// `` `a${b}c` ``
    unsafe fn template_literal(&mut self, t: usize) {
        let node = self.node(64);
        let c = self.closer(t);
        self.head(node, t, self.to(c), id(t, 2), 0);
        self.template(t, node, self.value(t), Val::new(expression::TEMPLATE, node));
    }
    /// The parts of a template, whose literal lies at `node`; `first` is the one in front, and `v` the value of the whole.
    unsafe fn template(&mut self, t: usize, node: *mut u8, first: Val, v: Val) {
        let c = self.closer(t);
        self.ahead(c + 1);
        let d = *self.depth.add(t);
        let mut count = 1;
        let mut j = self.ast.find(t + 1, d, 1);
        while j != c {
            count += 1;
            j = self.end(j);
        }
        let quasis = self.space((48 + 16) * count + 48);
        let values = quasis.add(48 * (count + 1));
        self.vector(node.add(16), quasis, count + 1);
        self.vector(node.add(40), values, count);
        Self::copy::<6>(first.node(), quasis);
        let mut j = self.ast.find(t + 1, d, 1);
        for i in 1..count {
            Self::copy::<6>(self.value(j).node(), quasis.add(48 * i));
            self.want(j, values.add(16 * (i - 1)), How::Plain, NOTHING);
            j = self.end(j);
        }
        Self::copy::<6>(self.value(c).node(), quasis.add(48 * count));
        self.bracket(c, values.add(16 * (count - 1)), v);
    }
    /// `yield`, `yield a`, `yield* a`
    unsafe fn yields(&mut self, t: usize) {
        let star = self.is(t + 1, YIELD_STAR);
        let e = self.end(t + star as usize);
        let node = self.node(32);
        self.head(node, t, self.to(e - 1), id(t, 2), star as u32);
        let v = Val::new(expression::YIELD, node);
        if e == t + 1 {
            self.none(node.add(16));
            self.set(t, v);
        } else {
            self.want(e, node.add(16), How::Plain, v);
        }
    }
    /// `++a`
    unsafe fn prefix(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.node(32);
        self.head(node, t, self.to(e - 1), id(t, 2), PREFIXES[self.kind(t) as usize] as u32);
        self.want(e, node.add(16), How::Target, Val::new(expression::UPDATE, node));
    }
    /// `...a` in a list
    unsafe fn spread(&mut self, t: usize) {
        let e = self.end(t);
        let node = self.node(32);
        self.head(node, t, self.to(e - 1), id(t, 2), 0);
        let tag = if self.frame(t) == OBJECT { member::SPREAD } else { expression::SPREAD };
        self.want(e, node.add(16), How::Plain, Val::new(tag, node));
    }
    /// `new a(b)`. The arguments stand behind the operand and its members, of which only the brackets are interesting.
    unsafe fn new_expression(&mut self, t: usize) {
        let e = self.end(t);
        let mut p = t + 1;
        while p < e && !self.is(p, NEWARGS) {
            p = if self.ast.is_opener(p) { self.closer(p) + 1 } else { p + 1 };
        }
        let node = self.node(64);
        node.add(32).cast::<u64>().write(0);
        let v = Val::new(expression::NEW, node);
        if p < e {
            let c = self.closer(p);
            self.head(node, t, self.to(c), id(t, 2), 0);
            self.want(p, node.add(16), How::Plain, NOTHING);
            self.list(c, node.add(40), LIST, v);
        } else {
            self.head(node, t, self.to(e - 1), id(t, 2), 0);
            self.empty(node.add(40));
            self.want(e, node.add(16), How::Plain, v);
        }
        *self.ends(t) = node;
    }
    /// `new.target`, `import.meta`: three tokens
    unsafe fn meta(&mut self, t: usize) {
        let node = self.node(16);
        self.head(node, t, self.to(t + 2), id(t, 2), 0);
        let tag = if self.kind(t) == k::KwNew { expression::NEW_TARGET } else { expression::IMPORT_META };
        self.give(t + 2, Val::new(tag, node), 0);
    }
    /// `import(a, b)`: the parenthesis has made a call, which this takes the place of.
    unsafe fn import_call(&mut self, t: usize) {
        let open = t + 1;
        let c = self.closer(open);
        let node = self.node(48);
        self.head(node, t, self.to(c), id(t, 2), NO_PHASE as u32);
        self.none(node.add(32));
        let v = Val::new(expression::IMPORT, node);
        let mut to = node.add(16);
        let mut e = self.ast.find(open + 1, *self.depth.add(open), 2);
        while e != c {
            self.want(e, to, How::Plain, NOTHING);
            if self.is(e + 1, CLOSE) {
                return self.order(Wait { e: c as u32, how: How::Ignore, back: 0, closes: 0, marks: 0, to, v });
            }
            to = node.add(32);
            e = self.end(e);
        }
        self.bracket(c, to, v);
    }

    // ---- properties ----

    /// `{ a }`, also in patterns: the name twice. The braces of a pattern make something else of it.
    #[inline(always)]
    unsafe fn short(&mut self, t: usize) {
        let name = self.value(t);
        let node = self.node(48 + 32);
        self.head(node, t, self.to(t), id(t, 2), 1);
        name.with_tag(member::KEY_NAME).write(node.add(16));
        Self::copy::<4>(name.node(), node.add(48));
        node.add(56).cast::<u32>().write(id(t, 1));
        Val::new(expression::NAME, node.add(48)).write(node.add(32));
        self.set(t, Val::new(member::PROPERTY, node));
    }
    /// `[a]` as the name of a property or member.
    unsafe fn computed(&mut self, t: usize) {
        let c = self.closer(t);
        if self.is(c + 1, PROP_COLON) {
            // The colon asks for something with a start and the name.
            let key = self.node(32);
            key.cast::<u64>().write(self.from(t) as u64);
            self.bracket(c, key.add(16), Val::new(COMPUTED_KEY, key));
        } else {
            self.member(t, c + 1);
        }
    }
    /// The name of a property or member at token `t`.
    #[inline(always)]
    pub unsafe fn key(&mut self, t: usize) -> Val {
        let v = self.value(t);
        let tag = KEYS[v.tag() as usize];
        // One comparison for both kinds of private names.
        if tag != 0 && self.kind(t) | 16 != k::PrivateIdentEscaped { v.with_tag(tag) } else { self.odd_key(t) }
    }
    /// A reserved word or a private name.
    #[cold]
    #[inline(never)]
    pub unsafe fn odd_key(&mut self, t: usize) -> Val {
        if matches!(self.kind(t), k::PrivateIdent | k::PrivateIdentEscaped) {
            return self.value(t).with_tag(member::KEY_PRIVATE);
        }
        Val::new(member::KEY_NAME, self.word(t))
    }
}
