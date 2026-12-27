//! One loop for all tokens of a kind, with nothing to guess in it, over a block of tokens at a time.
//!
//! A builder that takes the tokens in turn has to find out again and again what comes next. Here blocks of tokens go through these steps:
//!
//! 1. *Leaves*: names and literals, by the leaf pass of `ast_common`, 128 tokens ahead.
//! 2. *Handlers* for tokens that are rare or have much to do (about one of twelve): statements, functions, patterns. They run 64 tokens ahead. All closers are
//!    known, so a keyword can make everything that belongs to it, and give away the places for what it contains.
//! 3. *Lanes*: masks that say which tokens take part in which loop, 32 at a time.
//! 4. *Loops* over the tokens of each mask. The first one makes the nodes of brackets and operators, all in the same way, driven by a table. The others move
//!    values to their places, elements into lists, and statements around expressions.
//!
//! | file | what it does |
//! |---|---|
//! | `lanes.rs` | masks and the reach of open places |
//! | `loops.rs` | the loops, and the operators that are too odd for them |
//! | `builder.rs` | places, values, ends, memory |
//! | `lists.rs` | lists that grow where they stay |
//! | `expressions.rs`, `patterns.rs`, `functions.rs`, `statements.rs`, `modules.rs` | the handlers |
//! | `marks.rs` | comments with a meaning |
pub mod builder;
pub mod expressions;
pub mod functions;
pub mod lanes;
pub mod lists;
pub mod loops;
pub mod marks;
pub mod modules;
pub mod patterns;
pub mod statements;

use crate::nodes::statement;
use ast_common::comments::{Marks, comments};
use ast_common::kinds as k;
use ast_common::leaves::{Leaves, most};
use ast_common::program::program;
use ast_common::raw::{NO_SCOPE, Val};
use ast_common::{Design, Input};
use builder::{BEFORE, BEHIND, Builder, MOST, Memory};
use joined::pda::auto::Pda;
use joined::roles::*;
use joined::tape::{Out, Tape, room};
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::SourceType;
use std::alloc::Layout;
use std::mem::MaybeUninit;

#[derive(Default)]
pub struct Uniform {
    pda: Pda,
    out: Option<Out>,
    memory: Memory,
    marks: Marks,
    illegal: Vec<u32>,
}

impl Design for Uniform {
    fn name(&self) -> &'static str {
        "inplace-uniform"
    }
    fn about(&self) -> &'static str {
        "the automaton for JavaScript, every value written where it belongs at once, a loop for each kind of work"
    }
    fn takes(&self, source_type: SourceType) -> bool {
        // Whether a source is a script or a module has to be known.
        source_type.is_javascript() && !source_type.is_jsx() && !source_type.is_unambiguous()
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        self.run(input, lanes::MOST_TOKENS, &mut |_| {})
    }
}

/// The passes of `Uniform::run`.
pub const PASSES: [&str; 8] = ["comments", "automaton", "leaves", "handlers", "lanes", "nodes", "lists", "program"];

/// How many tokens the handlers are ahead of the loops, and the leaf pass ahead of the handlers.
const LEAD: usize = 64;

impl Uniform {
    /// Calls `mark` with the number of a pass whenever it begins. `block` is the number of tokens that go through all steps together, a multiple of 64.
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
        room(&mut m.seek, BEFORE + n + BEHIND);
        // SAFETY: the automaton has accepted the program, so that its lanes describe a tree; they have room in front and behind, as those of `Memory` have. The
        // leaves have a block of their own.
        unsafe {
            let bytes = most(input);
            let memory = input.allocator.alloc_layout(Layout::from_size_align_unchecked(bytes + 64, 64)).as_ptr().add(64);
            let val = m.val.as_mut_ptr().add(BEFORE);
            let leaves = Leaves::new(input, val, memory, std::mem::take(&mut self.illegal));
            let ast = self.pda.ast(&tape, out.role.as_ptr());
            let mut w = Builder::new(*input, ast, out.role.as_mut_ptr(), leaves, &mut self.memory);
            let mut directives = MaybeUninit::<AVec<Directive>>::uninit();
            let mut body = MaybeUninit::<AVec<Statement>>::uninit();
            w.leaves_until(2 * LEAD);
            w.begin(directives.as_mut_ptr().cast(), body.as_mut_ptr().cast());
            let mut from = 0;
            while from < n {
                let to = (from + block.min(lanes::MOST_TOKENS)).min(n);
                mark(2);
                w.leaves_until(to + 2 * LEAD);
                mark(3);
                w.handlers(to + LEAD);
                mark(4);
                let deepest = w.lanes(from, to);
                w.block(from, to, deepest, mark);
                from = to;
            }
            mark(7);
            self.illegal = std::mem::take(&mut w.leaves.illegal);
            if w.patience < 0 || self.illegal.iter().any(|&t| !w.is_tagged(t as usize)) {
                return Err(self.illegal.first().map_or(0, |&t| t as usize));
            }
            w.finish();
            if !self.marks.is_empty() {
                w.marks(&self.marks, comments.as_mut_slice());
            }
            let program = program(input, comments, directives.assume_init(), body.assume_init());
            mark(PASSES.len());
            Ok(program)
        }
    }
}

