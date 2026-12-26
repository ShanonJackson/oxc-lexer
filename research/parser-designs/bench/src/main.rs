//! All designs in one program. Each round lexes every file and parses it once, the way a tool reads a project; the designs take turns, and each is
//! compared with the first one round by round, so that a machine that gets slower or faster does so for all of them.
//!
//! Do not measure a parser by parsing one small file in a loop: the branch predictor learns the file by heart, and recursive descent then looks up to
//! 1.7 times as fast as it is.
mod clock;
mod designs;
mod input;
use clock::{cycles_per_tick, pin, processor, tick, ticks_per_ns};
use designs::{Design, all};
use input::{File, Lang, Tape, View, collect};
use oxc_lexer::Tokens;

const HELP: &str = "bench [options] <file or directory>...
  --check          compare all trees with that of recursive descent, token by token, instead of timing
  --rounds <n>     (default 9)
  --only <a,b>     only these designs; the first one is what the others are compared with
  --join <tokens>  put files together until a tape has that many tokens, for the designs that can read such tapes
  --tokens <n>     at most this many tokens per kind of file, from files picked by a hash of their paths (default 20000000)
  --min <bytes>, --max <bytes>   only files of such sizes
  --core <n>       the core to run on (default 3)";

struct Options {
    check: bool,
    rounds: usize,
    only: Vec<String>,
    join: usize,
    tokens: usize,
    min: usize,
    max: usize,
    core: usize,
    paths: Vec<String>,
}

fn options() -> Options {
    let mut o = Options { check: false, rounds: 9, only: vec![], join: 0, tokens: 20_000_000, min: 0, max: usize::MAX, core: 3, paths: vec![] };
    let mut args = std::env::args().skip(1);
    let number = |v: Option<String>| -> usize { v.and_then(|v| v.replace('_', "").parse().ok()).unwrap_or_else(|| stop(HELP)) };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" => o.check = true,
            "--rounds" => o.rounds = number(args.next()).max(1),
            "--join" => o.join = number(args.next()),
            "--tokens" => o.tokens = number(args.next()),
            "--min" => o.min = number(args.next()),
            "--max" => o.max = number(args.next()),
            "--core" => o.core = number(args.next()),
            "--only" => o.only = args.next().unwrap_or_default().split(',').map(String::from).collect(),
            _ if a.starts_with("--") => stop(HELP),
            _ => o.paths.push(a),
        }
    }
    if o.paths.is_empty() {
        stop(HELP);
    }
    o
}

fn stop(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2)
}

fn main() {
    if !std::is_x86_feature_detected!("avx2") || !std::is_x86_feature_detected!("bmi2") {
        stop("this needs AVX2 and BMI2");
    }
    let o = options();
    let pinned = pin(o.core);
    let (cycles, ns) = (cycles_per_tick(), ticks_per_ns());
    println!("{}, {:.2} GHz{}", processor(), cycles * ns, if pinned { "" } else { ", not tied to a core" });
    let paths = collect(&o.paths);
    for (lang, minified) in Lang::ALL.into_iter().flat_map(|l| [(l, false), (l, true)]) {
        let mut designs: Vec<Box<dyn Design>> = all().into_iter().filter(|d| d.takes(lang)).collect();
        if !o.only.is_empty() {
            designs.retain(|d| o.only.iter().any(|n| n == d.name()));
            designs.sort_by_key(|d| o.only.iter().position(|n| n == d.name()));
        }
        if designs.is_empty() {
            continue;
        }
        let (mut files, mut lengths, mut total, mut left_out) = (Vec::new(), Vec::new(), 0, 0);
        let mut tokens = Tokens::new();
        for path in paths.iter().filter(|p| Lang::of(p) == Some(lang)) {
            if total >= o.tokens {
                left_out += 1;
                continue;
            }
            let Some(f) = File::load(path) else { continue };
            if f.minified != minified || !(o.min..=o.max).contains(&f.len) || std::str::from_utf8(&f.bytes[..f.len]).is_err() {
                continue;
            }
            f.lex(&mut tokens);
            total += tokens.token_count();
            lengths.push(tokens.token_count());
            files.push(f);
        }
        if files.is_empty() {
            continue;
        }
        if o.join > 0 {
            // A tape holds modules or scripts, not both.
            let mut both: Vec<(File, usize)> = files.into_iter().zip(lengths).collect();
            both.sort_by_key(|(f, _)| f.module);
            (files, lengths) = both.into_iter().unzip();
        }
        let bytes: usize = files.iter().map(|f| f.len).sum();
        println!("\n{}{}: {} files, {} tokens, {} bytes", lang.name(), if minified { ", minified" } else { "" }, files.len(), total, bytes);
        if left_out > 0 {
            println!("({left_out} more files were not looked at, see --tokens)");
        }
        let most = lengths.iter().copied().max().unwrap().max(o.join) + files.len().min(o.join) + 16;
        for d in &mut designs {
            d.reserve(most);
        }
        if o.check {
            check(&files, &mut designs, o.join, &lengths);
        } else {
            time(&files, &lengths, &mut designs, &o, cycles, ns);
        }
    }
}

