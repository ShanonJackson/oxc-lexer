//! The five rules of [`super::lint`] once more, written only with the typed tree, the way a rule author
//! would. Same findings; no look at links, frames or raw roles.
use crate::kinds as k;
use super::lint::{DEBUGGER_RULE, EMPTY_RULE, EQEQEQ_RULE, KEYS_RULE, Keys, LABELS_RULE, hash};
use crate::roles::*;
use super::tree::*;
use super::values::Values;
use super::view::{Ast, Ty};
use oxc_lexer::Tokens;

const LOOK_FOR: Roles = Roles::new(&[DEBUGGER, BIN, BLOCK, SWITCH, LABEL, OBJECT]);

#[derive(Default)]
pub struct Rules {
    pub found: Vec<(u32, u32)>,
    keys: Keys<'static>,
}
impl Rules {
    pub fn digest(&self) -> u64 {
        self.found.iter().map(|&(p, r)| p as u64 * 64 + r as u64).sum::<u64>() + ((self.found.len() as u64) << 48)
    }
    pub fn run<'t>(&mut self, tree: &'t Ast<'t>, tokens: &'t Tokens) {
        self.found.clear();
        let mut values = Values::new(tree, tokens);
        // Open labels: the statement, and whether a jump has used it.
        let mut labels: Vec<(Labeled, bool)> = Vec::new();
        let mut keys = std::mem::take(&mut self.keys).recycle();
        for i in tree.with_roles(&LOOK_FOR, 0, tree.n) {
            if tree.role(i) == BIN {
                if matches!(tree.kind(i), k::EqEq | k::BangEq) {
                    self.report(tree.spans[i].start, EQEQEQ_RULE);
                }
                continue;
            }
            let Some(n) = tree.node_of(i) else { continue };
            match n.ty {
                Ty::DebuggerStatement => self.report(n.span().start, DEBUGGER_RULE),
                Ty::BlockStatement => {
                    if Block(n).body().is_empty() && !n.text().contains('/') {
                        self.report(n.span().start, EMPTY_RULE);
                    }
                }
                Ty::SwitchStatement => {
                    if Switch(n).cases().next().is_none() {
                        // The `{` is the last token but one.
                        self.report(tree.spans[n.end as usize - 2].start, EMPTY_RULE);
                    }
                }
                Ty::LabeledStatement => {
                    self.close_labels(&mut labels, n.start);
                    labels.push((Labeled(n), false));
                }
                Ty::LabelIdentifier => {
                    self.close_labels(&mut labels, n.start);
                    let name = values.name(tree, i);
                    if let Some(x) = labels.iter_mut().rev().find(|x| values.name(tree, x.0.label().at as usize) == name) {
                        x.1 = true;
                    }
                }
                Ty::ObjectExpression => self.object(Object(n), &mut values, &mut keys),
                _ => {}
            }
        }
        self.close_labels(&mut labels, u32::MAX);
        self.keys = keys.recycle();
    }
    fn report(&mut self, at: u32, rule: u32) {
        self.found.push((at, rule));
    }
    fn close_labels(&mut self, open: &mut Vec<(Labeled, bool)>, token: u32) {
        while let Some((s, used)) = open.pop_if(|x| x.0.end <= token) {
            if !used {
                self.report(s.span().start, LABELS_RULE);
            }
        }
    }
    fn object<'t>(&mut self, o: Object<'t>, values: &mut Values<'t>, keys: &mut Keys<'t>) {
        for p in o.properties() {
            let (key, computed, get, set, value) = match p.kind() {
                ElementKind::Property(p) => (p.key(), p.is_computed(), true, true, !p.is_computed() && !p.is_shorthand()),
                ElementKind::Method(m) => (m.key(), m.is_computed(), !m.is_setter(), !m.is_getter(), false),
                _ => continue,
            };
            if computed && !is_literal(key) {
                continue;
            }
            let name = values.name(o.tree, key.at as usize);
            if value && *name == *b"__proto__" {
                continue;
            }
            // The anchor of the object tells it from the others in the table.
            if keys.define(o.at, hash(&name), name, get, set) {
                self.report(key.span().start, KEYS_RULE);
            }
        }
    }
}
/// A literal, or a template without substitutions.
fn is_literal(n: Node) -> bool {
    n.end == n.start + 1 && matches!(n.expr().map(Expr::kind), Some(ExprKind::Literal(_) | ExprKind::Template(_)))
}
