//! `import` and `export`. There are few of them in a file, so that their nodes are made with the typed constructors, except for the names in braces.
use crate::nodes::*;
use crate::parser::*;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::Val;
use ast_common::tag;
use oxc_allocator::{Box as ABox, Vec as AVec};
use oxc_ast::ast::*;
use oxc_span::Span;
use std::mem::MaybeUninit;

/// How many words an `ExportSpecifier` has.
const SPECIFIER: usize = 16;
/// The number of a variant of `ModuleExportName`, in which there are the nodes themselves, 8 bytes behind the start, and not pointers to them.
macro_rules! name_tag {
    ($variant:ident, $words:literal) => {
        const {
            assert!(size_of::<ModuleExportName>() == 8 + 48);
            // SAFETY: nobody looks at the node, and all of its fields may be ones.
            let x = ModuleExportName::$variant(unsafe { std::mem::transmute::<[u64; $words], _>([1; $words]) });
            // SAFETY: the first byte is the number of the variant.
            unsafe { *(&raw const x).cast::<u8>() }
        }
    };
}
const JUST_NAME: u8 = name_tag!(IdentifierName, 4);
const VARIABLE: u8 = name_tag!(IdentifierReference, 4);
const STRING_NAME: u8 = name_tag!(StringLiteral, 6);

/// `type` in front of a name, or not.
fn kind_of(only_type: bool) -> ImportOrExportKind {
    if only_type { ImportOrExportKind::Type } else { ImportOrExportKind::Value }
}