/// Files that go on one tape, one after the other. The last one of a tape makes it longer than `join` only if it is alone.
fn groups(files: &[File], lengths: &[usize], join: usize) -> Vec<std::ops::Range<usize>> {
    let mut v: Vec<std::ops::Range<usize>> = Vec::new();
    let mut size = 0;
    for i in 0..files.len() {
        match v.last_mut() {
            Some(g) if size + lengths[i] < join && files[g.start].module == files[i].module => g.end = i + 1,
            _ => {
                v.push(i..i + 1);
                size = 0;
            }
        }
        size += lengths[i] + 1;
    }
    v
}

fn check(files: &[File], designs: &mut [Box<dyn Design>], join: usize, lengths: &[usize]) {
    let (first, others) = designs.split_first_mut().unwrap();
    let (mut tokens, mut pad) = (Tokens::new(), Vec::new());
    let mut trees = Vec::new();
    let mut counts = vec![[0usize; 5]; others.len()];
    let mut refused = 0;
    let mut shown = 0;
    for f in files {
        f.lex(&mut tokens);
        let v = View::file(f, &tokens, &mut pad);
        let ok = first.run(v).1;
        refused += !ok as usize;
        let tree = if ok { first.tree(v) } else { Vec::new() };
        for (d, c) in others.iter_mut().zip(&mut counts) {
            let taken = d.run(v).1;
            c[4] += (taken && d.fell_back()) as usize;
            match (ok, taken) {
                (true, true) => {
                    let mine = d.tree(v);
                    let bad = (0..v.n).find(|&i| tree[i].0 != mine[i].0 || matches!((tree[i].1, mine[i].1), (Some(a), Some(b)) if a != b));
                    c[bad.is_some() as usize] += 1;
                    if let Some(i) = bad
                        && shown < 20
                    {
                        shown += 1;
                        println!("  {}: {} token {i} `{}`: {:?} instead of {:?}", d.name(), f.path, v.text(i), mine[i], tree[i]);
                    }
                }
                (false, true) => c[2] += 1,
                (true, false) => c[3] += 1,
                (false, false) => {}
            }
        }
        if join > 0 {
            trees.push(ok.then_some(tree));
        }
    }
    println!("  {:<17} refuses {refused}", first.name());
    for (d, c) in others.iter().zip(&counts) {
        println!("  {:<17} same tree {}, different {}, accepts what {} refuses {}, refuses more {}; needed recursive descent {}", d.name(), c[0], c[1], first.name(), c[2], c[3], c[4]);
    }
    if join == 0 {
        return;
    }
    // The same files on common tapes.
    let mut tape = Tape::default();
    for d in others.iter_mut().filter(|d| d.joins_files()) {
        let (mut same, mut wrong, mut apart) = (0, 0, 0);
        for g in groups(files, lengths, join) {
            let list: Vec<&File> = files[g.clone()].iter().collect();
            let lexed: Vec<Tokens> = list.iter().map(|f| { let mut t = Tokens::new(); f.lex(&mut t); t }).collect();
            tape.fill(&list, &lexed);
            let v = View::tape(&tape);
            let fine = trees[g.clone()].iter().all(|t| t.is_some());
            let taken = d.run(v).1;
            if !taken {
                apart += 1;
                continue;
            }
            let mine = d.tree(v);
            let mut at = 0;
            let mut ok = fine;
            for tree in trees[g].iter().flatten() {
                ok &= tree.iter().zip(&mine[at..]).all(|(a, b)| a.0 == b.0 && !matches!((a.1, b.1), (Some(x), Some(y)) if x + at != y));
                at += tree.len() + 1;
            }
            if ok { same += 1 } else { wrong += 1 }
        }
        println!("  {:<17} on common tapes: same trees {same}, different or refused by {} {wrong}, not accepted as a whole {apart}", d.name(), first.name());
    }
}

const SIZES: [usize; 4] = [6_000, 60_000, 600_000, usize::MAX];

