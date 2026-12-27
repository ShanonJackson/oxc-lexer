//! The declarations that only TypeScript has, and what it adds to classes, imports and exports: functions like those in rare.rs.
//!
//! A namespace is read in steps, since its body has statements. The function here reads what stands in front of the brace.
use crate::engine::*;
use crate::rare::{Listed, Member, Modifiers, What, with_tag};
use crate::types::{QUALIFIED, VARIANCE_ALLOWED, fresh};
use ast_common::kinds::*;
use ast_common::raw::NONE_EXPRESSION;
use ast_common::tag;
use oxc_ast::ast::*;
use oxc_syntax::keyword::is_reserved_keyword;

const ALIAS: u8 = tag!(Statement::TSTypeAliasDeclaration);
const INTERFACE: u8 = tag!(Statement::TSInterfaceDeclaration);
const ENUM: u8 = tag!(Statement::TSEnumDeclaration);
const EXTERNAL_MODULE: u8 = tag!(Statement::TSExternalModuleDeclaration);
const NAMESPACE_: u8 = tag!(Statement::TSNamespaceDeclaration);
const GLOBAL: u8 = tag!(Statement::TSGlobalDeclaration);
const IMPORT_EQUALS: u8 = tag!(Statement::TSImportEqualsDeclaration);
/// The body of a namespace that is another one.
const INNER: u8 = tag!(TSNamespaceDeclarationBody::TSNamespaceDeclaration);
const BLOCK: u8 = tag!(TSNamespaceDeclarationBody::TSModuleBlock);
/// How many bytes the body of a namespace, module or `global` has.
const MODULE_BLOCK: usize = 64;

const _: () = assert!(
    size_of::<TSModuleBlock>() == MODULE_BLOCK && size_of::<TSNamespaceDeclaration>() == 72 && size_of::<TSExternalModuleDeclaration>() == 88
        && size_of::<TSGlobalDeclaration>() == 96 && size_of::<TSEnumDeclaration>() == 88 && size_of::<TSEnumMember>() == 48
        && size_of::<TSInterfaceDeclaration>() == 96 && size_of::<TSTypeAliasDeclaration>() == 80 && size_of::<TSImportEqualsDeclaration>() == 64
        && size_of::<TSClassImplements>() == 40 && size_of::<TSInterfaceHeritage>() == 40 && size_of::<TSNamespaceExportDeclaration>() == 48
);

impl<const LEAVES: bool> Core<LEAVES> {
    // ------------------------------------------------------------------------------------------ statements

    /// A statement that starts with a word that only TypeScript knows: `NO` if that is just a name. With `NAMESPACE` the token is the brace of a body that
    /// comes next, whose node is `Core::slot`, and the declaration is the value there.
    #[inline(never)]
    pub(crate) unsafe fn ts_statement(&mut self, p: usize, ctx: u32) -> usize {
        if self.kind(p) == KwAbstract && self.kind(p + 1) == KwClass && self.goes_on(p + 1) {
            return self.class_statement(p, self.from(p), Listed::default(), ctx);
        }
        let (q, v) = self.ts_declaration(p, ctx);
        if q != NO {
            self.set(if q & NAMESPACE != 0 { q & !NAMESPACE } else { q.wrapping_sub(1) }, v);
        }
        q
    }
    /// The same without classes. The declaration is what comes with the token.
    #[inline(always)]
    pub(crate) unsafe fn ts_declaration(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let next = self.kind(p + 1);
        let named = self.is(p + 1, IDENT);
        match self.kind(p) {
            KwType if named && self.goes_on(p + 1) => self.alias(p, ctx),
            KwInterface if named && self.goes_on(p + 1) => self.interface(p, ctx),
            KwEnum => self.enumeration(p, ctx),
            KwConst if next == KwEnum => self.enumeration(p, ctx),
            KwNamespace if named && self.goes_on(p + 1) => self.namespace(p, TSNamespaceDeclarationKind::Namespace),
            KwModule if named && self.goes_on(p + 1) => self.namespace(p, TSNamespaceDeclarationKind::Module),
            KwModule if next == String && self.goes_on(p + 1) => self.external_module(p),
            KwGlobal if next == LBrace => {
                let x = self.make(96, self.from(p), 0, id(p, 2), 0);
                w64(x, 16, *self.spans.add(p));
                w64(x, 88, 0);
                (self.block_of(x.add(24), p + 1), entry(x, 0, GLOBAL))
            }
            _ => (NO, 0),
        }
    }
    /// Whether the `declare` at `p` says something about a declaration behind it.
    #[inline(always)]
    pub(crate) unsafe fn is_declare(&self, p: usize) -> bool {
        self.kind(p) == KwDeclare && self.is(p + 1, DECLARED) && self.goes_on(p + 1)
    }
    /// The statement `v` has a `declare` in front of it, at token `p`. Whether it is one that can have it: not the names `type`, `let` and so on.
    pub(crate) unsafe fn declared(&mut self, v: u64, p: usize) -> bool {
        let x = node(v);
        let flag = match v as u8 {
            t::S_VAR | ENUM => 13,
            t::S_FUNCTION => 91,
            t::S_CLASS => 138,
            ALIAS => 72,
            INTERFACE | GLOBAL => 88,
            EXTERNAL_MODULE => 80,
            NAMESPACE_ => 65,
            IMPORT_EQUALS => 0,
            _ => return false,
        };
        if flag != 0 {
            w8(x, flag, 1);
        }
        w32(x, 0, self.from(p));
        true
    }

