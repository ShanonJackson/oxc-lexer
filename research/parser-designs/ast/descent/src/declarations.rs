//! The declarations that only TypeScript has: `interface`, `type`, `enum`, `namespace`, `import a = b`, and `declare` in front of others.
use crate::nodes::*;
use crate::parser::*;
use crate::types::VARIANCE_ALLOWED;
use ast_common::kinds::*;
use ast_common::leaves::id;
use ast_common::raw::{NO_SCOPE, Val};
use ast_common::tag;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use std::mem::MaybeUninit;
use std::ptr::null;

/// How many words a `TSEnumMember` has.
const MEMBER: usize = 6;

/// Where the flag lies that says `declare`, for the statements that have one.
fn declare_flag(tag: u8) -> Option<usize> {
    Some(match tag {
        VARIABLES | ENUM => 13,
        FUNCTION_DECLARATION => 91,
        CLASS_DECLARATION => 138,
        ALIAS => 72,
        INTERFACE | GLOBAL => 88,
        EXTERNAL_MODULE => 80,
        NAMESPACE => 65,
        _ => return None,
    })
}

impl<'a, const LEAVES: bool> Parser<'a, '_, LEAVES> {
    /// A statement that starts with a word that only TypeScript knows. The token is 0 if that is just a name.
    pub unsafe fn typescript_statement(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let next = self.k(p + 1);
        let named = self.is(p + 1, IDENTISH);
        match self.k(p) {
            KwType if named && !self.nl(p + 1) => self.alias(p, ctx),
            KwInterface if named && !self.nl(p + 1) => self.interface(p, ctx),
            KwNamespace if named && !self.nl(p + 1) => self.namespace(p, p + 1, TSNamespaceDeclarationKind::Namespace, ctx),
            KwModule if named && !self.nl(p + 1) => self.namespace(p, p + 1, TSNamespaceDeclarationKind::Module, ctx),
            KwModule if next == String && !self.nl(p + 1) => self.external_module(p, ctx),
            KwGlobal if next == LBrace => {
                let (block, q) = self.module_block(p + 1, ctx);
                let x = TSGlobalDeclaration::new(self.span_to(p, q), self.span(p, p + 1), block, false, &self.with(id(p, 2)));
                (self.put(GLOBAL, x), q)
            }
            KwAbstract if next == KwClass && !self.nl(p + 1) => {
                let (node, q) = self.exported_class(p, false, ctx);
                (Val::new(CLASS_DECLARATION, node), q)
            }
            KwDeclare
                if matches!(next, KwConst | KwVar | KwLet | KwFunction | KwClass | KwEnum | KwAbstract | KwType | KwInterface | KwNamespace)
                    | matches!(next, KwModule | KwGlobal | KwAsync | KwImport)
                    && !self.nl(p + 1) =>
            {
                // `/* @__NO_SIDE_EFFECTS__ */` counts in front of `declare` and not behind it.
                if self.is_marked(p + 1) {
                    self.unmark(p + 1);
                }
                let own = matches!(next, KwAbstract | KwType | KwInterface | KwNamespace | KwModule | KwGlobal);
                let (v, q) = if own { self.typescript_statement(p + 1, ctx | AMBIENT) } else { self.statement(p + 1, ctx | AMBIENT) };
                if q == 0 || self.failed() {
                    return self.refuse(p + 1);
                }
                // Not the names `type`, `let` and so on, and `import` only with a `=`.
                match declare_flag(v.tag()) {
                    Some(at) => *v.node().add(at) = 1,
                    None if v.tag() == IMPORT_EQUALS => {}
                    None => return self.refuse(p + 1),
                }
                *v.node().cast::<u32>() = self.start(p);
                if self.is_marked(p) {
                    self.apply_to_statement(p, v);
                }
                (v, q)
            }
            _ => (self.nothing(), 0),
        }
    }

    /// `type A<B> = C`
    unsafe fn alias(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let node = self.take(80);
        self.name_at(node.add(16), p + 1, 0);
        let (mut types, mut q) = (null(), p + 2);
        if self.k(q) == Lt {
            (types, q) = self.type_parameters(q, ctx, VARIANCE_ALLOWED);
        }
        q = self.expect(q, Eq);
        let (v, q) = if self.k(q) == KwIntrinsic && self.k(q + 1) != Dot {
            (self.bare(tag!(TSType::TSIntrinsicKeyword), q, q + 1, id(q, 1)), q + 1)
        } else {
            self.ty(q, ctx)
        };
        let q = self.semicolon(q);
        self.head(node, p, q, id(p, 2), NO_SCOPE);
        *node.cast::<*const u8>().add(6) = types;
        v.write(node.add(56));
        *node.cast::<u64>().add(9) = 0;
        (Val::new(ALIAS, node), q)
    }

    /// `interface A<B> extends C { .. }` with a name behind the first word.
    pub(crate) unsafe fn interface(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let node = self.take(96);
        self.name_at(node.add(16), p + 1, 0);
        let (mut types, mut q) = (null(), p + 2);
        if self.k(q) == Lt {
            (types, q) = self.type_parameters(q, ctx, VARIANCE_ALLOWED);
        }
        if self.k(q) == KwExtends {
            q = self.heritage(q + 1, ctx, node.add(56))
        } else {
            self.empty(node.add(56))
        }
        let (body, q) = self.type_members(q, ctx);
        self.head(node, p, q, id(p, 2), NO_SCOPE);
        *node.cast::<*const u8>().add(6) = types;
        *node.cast::<*mut u8>().add(10) = body;
        *node.cast::<u64>().add(11) = 0;
        (Val::new(INTERFACE, node), q)
    }

    /// `enum A { a, "b" = 1 }`, `const enum ..`
    pub(crate) unsafe fn enumeration(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let constant = self.k(p) == KwConst;
        let word = p + constant as usize;
        let name = word + 1;
        if !self.is(name, IDENTISH) {
            return self.refuse(name);
        }
        let node = self.take(88);
        self.name_at(node.add(16), name, 0);
        let open = name + 1;
        let mut q = self.expect(open, LBrace);
        let ctx = fresh(ctx) & !(AWAIT | YIELD | UNDECIDED);
        let base = self.top;
        while !matches!(self.k(q), RBrace | Eof) {
            let start = q;
            let key = match self.k(q) {
                LBracket => {
                    let tag = match self.k(q + 1) {
                        String => tag!(TSEnumMemberName::ComputedString),
                        TemplateNoSub => tag!(TSEnumMemberName::ComputedTemplateString),
                        _ => return self.refuse(q + 1),
                    };
                    let v = self.leaf(q + 1).with_tag(tag);
                    q = self.expect(q + 2, RBracket);
                    v
                }
                String => {
                    q += 1;
                    self.leaf(start).with_tag(tag!(TSEnumMemberName::String))
                }
                _ if self.is(q, NAMEISH) => {
                    q += 1;
                    Val::new(tag!(TSEnumMemberName::Identifier), self.key_name(start))
                }
                _ => return self.refuse(q),
            };
            let entry = self.top.cast::<u8>();
            self.top = self.top.add(MEMBER);
            let mut value = Val(NONE_EXPRESSION as u64);
            if self.k(q) == Eq {
                (value, q) = self.binary(q + 1, ctx);
            }
            self.head(entry, start, q, id(start, 3), 0);
            key.write(entry.add(16));
            value.write(entry.add(32));
            if self.k(q) != Comma {
                break;
            }
            q += 1;
        }
        let q = self.expect(q, RBrace);
        self.structs::<MEMBER>(base, node.add(48 + 16));
        self.head(node.add(48), open.min(self.n), q, id(open, 2), NO_SCOPE);
        self.head(node, p, q, id(word, 2), constant as u32);
        (Val::new(ENUM, node), q)
    }

    /// `namespace a.b { .. }` with the name `a` at `name`; `namespace` and `module` mean the same.
    unsafe fn namespace(&mut self, p: usize, name: usize, kind: TSNamespaceDeclarationKind, ctx: u32) -> (Val, usize) {
        if self.full(p) {
            return self.refuse(p);
        }
        let own = if p < name { self.name_as(name, 0) } else { self.inner_name(name) };
        let (body, q) = if self.k(name + 1) == Dot {
            if !self.is(name + 2, NAMEISH) {
                return self.refuse(name + 2);
            }
            let (v, q) = self.namespace(name + 2, name + 2, kind, ctx);
            (TSNamespaceDeclarationBody::TSNamespaceDeclaration(self.boxed(v)), q)
        } else {
            let (block, q) = self.module_block(name + 1, ctx);
            (TSNamespaceDeclarationBody::TSModuleBlock(self.boxed_node(block)), q)
        };
        // The outer one belongs to the keyword, an inner one to its name.
        let x = TSNamespaceDeclaration::new(self.span_to(p, q), own, body, kind, false, &self.with(id(p, 2)));
        (self.put(NAMESPACE, x), q)
    }
    /// A name behind a dot that is a node of its own.
    unsafe fn inner_name(&mut self, p: usize) -> BindingIdentifier<'a> {
        let mut node = MaybeUninit::<BindingIdentifier<'a>>::uninit();
        self.name_behind_dot(node.as_mut_ptr().cast(), p);
        node.assume_init()
    }
    /// `module "a" { .. }`, `module "a";`
    unsafe fn external_module(&mut self, p: usize, ctx: u32) -> (Val, usize) {
        let name = self.string_literal(p + 1);
        let (attributes, mut q) = self.attributes(p + 2);
        let mut body = None;
        if self.k(q) == LBrace {
            let (block, e) = self.module_block(q, ctx);
            body = Some(self.boxed_node(block));
            q = e;
        } else {
            q = self.semicolon(q);
        }
        let x = TSExternalModuleDeclaration::new(self.span_to(p, q), name, attributes, body, false, &self.with(id(p, 2)));
        (self.put(EXTERNAL_MODULE, x), q)
    }
    /// The body of a namespace or module, where `import` and `export` are allowed again. `await` and `yield` are what they are around the declaration.
    unsafe fn module_block(&mut self, open: usize, ctx: u32) -> (TSModuleBlock<'a>, usize) {
        let ctx = ctx & !(ALONE | FUNCTION_TOO | UNDECIDED) | OUTER;
        let mut directives = MaybeUninit::<AVec<'a, Directive<'a>>>::uninit();
        let mut q = self.expect(open, LBrace);
        let base = self.top;
        if self.k(q) == String {
            q = self.directives(q, ctx, directives.as_mut_ptr().cast())
        } else {
            self.empty(directives.as_mut_ptr().cast())
        }
        q = self.statements(q, ctx);
        q = self.expect(q, RBrace);
        let body = self.vec(base);
        (TSModuleBlock::new(self.span_to(open, q), directives.assume_init(), body, &self.with(id(open, 2))), q)
    }

    /// `import a = b.c;`, `import a = require("b");` with the name at `name`.
    pub(crate) unsafe fn import_equals(&mut self, p: usize, name: usize, kind: ImportOrExportKind) -> (Val, usize) {
        let own = self.name_as(name, 0);
        let first = name + 2;
        if !self.is(first, IDENTISH) {
            return self.refuse(first);
        }
        let (reference, q) = if self.k(first) == KwRequire && self.k(first + 1) == LParen {
            if self.k(first + 2) != String || self.k(first + 3) != RParen {
                return self.refuse(first + 2);
            }
            let q = first + 4;
            let name = self.string_literal(first + 2);
            let x = TSExternalModuleReference::new(self.span(first, q), name, &self.with(id(first, 2)));
            (self.put(tag!(TSModuleReference::ExternalModuleReference), x), q)
        } else {
            let mut q = first + 1;
            while self.k(q) == Dot {
                if self.is_reserved_word(q + 1) {
                    return self.refuse(q + 1);
                }
                q += 2;
            }
            let (v, q) = self.type_name(first);
            let tag = if v.tag() == crate::types::QUALIFIED { tag!(TSModuleReference::QualifiedName) } else { tag!(TSModuleReference::IdentifierReference) };
            (v.with_tag(tag), q)
        };
        let q = self.semicolon(q);
        if self.failed() {
            return self.refuse(q);
        }
        let x = TSImportEqualsDeclaration::new(self.span(p, q), own, reference.get(), kind, &self.with(id(p, 2)));
        (self.put(IMPORT_EQUALS, x), q)
    }
}