fn time(files: &[File], lengths: &[usize], designs: &mut [Box<dyn Design>], o: &Options, cycles: f64, ns: f64) {
    let (mut tokens, mut pad) = (Tokens::new(), Vec::new());
    // Only what every design accepts; all of them know the file afterwards, which does not matter before the first round.
    let mut good = vec![true; files.len()];
    let mut fell = vec![0; designs.len()];
    for (f, good) in files.iter().zip(&mut good) {
        f.lex(&mut tokens);
        let v = View::file(f, &tokens, &mut pad);
        for (d, fell) in designs.iter_mut().zip(&mut fell) {
            *good &= d.run(v).1;
            *fell += d.fell_back() as usize;
        }
    }
    let refused = good.iter().filter(|g| !**g).count();
    if refused > 0 {
        println!("({refused} files left out that not every design accepts)");
    }
    let mut class_tokens = [0; SIZES.len()];
    let class = |i: usize| SIZES.iter().position(|&s| files[i].len <= s).unwrap();
    for i in (0..files.len()).filter(|&i| good[i]) {
        class_tokens[class(i)] += lengths[i];
    }
    let total: usize = class_tokens.iter().sum();
    let kept_bytes: usize = files.iter().zip(&good).filter(|g| *g.1).map(|f| f.0.len).sum();
    let groups: Vec<Vec<usize>> = groups(files, lengths, o.join).into_iter().map(|g| g.filter(|&i| good[i]).collect::<Vec<_>>()).filter(|g| !g.is_empty()).collect();
    if o.join > 0 {
        println!("{} tapes", groups.len());
    }
    let most = groups.iter().map(Vec::len).max().unwrap();
    let mut lexed: Vec<Tokens> = (0..most).map(|_| Tokens::new()).collect();
    let mut tape = Tape::default();
    // By design, round and class of size.
    let mut times = vec![vec![[0u64; SIZES.len()]; o.rounds]; designs.len()];
    let mut lexing = Vec::new();
    for round in 0..o.rounds {
        for turn in 0..designs.len() {
            let at = (turn + round) % designs.len();
            let d = &mut designs[at];
            let mut lex = 0;
            for g in &groups {
                let t = tick();
                for (&i, l) in g.iter().zip(&mut lexed) {
                    files[i].lex(l);
                }
                lex += tick() - t;
                if g.len() > 1 && d.joins_files() {
                    let list: Vec<&File> = g.iter().map(|&i| &files[i]).collect();
                    tape.fill(&list, &lexed);
                    let (t, ok) = d.run(View::tape(&tape));
                    // By tokens, since nobody can say which file the time went to.
                    let all: usize = g.iter().map(|&i| lengths[i]).sum();
                    for &i in g {
                        times[at][round][class(i)] += (t as f64 * lengths[i] as f64 / all as f64) as u64;
                    }
                    if ok {
                        continue;
                    }
                }
                for (&i, l) in g.iter().zip(&lexed) {
                    let (t, ok) = d.run(View::file(&files[i], l, &mut pad));
                    assert!(ok);
                    times[at][round][class(i)] += t;
                }
            }
            lexing.push(lex);
        }
    }
    lexing.sort_unstable();
    let per = |ticks: f64, tokens: usize| ticks * cycles / tokens as f64;
    let lexer = lexing[lexing.len() / 2] as f64;
    let sums: Vec<Vec<f64>> = times.iter().map(|r| r.iter().map(|c| c.iter().sum::<u64>() as f64).collect()).collect();
    println!("the lexer takes {:.1} cycles per token", per(lexer, total));
    println!("\n  {:<17} {:>12} {:>9} {:>7}   {:<22} {:<15} {}", "", "cycles/token", "ns/token", "GB/s", "speed (10% to 90%)", "with the lexer", "fell back");
    for (at, d) in designs.iter().enumerate() {
        let mid = median(sums[at].clone());
        let r = ratios(&sums[0], &sums[at]);
        println!(
            "  {:<17} {:>12.2} {:>9.2} {:>7.2}   {:<22} {:<15} {}",
            d.name(),
            per(mid, total),
            mid / ns / total as f64,
            kept_bytes as f64 / (mid / ns),
            format!("{:.2}x ({:.2} to {:.2})", r.1, r.0, r.2),
            format!("{:.1}, {:.2}x", per(mid + lexer, total), (median(sums[0].clone()) + lexer) / (mid + lexer)),
            fell[at]
        );
    }
    let used: Vec<usize> = (0..SIZES.len()).filter(|&c| class_tokens[c] > 0).collect();
    if used.len() > 1 {
        println!("\n  by the size of the files");
        print!("  {:<17}", "");
        for &c in &used {
            print!(" {:>17}", ["up to 6 KB", "up to 60 KB", "up to 600 KB", "larger"][c]);
        }
        print!("\n  {:<17}", "tokens");
        for &c in &used {
            print!(" {:>17}", class_tokens[c]);
        }
        println!();
        for (at, d) in designs.iter().enumerate() {
            print!("  {:<17}", d.name());
            for &c in &used {
                let column = |at: usize| times[at].iter().map(|r| r[c] as f64).collect::<Vec<_>>();
                print!(" {:>10.2} {:>5.2}x", per(median(column(at)), class_tokens[c]), ratios(&column(0), &column(at)).1);
            }
            println!();
        }
    }
    println!();
    for d in designs.iter() {
        println!("  {:<17} {}", d.name(), d.about());
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
/// How much faster `b` is than `a`, round by round: the 10th, 50th and 90th percentile.
fn ratios(a: &[f64], b: &[f64]) -> (f64, f64, f64) {
    let mut v: Vec<f64> = a.iter().zip(b).map(|(a, b)| a / b).collect();
    v.sort_by(f64::total_cmp);
    (v[v.len() / 10], v[v.len() / 2], v[v.len() - 1 - v.len() / 10])
}