    /// `type A<B> = C`
    unsafe fn alias(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let x = self.take(80);
        self.leaf_to(x.add(16), p + 1);
        w64(x, 48, 0);
        let mut q = p + 2;
        if self.kind(q) == Lt {
            q = self.type_parameters(x.add(48), q, ctx, VARIANCE_ALLOWED);
        }
        q = self.close(q, Eq);
        let v;
        (q, v) = if self.kind(q) == KwIntrinsic && self.kind(q + 1) != Dot {
            (q + 1, self.bare(tag!(TSType::TSIntrinsicKeyword), q, q + 1, id(q, 1)))
        } else {
            self.ty(q, ctx)
        };
        q = self.terminated(q);
        self.head(x, p, q, id(p, 2), 0);
        put(&raw const v, x.add(56));
        w64(x, 72, 0);
        (q, entry(x, 0, ALIAS))
    }

    /// `interface A<B> extends C { .. }` with a name behind the first word.
    pub(crate) unsafe fn interface(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let x = self.take(96);
        self.leaf_to(x.add(16), p + 1);
        w64(x, 48, 0);
        let mut q = p + 2;
        if self.kind(q) == Lt {
            q = self.type_parameters(x.add(48), q, ctx, VARIANCE_ALLOWED);
        }
        if self.kind(q) == KwExtends { q = self.heritage(x.add(56), q + 1, ctx) } else { self.vector(x.add(56), std::ptr::null(), 0) }
        let (q, body) = self.type_members(q, ctx);
        self.head(x, p, q, id(p, 2), 0);
        w64(x, 80, body as u64);
        w64(x, 88, 0);
        (q, entry(x, 0, INTERFACE))
    }
    /// `A, B<C>` behind `implements`, or behind `extends` in an interface, as a vector at `to`.
    pub(crate) unsafe fn heritage(&mut self, to: *mut u8, mut q: usize, ctx: u32) -> usize {
        let base = self.top;
        loop {
            let p = q;
            if !self.is(p, IDENT) {
                return self.fail(p);
            }
            let x = self.aside(5);
            let name;
            (q, name) = self.type_name(p);
            put(&raw const name, x.add(16));
            let mut arguments = 0;
            // Unlike in types they may begin a line.
            if self.kind(q) == Lt {
                (q, arguments) = self.type_arguments(q, ctx);
            }
            w64(x, 32, arguments);
            self.head(x, p, q, id(p, 3), 0);
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
        }
        self.nodes(base, 5, to);
        q
    }

    /// `enum A { a, "b" = 1 }`, `const enum ..`
    unsafe fn enumeration(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let constant = self.kind(p) == KwConst;
        let word = p + constant as usize;
        let (name, open) = (word + 1, word + 2);
        if !self.is(name, IDENT) {
            return self.nothing(name);
        }
        let x = self.take(88);
        self.leaf_to(x.add(16), name);
        let mut q = self.close(open, LBrace);
        let ctx = fresh(ctx) & !(AWAIT_CTX | YIELD_CTX | UNDECIDED);
        let base = self.top;
        while !matches!(self.kind(q), RBrace | Eof) {
            let first = q;
            let key = match self.kind(q) {
                LBracket => {
                    let tag = match self.kind(q + 1) {
                        String => tag!(TSEnumMemberName::ComputedString),
                        TemplateNoSub => tag!(TSEnumMemberName::ComputedTemplateString),
                        _ => return self.nothing(q + 1),
                    };
                    q = self.close(q + 2, RBracket);
                    with_tag(self.literal(first + 1), tag)
                }
                String => {
                    q += 1;
                    with_tag(self.literal(first), tag!(TSEnumMemberName::String))
                }
                _ if self.is(q, NAMED) => {
                    q += 1;
                    with_tag(self.word(first), tag!(TSEnumMemberName::Identifier))
                }
                _ => return self.nothing(q),
            };
            let y = self.aside(6);
            let mut value = NONE_EXPRESSION as u64;
            if self.kind(q) == Eq {
                (q, value) = self.value(q + 1, ctx);
            }
            self.head(y, first, q, id(first, 3), 0);
            put(&raw const key, y.add(16));
            put(&raw const value, y.add(32));
            if self.kind(q) != Comma {
                break;
            }
            q += 1;
        }
        self.nodes(base, 6, x.add(48 + 16));
        let q = self.close(q, RBrace);
        self.head(x.add(48), open.min(self.n), q, id(open, 2), 0);
        self.head(x, p, q, id(word, 2), constant as u32);
        (q, entry(x, 0, ENUM))
    }

