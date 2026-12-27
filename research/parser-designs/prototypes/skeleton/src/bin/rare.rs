//! `rare <file>...`: every line of the files is a source of its own (`\n` stands for a line break, lines starting
//! with `//!` are skipped, .mjs files hold modules). Compares the parsers in ONLY with recursive descent.
use lab::input::Input;
use lab::lean::Tree;
use lab::parsers::all;
use lab::roles as r;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let verbose = std::env::var("VERBOSE").is_ok();
    for p in &mut all() {
        let (mut same, mut refused, mut differ, mut invalid, mut accepts) = (0, 0, 0, 0, 0);
        for path in std::env::args().skip(1) {
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("//!")) {
                let mut bytes = line.replace("\\n", "\n").into_bytes();
                let len = bytes.len();
                bytes.resize(len + oxc_lexer::PAD, 0);
                let input = Input { name: String::new(), bytes, len, module: path.ends_with(".mjs") };
                lex(&input, &mut tokens);
                let pad = pad_kinds(&tokens);
                let t = tape(&input, &tokens, &pad);
                let (mut a, mut b) = (Out::with_len(t.n), Out::with_len(t.n));
                let ok = lab::rd::parse(&t, &mut a).is_ok();
                let short: String = line.chars().take(110).collect();
                match (ok, p.parse(&t, &mut b)) {
                    (false, false) => invalid += 1,
                    (true, false) => {
                        refused += 1;
                        println!("{} refuses {short}", p.name());
                    }
                    (false, true) => {
                        accepts += 1;
                        if verbose {
                            println!("{} accepts what rd refuses: {short}", p.name());
                        }
                    }
                    (true, true) => {
                        let p = &*p;
                        let tree = p.lanes().map(|(depth, level)| Tree { t: &t, role: &b.role, link: &b.link, depth, level, norm: p.norm(), comma: p.levels().0, term: p.levels().1 });
                        let bad = (0..t.n).find_map(|i| {
                            let (x, y) = (r::NORM[a.role[i] as usize], p.norm()[b.role[i] as usize]);
                            let have = if x == y && r::HAS_LINK[x as usize] { tree.as_ref().map_or(b.link[i] as usize, |t| t.full_link(i)) } else { a.link[i] as usize };
                            (x != y || have != a.link[i] as usize)
                                .then(|| format!("token {i} `{}`: rd {} {}, here {} {}", t.text(i), r::NAMES[x as usize], a.link[i], r::NAMES[y as usize], have))
                        });
                        match bad {
                            Some(w) => {
                                differ += 1;
                                println!("{} DIFFERS {w}: {short}", p.name());
                            }
                            None => same += 1,
                        }
                    }
                }
            }
        }
        println!("== {}: same {same}, differ {differ}, refused {refused}, both refuse {invalid}, accepts more {accepts}", p.name());
    }
}
