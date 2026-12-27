//! A complete visit in token order: one decision per token, no recursion and no stack.
//!
//! What a separator, a colon or a `...` stands for depends on the bracket around it. Depth is stored
//! per token, so the role of the innermost open bracket at each depth lives in a table indexed by
//! depth: written at an opener, read by the tokens behind it, never popped.
//!
//! Every node of oxc's AST is reported once, at its anchor. The left side of an operator comes before
//! the operator and its right side after it; prefix nodes come before their children.
use crate::roles::*;
use super::view::*;
use oxc_ast::ast_kind::AstType as T;

/// Whether a statement can start behind the bracket that a token with this role opened. Functions and
/// classes are handled by `Frame::decl`.
const fn closes_statement(open: u8) -> bool {
    matches!(open, HEAD | FOR_HEAD | BLOCK | SWITCH_BODY)
}

/// Per depth: the opener's role, and whether a sequence or `for` head has begun in this frame.
#[derive(Clone, Copy)]
struct Frame {
    open: u8,
    seq: bool,
    semi: bool,
    /// How many bodies have to close in this frame until a function or class declaration ends, 0 if there is none: a class
    /// can extend a function or class expression, whose body comes first.
    decl: u32,
}

/// Roles that stand for the same single node (or, with `T::Program`, none) wherever they appear and
/// that need no bookkeeping. Everything else goes through the `match`.
const OTHER: u8 = 255;
static SIMPLE: [u8; 256] = {
    let mut t = [OTHER; 256];
    let list = [
        (REF, T::IdentifierReference),
        (BIND, T::BindingIdentifier),
        (ASSIGN, T::AssignmentExpression),
        (THIS, T::ThisExpression),
        (SUPER, T::Super),
        (SPREAD, T::SpreadElement),
        (UNARY, T::UnaryExpression),
        (PREFIX, T::UpdateExpression),
        (POSTFIX, T::UpdateExpression),
        (AWAIT, T::AwaitExpression),
        (YIELD, T::YieldExpression),
        (NEW, T::NewExpression),
        (IF, T::IfStatement),
        (WHILE, T::WhileStatement),
        (WITH, T::WithStatement),
        (FOR_IN, T::ForInStatement),
        (FOR_OF, T::ForOfStatement),
        (SWITCH, T::SwitchStatement),
        (TRY, T::TryStatement),
        (CATCH, T::CatchClause),
        (THROW, T::ThrowStatement),
        (BREAK, T::BreakStatement),
        (CONTINUE, T::ContinueStatement),
        (DEBUGGER, T::DebuggerStatement),
        (LABEL, T::LabelIdentifier),
        (DEFAULT_CASE, T::SwitchCase),
    ];
    let mut i = 0;
    while i < list.len() {
        t[list[i].0 as usize] = list[i].1 as u8;
        i += 1;
    }
    let none = [ASYNC, FN_STAR, METHOD_STAR, STATIC, GET, SET, FINALLY, DO_WHILE, FIELD, EXTENDS, FOR_AWAIT, AS, STAR];
    let mut i = 0;
    while i < none.len() {
        t[none[i] as usize] = T::Program as u8;
        i += 1;
    }
    t
};