    // ------------------------------------------------------------------------------------------ namespaces

    /// `namespace a.b {`; `namespace` and `module` mean the same. All nodes but their ends and the statements.
    unsafe fn namespace(&mut self, p: usize, kind: TSNamespaceDeclarationKind) -> (usize, u64) {
        let x = self.make(72, self.from(p), 0, id(p, 2), 0);
        self.leaf_to(x.add(16), p + 1);
        w64(x, 64, kind as u64);
        let mut last = x;
        let mut q = p + 2;
        while self.kind(q) == Dot {
            if !self.is(q + 1, NAMED) {
                return self.nothing(q + 1);
            }
            // The outer one belongs to the keyword, an inner one to its name.
            let y = self.make(72, self.from(q + 1), 0, id(q + 1, 2), 0);
            self.behind_dot(y.add(16), q + 1);
            w64(y, 64, kind as u64);
            put_as(entry(y, 0, 0), last.add(48), INNER);
            last = y;
            q += 2;
        }
        let b = self.take(MODULE_BLOCK);
        put_as(entry(b, 0, 0), last.add(48), BLOCK);
        (self.block_of(b, q), entry(x, 0, NAMESPACE_))
    }
    /// `module "a" {`, `module "a";`
    unsafe fn external_module(&mut self, p: usize) -> (usize, u64) {
        let x = self.make(88, self.from(p), 0, id(p, 2), 0);
        self.string(p + 1, x.add(16));
        w64(x, 64, 0);
        w64(x, 72, 0);
        w64(x, 80, 0);
        let mut q = p + 2;
        if self.kind(q) == KwWith && self.kind(q + 1) == LBrace {
            let with;
            (q, with) = self.attributes(q);
            w64(x, 64, with as u64);
        }
        let v = entry(x, 0, EXTERNAL_MODULE);
        if self.kind(q) == LBrace {
            let b = self.take(MODULE_BLOCK);
            w64(x, 72, b as u64);
            return (self.block_of(b, q), v);
        }
        let q = self.terminated(q);
        w32(x, 4, self.end(q.wrapping_sub(1)));
        (q, v)
    }
    /// Statements come next, from the brace at `open` on; `b` is the node of the body.
    unsafe fn block_of(&mut self, b: *mut u8, open: usize) -> usize {
        if self.kind(open) != LBrace {
            return self.fail(open);
        }
        self.slot = b as u64;
        open | NAMESPACE
    }
    /// The declaration `v` of a namespace or module ends at `end` of the text, and so do those in it.
    pub(crate) unsafe fn ended(&mut self, mut v: u64, end: u32) {
        loop {
            let x = node(v);
            w32(x, 4, end);
            if v as u8 != NAMESPACE_ || *x.add(48) != INNER {
                return;
            }
            v = entry(*x.add(56).cast::<*const u8>(), 0, NAMESPACE_);
        }
    }

    // ------------------------------------------------------------------------------------------ classes

    /// Whether `implements` at `p` is what it seems and not the name of the class.
    #[inline(always)]
    pub(crate) unsafe fn implements_ahead(&self, p: usize) -> bool {
        self.is(p + 1, IDENT)
    }
    /// `[a: B]: C;` with modifiers in front of it.
    pub(crate) unsafe fn class_index(&mut self, open: usize, start: u32, m: &Modifiers, ctx: u32) -> usize {
        let (q, x) = self.index_signature(open, ctx);
        // Like in an interface, unlike other members of a class
        let q = if self.kind(q) == Comma { q + 1 } else { self.terminated(q) };
        w64(x, 0, start as u64 | (self.end(q.wrapping_sub(1)) as u64) << 32);
        w8(x, 12, m.is_readonly as u8);
        w8(x, 13, m.is_static as u8);
        self.member = Member { what: What::Done, value: entry(x, 0, tag!(ClassElement::TSIndexSignature)), ..Member::default() };
        q
    }
    /// Whether the accessor with the function at `f` has the parameters that it needs: a getter none, a setter one, neither optional nor with a modifier.
    pub(crate) unsafe fn accessor_fits(&self, f: *mut u8, setter: bool) -> bool {
        let params = *f.add(64).cast::<*mut u8>();
        let (first, n) = (*params.add(16).cast::<*mut u8>(), *params.add(24).cast::<u32>());
        n == setter as u32 && *params.add(40).cast::<u64>() == 0 && (!setter || *first.add(12).cast::<u32>() == (NO_ACCESS as u32) << 8)
    }

