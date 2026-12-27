//! Declaration files, read by ordinary functions with loops.
//!
//! The steps are made for expressions and for statements in statements: what comes next is one jump, wherever the parser is, and what waits lies on a stack
//! of its own. A declaration file has hardly any of that. It is types, which are functions anyway, and lists of declarations, where each word at the start
//! says what follows. So here the lists are loops, and names are written where they are needed (see names.rs).
//!
//! Only what is usual in such files is known here. The steps read any other statement, for which the leaf pass starts in the middle of the program; it is also
//! they who find out what is wrong with a statement.
use crate::engine::*;
use crate::rare::{Listed, What, with_tag};
use crate::simd::{likely, unlikely};
use crate::types::CONST_ALLOWED;
use ast_common::kinds::*;
use ast_common::raw::NONE_EXPRESSION;
use ast_common::tag;
use oxc_ast::ast::*;

const FUNCTION: usize = 96;
const PARAMETERS: usize = 48;
/// So many words a `VariableDeclarator` has.
const DECLARATOR: usize = 7;
const _: () = assert!(size_of::<Function>() == FUNCTION && size_of::<FormalParameters>() == PARAMETERS && size_of::<VariableDeclarator>() == 8 * DECLARATOR);

impl Core<false> {
    /// The statements from token `p` on. They lie on the stack then, and the result is the token behind them: a brace or the end of the program.
    pub(crate) unsafe fn declarations(&mut self, mut p: usize, ctx: u32) -> usize {
        loop {
            let k = self.kind(p);
            if k == RBrace || k == Eof {
                return p;
            }
            let (bump, top) = (self.bump, self.top);
            let (mut q, mut v) = self.declaration(p, ctx);
            if unlikely(self.err != NO || self.unusual) {
                if self.refused {
                    return self.n;
                }
                (self.err, self.unusual, self.bump, self.top) = (NO, false, bump, top);
                (q, v) = self.by_steps(p, ctx);
                if self.err != NO {
                    self.refused = true;
                    return self.n;
                }
            }
            self.push(v);
            p = q;
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn by_steps(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        // What has failed here can work there.
        (*self.vain).clear();
        self.skip_to(p);
        self.run_statement(p, ctx)
    }

    /// The statement that starts with token `p`: the token behind it, and the statement.
    #[inline(always)]
    unsafe fn declaration(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let k = self.kind(p);
        if k == KwExport {
            let i = p + 1;
            let k = self.kind(i);
            if !matches!(k, KwConst | KwVar | KwLet | KwFunction | KwClass) {
                if k == KwDefault {
                    return self.default_export(p, ctx);
                }
                let declares = matches!(k, KwType | KwInterface | KwEnum | KwDeclare | KwAbstract | KwNamespace | KwModule | KwGlobal);
                if !declares || matches!(self.kind(i + 1), LBrace | Star) {
                    return self.export_list(p, ctx);
                }
            }
            let x = self.take(32);
            let (q, v) = self.declared_or_not(i, ctx, ctx);
            w64(x, 0, self.from(p) as u64 | (self.end(q.wrapping_sub(1)) as u64) << 32);
            w64(x, 8, id(p, 2) as u64);
            put(&raw const v, x.add(16));
            return (q, entry(x, 0, tag!(Statement::ExportDeclaration)));
        }
        if k == KwImport {
            return self.import_list(p, ctx);
        }
        self.declared_or_not(p, ctx, ctx & !(AWAIT_CTX | UNDECIDED))
    }
    #[inline(never)]
    unsafe fn import_list(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        if matches!(self.kind(p + 1), LParen | Dot) { self.unusual(p) } else { self.import(p, ctx) }
    }
    #[inline(never)]
    unsafe fn export_list(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        self.export(p, ctx)
    }
    /// A declaration, perhaps with `declare` in front of it. `inside` is the context behind that word and in declarations that only TypeScript has.
    #[inline(always)]
    unsafe fn declared_or_not(&mut self, p: usize, ctx: u32, inside: u32) -> (usize, u64) {
        let declared = self.is_declare(p);
        let (q, v) = self.plain_declaration(p + declared as usize, if declared { inside } else { ctx }, inside);
        if declared && !self.declared(v, p) {
            return self.unusual(p);
        }
        (q, v)
    }
    #[inline(always)]
    unsafe fn plain_declaration(&mut self, p: usize, ctx: u32, inside: u32) -> (usize, u64) {
        let next = self.kind(p + 1);
        match self.kind(p) {
            KwConst | KwVar if next != KwEnum => self.variables(p, ctx),
            KwLet if self.is(p + 1, IDENT) => self.variables(p, ctx),
            KwFunction => self.function(p, ctx),
            KwClass => self.class(p, p, 0, ctx),
            KwAbstract if next == KwClass && self.goes_on(p + 1) => self.class(p + 1, p, 1 << 8, inside),
            Semi => (p + 1, self.bare(t::S_EMPTY, p, p + 1, id(p, 2))),
            _ => {
                let (q, v) = self.ts_declaration(p, inside);
                if likely(q & NAMESPACE == 0) {
                    return (q, v);
                }
                if q == NO { self.unusual(p) } else { self.block(q & !NAMESPACE, v, inside) }
            }
        }
    }
    /// The statements of the declaration `v`, from the brace at `open` on. `Core::slot` is the node for them.
    unsafe fn block(&mut self, open: usize, v: u64, ctx: u32) -> (usize, u64) {
        // The statements in there would take what is wrong or unusual in front of them for their own.
        if self.full() || self.err != NO || self.unusual {
            return self.nothing(open);
        }
        let b = self.slot as *mut u8;
        w64(b, 0, self.from(open) as u64);
        w64(b, 8, id(open, 2) as u64);
        let base = self.top;
        let q = self.declarations(open + 1, ctx & !(AWAIT_CTX | YIELD_CTX | UNDECIDED));
        if self.kind(q) != RBrace || self.err != NO {
            return self.nothing(q);
        }
        let mut first = base;
        if self.kind(open + 1) == String {
            first = self.directives(base, self.top, b.add(16));
        } else {
            self.vector(b.add(16), std::ptr::null(), 0);
        }
        self.enums(first, b.add(40));
        self.top = base;
        let end = self.end(q);
        w32(b, 4, end);
        self.ended(v, end);
        (q + 1, v)
    }

    /// `const a: B, c: D;`
    #[inline(never)]
    unsafe fn variables(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let x = self.make(40, self.from(p), 0, id(p, 2), PREFIX[self.kind(p) as usize] as u32);
        let base = self.top;
        let mut q = p;
        loop {
            q += 1;
            let first = q;
            if !is_name(self.kind(q), ctx) {
                return self.unusual(q);
            }
            let name = self.word(q);
            q += 1;
            let d = self.aside(DECLARATOR);
            let (mut annotation, mut value) = (0, NONE_EXPRESSION as u64);
            if likely(self.kind(q) == Colon) {
                (q, annotation) = self.annotation(q, ctx);
            }
            if self.kind(q) == Eq {
                (q, value) = self.value(q + 1, ctx);
            }
            self.head(d, first, q, id(first, 3), 0);
            put_as(name, d.add(16), t::BIND);
            w64(d, 32, annotation);
            put(&raw const value, d.add(40));
            if likely(self.kind(q) != Comma) {
                break;
            }
        }
        self.nodes(base, DECLARATOR, x.add(16));
        q = self.terminated(q);
        w32(x, 4, self.end(q.wrapping_sub(1)));
        (q, entry(x, 0, t::S_VAR))
    }
    /// `function a<T>(b: C): D;`
    #[inline(never)]
    unsafe fn function(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let f = self.take(FUNCTION + PARAMETERS);
        let mut q = p + 1;
        w64(f, 32, 0);
        if likely(is_name(self.kind(q), ctx)) {
            self.leaf_to(f.add(16), q);
            q += 1;
        } else if self.nameless != p {
            return self.unusual(q);
        }
        w64(f, 0, self.from(p) as u64);
        w64(f, 8, id(p, 2) as u64);
        let q = self.signature_of(f, q, 0, FormalParameterKind::FormalParameter, ctx);
        w8(f, 88, FunctionType::TSDeclareFunction as u8);
        (q, entry(f, 0, t::S_FUNCTION))
    }
    /// Type parameters, parameters and return type of the function at `f`, which has no body.
    #[inline(always)]
    unsafe fn signature_of(&mut self, f: *mut u8, mut q: usize, types: u64, kind: FormalParameterKind, ctx: u32) -> usize {
        let params = f.add(FUNCTION);
        w64(f, 48, types);
        w64(f, 64, params as u64);
        w64(f, 72, 0);
        w64(f, 80, 0);
        w64(f, 88, 0);
        if self.kind(q) == Lt {
            q = self.type_parameters(f.add(48), q, ctx, CONST_ALLOWED);
        }
        if self.kind(q) != LParen {
            return self.fail(q);
        }
        if self.kind(q + 1) == RParen {
            self.plain_params(q, q + 1, kind as u32, params, self.bump);
            w64(f, 56, 0);
            q += 2;
        } else {
            q = self.parameters(params, q, kind as u32, ANY | RETURN_CTX | ctx & AMBIENT);
            w64(f, 56, self.this);
        }
        if self.kind(q) == Colon {
            q = self.return_type(f.add(72), q, ctx);
        }
        if unlikely(self.kind(q) == LBrace) {
            return self.unusual(q).0;
        }
        q = self.terminated(q);
        w32(f, 4, self.end(q.wrapping_sub(1)));
        q
    }

    /// `class A<T> extends B<C> { .. }` with `class` at `p`. The declaration starts with token `first`.
    #[inline(never)]
    unsafe fn class(&mut self, p: usize, first: usize, flags: u32, ctx: u32) -> (usize, u64) {
        let x = self.bump.sub(CLASS_SIZE);
        let open = self.class_from(p, self.from(first), Listed::default(), flags, ctx, true);
        if self.kind(open) != LBrace || self.err != NO {
            return self.nothing(open);
        }
        let b = self.make(40, self.from(open), 0, id(open, 2), 0);
        w64(x, 128, b as u64);
        let base = self.top;
        let mut q = open + 1;
        loop {
            let k = self.kind(q);
            if k == RBrace {
                break;
            }
            if k == Semi {
                q += 1;
                continue;
            }
            if k == Eof || self.err != NO {
                return self.nothing(q);
            }
            q = self.class_member(q, ctx | IN);
            if unlikely(self.err != NO) {
                // `Core::member` is still the one before.
                return self.nothing(q);
            }
            let mut m = self.member;
            match m.what {
                What::Done => {}
                What::Method => {
                    let f = m.function;
                    // The type parameters have been read.
                    let types = *f.add(48).cast::<u64>();
                    let flags = *f.add(88).cast::<u64>();
                    if flags >> 8 != 0 || m.inside != 0 {
                        return self.unusual(q);
                    }
                    q = self.signature_of(f, q, types, FormalParameterKind::UniqueFormalParameters, ctx);
                    w8(f, 88, FunctionType::TSEmptyBodyFunctionExpression as u8);
                    w32(node(m.value), 4, self.end(q.wrapping_sub(1)));
                    let kind = *node(m.value).add(13);
                    let setter = kind == MethodDefinitionKind::Set as u8;
                    if unlikely(setter || kind == MethodDefinitionKind::Get as u8) && self.err == NO && !self.accessor_fits(f, setter) {
                        return self.nothing(q);
                    }
                }
                What::Value => {
                    let x = node(m.value);
                    let v;
                    (q, v) = self.value(q + 1, ANY);
                    put(&raw const v, x.add(64));
                    q = self.terminated(q);
                    w32(x, 4, self.end(q.wrapping_sub(1)));
                    let tag = if m.value as u8 == t::FIELD { tag!(ClassElement::PropertyDefinition) } else { tag!(ClassElement::AccessorProperty) };
                    m.value = with_tag(m.value, tag);
                }
                What::Static => return self.unusual(q),
            }
            self.push(m.value);
        }
        self.enums(base, b.add(16));
        let end = self.end(q);
        w32(b, 4, end);
        w32(x, 4, end);
        (q + 1, entry(x, 0, t::S_CLASS))
    }

    /// `export default` in front of a declaration or a name.
    #[inline(never)]
    unsafe fn default_export(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let i = p + 2;
        let k = self.kind(i);
        if k == KwInterface {
            return self.ts_export_default(p, ctx);
        }
        let x = self.take(32);
        let abstract_ = k == KwAbstract && self.kind(i + 1) == KwClass;
        let (q, v) = if k == KwClass || abstract_ {
            let word = i + abstract_ as usize;
            self.nameless = word;
            let (q, v) = self.class(word, i, (abstract_ as u32) << 8, ctx);
            (q, entry(node(v), 0, tag!(ExportDefaultDeclarationKind::ClassDeclaration)))
        } else if k == KwFunction {
            self.nameless = i;
            let (q, v) = self.function(i, ctx);
            (q, entry(node(v), 0, tag!(ExportDefaultDeclarationKind::FunctionDeclaration)))
        } else {
            let (q, v) = self.value(i, ctx | IN);
            (self.terminated(q), v)
        };
        w64(x, 0, self.from(p) as u64 | (self.end(q.wrapping_sub(1)) as u64) << 32);
        w64(x, 8, id(p, 2) as u64);
        put(&raw const v, x.add(16));
        (q, entry(x, 0, tag!(Statement::ExportDefaultDeclaration)))
    }
}