/// Calls `f` with the type and anchor of every node.
pub fn visit(a: &Ast, mut f: impl FnMut(T, usize)) {
    let mut fr = [Frame { open: NONE, seq: false, semi: false, decl: 0 }; 257];
    f(T::Program, 0);
    if a.first() == 1 {
        f(T::Hashbang, 0);
    }
    let mut i = directives(a, a.first(), &mut f);
    let mut start = true;
    while i < a.n {
        let r = a.role(i);
        let d = a.frame(i) as usize;
        if a.ended(i) {
            start = true;
        }
        if start {
            start = false;
            fr[d].seq = false;
            if starts_expression(a, i, r) {
                f(T::ExpressionStatement, i);
            }
        }
        let simple = SIMPLE[r as usize];
        if simple != OTHER {
            if simple != T::Program as u8 {
                // SAFETY: the table holds discriminants of `AstType` only.
                f(unsafe { std::mem::transmute::<u8, T>(simple) }, i);
            }
            i += 1;
            continue;
        }
        match r {
            NAME => f(key_type(a.kind(i)), i),
            DOT => f(if is_private(a.kind(i + 1)) { T::PrivateFieldExpression } else { T::StaticMemberExpression }, i),
            CALL => {
                f(T::CallExpression, i);
                fr[d + 1] = Frame { open: CALL, seq: false, semi: false, decl: 0 };
            }
            CLOSE => {
                // The frame it closes is the one it stands in.
                let open = fr[d].open;
                if closes_statement(open) {
                    start = true;
                } else if matches!(open, FNBODY | CLASS_BODY) && d > 0 && fr[d - 1].decl > 0 {
                    fr[d - 1].decl -= 1;
                    start = fr[d - 1].decl == 0;
                }
            }
            SEP => {
                let open = fr[d].open;
                match open {
                    PARAMS | ARROW_PARAMS => {
                        if !matches!(a.role(i + 1), CLOSE | REST) {
                            f(T::FormalParameter, i + 1);
                        }
                    }
                    ARRAY | ARRAY_BIND | ARRAY_TGT if a.role(i - 1) == SEP || a.is_opener(i - 1) => f(T::Elision, i),
                    _ => {}
                }
            }
            SEMI => {
                start = true;
            }
            LIT => {
                let ty = literal_type(a.kind(i));
                f(ty, i);
                if ty == T::TemplateLiteral {
                    f(T::TemplateElement, i);
                }
            }
            BIN => {
                let ty = if is_logical(a.kind(i)) {
                    T::LogicalExpression
                } else if a.kind(i) == crate::kinds::KwIn && is_private(a.kind(i - 1)) && (i < 2 || !matches!(a.role(i - 2), DOT | QDOT)) {
                    T::PrivateInExpression
                } else {
                    T::BinaryExpression
                };
                f(ty, i);
            }
            KEY => {
                f(key_type(a.kind(i)), i);
                if fr[d].open == CLASS_BODY && a.role(i + 1) != PARAMS {
                    f(T::PropertyDefinition, i);
                }
            }
            PROP_COLON => f(
                match fr[d].open {
                    OBJECT => T::ObjectProperty,
                    OBJECT_BIND => T::BindingProperty,
                    _ => T::AssignmentTargetPropertyProperty,
                },
                i,
            ),
            GROUP => {
                fr[d + 1] = Frame { open: GROUP, seq: false, semi: false, decl: 0 };
                if is_target_group(a, i, fr[d].open) {
                    // Parentheses around a target leave no node.
                    fr[d + 1].open = CONTINUE;
                } else {
                    f(T::ParenthesizedExpression, i);
                }
            }
            INDEX => {
                f(T::ComputedMemberExpression, i);
                fr[d + 1] = Frame { open: INDEX, seq: false, semi: false, decl: 0 };
            }
            BLOCK => {
                f(T::BlockStatement, i);
                fr[d + 1] = Frame { open: BLOCK, seq: false, semi: false, decl: 0 };
                start = true;
            }
            FNBODY => {
                f(T::FunctionBody, i);
                fr[d + 1] = Frame { open: FNBODY, seq: false, semi: false, decl: 0 };
                start = true;
                i = directives(a, i + 1, &mut f);
                continue;
            }
            PARAMS | ARROW_PARAMS => {
                if r == PARAMS {
                    match fr[d].open {
                        OBJECT if a.role(i - 1) != FN_EXPR && !after_function(a, i) => {
                            f(T::ObjectMethodProperty, i);
                            f(T::Function, i);
                        }
                        CLASS_BODY if !after_function(a, i) => {
                            f(T::MethodDefinition, i);
                            f(T::Function, i);
                        }
                        _ => {}
                    }
                }
                f(T::FormalParameters, i);
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
                if !matches!(a.role(i + 1), CLOSE | REST) {
                    f(T::FormalParameter, i + 1);
                }
            }
            ARROW => {
                f(T::ArrowFunctionExpression, i);
                if a.role(i - 1) == BIND {
                    f(T::FormalParameters, i - 1);
                    f(T::FormalParameter, i - 1);
                }
            }
            FN_EXPR => {
                f(T::Function, i);
                fr[d].decl += (fr[d].decl > 0) as u32;
            }
            FN_DECL => {
                f(T::Function, i);
                fr[d].decl = 1;
            }
            CLASS_EXPR => {
                f(T::Class, i);
                fr[d].decl += (fr[d].decl > 0) as u32;
            }
            CLASS_DECL => {
                f(T::Class, i);
                fr[d].decl = 1;
            }
            VAR => {
                f(T::VariableDeclaration, i);
                f(T::VariableDeclarator, i + 1);
                fr[d].seq = false;
            }
            DSEP => f(T::VariableDeclarator, i + 1),
            OBJECT | ARRAY | OBJECT_BIND | ARRAY_BIND | OBJECT_TGT | ARRAY_TGT => {
                f(
                    match r {
                        OBJECT => T::ObjectExpression,
                        ARRAY => T::ArrayExpression,
                        OBJECT_BIND => T::ObjectPattern,
                        ARRAY_BIND => T::ArrayPattern,
                        OBJECT_TGT => T::ObjectAssignmentTarget,
                        _ => T::ArrayAssignmentTarget,
                    },
                    i,
                );
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
            }
            SHORT if fr[d].open == OBJECT => {
                f(T::ObjectProperty, i);
                f(T::IdentifierName, i);
                f(T::IdentifierReference, i);
            }
            SHORT => {
                f(T::AssignmentTargetPropertyIdentifier, i);
                f(T::IdentifierReference, i);
            }
            SHORT_BIND => {
                f(T::BindingProperty, i);
                f(T::IdentifierName, i);
                f(T::BindingIdentifier, i);
            }
            DEFAULT => match fr[d].open {
                OBJECT_BIND | ARRAY_BIND => f(T::AssignmentPattern, i),
                ARRAY_TGT => f(T::AssignmentTargetWithDefault, i),
                OBJECT_TGT if a.role(i - 1) != SHORT => f(T::AssignmentTargetWithDefault, i),
                _ => {}
            },
            REST => match fr[d].open {
                PARAMS | ARROW_PARAMS => {
                    f(T::FormalParameterRest, i);
                    f(T::BindingRestElement, i);
                }
                OBJECT_BIND | ARRAY_BIND => f(T::BindingRestElement, i),
                _ => f(T::AssignmentTargetRest, i),
            },
            COND_Q => {
                f(T::ConditionalExpression, i);
                fr[d + 1] = Frame { open: COND_Q, seq: false, semi: false, decl: 0 };
            }
            SEQ => {
                if !fr[d].seq {
                    f(T::SequenceExpression, i);
                    fr[d].seq = true;
                }
            }
            QDOT => {
                if !a.is_opener(i + 1) {
                    f(if is_private(a.kind(i + 1)) { T::PrivateFieldExpression } else { T::StaticMemberExpression }, i);
                }
                if first_in_chain(a, i) {
                    f(T::ChainExpression, i);
                }
            }
            TAGGED => {
                f(T::TaggedTemplateExpression, i);
                f(T::TemplateLiteral, i);
                f(T::TemplateElement, i);
            }
            TPL_HEAD | TAG_HEAD => {
                if r == TAG_HEAD {
                    f(T::TaggedTemplateExpression, i);
                }
                f(T::TemplateLiteral, i);
                f(T::TemplateElement, i);
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
            }
            TPL_MID | TPL_TAIL => {
                f(T::TemplateElement, i);
                fr[d].seq = false;
            }
            META => {
                f(if a.kind(i) == crate::kinds::KwNew { T::NewTarget } else { T::ImportMeta }, i);
                i += 3;
                continue;
            }
            IMPORT_CALL => {
                f(T::ImportExpression, i);
                fr[d + 1] = Frame { open: CALL, seq: false, semi: false, decl: 0 };
                i += 2;
                continue;
            }
            COMPUTED => {
                fr[d + 1] = Frame { open: COMPUTED, seq: false, semi: false, decl: 0 };
                if fr[d].open == CLASS_BODY && a.role(a.link(i) + 1) != PARAMS {
                    f(T::PropertyDefinition, i);
                }
            }
            CLASS_BODY => {
                f(T::ClassBody, i);
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
            }
            STATIC_BLOCK => {
                f(T::StaticBlock, i);
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
                start = true;
            }
            NEWARGS | HEAD | FOR_HEAD | SWITCH_BODY => fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 },
            CATCH_HEAD => {
                f(T::CatchParameter, i + 1);
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
            }
            CASE => {
                f(T::SwitchCase, i);
                fr[d + 1] = Frame { open: r, seq: false, semi: false, decl: 0 };
            }
            CASE_COLON | ELSE | DO => {
                start = true;
                if r == DO {
                    f(T::DoWhileStatement, i);
                }
            }
            FOR_SEMI => {
                if !fr[d].semi {
                    f(T::ForStatement, i);
                }
                fr[d].semi = true;
                fr[d].seq = false;
            }
            RETURN => {
                f(T::ReturnStatement, i);
                // The level lane does not mark this line break.
                start = a.newline_before(i + 1);
            }
            LABEL_COLON => {
                f(T::LabeledStatement, i);
                start = true;
            }
            EMPTY => {
                if fr[d].open != CLASS_BODY {
                    f(T::EmptyStatement, i);
                }
                start = true;
            }
            IMPORT => {
                i = import(a, i, &mut f);
                start = true;
                continue;
            }
            EXPORT => match a.role(i + 1) {
                EXPORT_DEFAULT => {
                    f(T::ExportDefaultDeclaration, i);
                    i += 2;
                    continue;
                }
                STAR | EXPORT_SPECS => {
                    i = export(a, i, &mut f);
                    start = true;
                    continue;
                }
                _ => f(T::ExportDeclaration, i),
            },
            _ => {}
        }
        i += 1;
    }
}

