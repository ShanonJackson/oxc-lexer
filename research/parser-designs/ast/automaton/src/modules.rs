//! `import` and `export`. There are few of them in a file, so that the lists of names are not read by steps but by plain functions, with the typed constructors
//! of `oxc_ast`. The events in them are left out.
use crate::events::*;
use crate::machine::*;
use crate::nodes::*;
use crate::tables::VALUE;
use ast_common::build::WithId;
use ast_common::kinds::{KwImport, String};
use ast_common::raw::{Val, node_id};
use ast_common::tag;
use lanes::roles::*;
use oxc_allocator::{Box as ABox, Vec as AVec};
use oxc_ast::ast::*;
use oxc_span::Span;
use oxc_str::Ident as Name;
use std::mem::transmute;

type S = Span;
type A = &'static oxc_allocator::Allocator;

unsafe fn with(z: &St, id: u32) -> WithId<'static> {
    WithId { allocator: rest!(z).input.allocator, id }
}
unsafe fn arena(z: &St) -> A {
    rest!(z).input.allocator
}
/// From the start of token `from` to the end of the token in front of `to`
unsafe fn span(z: &St, from: usize, to: usize) -> S {
    Span::new(start_of!(z, from), end_of!(z, to - 1))
}

/// Gives the reserved word at token `j` the node of a name.
#[cold]
#[inline(never)]
pub unsafe fn name_of_word(z: &mut St, j: usize) {
    let s = rest!(z).input.spans[j];
    let name = IdentifierName::boxed(s, Name::from(rest!(z).text(s.start, s.end)), &with(z, id(j, 0)));
    val!(z, j) = Val::new(IDENTIFIER, transmute::<ABox<IdentifierName>, *const u8>(name));
}
/// The name at token `j` as `IdentifierName`, `BindingIdentifier` or `IdentifierReference`, which have the same shape. `which` is 1 for the second node of the
/// same token. The leaf pass has not necessarily been there yet.
unsafe fn name<T>(z: &mut St, j: usize, which: u32) -> T {
    const { assert!(size_of::<T>() == 32) };
    skip_to(z, j);
    if val!(z, j).tag() != IDENTIFIER {
        name_of_word(z, j);
    }
    let mut node = val!(z, j).node().cast::<[u64; 4]>().read();
    node[1] = node[1] & !0xFFFF_FFFF | id(j, which) as u64;
    node.as_ptr().cast::<T>().read()
}
unsafe fn string(z: &mut St, j: usize, which: u32) -> StringLiteral<'static> {
    skip_to(z, j);
    let mut s = val!(z, j).node().cast::<StringLiteral>().read();
    s.node_id = node_id(id(j, which));
    s
}
unsafe fn module_name(z: &mut St, j: usize, which: u32) -> ModuleExportName<'static> {
    if kind!(z, j) == String { ModuleExportName::StringLiteral(string(z, j, which)) } else { ModuleExportName::IdentifierName(name(z, j, which)) }
}

/// A statement of variant `$tag` from the first token up to `$end`, or up to the `;` there.
macro_rules! done { ($z:ident, $tag:expr, $node:expr, $end:expr) => {{
    let node = ABox::new_in($node, &arena($z));
    finish($z, $tag, transmute::<ABox<_>, *const u8>(node), $end);
}}; }
/// Puts the statement into the list and goes on with token `end`.
unsafe fn finish(z: &mut St, tag: u8, node: *const u8, end: usize) {
    put_new(frame!(z).slot, tag, node);
    skip_to(z, end);
    // A name or string in front of the next statement is no expression.
    val!(z, end - 1) = cx!(z).nothing;
    // The place for the node of this statement serves for the next one.
    frame!(z).slot = z.top;
    z.top = z.top.add(16);
    set8(frame!(z).stmt, *z.spans.add(end));
}
/// The token behind a `;` at `j`, if there is one
unsafe fn semicolon(z: &St, j: usize) -> usize {
    j + (role!(z, j) == SEMI) as usize
}

/// `with { type: "json" }` at token `j`, and the token behind it
unsafe fn attributes(z: &mut St, j: usize) -> (Option<ABox<'static, WithClause<'static>>>, usize) {
    let open = j + 1;
    if role!(z, j) != WITH || role!(z, open) != ATTRS {
        return (None, j);
    }
    let mut entries = AVec::new_in(&arena(z));
    let mut j = open + 1;
    while role!(z, j) != CLOSE {
        let key = if kind!(z, j) == String { ImportAttributeKey::StringLiteral(string(z, j, 0)) } else { ImportAttributeKey::Identifier(name(z, j, 0)) };
        let value = string(z, j + 2, 0);
        entries.push(ImportAttribute::new(span(z, j, j + 3), key, value, &with(z, id(j + 1, 2))));
        j += 3;
        j += (role!(z, j) == SEP) as usize;
    }
    let clause = WithClause::boxed(span(z, open, j + 1), WithClauseKeyword::With, entries, &with(z, id(open, 2)));
    (Some(clause), j + 1)
}

