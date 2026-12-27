//! Checks the tree-order walk: every node with its type, byte span and parent must be in oxc's AST and
//! the other way round. `nodes <file or directory>...`, SHOW=<n>.
use lab::input::{collect, load};
use lab::oracle::{Collect, fix_module, Rec, parse, text, type_name};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::view::Ast;
use lab::walk::{Visitor, Walker};
use oxc_allocator::Allocator;
use oxc_ast::ast_kind::AstType as T;
use oxc_ast_visit::Visit;
use oxc_lexer::Tokens;

struct TapeCollect<'t> {
    a: Ast<'t>,
    len: u32,
    nodes: Vec<Rec>,
    stack: Vec<usize>,
}
impl Visitor for TapeCollect<'_> {
    fn enter(&mut self, ty: T, start: usize, _: usize) {
        let s = self.a.spans[start].start;
        self.stack.push(self.nodes.len());
        self.nodes.push((s, 0, ty as u8, 0, 0, 255));
    }
    fn leave(&mut self, ty: T, start: usize, end: usize) {
        let at = self.stack.pop().unwrap();
        let p = self.stack.last().map_or(u32::MAX, |&p| p as u32);
        let r = &mut self.nodes[at];
        assert_eq!(r.2, ty as u8, "enter and leave disagree");
        assert_eq!(r.0, self.a.spans[start].start);
        r.1 = if end > 0 { self.a.spans[end - 1].end } else { 0 };
        r.3 = p;
        match ty {
            T::Program => (r.0, r.1) = (0, self.len),
            T::Hashbang => (r.0, r.1) = (0, self.a.spans[0].end),
            T::TemplateElement => {
                r.0 += 1;
                r.1 -= if self.a.src[r.1 as usize - 1] == b'{' { 2 } else { 1 };
            }
            _ => {}
        }
    }
}

fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let (mut files, mut skipped, mut bad, mut nodes, mut toks) = (0, 0, 0, 0usize, 0usize);
    let mut counts = [[0usize; 2]; 256];
    let (mut out, mut p) = (Out::with_len(0), lab::view::Reader::default());
    for path in collect(std::env::args().skip(1)) {
        let mut input = load(&path);
        fix_module(&mut input);
        let Some(src) = text(&input) else { skipped += 1; continue };
        let alloc = Allocator::default();
        let program = match parse(&alloc, src, input.module) {
            Ok(p) => p,
            Err(e) => {
                skipped += 1;
                println!("oxc_parser refuses {path}: {}", e.lines().next().unwrap_or(""));
                continue;
            }
        };
        let mut want = Collect::default();
        want.visit_program(&program);
        let mut want = want.nodes;

        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        // One parser and one output for all files, as in a tool, with wrong values in front of every parse.
        out.role.resize(out.role.len().max(t.n + 64), 0);
        out.link.resize(out.role.len(), 0);
        out.role.fill(lab::roles::REF);
        out.link.fill(7);
        if !p.parse(&t, &mut out) {
            skipped += 1;
            println!("v3 refuses {path}");
            continue;
        }
        // SAFETY: the lanes of this parse, which `p` keeps.
        let a = unsafe { p.ast(&t, &out) };
        let v = TapeCollect { a, len: input.len as u32, nodes: Vec::new(), stack: Vec::new() };
        let mut w = Walker::new(a, v);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.program()));
        if r.is_err() {
            println!("PANIC in {path}");
            bad += 1;
            files += 1;
            continue;
        }
        let list = w.v.nodes;
        let mut got: Vec<Rec> = list
            .iter()
            .map(|r| if r.3 == u32::MAX { (r.0, r.1, r.2, 0, 0, 255) } else { let p = list[r.3 as usize]; (r.0, r.1, r.2, p.0, p.1, p.2) })
            .collect();
        files += 1;
        nodes += want.len();
        toks += t.n;
        for r in &want {
            counts[r.2 as usize][0] += 1;
        }
        for r in &got {
            counts[r.2 as usize][1] += 1;
        }
        want.sort_unstable();
        got.sort_unstable();
        if want != got {
            bad += 1;
            println!("DIFFER {path}: oxc {} nodes, tape {}", want.len(), got.len());
            let mut shown = 0;
            let (mut i, mut j) = (0, 0);
            while (i < want.len() || j < got.len()) && shown < show {
                let ord = match (want.get(i), got.get(j)) {
                    (Some(a), Some(b)) => a.cmp(b),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    _ => std::cmp::Ordering::Greater,
                };
                let (who, r) = match ord {
                    std::cmp::Ordering::Equal => {
                        i += 1;
                        j += 1;
                        continue;
                    }
                    std::cmp::Ordering::Less => {
                        i += 1;
                        ("only oxc ", want[i - 1])
                    }
                    std::cmp::Ordering::Greater => {
                        j += 1;
                        ("only tape", got[j - 1])
                    }
                };
                shown += 1;
                let cut: String = String::from_utf8_lossy(&input.bytes[r.0 as usize..(r.1 as usize).max(r.0 as usize)]).chars().take(60).collect();
                println!("   {who} {} {}..{} in {} {}..{}  {:?}", type_name(r.2), r.0, r.1, type_name(r.5), r.3, r.4, cut);
            }
        }
    }
    println!("{files} files compared, {skipped} skipped, {bad} differ; {toks} tokens, {nodes} nodes ({:.3} a token)", nodes as f64 / toks.max(1) as f64);
    let wrong: Vec<_> = (0..200).filter(|&t| counts[t][0] != counts[t][1]).map(|t| (type_name(t as u8), counts[t])).collect();
    println!("types whose counts disagree: {wrong:?}");
    if std::env::var("COUNTS").is_ok() {
        let mut v: Vec<_> = (0..200).filter(|&t| counts[t][0] > 0).collect();
        v.sort_by_key(|&t| std::cmp::Reverse(counts[t][0]));
        for t in v {
            println!("{:<36}{:>10}", type_name(t as u8), counts[t][0]);
        }
    }
}