/// `function [*] [name]` in front of the parameters at `i`.
fn after_function(a: &Ast, i: usize) -> bool {
    let mut j = i - 1;
    if a.role(j) == BIND && j > 0 {
        j -= 1;
    }
    if a.role(j) == FN_STAR && j > 0 {
        j -= 1;
    }
    matches!(a.role(j), FN_EXPR | FN_DECL)
}

fn starts_expression(a: &Ast, i: usize, r: u8) -> bool {
    match r {
        REF | LIT | THIS | SUPER | GROUP | ARRAY | ARRAY_TGT | OBJECT_TGT | OBJECT | TPL_HEAD | UNARY | PREFIX | AWAIT | YIELD | NEW | META
        | IMPORT_CALL | ARROW_PARAMS | FN_EXPR | CLASS_EXPR | NAME => true,
        BIND => a.role(i + 1) == ARROW,
        ASYNC => matches!(a.role(i + 1), ARROW_PARAMS | BIND | FN_EXPR),
        _ => false,
    }
}

/// `"use strict";` and the like from token `i` on.
pub(super) fn directives(a: &Ast, mut i: usize, f: &mut impl FnMut(T, usize)) -> usize {
    while a.role(i) == LIT && literal_type(a.kind(i)) == T::StringLiteral && a.step_end(i + 1).is_none() && a.role(i + 1) != SEQ {
        f(T::Directive, i);
        f(T::StringLiteral, i);
        i = a.semi(i + 1);
    }
    i
}