impl<'a> Parser<'a, '_> {
    /// Whether a module can export a thing under the name at `p`: any word or a string.
    #[inline(always)]
    unsafe fn is_module_name(&self, p: usize) -> bool {
        self.is(p, NAMEISH) || self.k(p) == String
    }
    /// Such a name as a `ModuleExportName` at `to`.
    #[inline(always)]
    unsafe fn module_name(&mut self, to: *mut u8, p: usize) {
        if self.k(p) == String {
            *to = STRING_NAME;
            copy(self.string(p).node(), to.add(8), 6);
        } else {
            *to = JUST_NAME;
            self.name_at(to.add(8), p, 0);
        }
    }
    /// The name at `p` as an `IdentifierName`, a `BindingIdentifier` or an `IdentifierReference`, which have the same layout.
    pub(crate) unsafe fn name_as<T>(&mut self, p: usize, which: u32) -> T {
        const { assert!(size_of::<T>() == 32) };
        let mut node = [0u64; 4];
        self.name_at(node.as_mut_ptr().cast(), p, which);
        node.as_ptr().cast::<T>().read()
    }
    /// A node that a typed constructor has made, for a field of one that is made in the same way.
    pub(crate) unsafe fn boxed_node<T>(&mut self, x: T) -> ABox<'a, T> {
        let v = self.put(0, x);
        self.boxed(v)
    }

    /// Notes that something makes the source a module, unless it belongs to a namespace.
    pub(crate) fn is_module(&mut self, ctx: u32) {
        if ctx & UNDECIDED != 0 {
            self.found |= MODULE;
        }
    }

    /// `import ..` as a statement.
    pub unsafe fn import(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let mut kind = ImportOrExportKind::Value;
        if self.ts {
            let next = self.k(q + 1);
            if self.k(q) == KwType && (matches!(next, LBrace | Star) || self.is(q + 1, IDENTISH) && (next != KwFrom || matches!(self.k(q + 2), KwFrom | Eq))) {
                kind = ImportOrExportKind::Type;
                q += 1;
            }
            if self.is(q, IDENTISH) && self.k(q + 1) == Eq {
                if self.k(q + 2) == KwRequire && self.k(q + 3) == LParen {
                    self.is_module(ctx);
                }
                return self.import_equals(p, q, kind);
            }
        }
        self.is_module(ctx);
        // `import source a from "m"`, `import defer * as a from "m"`; not behind `type`
        let mut phase = None;
        let star = self.k(q + 1) == Star;
        if q == p + 1
            && (star || self.is_name(q + 1, ctx))
            && self.is_word(q, if star { "defer" } else { "source" })
            && (self.k(q + 1) != KwFrom || self.k(q + 2) == KwFrom)
        {
            phase = Some(if star { ImportPhase::Defer } else { ImportPhase::Source });
            q += 1;
            if !star && self.k(q + 1) != KwFrom {
                return self.refuse(q + 1);
            }
        }
        let mut specifiers = None;
        if self.k(q) != String {
            let base = self.top;
            // Whether `*` or `{` comes next: at the start or behind the comma after the default import.
            let mut more = true;
            if self.is_name(q, ctx) && !(self.k(q) == KwFrom && self.k(q + 1) == String) {
                let local = self.name_as(q, 0);
                let x = ImportDefaultSpecifier::new(self.span(q, q + 1), local, &self.with(id(q, 2)));
                let v = self.put(tag!(ImportDeclarationSpecifier::ImportDefaultSpecifier), x);
                self.push(v);
                q += 1;
                more = self.k(q) == Comma;
                q += more as usize;
                if more && kind == ImportOrExportKind::Type {
                    // `import type a, { b } from "m"`
                    return self.refuse(q);
                }
            }
            if more {
                match self.k(q) {
                    Star => {
                        if self.k(q + 1) != KwAs || !self.is_name(q + 2, ctx) {
                            return self.refuse(q + 1);
                        }
                        let local = self.name_as(q + 2, 0);
                        let x = ImportNamespaceSpecifier::new(self.span(q, q + 3), local, &self.with(id(q, 2)));
                        let v = self.put(tag!(ImportDeclarationSpecifier::ImportNamespaceSpecifier), x);
                        self.push(v);
                        q += 3;
                    }
                    LBrace => q = self.import_specifiers(q, ctx),
                    _ => return self.refuse(q),
                }
            }
            q = self.expect(q, KwFrom);
            specifiers = Some(self.vec(base));
        }
        if self.k(q) != String {
            return self.refuse(q);
        }
        let source = self.string_literal(q);
        let (attributes, q) = self.attributes(q + 1);
        let q = self.semicolon(q);
        let x = ImportDeclaration::new(self.span(p, q), specifiers, source, phase, attributes, kind, &self.with(id(p, 2)));
        (self.put(tag!(Statement::ImportDeclaration), x), q)
    }

    /// Whether `type` at `p` in a list of names marks what follows it.
    unsafe fn is_type_only(&self, p: usize) -> bool {
        if self.k(p) != KwType {
            return false;
        }
        match self.k(p + 1) {
            Comma | RBrace => false,
            KwAs => {
                let k = self.k(p + 2);
                if k == KwAs { !matches!(self.k(p + 3), Comma | RBrace) } else { matches!(k, Comma | RBrace) }
            }
            _ => true,
        }
    }
    /// Pushes what `{ a, b as c }` imports. Returns the token behind it.
    unsafe fn import_specifiers(&mut self, open: usize, ctx: u32) -> usize {
        let mut q = open + 1;
        while self.k(q) != RBrace {
            let p = q;
            let only_type = self.is_type_only(q);
            q += only_type as usize;
            if !self.is_module_name(q) {
                return self.fail(q);
            }
            // What an import makes known is a name.
            let renamed = self.k(q + 1) == KwAs && !matches!(self.k(q + 2), Comma | RBrace);
            let local = q + 2 * renamed as usize;
            if !self.is_name(local, ctx) {
                return self.fail(local);
            }
            let node = self.node(104, p, local + 1, id(p, 2), kind_of(only_type) as u32);
            self.module_name(node.add(16), q);
            if renamed {
                self.name_at(node.add(72), local, 0);
            } else {
                copy(node.add(24), node.add(72), 4);
                *node.add(72 + 8).cast::<u32>() = id(q, 1);
            }
            self.push(Val::new(tag!(ImportDeclarationSpecifier::ImportSpecifier), node));
            q = local + 1;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        self.expect(q, RBrace)
    }

    /// `with { type: "json" }` behind the name of a module.
    pub(crate) unsafe fn attributes(&mut self, p: usize) -> (Option<ABox<'a, WithClause<'a>>>, usize) {
        let keyword = match self.k(p) {
            KwWith => WithClauseKeyword::With,
            Ident if self.is_word(p, "assert") && !self.nl(p) => WithClauseKeyword::Assert,
            _ => return (None, p),
        };
        let open = p + 1;
        if self.k(open) != LBrace {
            return (None, p);
        }
        let mut entries = AVec::new_in(&self.input.allocator);
        let mut q = open + 1;
        while self.k(q) != RBrace {
            if !self.is_module_name(q) || self.k(q + 1) != Colon || self.k(q + 2) != String {
                q = self.fail(q);
                break;
            }
            let key = if self.k(q) == String {
                ImportAttributeKey::StringLiteral(self.string_literal(q))
            } else {
                ImportAttributeKey::Identifier(self.name_as(q, 0))
            };
            let value = self.string_literal(q + 2);
            entries.push(ImportAttribute::new(self.span(q, q + 3), key, value, &self.with(id(q + 1, 2))));
            q += 3;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RBrace);
        let x = WithClause::new(self.span_to(open, q), keyword, entries, &self.with(id(open, 2)));
        (Some(self.boxed_node(x)), q)
    }
    /// The span of a node that may be nonsense, because of an error between `p` and `q`.
    pub(crate) unsafe fn span_to(&self, p: usize, q: usize) -> Span {
        if p < q { self.span(p, q) } else { Span::new(0, 0) }
    }

    /// `export ..` as a statement.
    #[inline(never)]
    pub unsafe fn export(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        if ctx & (OUTER | ALONE) != OUTER {
            return self.refuse(p);
        }
        self.is_module(ctx);
        let (v, q) = self.exported(p, ctx);
        if self.is_marked(p) || self.is_marked(p + 1) {
            // Behind `default` or in front of what is exported they have been found already.
            self.apply_to_statement(p, v);
            self.apply_to_statement(p + 1, v);
        }
        (v, q)
    }
    unsafe fn exported(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let mut q = p + 1;
        let mut kind = ImportOrExportKind::Value;
        if self.ts && self.k(q) == KwType && matches!(self.k(q + 1), LBrace | Star) {
            kind = ImportOrExportKind::Type;
            q += 1;
        }
        let (v, e) = match self.k(q) {
            KwDefault => {
                let (v, e) = self.exported_default(q + 1, ctx);
                return (self.one(EXPORT_DEFAULT, p, e, id(p, 2), 0, v), e);
            }
            LBrace => return self.export_list(p, q, kind, ctx),
            Star => return self.export_all(p, q, kind),
            KwVar | KwConst | KwFunction => self.statement(q, ctx),
            KwClass | At => {
                let (node, e) = self.exported_class(q, false, ctx);
                (Val::new(CLASS_DECLARATION, node), e)
            }
            // Declarations only, not the variables `let` and `async`.
            KwLet if self.is(q + 1, IDENTISH) || matches!(self.k(q + 1), LBracket | LBrace) => self.statement(q, ctx),
            KwAsync if self.k(q + 1) == KwFunction && !self.nl(q + 1) => self.statement(q, ctx),
            _ if !self.ts => return self.refuse(q),
            Eq => {
                let (v, e) = self.binary(q + 1, fresh(ctx));
                let e = self.semicolon(e);
                return (self.one(tag!(Statement::TSExportAssignment), p, e, id(p, 2), 0, v), e);
            }
            KwAs if self.k(q + 1) == KwNamespace => {
                if !self.is(q + 2, IDENTISH) {
                    return self.refuse(q + 2);
                }
                let name = self.name_as(q + 2, 0);
                let e = self.semicolon(q + 3);
                let x = TSNamespaceExportDeclaration::new(self.span(p, e), name, &self.with(id(p, 2)));
                return (self.put(tag!(Statement::TSNamespaceExportDeclaration), x), e);
            }
            KwImport => {
                let (v, e) = self.import(q, ctx);
                if v.tag() != IMPORT_EQUALS {
                    return self.refuse(q);
                }
                (v, e)
            }
            KwEnum => self.enumeration(q, ctx),
            KwAbstract..=KwUnknown => {
                let (v, e) = self.typescript_statement(q, ctx);
                if e == 0 {
                    return self.refuse(q);
                }
                (v, e)
            }
            _ => return self.refuse(q),
        };
        (self.one(EXPORT_DECLARATION, p, e, id(p, 2), 0, v), e)
    }
    /// What stands behind `export default`: an `ExportDefaultDeclarationKind`.
    unsafe fn exported_default(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let function = match self.k(p) {
            KwFunction => self.function_declaration(p, p, 0, ctx, true),
            KwAsync if self.k(p + 1) == KwFunction && !self.nl(p + 1) => self.function_declaration(p, p + 1, AWAIT, ctx, true),
            KwAbstract if self.k(p + 1) != KwClass || self.nl(p + 1) => (Val(0), 0),
            KwClass | At | KwAbstract => {
                let (node, q) = self.exported_class(p, true, ctx);
                return (Val::new(tag!(ExportDefaultDeclarationKind::ClassDeclaration), node), q);
            }
            // Even if a line ends behind it.
            KwInterface => {
                if !self.is(p + 1, IDENTISH) {
                    return self.refuse(p + 1);
                }
                let (v, q) = self.interface(p, ctx);
                return (v.with_tag(tag!(ExportDefaultDeclarationKind::TSInterfaceDeclaration)), q);
            }
            _ => (Val(0), 0),
        };
        if function.1 != 0 {
            return (function.0.with_tag(tag!(ExportDefaultDeclarationKind::FunctionDeclaration)), function.1);
        }
        let (v, q) = self.binary(p, fresh(ctx));
        (v, self.semicolon(q))
    }

    /// `export { a, b as c } from "m"`
    unsafe fn export_list(&mut self, p: usize, open: usize, kind: ImportOrExportKind, ctx: u32) -> (Val, usize) {
        let base = self.top;
        let mut q = open + 1;
        // The first name that cannot be one of this module.
        let mut foreign = 0;
        while self.k(q) != RBrace {
            let first = q;
            let only_type = self.is_type_only(q);
            q += only_type as usize;
            let renamed = self.k(q + 1) == KwAs && !matches!(self.k(q + 2), Comma | RBrace);
            let last = q + 2 * renamed as usize;
            if !self.is_module_name(q) || !self.is_module_name(last) {
                return self.refuse(q);
            }
            if foreign == 0 && !self.is_name(q, ctx) {
                foreign = q;
            }
            let node = self.top.cast::<u8>();
            self.top = self.top.add(SPECIFIER);
            self.head(node, first, last + 1, id(first, 2), kind_of(only_type) as u32);
            self.module_name(node.add(16), q);
            if renamed {
                self.module_name(node.add(72), last);
            } else {
                copy(node.add(16), node.add(72), 7);
                *node.add(80 + 8).cast::<u32>() = id(q, 1);
            }
            q = last + 1;
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RBrace);
        let mut specifiers = MaybeUninit::<AVec<ExportSpecifier>>::uninit();
        self.structs::<SPECIFIER>(base, specifiers.as_mut_ptr().cast());
        let mut specifiers = specifiers.assume_init();
        if self.k(q) == KwFrom {
            if self.k(q + 1) != String {
                return self.refuse(q + 1);
            }
            let source = self.string_literal(q + 1);
            let (attributes, q) = self.attributes(q + 2);
            let q = self.semicolon(q);
            let x = ExportFromDeclaration::new(self.span(p, q), specifiers, source, kind, attributes, &self.with(id(p, 2)));
            return (self.put(tag!(Statement::ExportFromDeclaration), x), q);
        }
        if foreign != 0 {
            return self.refuse(foreign);
        }
        // Without `from` the first names are variables of this module.
        for specifier in &mut specifiers {
            // The two look the same but for their number. A string cannot be here, since `foreign` is 0.
            *(&raw mut specifier.local).cast::<u8>() = VARIABLE;
        }
        let q = self.semicolon(q);
        let x = ExportNamedDeclaration::new(self.span(p, q), specifiers, kind, &self.with(id(p, 2)));
        (self.put(tag!(Statement::ExportNamedDeclaration), x), q)
    }
    /// `export * as a from "m"` with the star at `star`.
    unsafe fn export_all(&mut self, p: usize, star: usize, kind: ImportOrExportKind) -> (Val, usize) {
        let mut q = star + 1;
        let mut exported = None;
        if self.k(q) == KwAs {
            if !self.is_module_name(q + 1) {
                return self.refuse(q + 1);
            }
            let mut name = MaybeUninit::<ModuleExportName>::uninit();
            self.module_name(name.as_mut_ptr().cast(), q + 1);
            exported = Some(name.assume_init());
            q += 2;
        }
        let q = self.expect(q, KwFrom);
        if self.k(q) != String {
            return self.refuse(q);
        }
        let source = self.string_literal(q);
        let (attributes, q) = self.attributes(q + 1);
        let q = self.semicolon(q);
        let x = ExportAllDeclaration::new(self.span(p, q), exported, source, attributes, kind, &self.with(id(p, 2)));
        (self.put(tag!(Statement::ExportAllDeclaration), x), q)
    }
}
