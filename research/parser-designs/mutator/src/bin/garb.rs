//! `garb <parser> <module: 0|1> <times> <program>..`: how often a parser accepts a program when its output holds random leftovers before; prints two of the seeds.
use mutator::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut p = parsers().into_iter().find(|p| p.name() == a[1]).expect("unknown parser");
    p.reserve(SIZE);
    let mut h = Harness::default();
    let module = a[2] == "1";
    let times: u64 = a[3].parse().unwrap();
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    for text in &a[4..] {
        if !h.lex(text.replace("\\n", "\n").as_bytes(), module) {
            println!("   the lexer refuses {text}");
            continue;
        }
        let rd = h.rd().is_ok();
        let (mut yes, mut seeds) = (0, Vec::new());
        for _ in 0..times {
            let x = rng.next();
            if h.run_on_garbage(p.as_mut(), x) {
                yes += 1;
                if seeds.len() < 2 && !rd {
                    seeds.push(x);
                }
            }
        }
        println!("{} accepts {yes} of {times}, rd {rd}: {text} {seeds:x?}", a[1]);
    }
}