/// Whether the parentheses at `i` surround the target of an assignment. `open` is the role of the bracket they stand in, or
/// `CONTINUE` if that is such a pair of parentheses, too.
pub(super) fn is_target_group(a: &Ast, i: usize, open: u8) -> bool {
    let e = a.link(i) + 1;
    // Not in `++(a).b`.
    if i > 0 && a.role(i - 1) == PREFIX {
        return a.link(i - 1) == e;
    }
    match a.role(e) {
        ASSIGN | POSTFIX => true,
        // Not in `for (var x = (a) in b)`.
        FOR_IN | FOR_OF => a.role(i - 1) == FOR_HEAD,
        DEFAULT => matches!(open, ARRAY_TGT | OBJECT_TGT),
        SEP | CLOSE if matches!(open, ARRAY_TGT | OBJECT_TGT) => target_position(a, i),
        CLOSE if open == CONTINUE => a.role(i - 1) == GROUP,
        _ => false,
    }
}
/// Inside a pattern: directly behind its opener, a separator, `key:` or `...`.
fn target_position(a: &Ast, i: usize) -> bool {
    matches!(a.role(i - 1), ARRAY_TGT | SEP | PROP_COLON | REST | SPREAD)
}

/// Whether no other `?.` belongs to the chain in front of the one at `i`.
pub(super) fn first_in_chain(a: &Ast, i: usize) -> bool {
    let mut at = a.before(i);
    loop {
        match a.role(at) {
            QDOT => return false,
            CALL | INDEX if a.role(at - 1) == QDOT => return false,
            DOT | CALL | INDEX => at = a.before(at),
            _ => return true,
        }
    }
}

