//! Builds oxc's pointer AST in one forward pass over the tokens.
//!
//! Every expression under construction lives in a *slot*: the 16 bytes (tag, pointer) of the place
//! it belongs to, which is a field of its parent or an element of a list. A slot always holds the
//! outermost expression finished so far.
//! - An operand is written to the current hole.
//! - An operator takes what the slot holds as its left side and puts itself there instead; its right
//!   side is the next hole. Nothing is ever moved twice and nothing is searched.
//! - Which slot an infix operator applies to follows from the links. Every operator leaves a note at
//!   the token where its right side ends, `ends[link] = own slot`; the first note stays, because of all
//!   operators that end at one token the outermost comes first. An infix operator at token `i` applies
//!   to `ends[i]`, or, without a note, to the operand right in front of it.
//!
//! Lists are collected on a stack and copied to the arena at their closer. `if` statements get
//! their end from their last child in a reverse sweep at the end.
//! Constructs that make up few tokens (loops, switch, try, classes, templates, `new`, patterns, modules)
//! go through the recursive builder; statement lists inside them come back here.
use super::build::Builder;
use crate::kinds as k;
use crate::roles::*;
use super::view::is_logical;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::Span;
use oxc_str::Ident;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::scope::ScopeId;
use std::mem::{ManuallyDrop, transmute};

/// An enum value of 16 bytes as two words.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Pair {
    pub tag: u64,
    pub ptr: *mut u64,
}
/// An open bracket.
#[derive(Clone, Copy)]
pub struct Frame {
    /// Where the list goes, or what comes behind the bracket.
    vec: *mut u64,
    /// First element of the list.
    base: *mut Pair,
    /// The slot of the expression that the bracket belongs to.
    slot: *mut Pair,
    /// `span.end` of the statement being built.
    stmt: *mut u32,
    /// `span.end` of the object property being built.
    prop: *mut u32,
    /// The innermost `if` that can still get an `else`.
    last_if: *mut u64,
    /// Open sequence expression and its first element.
    seq: *mut u64,
    seq_base: *mut Pair,
    /// Open variable declaration: node, first and current declarator.
    var: *mut u64,
    var_base: *mut Pair,
    decl: *mut u64,
    kind: u8,
}
const RUN: u8 = 254;
/// Function body whose function is a statement; `FNBODY` is one in an expression.
const DECL_BODY: u8 = 253;

pub struct Linear {
    ends: Vec<*mut Pair>,
    stack: Vec<Pair>,
    frames: Vec<Frame>,
    /// (`if` statement, slot of a child)
    fix: Vec<(*mut u64, *mut Pair)>,
    pub sp: *mut Pair,
    pub fp: *mut Frame,
    dummy: Box<u64>,
}
impl Default for Linear {
    fn default() -> Self {
        let null = std::ptr::null_mut();
        Self { ends: Vec::new(), stack: Vec::new(), frames: Vec::new(), fix: Vec::new(), sp: null, fp: null as *mut Frame, dummy: Box::new(0) }
    }
}
impl Linear {
    /// Prepares for a file of `n` tokens.
    pub fn reset(&mut self, n: usize) {
        self.ends.clear();
        self.ends.resize(n + 8, std::ptr::null_mut());
        // No token opens more than one declarator (4 pairs) and one element.
        self.stack.reserve(n * 5 + 64);
        self.sp = self.stack.as_mut_ptr().wrapping_add(8);
        // The parser refuses deeper nesting; every nested run adds a frame of its own.
        self.frames.reserve(4096);
        self.fp = self.frames.as_mut_ptr();
        self.fix.clear();
    }
}