impl Builder<'_, '_, '_> {
    /// What stands in front of the first statement.
    unsafe fn begin(&mut self, directives: *mut u8, body: *mut u8) {
        self.empty(body);
        let start = (self.n != 0 && *self.kinds == k::Hashbang) as usize;
        let s = self.directives(start, directives);
        *self.place.offset(s as isize - 1) = body;
        if s != 0 {
            *self.role.add(s - 1) = lanes::BODY_START;
        }
        self.first = s == 0;
    }
    /// The rare tokens in front of token `until`, or a few more.
    #[inline(never)]
    unsafe fn handlers(&mut self, until: usize) {
        let until = until.min(self.n);
        while self.handled < until {
            let i = self.handled;
            let mut rare = lanes::rare(self.role, self.kinds, i);
            if self.n - i < 64 {
                rare &= (1 << (self.n - i)) - 1;
            }
            while rare != 0 {
                let t = i + rare.trailing_zeros() as usize;
                rare &= rare - 1;
                self.reserve(MOST);
                self.handle(t);
            }
            self.handled += 64;
        }
    }
    #[inline(always)]
    unsafe fn handle(&mut self, t: usize) {
        match *self.role.add(t) {
            VAR => self.variables(t),
            DSEP => self.declarator(t),
            RETURN => self.return_or_throw(t, statement::RETURN),
            THROW => self.return_or_throw(t, statement::THROW),
            IF => self.conditional_statement(t),
            FOR => self.for_statement(t),
            WHILE => self.while_or_with(t, statement::WHILE, 0),
            WITH => self.while_or_with(t, statement::WITH, NO_SCOPE),
            DO => self.do_statement(t),
            SWITCH => self.switch(t),
            CASE | DEFAULT_CASE => self.case(t),
            LABEL => self.label(t),
            BREAK => self.jump(t, statement::BREAK),
            CONTINUE => self.jump(t, statement::CONTINUE),
            DEBUGGER => self.debugger(t),
            EMPTY => self.empty_statement(t),
            TRY => self.attempt(t),
            CATCH => self.catch(t),
            FINALLY => self.finally(t),
            FN_DECL => self.function(t, true),
            FN_EXPR => self.function(t, false),
            ARROW_PARAMS => self.arrow_parameters(t),
            ARROW => self.arrow(t),
            KEY => self.member_name(t),
            COMPUTED => self.computed(t),
            CLASS_DECL => self.class(t, true),
            CLASS_EXPR => self.class(t, false),
            EXTENDS => self.extends(t),
            CLASS_BODY => self.class_body(t),
            STATIC_BLOCK => self.static_block(t),
            ARRAY_BIND => self.bound_array(t),
            OBJECT_BIND => self.bound_object(t),
            ARRAY_TGT => self.target_array(t),
            OBJECT_TGT => self.target_object(t),
            SHORT => self.short(t),
            SEP | ARRAY => self.missing_element(t),
            NEW => self.new_expression(t),
            PREFIX => self.prefix(t),
            SPREAD => self.spread(t),
            YIELD => self.yields(t),
            META => self.meta(t),
            IMPORT_CALL => self.import_call(t),
            TPL_HEAD => self.template_literal(t),
            BIN => self.inside(t),
            IMPORT => self.import(t),
            EXPORT => match *self.role.add(t + 1) {
                EXPORT_SPECS => self.export_list(t),
                STAR => self.export_all(t),
                _ => self.export(t),
            },
            _ => {}
        }
    }
    /// All loops for the tokens of a block, whose masks are ready.
    unsafe fn block(&mut self, from: usize, to: usize, deepest: usize, mark: &mut dyn FnMut(usize)) {
        mark(5);
        // SAFETY: the masks and the two lists of tokens change only where this function says so.
        let masks = std::slice::from_raw_parts(self.m.masks.as_ptr(), (to - from).div_ceil(64));
        let (tokens, opens) = (self.m.tokens.as_mut_ptr(), self.m.opens.as_mut_ptr());
        unsafe fn up_to<'x>(list: *mut i32, end: *mut i32) -> &'x [i32] {
            std::slice::from_raw_parts(list, end.offset_from_unsigned(list))
        }

        let nodes = up_to(tokens, lanes::list(masks, |m| m.nodes, from, tokens));
        self.reserve(loops::MOST_OF_NODE * nodes.len() + 64);
        let odd = self.nodes(nodes);
        self.fill(nodes);
        self.fill_taken(to);
        if odd {
            self.odd_left_sides(nodes);
        }
        mark(6);
        self.empties(up_to(tokens, lanes::short_list(masks, |m| m.empties, from, tokens)));

        // What is in front of the first token takes part in the lists of the first block.
        let first = std::mem::take(&mut self.first) && self.begins_statement(0);
        let extra = first as usize;
        if first {
            (*tokens, *opens) = (-1, -1);
        }
        let items = up_to(tokens, lanes::list(masks, |m| m.items, from, tokens.add(extra)));
        let opens = up_to(opens, lanes::short_list(masks, |m| m.opens, from, opens.add(extra)));
        self.m.lists.room(deepest, items.len());
        self.items(items, opens);
        let statements = up_to(tokens, lanes::short_list(masks, |m| m.expressions, from, tokens));
        self.reserve(32 * statements.len() + 32);
        if first && !self.has_keyword(0) {
            self.expressions(&[-1]);
        }
        self.expressions(statements);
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