pub(super) fn import<F: FnMut(T, usize) + ?Sized>(a: &Ast, i: usize, f: &mut F) -> usize {
    f(T::ImportDeclaration, i);
    let mut j = i + 1;
    loop {
        match a.role(j) {
            BIND => {
                f(T::ImportDefaultSpecifier, j);
                f(T::BindingIdentifier, j);
                j += 1;
            }
            STAR => {
                f(T::ImportNamespaceSpecifier, j);
                f(T::BindingIdentifier, j + 2);
                j += 3;
            }
            IMPORT_SPECS => {
                j += 1;
                while a.role(j) != CLOSE {
                    let e = if a.role(j) == IMPORTED { j + 3 } else { j + 1 };
                    f(T::ImportSpecifier, j);
                    f(key_type(a.kind(j)), j);
                    f(T::BindingIdentifier, e - 1);
                    j = e + (a.role(e) == SEP) as usize;
                }
                j += 1;
            }
            SEP | FROM => j += 1,
            _ => break,
        }
    }
    source(a, j, f)
}
fn source<F: FnMut(T, usize) + ?Sized>(a: &Ast, j: usize, f: &mut F) -> usize {
    f(T::StringLiteral, j);
    let mut e = j + 1;
    if a.role(e) == WITH {
        f(T::WithClause, e + 1);
        e += 2;
        while a.role(e) != CLOSE {
            f(T::ImportAttribute, e);
            f(key_type(a.kind(e)), e);
            f(T::StringLiteral, e + 2);
            e += 3 + (a.role(e + 3) == SEP) as usize;
        }
        e += 1;
    }
    a.semi(e)
}
pub(super) fn export<F: FnMut(T, usize) + ?Sized>(a: &Ast, i: usize, f: &mut F) -> usize {
    if a.role(i + 1) == STAR {
        f(T::ExportAllDeclaration, i);
        let mut j = i + 2;
        if a.role(j) == AS {
            f(key_type(a.kind(j + 1)), j + 1);
            j += 2;
        }
        return source(a, j + 1, f);
    }
    let close = a.link(i + 1);
    let from = a.role(close + 1) == FROM;
    f(if from { T::ExportFromDeclaration } else { T::ExportNamedDeclaration }, i);
    let mut j = i + 2;
    while j < close {
        let e = if a.role(j + 1) == AS { j + 3 } else { j + 1 };
        f(T::ExportSpecifier, j);
        f(if from { key_type(a.kind(j)) } else { T::IdentifierReference }, j);
        f(key_type(a.kind(e - 1)), e - 1);
        j = e + (a.role(e) == SEP) as usize;
    }
    if from { source(a, close + 2, f) } else { a.semi(close + 1) }
}
