//! `nest <parser> <shape>`: how deep a parser gets on a stack of 8 MB. Doubles the depth, each step in a
//! process of its own because running out of stack ends the process.
//! `nest <parser> <shape> <depth>`: one step; prints the tokens and exits 0 if accepted.
use lab::oracle::{Goal, Lexed};
use lab::parsers::all;
use lab::tape::Out;

/// Name, opening part, middle, closing part, start, end.
const SHAPES: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("array", "[", "1", "]", "x = ", ";"),
    ("group", "(", "1", ")", "x = ", ";"),
    ("object", "{a:", "1", "}", "x = ", ";"),
    ("call", "f(", "1", ")", "x = ", ";"),
    ("index", "a[", "1", "]", "x = ", ";"),
    ("template", "`${", "1", "}`", "x = ", ";"),
    ("not", "!", "a", "", "x = ", ";"),
    ("arrow", "a=>", "1", "", "x = ", ";"),
    ("arrow_params", "(a = ", "1", ") => a", "x = ", ";"),
    ("assign", "a=", "1", "", "x = ", ";"),
    ("power", "a**", "1", "", "x = ", ";"),
    ("cond", "a?b:", "1", "", "x = ", ";"),
    ("new", "new ", "a", "", "x = ", ";"),
    ("block", "{", ";", "}", "", ""),
    ("if", "if(a)", ";", "", "", ""),
    ("else", "if(a);else ", ";", "", "", ""),
    ("function", "function f(){", ";", "}", "", ""),
    ("class", "class A{a(){", ";", "}}", "", ""),
    ("label", "", "", "", "", ""),
    ("pattern", "[", "a", "]", "var ", " = 1;"),
    ("target", "[", "a", "]", "", " = 1;"),
    // Long, not deep: a loop has to take these.
    ("plus", "a+", "1", "", "x = ", ";"),
    ("dots", "a.", "a", "", "x = ", ";"),
    ("commas", "a,", "a", "", "x = ", ";"),
    ("statements", "a;", "", "", "", ""),
    ("tags", "", "", "``", "a?.b; x", ";"),
    ("calls", "", "", "(1)", "a?.b; x", "``;"),
    ("coalesce", "a??", "a", "", "x = ", ";"),
    ("async_params", "async (a = ", "1", ") => a", "x = ", ";"),
    ("default_object", "{a = ", "1", "}", "(", " = 1);"),
    ("computed", "{[", "a", "]: a}", "(", " = 1);"),
    ("class_extends", "class extends ", "a", " {}", "x = ", ";"),
    ("members", "a.", "a", "", "", " = 1;"),
    ("not_group", "(!", "a", ")", "x = ", ";"),
    ("class_target", "class extends (", "a", ") {}.a = 1", "x = ", ";"),
    ("func_target", "function () { x = ", "a", "}.a = 1", "x = ", ";"),
    ("index_target", "a[", "a", "].a = 1", "x = ", ";"),
    ("async_calls", "async(", "a", ")", "x = ", ";"),
    ("coalesce_groups", "(", "a", " ?? a)", "x = ", ";"),
];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let Some(shape) = a.get(2) else {
        println!("{}", SHAPES.iter().map(|s| s.0).collect::<Vec<_>>().join(" "));
        return;
    };
    let (_, open, middle, close, start, end) = *SHAPES.iter().find(|s| s.0 == shape.as_str()).expect("unknown shape");
    if let Some(depth) = a.get(3) {
        let depth: usize = depth.parse().unwrap();
        let text = if shape == "label" {
            (0..depth).map(|i| format!("a{i}:")).collect::<String>() + ";"
        } else {
            format!("{start}{}{middle}{}{end}", open.repeat(depth), close.repeat(depth))
        };
        let x = Lexed::new("nest", &text, Goal::Script);
        let t = x.tape();
        let mut out = Out::with_len(t.n);
        let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
        let ok = p.parse(&t, &mut out);
        println!("{} tokens", t.n);
        std::process::exit(!ok as i32);
    }
    let run = |depth: usize| {
        let o = std::process::Command::new(&a[0]).args([&a[1], shape, &depth.to_string()]).output().unwrap();
        (o.status.success(), o.status.code())
    };
    // The largest depth that works, to about 2%.
    let (mut good, mut bad) = (0, 1 << 21);
    let mut code = None;
    let mut d = 1024;
    while good * 51 / 50 < bad && d <= 1 << 21 {
        let (ok, c) = run(d);
        if ok {
            good = d;
            d = if bad == 1 << 21 { d * 2 } else { (good + bad) / 2 };
        } else {
            (bad, code) = (d, c);
            d = (good + bad) / 2;
        }
        if d == good || d > 1 << 21 {
            break;
        }
    }
    let how = match code {
        _ if bad == 1 << 21 && code.is_none() && good >= 1 << 20 => "no limit found".to_string(),
        None => "then the process is killed (stack)".to_string(),
        Some(c) => format!("then it refuses (exit code {c})"),
    };
    println!("{:<6} {shape:<13} depth {good:>8}, {how}", a[1]);
}
