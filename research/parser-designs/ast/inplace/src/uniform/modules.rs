//! `import` and `export` with braces, stars and strings. One handler reads all of their tokens and uses the constructors of `oxc_ast`: they are rare.
use super::builder::*;
use super::lanes::IGNORED;
use crate::nodes::*;
use ast_common::build::WithId;
use ast_common::kinds as k;
use ast_common::leaves::id;
use ast_common::raw::Val;
use ast_common::tag;
use joined::roles::*;
use oxc_allocator::{Box, Vec as AVec};
use oxc_ast::ast::*;
use oxc_span::Span;

impl<'a> Builder<'a, '_, '_> {
    fn with(&self, id: u32) -> WithId<'a> {
        WithId { allocator: self.input.allocator, id }
    }
    unsafe fn span(&self, first: usize, last: usize) -> Span {
        Span::new(self.from(first), self.to(last))
    }
    unsafe fn name_at(&mut self, t: usize) -> oxc_str::Ident<'a> {
        let v = *self.val.add(t);
        let node = if v.tag() == expression::NAME { v.node() } else { self.word(t) };
        (*node.cast::<IdentifierName<'a>>()).name
    }
    unsafe fn string_at(&self, t: usize, which: u32) -> StringLiteral<'a> {
        let node = &*(*self.val.add(t)).node().cast::<StringLiteral<'a>>();
        StringLiteral::new(node.span, node.value, node.raw, &self.with(id(t, which)))
    }
    unsafe fn bound_at(&mut self, t: usize) -> BindingIdentifier<'a> {
        let name = self.name_at(t);
        BindingIdentifier::new(self.span(t, t), name, &self.with(id(t, 0)))
    }
    unsafe fn module_name(&mut self, t: usize, reference: bool, which: u32) -> ModuleExportName<'a> {
        if *self.kinds.add(t) == k::String {
            return ModuleExportName::StringLiteral(self.string_at(t, which));
        }
        let (span, name, with) = (self.span(t, t), self.name_at(t), self.with(id(t, which)));
        if reference {
            ModuleExportName::IdentifierReference(IdentifierReference::new(span, name, &with))
        } else {
            ModuleExportName::IdentifierName(IdentifierName::new(span, name, &with))
        }
    }

    /// Keeps the loops and the other handlers away from what stands in the braces at `open`. Returns the closer.
    unsafe fn braces(&mut self, open: usize) -> usize {
        let c = self.closer(open);
        self.leaves_until(c);
        c
    }
    /// The same when all roles have been read.
    unsafe fn done(&mut self, open: usize, c: usize) {
        for t in open + 1..c {
            *self.role.add(t) = IGNORED;
        }
    }
    pub unsafe fn import(&mut self, t: usize) {
        let mut j = t + 1;
        let mut list = AVec::new_in(&self.input.allocator);
        let mut any = false;
        loop {
            match *self.role.add(j) {
                BIND => {
                    let local = self.bound_at(j);
                    let x = ImportDefaultSpecifier::boxed(self.span(j, j), local, &self.with(id(j, 3)));
                    list.push(ImportDeclarationSpecifier::ImportDefaultSpecifier(x));
                    j += 1;
                }
                STAR => {
                    let local = self.bound_at(j + 2);
                    let x = ImportNamespaceSpecifier::boxed(self.span(j, j + 2), local, &self.with(id(j, 2)));
                    list.push(ImportDeclarationSpecifier::ImportNamespaceSpecifier(x));
                    j += 3;
                }
                IMPORT_SPECS => {
                    let first = j;
                    let c = self.braces(j);
                    j += 1;
                    while j < c {
                        let last = j + 2 * self.is(j, IMPORTED) as usize;
                        let imported = self.module_name(j, false, (last == j) as u32);
                        let local = self.bound_at(last);
                        let x = ImportSpecifier::boxed(self.span(j, last), imported, local, ImportOrExportKind::Value, &self.with(id(j, 2)));
                        list.push(ImportDeclarationSpecifier::ImportSpecifier(x));
                        j = last + 1 + self.is(last + 1, SEP) as usize;
                    }
                    self.done(first, c);
                    j = c + 1;
                }
                SEP => {
                    *self.role.add(j) = IGNORED;
                    j += 1;
                }
                FROM => j += 1,
                _ => break,
            }
            any = true;
        }
        let (source, with, e) = self.source(j);
        let span = Span::new(self.from(t), self.statement_end(e));
        let x = ImportDeclaration::boxed(span, any.then_some(list), source, None, with, ImportOrExportKind::Value, &self.with(id(t, 2)));
        self.module_item(t, tag!(Statement::ImportDeclaration), x);
    }
    unsafe fn module_item<T>(&mut self, t: usize, tag: u8, x: Box<'a, T>) {
        let node = std::mem::transmute::<Box<'a, T>, *mut u8>(x);
        self.put(t, Val::new(tag, node));
    }
    /// `"a"`, `"a" with { b: "c" }`, and the token behind it.
    unsafe fn source(&mut self, t: usize) -> (StringLiteral<'a>, Option<Box<'a, WithClause<'a>>>, usize) {
        self.leaves_until(t + 1);
        let source = self.string_at(t, 0);
        if !self.is(t + 1, WITH) {
            return (source, None, t + 1);
        }
        let open = t + 2;
        let c = self.braces(open);
        let mut list = AVec::new_in(&self.input.allocator);
        let mut j = open + 1;
        while j < c {
            let key = if *self.kinds.add(j) == k::String {
                ImportAttributeKey::StringLiteral(self.string_at(j, 0))
            } else {
                let name = self.name_at(j);
                ImportAttributeKey::Identifier(IdentifierName::new(self.span(j, j), name, &self.with(id(j, 0))))
            };
            let value = self.string_at(j + 2, 0);
            list.push(ImportAttribute::new(self.span(j, j + 2), key, value, &self.with(id(j + 1, 2))));
            j += 3 + self.is(j + 3, SEP) as usize;
        }
        self.done(open, c);
        *self.role.add(t + 1) = IGNORED;
        let with = WithClause::boxed(self.span(open, c), WithClauseKeyword::With, list, &self.with(id(open, 2)));
        (source, Some(with), c + 1)
    }

    /// `export { a, b as c }`, with or without `from`
    pub unsafe fn export_list(&mut self, t: usize) {
        let open = t + 1;
        let c = self.braces(open);
        let from = self.is(c + 1, FROM);
        let mut list = AVec::new_in(&self.input.allocator);
        let mut j = open + 1;
        while j < c {
            let last = j + 2 * self.is(j + 1, AS) as usize;
            let local = self.module_name(j, !from, 0);
            let exported = self.module_name(last, false, (last == j) as u32);
            list.push(ExportSpecifier::new(self.span(j, last), local, exported, ImportOrExportKind::Value, &self.with(id(j, 2))));
            j = last + 1 + self.is(last + 1, SEP) as usize;
        }
        self.done(open, c);
        let with = self.with(id(t, 2));
        if from {
            let (source, attributes, e) = self.source(c + 2);
            let span = Span::new(self.from(t), self.statement_end(e));
            let x = ExportFromDeclaration::boxed(span, list, source, ImportOrExportKind::Value, attributes, &with);
            self.module_item(t, tag!(Statement::ExportFromDeclaration), x);
        } else {
            let span = Span::new(self.from(t), self.statement_end(c + 1));
            let x = ExportNamedDeclaration::boxed(span, list, ImportOrExportKind::Value, &with);
            self.module_item(t, tag!(Statement::ExportNamedDeclaration), x);
        }
    }
    /// `export * from "a"`, `export * as b from "a"`
    pub unsafe fn export_all(&mut self, t: usize) {
        let named = self.is(t + 2, AS);
        let exported = if named { Some(self.module_name(t + 3, false, 0)) } else { None };
        let (source, attributes, e) = self.source(t + 3 + 2 * named as usize);
        let span = Span::new(self.from(t), self.statement_end(e));
        let x = ExportAllDeclaration::boxed(span, exported, source, attributes, ImportOrExportKind::Value, &self.with(id(t, 2)));
        self.module_item(t, tag!(Statement::ExportAllDeclaration), x);
    }
}