    // ------------------------------------------------------------------------------------------ imports and exports

    /// Whether token `i` is a word that is never a name.
    unsafe fn is_reserved_word(&self, i: usize) -> bool {
        let text = std::str::from_utf8_unchecked(self.text(i));
        let sometimes = ["let", "static", "implements", "interface", "package", "private", "protected", "public", "await", "yield"];
        is_reserved_keyword(text) && !sometimes.contains(&text)
    }
    /// `import a = b.c;`, `import a = require("b");` with the name at `name`.
    pub(crate) unsafe fn import_equals(&mut self, p: usize, name: usize) -> (usize, u64) {
        let kind = if name == p + 1 { ImportOrExportKind::Value } else { ImportOrExportKind::Type };
        let x = self.make(64, self.from(p), 0, id(p, 2), kind as u32);
        self.leaf_to(x.add(16), name);
        let first = name + 2;
        if !self.is(first, IDENT) {
            return self.nothing(first);
        }
        let (mut q, reference);
        if self.kind(first) == KwRequire && self.kind(first + 1) == LParen {
            if self.kind(first + 2) != String || self.kind(first + 3) != RParen {
                return self.nothing(first + 2);
            }
            q = first + 4;
            let y = self.between(64, first, q, id(first, 2), 0);
            self.string(first + 2, y.add(16));
            reference = entry(y, 0, tag!(TSModuleReference::ExternalModuleReference));
        } else {
            q = first + 1;
            while self.kind(q) == Dot {
                // Keywords cannot stand here, unlike elsewhere. The lexer takes them for names behind a dot.
                if self.is_reserved_word(q + 1) {
                    return self.nothing(q + 1);
                }
                q += 2;
            }
            let v;
            (q, v) = self.type_name(first);
            reference = with_tag(v, if v as u8 == QUALIFIED { tag!(TSModuleReference::QualifiedName) } else { tag!(TSModuleReference::IdentifierReference) });
        }
        put(&raw const reference, x.add(48));
        q = self.terminated(q);
        w32(x, 4, self.end(q.wrapping_sub(1)));
        (q, entry(x, 0, IMPORT_EQUALS))
    }
    /// `export` at `p` with something behind it, at `q`, that only TypeScript can have there and that is no declaration with a word of its own.
    pub(crate) unsafe fn ts_export(&mut self, p: usize, q: usize, ctx: u32) -> (usize, u64) {
        match self.kind(q) {
            Eq => {
                let (e, v) = self.value(q + 1, fresh(ctx));
                let e = self.terminated(e);
                (e, self.wrap(tag!(Statement::TSExportAssignment), p, e, id(p, 2), 0, v))
            }
            KwAs if self.kind(q + 1) == KwNamespace && self.is(q + 2, IDENT) => {
                let e = self.terminated(q + 3);
                let x = self.between(48, p, e, id(p, 2), 0);
                self.leaf_to(x.add(16), q + 2);
                (e, entry(x, 0, tag!(Statement::TSNamespaceExportDeclaration)))
            }
            KwImport => {
                let (e, v) = self.import(q, ctx);
                if self.err != NO || v as u8 != IMPORT_EQUALS {
                    return self.nothing(q);
                }
                (e, self.wrap(tag!(Statement::ExportDeclaration), p, e, id(p, 2), 0, v))
            }
            _ => self.nothing(q),
        }
    }
    /// `export default interface A {}`
    pub(crate) unsafe fn ts_export_default(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        // Even if a line ends in front of the name
        if !self.is(p + 3, IDENT) {
            return self.nothing(p + 3);
        }
        let (q, v) = self.interface(p + 2, ctx);
        let v = with_tag(v, tag!(ExportDefaultDeclarationKind::TSInterfaceDeclaration));
        (q, self.wrap(tag!(Statement::ExportDefaultDeclaration), p, q, id(p, 2), 0, v))
    }
}
