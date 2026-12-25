//! `cases <parser> [file]...`: every line of cases/*.txt (or the files given) as a script and as a module, judged by the
//! parser, recursive descent and oxc_parser. Prints where they disagree.
use lab::parsers::all;
use vfuzz::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    p.reserve(SIZE);
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(200);
    let mut h = Harness::default();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/cases");
    let files: Vec<String> = if a.len() > 2 {
        a[2..].to_vec()
    } else {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path().to_str().unwrap().to_string()).collect();
        v.sort();
        v
    };
    let names = [
        "FALSE ACCEPT: the parser accepts, rd refuses",
        "the parser accepts, only oxc_parser refuses",
        "FALSE REFUSAL: rd and oxc_parser accept",
        "WRONG TREE",
        "rd accepts, oxc_parser refuses (the parser refuses too)",
        "rd refuses, oxc_parser accepts",
    ];
    let mut lists: Vec<Vec<String>> = vec![Vec::new(); names.len()];
    let mut counts = [0usize; 4];
    watchdog();
    for f in files {
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            if line.trim().is_empty() || line.starts_with("//#") {
                continue;
            }
            let text = line.replace("\\n", "\n");
            for module in [false, true] {
                let what = if module { "module" } else { "script" };
                if !h.lex(text.as_bytes(), module) {
                    counts[0] += 1;
                    continue;
                }
                let rd = h.rd().is_ok();
                let v = h.run(p.as_mut());
                let oxc = h.oxc();
                counts[1] += 1;
                counts[2] += (rd && oxc.is_none()) as usize;
                counts[3] += v as usize;
                let msg = format!("{what} {line}    [{}]", oxc.clone().unwrap_or_default());
                match (v, rd, oxc.is_none()) {
                    (true, false, _) => lists[0].push(msg),
                    (true, true, false) => lists[1].push(msg),
                    (false, true, true) => lists[2].push(format!("{msg} {}", p.why())),
                    (false, true, false) => lists[4].push(msg),
                    (_, false, true) => lists[5].push(msg),
                    (true, true, true) => {
                        if let Some(d) = h.difference(p.as_ref()) {
                            lists[3].push(format!("{msg} {d}"));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    println!("{} programs, {} more with lexer errors; {} valid for rd and oxc_parser, {} accepted by {}", counts[1], counts[0], counts[2], counts[3], a[1]);
    for (n, l) in names.iter().zip(&lists) {
        println!("--- {n}: {}", l.len());
        for m in l.iter().take(show) {
            println!("  {m}");
        }
    }
}
