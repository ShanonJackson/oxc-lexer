//! One token after the other, with a handler for each role of the automaton.
//!
//! | file | what it does |
//! |---|---|
//! | `lanes.rs` | what the builder wants to know about every token, 32 at a time |
//! | `builder.rs` | places, values, ends, memory |
//! | `lists.rs` | lists that grow where they stay |
//! | `expressions.rs`, `patterns.rs`, `functions.rs`, `statements.rs`, `modules.rs` | the handlers |
//! | `marks.rs` | comments with a meaning |
pub mod builder;
pub mod expressions;
pub mod functions;
pub mod lanes;
pub mod lists;
pub mod marks;
pub mod modules;
pub mod patterns;
pub mod statements;

use crate::nodes::{expression, statement};
use ast_common::comments::{Marks, comments};
use ast_common::kinds as k;
use ast_common::leaves::{Leaves, most};
use ast_common::program::program;
use ast_common::raw::Val;
use ast_common::{Design, Input};
use builder::{BEFORE, BEHIND, Builder, Memory};
use joined::pda::auto::Pda;
use joined::roles::*;
use joined::tape::{Out, Tape, room};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::SourceType;
use std::alloc::Layout;
use std::mem::MaybeUninit;

#[derive(Default)]
pub struct Ordered {
    pda: Pda,
    out: Option<Out>,
    memory: Memory,
    masks: Vec<lanes::Masks>,
    marks: Marks,
    illegal: Vec<u32>,
}

impl Design for Ordered {
    fn name(&self) -> &'static str {
        "inplace-ordered"
    }
    fn about(&self) -> &'static str {
        "the automaton for JavaScript, every value written where it belongs at once, a handler per role"
    }
    fn takes(&self, source_type: SourceType) -> bool {
        // Whether a source is a script or a module has to be known.
        source_type.is_javascript() && !source_type.is_jsx() && !source_type.is_unambiguous()
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        self.run(input, 4096, &mut |_| {})
    }
}

/// The passes of `Ordered::run`.
pub const PASSES: [&str; 6] = ["comments", "automaton", "leaves", "lanes", "builder", "program"];

/// How many tokens the leaf pass has to be ahead of the handlers.
const LEAD: usize = 64;

