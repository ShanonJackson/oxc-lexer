//! Compares trees with those of `oxc_parser`.
mod hidden;

use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast::{AstKind, AstType};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{ContentEq, GetSpan, SourceType, Span};

/// Every node on the way through the tree: type, span and the place of its parent in this list.
#[derive(Default)]
pub struct Nodes<'a> {
    pub all: Vec<(u8, Span, u32)>,
    ids: Vec<u32>,
    stack: Vec<u32>,
    /// What literals look like in the source, which `ContentEq` leaves out.
    raw: Vec<Option<&'a str>>,
}
impl<'a> Visit<'a> for Nodes<'a> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let raw = match kind {
            AstKind::StringLiteral(x) => &x.raw,
            AstKind::NumericLiteral(x) => &x.raw,
            AstKind::BigIntLiteral(x) => &x.raw,
            AstKind::RegExpLiteral(x) => &x.raw,
            AstKind::JSXText(x) => &x.raw,
            _ => &None,
        };
        self.raw.push(raw.map(|s| s.as_str()));
        self.stack.push(self.all.len() as u32);
        self.all.push((kind.ty() as u8, kind.span(), self.stack.len().checked_sub(2).map_or(u32::MAX, |i| self.stack[i])));
        self.ids.push(kind.node_id().index() as u32);
    }
    fn leave_node(&mut self, _: AstKind<'a>) {
        self.stack.pop();
    }
}
impl<'a> Nodes<'a> {
    pub fn of(p: &Program<'a>) -> Self {
        let mut n = Nodes::default();
        n.visit_program(p);
        n
    }
    /// How many ids occur more than once, and the first two nodes with the same.
    fn doubled(&self) -> Option<(usize, u32, [(u8, Span, u32); 2])> {
        let mut ids: Vec<_> = self.ids.iter().copied().zip(0..).collect();
        ids.sort_unstable();
        let mut pairs = ids.windows(2).filter(|w| w[0].0 == w[1].0);
        let first = pairs.next()?;
        Some((pairs.count() + 1, first[0].0, [self.all[first[0].1], self.all[first[1].1]]))
    }
}

/// The tree of `oxc_parser` if it has nothing to say about the program.
pub fn oxc<'a>(allocator: &'a Allocator, text: &'a str, source_type: SourceType) -> Result<Program<'a>, String> {
    let r = Parser::new(allocator, text, source_type).parse();
    if r.fatal_error || !r.diagnostics.is_empty() {
        return Err(r.diagnostics.iter().map(|d| d.message.to_string()).next().unwrap_or("fatal".into()));
    }
    Ok(r.program)
}

/// What is wrong with `mine`, in words.
pub fn differences(mine: &Program, want: &Program, semantic: bool) -> Vec<String> {
    let mut out = Vec::new();
    let text = want.source_text;
    let cut = |s: Span| text.get(s.start as usize..s.end as usize).map_or("?".into(), |t| format!("{:?}", t.chars().take(70).collect::<String>()));
    let (a, b) = (Nodes::of(mine), Nodes::of(want));
    if let Some(i) = (0..a.all.len().max(b.all.len())).find(|&i| a.all.get(i) != b.all.get(i)) {
        let show = |n: &Nodes| match n.all.get(i) {
            // SAFETY: the number comes from a kind.
            Some(&(k, s, p)) => {
                let name = |k: u8| format!("{:?}", unsafe { std::mem::transmute::<u8, AstType>(k) });
                let parent = if p == u32::MAX { String::new() } else { format!(" in {}", name(n.all[p as usize].0)) };
                format!("{} {}..{}{parent} {}", name(k), s.start, s.end, cut(s))
            }
            None => "nothing".into(),
        };
        out.push(format!("node {i}: {}\n      oxc_parser: {}", show(&a), show(&b)));
    }
    // In a tree with other nodes, names and values may be anything.
    if out.is_empty() && !mine.content_eq(want) {
        out.push("the content differs".into());
    }
    if out.is_empty() && let Some(i) = (0..a.raw.len()).find(|&i| a.raw[i] != b.raw[i]) {
        out.push(format!("the raw text of node {i}: {:?} instead of {:?}", a.raw[i], b.raw[i]));
    }
    if let Some((doubled, id, nodes)) = a.doubled() {
        // SAFETY: the numbers come from kinds.
        let show = nodes.map(|(k, s, _)| format!("{:?} {}..{}", unsafe { std::mem::transmute::<u8, AstType>(k) }, s.start, s.end));
        out.push(format!("{doubled} node ids are not unique: {id} is {} and {}", show[0], show[1]));
    }
    let (x, y) = (&mine.comments, &want.comments);
    if x.len() != y.len() {
        out.push(format!("{} comments instead of {}", x.len(), y.len()));
    } else if let Some(i) = (0..x.len()).find(|&i| x[i] != y[i]) {
        out.push(format!("comment {i}: {:?}\n      oxc_parser: {:?}", x[i], y[i]));
    }
    if mine.source_text.as_ptr() != text.as_ptr() || mine.source_text.len() != text.len() || mine.source_type != want.source_type || mine.span != want.span {
        out.push(format!("the program itself: {:?} {:?}, oxc_parser: {:?} {:?}", mine.span, mine.source_type, want.span, want.source_type));
    }
    if out.is_empty() {
        out.extend(hidden::hidden(mine, want));
    }
    if semantic && out.is_empty() {
        let (x, y) = (SemanticBuilder::new().build(mine), SemanticBuilder::new().build(want));
        let count = |s: &oxc_semantic::Semantic| (s.scoping().scopes_len(), s.scoping().symbols_len(), s.scoping().references_len(), s.nodes().len());
        if count(&x.semantic) != count(&y.semantic) || x.diagnostics.len() != y.diagnostics.len() {
            out.push(format!("the semantic analysis finds {:?} instead of {:?}", count(&x.semantic), count(&y.semantic)));
        }
    }
    out
}