unsafe fn import_statement(z: &mut St) {
    let first = z.i;
    let mut j = first + 1;
    let mut specifiers = None;
    if role!(z, j) != SOURCE {
        let mut list = AVec::new_in(&arena(z));
        if role!(z, j) == BIND {
            let local = name(z, j, 0);
            let x = ImportDefaultSpecifier::boxed(span(z, j, j + 1), local, &with(z, id(j, 2)));
            list.push(ImportDeclarationSpecifier::ImportDefaultSpecifier(x));
            j += 1;
            j += (role!(z, j) == SEP) as usize;
        }
        if role!(z, j) == STAR {
            let local = name(z, j + 2, 0);
            let x = ImportNamespaceSpecifier::boxed(span(z, j, j + 3), local, &with(z, id(j, 2)));
            list.push(ImportDeclarationSpecifier::ImportNamespaceSpecifier(x));
            j += 3;
        } else if role!(z, j) == IMPORT_SPECS {
            j += 1;
            while role!(z, j) != CLOSE {
                // `a as b`, `a`
                let renamed = role!(z, j) == IMPORTED;
                let end = j + 1 + 2 * renamed as usize;
                let imported = module_name(z, j, 0);
                let local = name(z, end - 1, !renamed as u32);
                let x = ImportSpecifier::boxed(span(z, j, end), imported, local, ImportOrExportKind::Value, &with(z, id(j, 2)));
                list.push(ImportDeclarationSpecifier::ImportSpecifier(x));
                j = end + (role!(z, end) == SEP) as usize;
            }
            j += 1;
        }
        // `from`
        j += 1;
        specifiers = Some(list);
    }
    let source = string(z, j, 0);
    let (attributes, j) = attributes(z, j + 1);
    let end = semicolon(z, j);
    let x = ImportDeclaration::new(span(z, first, end), specifiers, source, None, attributes, ImportOrExportKind::Value, &with(z, id(first, 2)));
    done!(z, tag!(Statement::ImportDeclaration), x, end);
}

/// `export { a, b as c }`, with or without `from "m"`
unsafe fn export_names(z: &mut St) {
    let first = z.i;
    let mut j = first + 2;
    let mut list = AVec::new_in(&arena(z));
    while role!(z, j) != CLOSE {
        // `a as b`, `a`
        let renamed = role!(z, j + 1) == AS;
        let end = j + 1 + 2 * renamed as usize;
        let local = module_name(z, j, 0);
        let exported = module_name(z, end - 1, !renamed as u32);
        list.push(ExportSpecifier::new(span(z, j, end), local, exported, ImportOrExportKind::Value, &with(z, id(j, 2))));
        j = end + (role!(z, end) == SEP) as usize;
    }
    j += 1;
    let with = |z: &St| with(z, id(first, 2));
    if role!(z, j) == FROM {
        let source = string(z, j + 1, 0);
        let (attributes, j) = attributes(z, j + 2);
        let end = semicolon(z, j);
        let x = ExportFromDeclaration::new(span(z, first, end), list, source, ImportOrExportKind::Value, attributes, &with(z));
        done!(z, tag!(Statement::ExportFromDeclaration), x, end);
        return;
    }
    // The names are variables of this module.
    for x in &mut list {
        if let ModuleExportName::IdentifierName(name) = &x.local {
            x.local = ModuleExportName::IdentifierReference(std::mem::transmute_copy::<IdentifierName, IdentifierReference>(name));
        }
    }
    let end = semicolon(z, j);
    let x = ExportNamedDeclaration::new(span(z, first, end), list, ImportOrExportKind::Value, &with(z));
    done!(z, tag!(Statement::ExportNamedDeclaration), x, end);
}
/// `export * from "m"`, `export * as a from "m"`
unsafe fn export_all(z: &mut St) {
    let first = z.i;
    let mut j = first + 2;
    let mut exported = None;
    if role!(z, j) == AS {
        exported = Some(module_name(z, j + 1, 0));
        j += 2;
    }
    let source = string(z, j + 1, 0);
    let (attributes, j) = attributes(z, j + 2);
    let end = semicolon(z, j);
    let x = ExportAllDeclaration::new(span(z, first, end), exported, source, attributes, ImportOrExportKind::Value, &with(z, id(first, 2)));
    done!(z, tag!(Statement::ExportAllDeclaration), x, end);
}
#[cold]
#[inline(never)]
unsafe fn module_statement(z: &mut St) {
    match role!(z, z.i + 1) {
        _ if kind!(z, z.i) == KwImport => import_statement(z),
        EXPORT_SPECS => export_names(z),
        _ => export_all(z),
    }
}

step!(import(z) {
    let mut t = z;
    module_statement(&mut t);
    z = t;
    next!(z)
});
step!(
/// `export` in front of a declaration, a list of names or `*`, or `export default`
export(z) {
    let i = z.i;
    if matches!(role!(z, i + 1), EXPORT_SPECS | STAR) {
        go!(z, import)
    }
    let n = frame!(z).stmt;
    set_id(n, id(i, 2), 0);
    if role!(z, i + 1) == EXPORT_DEFAULT {
        put_new(frame!(z).slot, EXPORT_DEFAULT_STATEMENT, n);
        let what = i + 2 + (role!(z, i + 2) == ASYNC) as usize;
        if !matches!(role!(z, what), FN_DECL | CLASS_DECL) {
            // An expression up to the end of the statement
            z.tab = VALUE.as_ptr();
            next!(z)
        }
        frame!(z).decl = n;
        go!(z, export_default)
    }
    put_new(frame!(z).slot, EXPORT_STATEMENT, n);
    ends_with!(z, n, 24);
    begin!(z, n.add(16), i + 1);
    next!(z)
});
step!(export_default(z) {
    let n = frame!(z).decl;
    remember(&mut rest!(z).lists.defaults, n);
    ends_with!(z, n, 24);
    begin!(z, n.add(16), z.i + 2);
    next!(z)
});
fn remember(list: &mut Vec<*mut u8>, n: *mut u8) {
    list.push(n);
}
/// What is declared behind `export default` has a number of its own there.
pub unsafe fn number_defaults(list: &[*mut u8]) {
    for n in list {
        let tag = n.add(16);
        *tag = if *tag == CLASS_DECLARATION { DEFAULT_CLASS } else { DEFAULT_FUNCTION };
    }
}