impl Ordered {
    /// Calls `mark` with the number of a pass whenever it begins. Leaves, lanes and nodes take turns, `block` tokens at a time.
    pub fn run<'a>(&mut self, input: &Input<'a, '_>, block: usize, mark: &mut dyn FnMut(usize)) -> Result<Program<'a>, usize> {
        let n = input.n;
        mark(0);
        let mut comments = comments(input, &mut self.marks);
        mark(1);
        // SAFETY: `Input` promises this room around the kinds.
        let pad = unsafe { std::slice::from_raw_parts(input.kinds.as_ptr().sub(ast_common::BEFORE), ast_common::BEFORE + n + ast_common::BEHIND) };
        let tape = Tape { kinds: input.kinds, spans: input.spans, src: input.text.as_bytes(), n, module: input.module(), pad, own: &[] };
        let out = self.out.get_or_insert_with(|| Out::with_len(2 * n + BEHIND));
        if out.role.len() < n + BEHIND {
            *out = Out::with_len(2 * n + BEHIND);
        }
        self.pda.parse(&tape, out).map_err(|stop| stop.0)?;
        // The program ends like a block.
        out.role[n..n + BEHIND].fill(CLOSE);
        mark(2);
        let m = &mut self.memory;
        if m.val.len() < BEFORE + n + BEHIND {
            m.val = vec![Val(0); 2 * n + BEFORE + BEHIND];
        }
        room(&mut m.place, BEFORE + n + BEHIND);
        room(&mut m.limit, BEFORE + n + BEHIND);
        // SAFETY: the automaton has accepted the program, so that its lanes describe a tree; they have room in front and behind, as `val`, `place` and `limit`
        // have. The leaves have a block of their own.
        unsafe {
            let bytes = most(input);
            let memory = input.allocator.alloc_layout(Layout::from_size_align_unchecked(bytes + 64, 64)).as_ptr().add(64);
            let val = m.val.as_mut_ptr().add(BEFORE);
            let leaves = Leaves::new(input, val, memory, std::mem::take(&mut self.illegal));
            let ast = self.pda.ast(&tape, out.role.as_ptr());
            let mut w = Builder::new(*input, ast, out.role.as_mut_ptr(), leaves, &mut self.memory);
            let start = (input.kinds[0] == k::Hashbang) as usize;
            if input.kinds[start] == k::String {
                statements::mark_directives(w.kinds, w.key, w.role, start);
            }
            let mut directives = MaybeUninit::<AVec<Directive>>::uninit();
            let mut body = MaybeUninit::<AVec<Statement>>::uninit();
            w.start();
            w.leaves_until(LEAD);
            w.enter(0, BLOCK, body.as_mut_ptr().cast(), n);
            if w.is(start, statements::DIRECTIVE) {
                w.directives(start, directives.as_mut_ptr().cast());
            } else {
                w.empty(directives.as_mut_ptr().cast());
            }
            let mut carry = lanes::Carry::default();
            self.masks.clear();
            let mut from = 0;
            while from < n {
                let to = (from + block).min(n);
                mark(2);
                w.leaves_until(to + 2 * LEAD);
                mark(3);
                // One word more than the handlers need: if the last token begins a chain of members, this finds its end.
                for i in (64 * self.masks.len()..n.min(to + 64)).step_by(64) {
                    let mut x = lanes::block(&mut w, i, &mut carry);
                    if n - i < 64 {
                        x.handled &= (1 << (n - i)) - 1;
                        x.starts &= (1 << (n - i - 1)) - 1;
                    } else if n - i == 64 {
                        x.starts &= !0 >> 1;
                    }
                    self.masks.push(x);
                }
                mark(4);
                w.in_order(from, &self.masks[from / 64..to.div_ceil(64)]);
                from = to;
            }
            w.finish();
            if !self.marks.is_empty() {
                w.marks(&self.marks, comments.as_mut_slice());
            }
            mark(5);
            self.illegal = std::mem::take(&mut w.leaves.illegal);
            if self.illegal.iter().any(|&t| !w.is_tagged(t as usize)) {
                return Err(self.illegal[0] as usize);
            }
            let program = program(input, comments, directives.assume_init(), body.assume_init());
            mark(6);
            Ok(program)
        }
    }
}

