//! The typed tree in use: `demo <file>` prints what a file imports, its functions, and its calls with callee, number of
//! arguments and enclosing function.
use lab::index::{Function, Functions};
use lab::input::load;
use lab::roles::{ARROW, CALL};
use lab::tree::*;
use lab::v4;

const CALLS: Roles = Roles::new(&[CALL]);

fn main() {
    let path = std::env::args().nth(1).expect("demo <file>");
    let Some(file) = Parsed::new(load(&path)) else { return println!("not JavaScript that the parser accepts") };
    let tree = file.tree();

    // Statement by statement, through the typed views.
    for s in tree.program().body() {
        match s.kind() {
            StmtKind::Import(i) => {
                let names: Vec<_> = i.specifiers().map(|s| s.alias().text()).collect();
                println!("import {names:?} from {}", i.source().text());
            }
            StmtKind::Var(v) => {
                for d in v.declarators() {
                    if let (PatternKind::Name(n), Some(x)) = (d.pattern().kind(), d.init()) {
                        println!("{} {} = {:?}", tree.text(v.at as usize), n.text(), x.ty);
                    }
                }
            }
            StmtKind::Function(f) => println!("function {} with {} parameters", f.name().map_or("", |n| n.text()), f.params().iter().count()),
            _ => {}
        }
    }

    // All calls, wherever they are: a scan over the roles, then the node of each token found.
    let mut functions = Functions::default();
    functions.build(&tree);
    let name = |f: &Function| match tree.role(f.body as usize - 1) {
        ARROW => format!("arrow function in line {}", line(&tree, f.start as usize)),
        _ => tree.text(f.start as usize - 1).to_string(),
    };
    for i in tree.with_roles(&CALLS, 0, tree.n) {
        let Some(ExprKind::Call(c)) = tree.node_of(i).and_then(|n| n.expr()).map(|e| e.kind()) else { continue };
        let around = functions.around(i).map_or("the file".to_string(), name);
        println!("line {}: {}(…) with {} arguments, in {around}", line(&tree, i), c.callee().text().lines().next().unwrap(), c.arguments().count());
    }

    // Every node by type, with the other format.
    let file = v4::tree::Parsed::new(load(&path)).unwrap();
    let mut types = v4::types::Types::new();
    types.fill(&file.tree());
    let mut count = std::collections::BTreeMap::new();
    types.for_each(|t, _| *count.entry(format!("{t:?}")).or_insert(0) += 1);
    println!("{count:?}");
}

fn line(tree: &lab::view::Ast, i: usize) -> usize {
    tree.src[..tree.spans[i].start as usize].iter().filter(|&&c| c == b'\n').count() + 1
}