pub(super) fn pair<T>(e: T) -> Pair {
    const { assert!(size_of::<T>() == 16) };
    let e = ManuallyDrop::new(e);
    let p = &raw const e as *const u8;
    // SAFETY: tag byte and pointer of a 16-byte enum of boxes.
    unsafe { Pair { tag: *p as u64, ptr: *(p.add(8) as *const *mut u64) } }
}
#[inline(always)]
pub(super) unsafe fn get(s: *mut Pair) -> Pair {
    // Two loads of the size of the two stores: one 16-byte load could not be forwarded from them.
    unsafe { Pair { tag: (&raw const (*s).tag).read_volatile(), ptr: (&raw const (*s).ptr).read_volatile() } }
}
#[inline(always)]
pub(super) unsafe fn set(s: *mut Pair, tag: u64, ptr: *mut u64) {
    unsafe { *s = Pair { tag, ptr } }
}
#[inline(always)]
pub(super) fn word(lo: u32, hi: u32) -> u64 {
    lo as u64 | (hi as u64) << 32
}
#[inline(always)]
pub(super) fn none_expr() -> u64 {
    pair(None::<Expression>).tag
}
#[inline(always)]
pub(super) fn none_stmt() -> u64 {
    pair(None::<Statement>).tag
}
#[inline(always)]
pub(super) fn none_ref() -> u32 {
    // SAFETY: a u32 with a niche.
    unsafe { transmute(None::<ReferenceId>) }
}
#[inline(always)]
pub(super) fn none_scope() -> u32 {
    // SAFETY: a u32 with a niche.
    unsafe { transmute(None::<ScopeId>) }
}
#[inline(always)]
pub(super) fn ident(n: Ident) -> [u64; 2] {
    // SAFETY: pointer, length, hash.
    unsafe { transmute(n) }
}
#[inline(always)]
pub(super) fn bits(s: Span) -> u64 {
    word(s.start, s.end)
}
/// `span.end` of the node at `n`.
#[inline(always)]
fn end_of(n: *mut u64) -> *mut u32 {
    n.cast::<u32>().wrapping_add(1)
}