impl Builder<'_, '_, '_> {
    /// All handlers, from token to token.
    #[inline(never)]
    unsafe fn in_order(&mut self, from: usize, masks: &[lanes::Masks]) {
        if from == 0 && self.n != 0 && lanes::starts_at_once(self.role) {
            self.reserve(1);
            self.expression_statement(0);
        }
        for (i, m) in masks.iter().enumerate() {
            self.reserve(65);
            let mut b = m.handled | m.starts;
            while b != 0 {
                let j = b.trailing_zeros() as usize;
                b &= b - 1;
                let t = from + 64 * i + j;
                if m.handled >> j & 1 != 0 {
                    self.handle(t);
                }
                if m.starts >> j & 1 != 0 {
                    self.expression_statement(t + 1);
                }
            }
        }
    }
    #[inline(always)]
    unsafe fn handle(&mut self, t: usize) {
        match *self.role.add(t) {
            BIN => self.binary(t),
            ASSIGN => self.assignment(t),
            CALL => self.call(t),
            INDEX => self.index(t),
            DOT => self.dot(t),
            QDOT => self.optional(t),
            COND_Q => self.conditional(t),
            COND_C | FOR_IN | FOR_OF | TPL_MID | FIELD => self.place_is_known(t),
            SEQ => self.sequence(t),
            POSTFIX => self.postfix(t),
            TAGGED | TAG_HEAD => self.tagged(t),
            NEWARGS => self.new_arguments(t),
            GROUP => self.group(t),
            UNARY => self.unary(t, expression::UNARY),
            AWAIT => self.unary(t, expression::AWAIT),
            PREFIX => self.prefix(t),
            SPREAD => self.spread(t),
            YIELD => self.yields(t),
            NEW => self.new_expression(t),
            META => self.meta(t),
            IMPORT_CALL => self.import_call(t),
            ARRAY => self.literal(t, ARRAY, expression::ARRAY),
            OBJECT => self.literal(t, OBJECT, expression::OBJECT),
            TPL_HEAD => self.template_literal(t),
            SEP => self.comma(t),
            PROP_COLON => self.property(t),
            SHORT => self.short(t),
            SHORT_BIND => self.short_bound(t),
            KEY => self.field_name(t),
            COMPUTED => self.computed(t),
            ARRAY_BIND => self.bound_array(t),
            OBJECT_BIND => self.bound_object(t),
            ARRAY_TGT => self.target_array(t),
            OBJECT_TGT => self.target_object(t),
            DEFAULT => self.default(t),
            REST => self.rest(t),
            FN_DECL => self.function(t, true),
            FN_EXPR => self.function(t, false),
            PARAMS => self.method(t),
            ARROW_PARAMS => self.arrow_parameters(t),
            ARROW => self.arrow(t),
            FNBODY => self.body(t),
            CLASS_DECL => self.class(t, true),
            CLASS_EXPR => self.class(t, false),
            EXTENDS => self.extends(t),
            CLASS_BODY => self.class_body(t),
            STATIC_BLOCK => self.static_block(t),
            BLOCK => self.block(t),
            VAR => self.variables(t),
            DSEP => self.declarator(t),
            INIT => self.initializer(t),
            RETURN => self.return_or_throw(t, statement::RETURN),
            THROW => self.return_or_throw(t, statement::THROW),
            IF => self.conditional_statement(t),
            ELSE => self.alternative(t),
            FOR => self.for_statement(t),
            FOR_SEMI => self.for_semicolon(t),
            WHILE => self.while_or_with(t, statement::WHILE, 0),
            WITH if self.is_front(t.wrapping_sub(1), SOURCE) => {}
            WITH => self.while_or_with(t, statement::WITH, ast_common::raw::NO_SCOPE),
            DO => self.do_statement(t),
            DO_WHILE => self.do_while(t),
            SWITCH => self.switch(t),
            SWITCH_BODY => self.switch_body(t),
            CASE | DEFAULT_CASE => self.case(t),
            LABEL => self.label(t),
            BREAK => self.jump(t, statement::BREAK),
            CONTINUE => self.jump(t, statement::CONTINUE),
            DEBUGGER => self.debugger(t),
            EMPTY => self.empty_statement(t),
            TRY => self.attempt(t),
            CATCH => self.catch(t),
            FINALLY => self.finally(t),
            IMPORT => self.import(t),
            EXPORT => match *self.role.add(t + 1) {
                EXPORT_SPECS => self.export_list(t),
                STAR => self.export_all(t),
                _ => self.export(t),
            },
            _ => {}
        }
    }
    /// `,` in anything that has brackets
    #[inline(always)]
    unsafe fn comma(&mut self, t: usize) {
        match self.frame(self.around(t)).role {
            CALL | NEWARGS | OBJECT => {
                if !self.is(t + 1, CLOSE) {
                    self.item(t);
                }
            }
            ARRAY => self.element(t),
            PARAMS => self.parameter(t),
            ARRAY_BIND => self.bound_element(t),
            OBJECT_BIND => self.bound_item(t),
            ARRAY_TGT => self.target_element(t),
            OBJECT_TGT => self.target_item(t),
            expressions::IMPORT_ARGUMENTS => {
                if !self.is(t + 1, CLOSE) {
                    let node = self.frame(self.around(t)).owner;
                    self.take(t, node.add(32));
                }
            }
            // Of an import or export
            _ => {}
        }
    }
    /// Whether the template that a part belongs to has a tag, and may contain any escapes.
    unsafe fn is_tagged(&self, t: usize) -> bool {
        let mut head = t;
        if matches!(*self.role.add(t), TPL_MID | TPL_TAIL) {
            // SAFETY: a part that is not the first one stands in a bracket.
            let d = if self.is(t, TPL_MID) { self.deep(t) - 1 } else { self.deep(t) };
            head = joined::read::opener(self.depth, t, d as u8).unwrap_or(0);
        }
        matches!(*self.role.add(head), TAGGED | TAG_HEAD)
    }
}
