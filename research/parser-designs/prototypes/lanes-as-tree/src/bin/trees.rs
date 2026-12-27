//! Checks the typed tree against oxc's AST: children (type, span, parent of every node, in the same
//! order) and `Node::parent`. `trees <file or directory>...`, SHOW=<n>, PARENTS=<n> checks the parent
//! of every n-th node (default 1; a parent in a long list costs a walk over it).
use lab::input::{collect, load};
use lab::oracle::{Collect, Rec, fix_module, parse, text, type_name};
use lab::tree::{Buffers, Node, Parsed};
use lab::view::Ast;
use oxc_allocator::Allocator;
use oxc_ast::ast::TemplateLiteral;
use oxc_ast::ast_kind::AstKind;
use oxc_ast_visit::Visit;

/// oxc visits all texts of a template before its expressions; this visits them as they are written.
#[derive(Default)]
struct SourceOrder(Collect);
impl<'a> Visit<'a> for SourceOrder {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.0.enter_node(kind);
    }
    fn leave_node(&mut self, kind: AstKind<'a>) {
        self.0.leave_node(kind);
    }
    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        // SAFETY: only used while `it` lives.
        let kind = AstKind::TemplateLiteral(unsafe { &*std::ptr::from_ref(it) });
        self.enter_node(kind);
        for (i, q) in it.quasis.iter().enumerate() {
            self.visit_template_element(q);
            if let Some(e) = it.expressions.get(i) {
                self.visit_expression(e);
            }
        }
        self.leave_node(kind);
    }
}

struct Walk<'t> {
    nodes: Vec<Rec>,
    parents: Option<Vec<(Node<'t>, Node<'t>)>>,
    all: Vec<Node<'t>>,
}
impl<'t> Walk<'t> {
    fn go(&mut self, n: Node<'t>, parent: Option<Node<'t>>) {
        let s = n.span();
        let p = parent.map_or((0, 0, 255), |p| (p.span().start, p.span().end, p.ty as u8));
        self.nodes.push((s.start, s.end, n.ty as u8, p.0, p.1, p.2));
        if let (Some(v), Some(p)) = (&mut self.parents, parent) {
            v.push((n, p));
        }
        self.all.push(n);
        n.for_each_child(|c| self.go(c, Some(n)));
    }
}
fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (show, every) = (env("SHOW", 3), env("PARENTS", 1));
    let (mut files, mut skipped, mut bad, mut nodes, mut parents) = (0, 0, 0, 0usize, 0usize);
    let (mut answers, mut summary) = (0usize, vec![[0usize; 2]; 256]);
    let mut buffers = Buffers::default();
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        let alloc = Allocator::default();
        let mut want = SourceOrder::default();
        match text(&input).map(|s| parse(&alloc, s, input.module)) {
            Some(Ok(p)) => want.visit_program(&p),
            _ => {
                skipped += 1;
                continue;
            }
        }
        let want = want.0;
        let source = input.bytes.clone();
        // The same memory for all files, as in a tool.
        let file = match Parsed::with(input, std::mem::take(&mut buffers)) {
            Ok(file) => file,
            Err(b) => {
                buffers = b;
                skipped += 1;
                continue;
            }
        };
        files += 1;
        let tree: Ast = file.tree();
        let mut w = Walk { nodes: Vec::new(), parents: (every > 0).then(Vec::new), all: Vec::new() };
        w.go(*tree.program(), None);
        nodes += want.nodes.len();
        let mut wrong = false;
        if w.nodes != want.nodes {
            wrong = true;
            println!("DIFFER {path}: oxc {} nodes, tree {}", want.nodes.len(), w.nodes.len());
            for (i, (a, b)) in want.nodes.iter().zip(&w.nodes).enumerate().filter(|x| x.1.0 != x.1.1).take(show.min(1)) {
                let cut = |r: &Rec| format!("{} {}..{} in {} {}..{} {:?}", type_name(r.2), r.0, r.1, type_name(r.5), r.3, r.4, String::from_utf8_lossy(&source[r.0 as usize..r.1.min(r.0 + 50) as usize]));
                println!("   node {i}: oxc  {}\n            tree {}", cut(a), cut(b));
            }
        }
        let mut shown = 0;
        for (n, p) in w.parents.unwrap_or_default().into_iter().step_by(every.max(1)) {
            parents += 1;
            let got = n.parent();
            if got != Some(p) && shown < show {
                shown += 1;
                wrong = true;
                println!("PARENT {path}: of {n:?} {:?} is {p:?}, not {got:?}", n.text().chars().take(40).collect::<String>());
            }
        }
        if env("NODE_OF", 1) > 0 {
            // Every answer must be a node of the tree, and every node must be found from its anchor or
            // no node of that type (or it shares the token with an inner one, see `summary`).
            let all: std::collections::HashSet<_> = w.all.iter().map(|n| (n.ty as u8, n.start, n.at, n.end)).collect();
            for i in tree.first()..tree.n {
                if let Some(n) = tree.node_of(i) {
                    answers += 1;
                    let known = all.contains(&(n.ty as u8, n.start, n.at, n.end));
                    if !known && shown < show {
                        shown += 1;
                        wrong = true;
                        println!("NODE_OF {path}: token {i} {:?} makes {n:?}, which is not in the tree", tree.text(i));
                    }
                }
            }
            for n in &w.all {
                let same = n.ty != oxc_ast::ast_kind::AstType::Program && tree.node_of(n.at as usize) == Some(*n);
                summary[n.ty as usize][same as usize] += 1;
                if !same && n.ty == oxc_ast::ast_kind::AstType::ParenthesizedExpression {
                    wrong = true;
                    println!("NODE_OF {path}: {n:?} is not found from its parenthesis");
                }
            }
        }
        bad += wrong as usize;
        buffers = file.into_buffers();
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ; {nodes} nodes, {parents} parents, {answers} nodes from tokens");
    if std::env::var("COUNTS").is_ok() {
        for (t, [no, yes]) in summary.iter().enumerate().filter(|x| x.1[0] > 0) {
            println!("  not found from its anchor: {} {no}, found {yes}", type_name(t as u8));
        }
    }
}