impl<'a, const HOW: u8> Builder<'a, '_, HOW> {
    #[inline(always)]
    pub(super) fn raw(&self, size: usize) -> *mut u64 {
        // SAFETY: a valid layout.
        let l = unsafe { std::alloc::Layout::from_size_align_unchecked(size, 8) };
        self.b.allocator.alloc_layout(l).as_ptr().cast()
    }
    #[inline(always)]
    pub(super) fn id(&self) -> u32 {
        let id = self.b.next.get();
        self.b.next.set(id + 1);
        id
    }
    #[inline(always)]
    unsafe fn header(&self, n: *mut u64, start: u32, end: u32, extra: u32) {
        unsafe {
            *n = word(start, end);
            *n.add(1) = word(self.id(), extra);
        }
    }
    #[inline(always)]
    unsafe fn named_node(&self, n: *mut u64, s: Span, extra: u32, name: [u64; 2]) {
        unsafe {
            *n = bits(s);
            *n.add(1) = word(self.id(), extra);
            *n.add(2) = name[0];
            *n.add(3) = name[1];
        }
    }
    /// Copies `n` elements to the arena and writes the vector at `vec`.
    #[inline(always)]
    unsafe fn list(&self, vec: *mut u64, base: *mut Pair, n: usize) {
        unsafe {
            let to = if n == 0 {
                std::ptr::without_provenance_mut::<u64>(8)
            } else {
                let to = self.raw(n * 16).cast::<Pair>();
                for j in 0..n {
                    *to.add(j) = get(base.add(j));
                }
                to.cast()
            };
            self.vector(vec, to, n);
        }
    }
    #[inline(always)]
    pub(super) unsafe fn vector(&self, vec: *mut u64, to: *mut u64, n: usize) {
        unsafe {
            *vec = to as u64;
            *vec.add(1) = word(n as u32, n as u32);
            *vec.add(2) = self.arena;
        }
    }
    #[cold]
    unsafe fn close_seq(&self, f: *mut Frame, sp: *mut Pair, end: u32) -> *mut Pair {
        unsafe {
            let (seq, base) = ((*f).seq, (*f).seq_base);
            self.list(seq.add(2), base, sp.offset_from(base) as usize + 1);
            *end_of(seq) = end;
            (*f).seq = std::ptr::null_mut();
            base.sub(1)
        }
    }
    /// Declarator at token `i` on top of the stack. Returns the token behind its name and `=`.
    #[inline(always)]
    unsafe fn declarator(&mut self, f: *mut Frame, sp: &mut *mut Pair, hole: &mut *mut Pair, i: usize) -> usize {
        unsafe {
            let d = sp.add(1).cast::<u64>();
            *sp = sp.add(4);
            (*f).decl = d;
            self.header(d, self.span(i).start, 0, 0);
            *d.add(4) = 0;
            *d.add(5) = none_expr();
            let mut j = i + 1;
            if self.role(i) == BIND {
                let n = self.raw(32);
                let name = ident(self.name(i));
                self.named_node(n, self.span(i), 0, name);
                set(d.add(2).cast(), 0, n);
            } else {
                self.enter(i, *sp, f);
                let p = pair(self.pattern());
                set(d.add(2).cast(), p.tag, p.ptr);
                j = self.i;
            }
            *hole = d.add(5).cast();
            j + (self.role(j) == INIT) as usize
        }
    }
    /// Hands over to the recursive builder.
    #[inline(always)]
    fn enter(&mut self, i: usize, sp: *mut Pair, f: *mut Frame) {
        self.i = i;
        self.l.sp = sp;
        self.l.fp = f;
    }

    /// Function at token `i` up to and including the `{` of its body. Returns function, body and `i`.
    #[inline(always)]
    pub(super) unsafe fn function_head(&mut self, i: usize, ty: u32) -> (*mut u64, *mut u64) {
        unsafe {
            let s = self.span(i).start;
            let is_async = self.role(i) == ASYNC;
            self.i = i + 1 + is_async as usize;
            let generator = self.eat(FN_STAR);
            let n = self.raw(96);
            if self.at(BIND) {
                let name = ident(self.name(self.i));
                self.named_node(n.add(2), self.span(self.i), 0, name);
                self.i += 1;
            } else {
                let none = &raw const *&ManuallyDrop::new(None::<BindingIdentifier>);
                n.add(2).cast::<ManuallyDrop<Option<BindingIdentifier>>>().copy_from_nonoverlapping(none, 1);
            }
            let params = self.params(FormalParameterKind::FormalParameter);
            let end = self.span(self.link(self.i)).end;
            self.header(n, s, end, none_scope());
            *n.add(6) = 0;
            *n.add(7) = 0;
            *n.add(8) = transmute::<_, u64>(params);
            *n.add(9) = 0;
            let body = self.function_body(end);
            *n.add(10) = body as u64;
            *n.add(11) = (ty | (generator as u32) << 8 | (is_async as u32) << 16) as u64;
            (n, body)
        }
    }
    /// `{` and directives of a function body.
    #[inline(always)]
    pub(super) unsafe fn function_body(&mut self, end: u32) -> *mut u64 {
        unsafe {
            let body = self.raw(64);
            self.header(body, self.span(self.i).start, end, 0);
            self.i += 1;
            let d = self.directives();
            body.add(2).cast::<AVec<Directive>>().write(d);
            body
        }
    }

    /// Statements up to the closer of the list that starts at the current token (or `case`, `default`).
    pub fn run(&mut self) -> AVec<'a, Statement<'a>> {
        // SAFETY: the tape comes from a parser that accepted the file, so every slot is filled before
        // it is read, frames and stack are balanced, and the stacks have room for all tokens.
        unsafe { self.run_inner() }
    }

    #[inline(never)]
    unsafe fn run_inner(&mut self) -> AVec<'a, Statement<'a>> {
        unsafe {
            let null = std::ptr::null_mut();
            let dummy: *mut u32 = (&raw mut *self.l.dummy).cast();
            let ends = self.l.ends.as_mut_ptr();
            let mut out = [0u64; 3];
            let mut i = self.i;
            let mut sp = self.l.sp;
            let mut f = self.l.fp.add(1);
            let fresh = Frame {
                vec: null,
                base: null.cast(),
                slot: null.cast(),
                stmt: dummy,
                prop: dummy,
                last_if: null,
                seq: null,
                seq_base: null.cast(),
                var: null,
                var_base: null.cast(),
                decl: null,
                kind: RUN,
            };
            *f = Frame { vec: (&raw mut out).cast(), base: sp.add(1), ..fresh };
            let fixes = self.l.fix.len();
            // Where the next operand or statement goes, and the slot of the operand just extended.
            let mut hole: *mut Pair = sp.add(1);
            let mut cur: *mut Pair = null.cast();

            /// Opens a bracket.
            macro_rules! open {
                ($kind:expr, $vec:expr, $slot:expr) => {{
                    f = f.add(1);
                    (*f).vec = $vec;
                    (*f).base = sp.add(1);
                    (*f).slot = $slot;
                    (*f).stmt = dummy;
                    (*f).prop = dummy;
                    (*f).last_if = null;
                    (*f).seq = null;
                    (*f).decl = null;
                    (*f).kind = $kind;
                }};
            }
            /// Leaves a note where the right side of an operator ends.
            macro_rules! note {
                ($at:expr, $slot:expr) => {{
                    let e = ends.add($at);
                    let old = *e;
                    *e = if old.is_null() { $slot } else { old };
                }};
            }
            macro_rules! left {
                () => {{
                    let noted = *ends.add(i);
                    let slot = if noted.is_null() { cur } else { noted };
                    (slot, get(slot))
                }};
            }

            'stmt: loop {
                // A statement starts at token `i`.
                let slot = hole;
                let next = sp.add(1);
                let s = self.span(i).start;
                match self.raw_role(i) {
                    CLOSE | 7 | 8 => {
                        let n = sp.offset_from((*f).base) as usize + 1;
                        self.list((*f).vec, (*f).base, n);
                        sp = (*f).base.sub(1);
                        let kind = (*f).kind;
                        if kind == RUN {
                            break 'stmt;
                        }
                        cur = (*f).slot;
                        f = f.sub(1);
                        i += 1;
                        if kind != FNBODY {
                            hole = sp.add(1);
                            continue 'stmt;
                        }
                        // The function was an operand: go on with the expression.
                        if self.ended(i) {
                            i = self.finish(f, &mut sp, i);
                            hole = sp.add(1);
                            continue 'stmt;
                        }
                    }
                    CASE | DEFAULT_CASE | NONE => {
                        let n = sp.offset_from((*f).base) as usize + 1;
                        self.list((*f).vec, (*f).base, n);
                        break 'stmt;
                    }
                    VAR => {
                        sp = if slot == next { next } else { sp };
                        let n = self.raw(40);
                        let kind = match self.kind(i) {
                            k::KwVar => 0,
                            k::KwLet => 1,
                            _ => 2,
                        };
                        self.header(n, s, 0, kind);
                        set(slot, 32, n);
                        (*f).stmt = end_of(n);
                        (*f).var = n;
                        (*f).var_base = sp.add(1);
                        i = self.declarator(f, &mut sp, &mut hole, i + 1);
                        if self.ended(i) {
                            i = self.finish(f, &mut sp, i);
                            hole = sp.add(1);
                            continue 'stmt;
                        }
                    }
                    IF => {
                        sp = if slot == next { next } else { sp };
                        let n = self.raw(64);
                        self.header(n, s, 0, 0);
                        *n.add(6) = none_stmt();
                        *n.add(7) = (*f).last_if as u64;
                        (*f).last_if = n;
                        set(slot, 10, n);
                        self.l.fix.push((n, n.add(4).cast()));
                        open!(HEAD, n.add(4), null.cast());
                        hole = n.add(2).cast();
                        i += 2;
                    }
                    ELSE => {
                        let n = (*f).last_if;
                        (*f).last_if = *n.add(7) as *mut u64;
                        hole = n.add(6).cast();
                        self.l.fix.push((n, hole));
                        i += 1;
                        continue 'stmt;
                    }
                    RETURN => {
                        sp = if slot == next { next } else { sp };
                        let n = self.raw(32);
                        self.header(n, s, self.span(i).end, 0);
                        *n.add(2) = none_expr();
                        set(slot, 12, n);
                        (*f).stmt = end_of(n);
                        hole = n.add(2).cast();
                        i += 1;
                        if self.breaks(i) {
                            hole = sp.add(1);
                            (*f).stmt = dummy;
                            continue 'stmt;
                        }
                    }
                    BLOCK => {
                        sp = if slot == next { next } else { sp };
                        let n = self.raw(40);
                        self.header(n, s, self.span(self.link(i)).end, none_scope());
                        set(slot, 0, n);
                        open!(BLOCK, n.add(2), null.cast());
                        hole = sp.add(1);
                        i += 1;
                        continue 'stmt;
                    }
                    r @ (FN_DECL | ASYNC) if r == FN_DECL || self.role(i + 1) == FN_DECL => {
                        sp = if slot == next { next } else { sp };
                        self.enter(i, sp, f);
                        let (n, body) = self.function_head(i, 0);
                        i = self.i;
                        set(slot, 33, n);
                        open!(DECL_BODY, body.add(5), null.cast());
                        hole = sp.add(1);
                        continue 'stmt;
                    }
                    SEMI | EMPTY | FOR | 70 | WHILE | WITH | DO | SWITCH | TRY | CLASS_DECL | LABEL | BREAK | CONTINUE | THROW | DEBUGGER | IMPORT | EXPORT => {
                        sp = if slot == next { next } else { sp };
                        self.enter(i, sp, f);
                        let p = pair(self.stmt());
                        set(slot, p.tag, p.ptr);
                        i = self.i;
                        hole = sp.add(1);
                        continue 'stmt;
                    }
                    _ => {
                        sp = if slot == next { next } else { sp };
                        let n = self.raw(32);
                        self.header(n, s, 0, 0);
                        set(slot, 6, n);
                        (*f).stmt = end_of(n);
                        hole = n.add(2).cast();
                    }
                }

                // Tokens of an expression, up to one that ends it.
                loop {
                    match self.raw_role(i) {
                        REF => {
                            let n = self.raw(32);
                            let name = ident(self.name(i));
                            self.named_node(n, self.span(i), none_ref(), name);
                            set(hole, 7, n);
                            cur = hole;
                            i += 1;
                        }
                        LIT | 35 | 37 | 38 => {
                            self.enter(i + 1, sp, f);
                            let p = pair(self.literal(i));
                            set(hole, p.tag, p.ptr);
                            cur = hole;
                            i += 1;
                        }
                        DOT => {
                            let x = get(cur);
                            let name = self.span(i + 1);
                            let start = *x.ptr as u32;
                            if self.kind(i + 1) == k::PrivateIdent || self.kind(i + 1) == k::PrivateIdentEscaped {
                                let e = pair(self.named(start, cur.cast::<Expression>().read(), i + 1, false));
                                set(cur, e.tag, e.ptr);
                            } else {
                                let n = self.raw(64);
                                let id = ident(self.name(i + 1));
                                self.header(n, start, name.end, 0);
                                *n.add(2) = x.tag;
                                *n.add(3) = x.ptr as u64;
                                self.named_node(n.add(4), name, 0, id);
                                set(cur, 49, n);
                            }
                            i += 2;
                        }
                        SEP => {
                            *(*f).prop = self.span(i - 1).end;
                            (*f).prop = dummy;
                            if hole == sp && (self.role(i - 1) == SEP || self.is_open(i - 1)) {
                                let e = pair(ArrayExpressionElement::Elision(self.elision_at(i)));
                                set(sp, e.tag, e.ptr);
                            }
                            sp = sp.add(1);
                            hole = sp;
                            i += 1;
                            // Elements and properties never start a statement.
                            continue;
                        }
                        CLOSE | 7 | 8 => {
                            if !(*f).seq.is_null() {
                                sp = self.close_seq(f, sp, self.span(i - 1).end);
                            }
                            let kind = (*f).kind;
                            match kind {
                                CALL | ARRAY | OBJECT => {
                                    *(*f).prop = self.span(i - 1).end;
                                    let empty = self.role(i - 1) == SEP || self.is_open(i - 1);
                                    let n = sp.offset_from((*f).base) as usize + 1 - empty as usize;
                                    self.list((*f).vec, (*f).base, n);
                                    sp = (*f).base.sub(1);
                                }
                                HEAD => {
                                    hole = (*f).vec.cast();
                                    f = f.sub(1);
                                    i += 1;
                                    continue 'stmt;
                                }
                                GROUP => {
                                    let inner = get((*f).vec.cast());
                                    if inner.tag == 18 {
                                        *inner.ptr.cast::<u8>().add(93) = 1;
                                    } else if inner.tag == 10 {
                                        *inner.ptr.cast::<u8>().add(58) = 1;
                                    }
                                }
                                INDEX => {}
                                _ => {
                                    // End of a block: the last statement had no `;`.
                                    i = self.finish(f, &mut sp, i);
                                    hole = sp.add(1);
                                    continue 'stmt;
                                }
                            }
                            cur = (*f).slot;
                            f = f.sub(1);
                            i += 1;
                        }
                        SEMI => {
                            i = self.finish(f, &mut sp, i);
                            hole = sp.add(1);
                            continue 'stmt;
                        }
                        r @ (BIN | ASSIGN | 15 | 18..=31) => {
                            let (slot, mut x) = left!();
                            let start = *x.ptr as u32;
                            let e = self.link(i);
                            let kind = self.kind(i);
                            let n = self.raw(48);
                            let (tag, op) = if r == ASSIGN || r == 15 {
                                x = target(x);
                                (11, super::build::assignment_operator(kind) as u32)
                            } else if is_logical(kind) {
                                (20, logical(kind))
                            } else {
                                (13, super::build::binary_operator(kind) as u32)
                            };
                            self.header(n, start, self.span(e - 1).end, op);
                            *n.add(2) = x.tag;
                            *n.add(3) = x.ptr as u64;
                            set(slot, tag, n);
                            note!(e, slot);
                            hole = n.add(4).cast();
                            i += 1;
                            continue;
                        }
                        CALL => {
                            let x = get(cur);
                            let n = self.raw(64);
                            self.header(n, *x.ptr as u32, self.span(self.link(i)).end, 0);
                            *n.add(2) = x.tag;
                            *n.add(3) = x.ptr as u64;
                            *n.add(4) = 0;
                            set(cur, 14, n);
                            open!(CALL, n.add(5), cur);
                            sp = sp.add(1);
                            hole = sp;
                            i += 1;
                            continue;
                        }
                        KEY if self.role(i + 1) == PROP_COLON => {
                            let n = self.raw(48);
                            self.header(n, self.span(i).start, 0, 0);
                            if self.kind(i) == k::Ident || self.kind(i) > k::TemplateTailCooked {
                                let m = self.raw(32);
                                let name = ident(self.name(i));
                                self.named_node(m, self.span(i), 0, name);
                                set(n.add(2).cast(), 64, m);
                            } else {
                                self.i = i;
                                let key = pair(self.key());
                                set(n.add(2).cast(), key.tag, key.ptr);
                            }
                            set(sp, 0, n);
                            (*f).prop = end_of(n);
                            hole = n.add(4).cast();
                            i += 2;
                            continue;
                        }
                        INDEX => {
                            let x = get(cur);
                            let n = self.raw(48);
                            self.header(n, *x.ptr as u32, self.span(self.link(i)).end, 0);
                            *n.add(2) = x.tag;
                            *n.add(3) = x.ptr as u64;
                            set(cur, 48, n);
                            open!(INDEX, null, cur);
                            hole = n.add(4).cast();
                            i += 1;
                            continue;
                        }
                        GROUP => {
                            let n = self.raw(32);
                            self.header(n, self.span(i).start, self.span(self.link(i)).end, 0);
                            set(hole, 23, n);
                            open!(GROUP, n.add(2), hole);
                            hole = n.add(2).cast();
                            i += 1;
                            continue;
                        }
                        UNARY => {
                            let e = self.link(i);
                            let n = self.raw(32);
                            self.header(n, self.span(i).start, self.span(e - 1).end, super::build::unary_operator(self.kind(i)) as u32);
                            set(hole, 27, n);
                            note!(e, hole);
                            hole = n.add(2).cast();
                            i += 1;
                            continue;
                        }
                        THIS => {
                            let n = self.raw(16);
                            self.header(n, self.span(i).start, self.span(i).end, 0);
                            set(hole, 26, n);
                            cur = hole;
                            i += 1;
                        }
                        r @ (OBJECT | ARRAY) => {
                            let n = self.raw(40);
                            self.header(n, self.span(i).start, self.span(self.link(i)).end, 0);
                            set(hole, if r == OBJECT { 22 } else { 9 }, n);
                            open!(r, n.add(2), hole);
                            sp = sp.add(1);
                            hole = sp;
                            i += 1;
                            continue;
                        }
                        DSEP => {
                            *end_of((*f).decl) = self.span(i - 1).end;
                            i = self.declarator(f, &mut sp, &mut hole, i + 1);
                        }
                        COND_Q => {
                            let (slot, x) = left!();
                            let n = self.raw(64);
                            self.header(n, *x.ptr as u32, self.span(self.link(self.link(i)) - 1).end, 0);
                            *n.add(2) = x.tag;
                            *n.add(3) = x.ptr as u64;
                            set(slot, 17, n);
                            open!(COND_Q, n.add(6), slot);
                            hole = n.add(4).cast();
                            i += 1;
                            continue;
                        }
                        COND_C => {
                            hole = (*f).vec.cast();
                            note!(self.link(i), (*f).slot);
                            f = f.sub(1);
                            i += 1;
                            continue;
                        }
                        SEQ => {
                            if (*f).seq.is_null() {
                                let (slot, x) = left!();
                                let n = self.raw(40);
                                self.header(n, *x.ptr as u32, 0, 0);
                                sp = sp.add(1);
                                set(sp, x.tag, x.ptr);
                                set(slot, 24, n);
                                (*f).seq = n;
                                (*f).seq_base = sp;
                            }
                            sp = sp.add(1);
                            hole = sp;
                            i += 1;
                            continue;
                        }
                        r @ (FN_EXPR | ASYNC) if r == FN_EXPR || self.role(i + 1) == FN_EXPR => {
                            self.enter(i, sp, f);
                            let (n, body) = self.function_head(i, 1);
                            i = self.i;
                            set(hole, 18, n);
                            open!(FNBODY, body.add(5), hole);
                            hole = sp.add(1);
                            continue 'stmt;
                        }
                        r @ (BIND | ARROW_PARAMS | ASYNC) if r != ASYNC || hole != sp || (*f).kind != OBJECT => {
                            self.enter(i, sp, f);
                            let start = self.start();
                            let is_async = self.eat(ASYNC);
                            let params = self.arrow_params();
                            let e = self.link(self.i);
                            let n = self.raw(64);
                            self.header(n, start, self.span(e - 1).end, none_scope());
                            *n.add(2) = 0;
                            *n.add(3) = transmute::<_, u64>(params);
                            *n.add(4) = 0;
                            *n.add(7) = is_async as u64;
                            set(hole, 10, n);
                            note!(e, hole);
                            self.i += 1;
                            if self.at(FNBODY) {
                                let body = self.function_body(self.span(self.link(self.i)).end);
                                i = self.i;
                                set(n.add(5).cast(), 64, body);
                                open!(FNBODY, body.add(5), hole);
                                hole = sp.add(1);
                                continue 'stmt;
                            }
                            i = self.i;
                            hole = n.add(5).cast();
                            continue;
                        }
                        POSTFIX => {
                            let x = get(cur);
                            let n = self.raw(32);
                            let start = *x.ptr as u32;
                            let x = target(x);
                            self.header(n, start, self.span(i).end, (self.kind(i) != k::PlusPlus) as u32);
                            *n.add(2) = x.tag;
                            *n.add(3) = x.ptr as u64;
                            set(cur, 28, n);
                            i += 1;
                        }
                        SHORT if (*f).kind == OBJECT => {
                            let (n, m, v) = (self.raw(48), self.raw(32), self.raw(32));
                            let (s, name) = (self.span(i), ident(self.name(i)));
                            self.header(n, s.start, s.end, 1);
                            self.named_node(m, s, 0, name);
                            self.named_node(v, s, none_ref(), name);
                            set(n.add(2).cast(), 64, m);
                            set(n.add(4).cast(), 7, v);
                            set(sp, 0, n);
                            (*f).prop = end_of(n);
                            i += 1;
                        }
                        ELSE | CASE | DEFAULT_CASE | NONE | DO_WHILE => {
                            i = self.finish(f, &mut sp, i);
                            hole = sp.add(1);
                            continue 'stmt;
                        }
                        QDOT => {
                            self.enter(i, sp, f);
                            let x = get(cur);
                            let e = pair(self.chain(*x.ptr as u32, cur.cast::<Expression>().read()));
                            set(cur, e.tag, e.ptr);
                            i = self.i;
                        }
                        TAGGED | TAG_HEAD => {
                            self.enter(i, sp, f);
                            let x = get(cur);
                            let start = *x.ptr as u32;
                            let quasi = self.template();
                            let e = Expression::new_tagged_template_expression(self.since(start), cur.cast::<Expression>().read(), None, quasi, &self.b);
                            let e = pair(e);
                            set(cur, e.tag, e.ptr);
                            i = self.i;
                        }
                        _ => {
                            self.enter(i, sp, f);
                            let p = if (*f).kind == OBJECT && hole == sp {
                                (*f).prop = dummy;
                                pair(self.property())
                            } else if self.role(i) == SPREAD {
                                pair(Argument::SpreadElement(self.spread()))
                            } else if matches!(self.role(i), OBJECT_TGT | ARRAY_TGT) {
                                pair(self.assign(usize::MAX))
                            } else {
                                pair(self.operand())
                            };
                            set(hole, p.tag, p.ptr);
                            cur = hole;
                            i = self.i;
                        }
                    }
                    // A line break can end the statement.
                    if self.ended(i) {
                        i = self.finish(f, &mut sp, i);
                        hole = sp.add(1);
                        continue 'stmt;
                    }
                }
            }
            // Children come behind their parents: from the back, every child is finished first.
            for j in (fixes..self.l.fix.len()).rev() {
                let (n, child) = self.l.fix[j];
                let end = *end_of((*child).ptr);
                *end_of(n) = (*end_of(n)).max(end);
            }
            self.l.fix.truncate(fixes);
            self.i = i;
            transmute::<[u64; 3], AVec<Statement>>(out)
        }
    }

    /// Ends the statement in front of token `i` or with the `;` at `i`.
    #[inline(always)]
    unsafe fn finish(&mut self, f: *mut Frame, sp: &mut *mut Pair, i: usize) -> usize {
        unsafe {
            let last = self.span(i - 1).end;
            if !(*f).seq.is_null() {
                *sp = self.close_seq(f, *sp, last);
            }
            if !(*f).decl.is_null() {
                *end_of((*f).decl) = last;
                (*f).decl = std::ptr::null_mut();
                let base = (*f).var_base;
                let n = (sp.offset_from(base) as usize + 1) / 4;
                let to = self.raw(n * 56);
                for j in 0..n {
                    let from = base.add(j * 4).cast::<u64>();
                    for w in 0..7 {
                        *to.add(j * 7 + w) = from.add(w).read_volatile();
                    }
                }
                self.vector((*f).var.add(2), to, n);
                *sp = base.sub(1);
            }
            let semi = (self.role(i) == SEMI) as usize;
            *(*f).stmt = self.span(i + semi - 1).end;
            i + semi
        }
    }

    /// Whether nothing belongs to the `return` in front of token `i` because of a line break.
    #[inline(always)]
    pub(super) fn breaks(&self, i: usize) -> bool {
        let (a, b) = (self.span(i - 1).end as usize, self.span(i).start as usize);
        let src = self.src.as_bytes();
        // Usually nothing or one blank.
        b != a && !(b == a + 1 && src[a] == b' ') && !matches!(self.role(i), SEMI | CLOSE | NONE) && self.view.newline_before(i)
    }
    /// Role without folding the parser's raw classes; every `match` on it has to name them.
    #[inline(always)]
    fn raw_role(&self, i: usize) -> u8 {
        // SAFETY: see `role`.
        unsafe { *self.roles.add(i) }
    }
    #[inline(always)]
    fn is_open(&self, i: usize) -> bool {
        self.link(i) > i && self.view.is_opener(i)
    }
}

#[inline(always)]
pub(super) fn logical(kind: u8) -> u32 {
    match kind {
        k::PipePipe => 0,
        k::AmpAmp => 1,
        _ => 2,
    }
}
/// Expression as assignment target: names have another tag, parentheses vanish.
#[inline(always)]
pub(super) unsafe fn target(mut x: Pair) -> Pair {
    unsafe {
        while x.tag == 23 {
            x = get(x.ptr.add(2).cast());
        }
        if x.tag == 7 {
            x.tag = 0;
        }
        x
    }
}
