//! Random access: from a call to its callee, its arguments and the function around it.
use super::index::Functions;
use crate::roles::*;
use super::view::{Ast, COMMA_LEVEL};
use oxc_ast::AstKind;
use oxc_ast::ast::*;
use oxc_semantic::AstNodes;
use oxc_span::GetSpan;

pub const CALLEE: u32 = 1;
pub const ARGUMENTS: u32 = 2;
pub const FUNCTION: u32 = 4;
/// The tape answers [`FUNCTION`] from an index instead of by a search.
pub const INDEXED: u32 = 8;

/// Byte offsets, so that both formats can give the same answer.
#[derive(Default, PartialEq, Eq, Debug, Clone, Copy)]
pub struct Answer {
    /// The name that is called: `f` in `f()`, `g` in `a.b.g()`, or where the callee ends.
    pub callee: u32,
    pub arguments: u32,
    /// Sum of the offsets at which the arguments start.
    pub starts: u32,
    /// Start of the body of the enclosing function.
    pub function: u32,
}

/// `i` is the `(` of the call.
#[inline(always)]
pub fn tape<const Q: u32>(a: &Ast, f: &Functions, i: usize) -> Answer {
    let mut x = Answer::default();
    if Q & CALLEE != 0 {
        let e = i - (a.role(i - 1) == QDOT) as usize;
        let c = a.before(e);
        x.callee = match a.role(c) {
            REF => a.spans[c].start,
            DOT | INDEX => a.spans[c + 1].start,
            QDOT if a.role(c + 1) != CALL => a.spans[c + 1 + a.is_opener(c + 1) as usize].start,
            _ => a.spans[e - 1].end,
        };
    }
    if Q & ARGUMENTS != 0 {
        let (mut p, end) = (i + 1, a.link(i));
        while p < end {
            x.arguments += 1;
            x.starts = x.starts.wrapping_add(a.spans[p].start);
            // One token long is the most frequent argument.
            p = if a.levels[p + 1] & if super::SPANS { 15 } else { 255 } == COMMA_LEVEL && !a.is_opener(p) { p + 2 } else { a.find(p, a.frame(i) + 1, COMMA_LEVEL) + 1 };
        }
    }
    if Q & FUNCTION != 0 {
        x.function = if Q & INDEXED != 0 { f.around(i).map(|f| f.body as usize) } else { a.enclosing_function(i) }.map_or(0, |b| a.spans[b].start);
    }
    x
}

#[inline(always)]
pub fn nodes<'a, const Q: u32>(n: &AstNodes<'a>, c: &'a CallExpression<'a>) -> Answer {
    let mut x = Answer::default();
    if Q & CALLEE != 0 {
        let member = |m: &MemberExpression| match m {
            MemberExpression::StaticMemberExpression(m) => m.property.span.start,
            MemberExpression::ComputedMemberExpression(m) => m.expression.span().start,
            MemberExpression::PrivateFieldExpression(m) => m.field.span.start,
        };
        x.callee = match &c.callee {
            Expression::Identifier(i) => i.span.start,
            Expression::StaticMemberExpression(m) => m.property.span.start,
            e => e.as_member_expression().map_or_else(|| e.span().end, member),
        };
    }
    if Q & ARGUMENTS != 0 {
        x.arguments = c.arguments.len() as u32;
        x.starts = c.arguments.iter().fold(0, |s, a| s.wrapping_add(a.span().start));
    }
    if Q & FUNCTION != 0 {
        let mut id = c.node_id.get();
        loop {
            id = n.parent_id(id);
            match n.kind(id) {
                AstKind::Function(f) => x.function = f.body.as_ref().unwrap().span.start,
                AstKind::ArrowFunctionExpression(f) => x.function = f.body.span().start,
                AstKind::Program(_) => {}
                _ => continue,
            }
            break;
        }
    }
    x
}
