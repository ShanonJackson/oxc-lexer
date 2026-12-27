//! Parsers that write `oxc_ast`, side by side. Each round lexes every file and parses it once, the way a tool reads a project; the designs take turns,
//! and each is compared with the first one round by round, so that a machine that gets slower or faster does so for all of them.
//!
//! `--check` compares the trees with those of `oxc_parser` instead. That one is never timed here, unless `--oxc` asks for it.
mod check;
mod clock;
mod designs;
mod input;
mod leaves;
mod programs;
use ast_common::{Design, Input};
use clock::{Rate, Took, pin, processor, tick, ticks_per_ns};
use input::{File, Lang, collect};
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;

const HELP: &str = "ast-bench [options] <file or directory>...
  --check          compare all trees with those of oxc_parser instead of timing. LAX=1 lists what is accepted against its will
  --cases <file>   the same for a list of small programs, one in a line
  --programs <file> the same for programs from the grammar: DUMP=2 NOOXC=1 gram js,ts,tsx,dts <seconds> <seed> > file (`generator/src/bin/gram.rs`)
  --fuzz <seconds> the same for damaged pieces of the files; --seed <n> starts elsewhere, --long takes pieces of up to 3,000 tokens
                   and shows programs as they are, here and with --programs, instead of the shortest one with the same mistake
  --show <n>       at most so many differences for each design (default 5); of small programs all other trees and crashes are shown in any case
  --oxc            time oxc_parser as well, which includes its own lexer
  --rounds <n>     (default 9)
  --quiet <a,b>    for a machine that others use, too: the cycles per token that the lexer takes when it is quiet, for each kind of file in the
                   order in which they are printed. Rounds in which it takes 7 % more do not count, and there will be more for up to 4 minutes
  --only <a,b>     only these designs; the first one is what the others are compared with
  --tokens <n>     at most this many tokens per kind of file, from files picked by a hash of their paths (default 20000000)
  --min <bytes>, --max <bytes>   only files of such sizes
  --core <n>       the core to run on (default 3)";

struct Options {
    check: bool,
    cases: Vec<String>,
    programs: Vec<String>,
    fuzz: usize,
    seed: usize,
    long: bool,
    show: usize,
    oxc: bool,
    rounds: usize,
    quiet: Vec<f64>,
    only: Vec<String>,
    tokens: usize,
    min: usize,
    max: usize,
    core: usize,
    paths: Vec<String>,
}

fn options() -> Options {
    let mut o =
        Options { check: false, cases: vec![], programs: vec![], fuzz: 0, seed: 1, long: false, show: 5, oxc: false, rounds: 9, quiet: vec![], only: vec![], tokens: 20_000_000, min: 0, max: usize::MAX, core: 3, paths: vec![] };
    let mut args = std::env::args().skip(1);
    let number = |v: Option<String>| -> usize { v.and_then(|v| v.replace('_', "").parse().ok()).unwrap_or_else(|| stop(HELP)) };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" => o.check = true,
            "--cases" => o.cases.extend(args.next()),
            "--programs" => o.programs.extend(args.next()),
            "--fuzz" => o.fuzz = number(args.next()),
            "--seed" => o.seed = number(args.next()),
            "--long" => o.long = true,
            "--show" => o.show = number(args.next()),
            "--oxc" => o.oxc = true,
            "--rounds" => o.rounds = number(args.next()).max(1),
            "--quiet" => o.quiet = args.next().unwrap_or_default().split(',').map(|x| x.parse().unwrap_or_else(|_| stop(HELP))).collect(),
            "--tokens" => o.tokens = number(args.next()),
            "--min" => o.min = number(args.next()),
            "--max" => o.max = number(args.next()),
            "--core" => o.core = number(args.next()),
            "--only" => o.only = args.next().unwrap_or_default().split(',').map(String::from).collect(),
            _ if a.starts_with("--") => stop(HELP),
            _ => o.paths.push(a),
        }
    }
    if o.paths.is_empty() && o.cases.is_empty() && o.programs.is_empty() {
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
    ast_common::raw::verify();
    let o = options();
    if !o.cases.is_empty() || !o.programs.is_empty() {
        let mut designs = designs::all();
        designs.retain(|d| o.only.is_empty() || o.only.iter().any(|n| n == d.name()));
        let wrong = o.cases.iter().fold(false, |wrong, f| programs::cases(f, &mut designs, o.show) | wrong);
        let wrong = o.programs.iter().fold(wrong, |wrong, f| programs::generated(f, &mut designs, o.long, o.show) | wrong);
        std::process::exit(wrong as i32);
    }
    let untimed = o.check || o.fuzz > 0;
    let pinned = !untimed && pin(o.core);
    let (rate, ns) = (Rate::new(), if untimed { 1.0 } else { ticks_per_ns() });
    if !untimed {
        println!("{}, {:.2} GHz{}", processor(), rate.best * ns, if pinned { "" } else { ", not tied to a core" });
    }
    let paths = collect(&o.paths);
    let mut quiet = o.quiet.iter().copied();
    let mut wrong = false;
    for (lang, minified) in Lang::ALL.into_iter().flat_map(|l| [(l, false), (l, true)]) {
        let (mut files, mut lengths, mut total, mut left_out) = (Vec::new(), Vec::new(), 0, 0);
        let mut tokens = Tokens::new();
        for path in paths.iter().filter(|p| Lang::of(p) == Some(lang)) {
            if total >= o.tokens {
                left_out += 1;
                continue;
            }
            let Some(f) = File::load(path) else { continue };
            if f.minified != minified || !(o.min..=o.max).contains(&f.len) {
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
        let mut designs = designs::all();
        if o.only.iter().any(|n| n == "leaves") {
            designs.push(Box::new(leaves::Only::default()));
        }
        if o.oxc || o.only.iter().any(|n| n == "oxc_parser") {
            designs.push(Box::new(designs::Judge));
        }
        designs.retain(|d| files.iter().all(|f| d.takes(f.source_type)));
        if !o.only.is_empty() {
            designs.retain(|d| o.only.iter().any(|n| n == d.name()));
            designs.sort_by_key(|d| o.only.iter().position(|n| n == d.name()));
        }
        if designs.is_empty() {
            continue;
        }
        let bytes: usize = files.iter().map(|f| f.len).sum();
        println!("\n{}{}: {} files, {} tokens, {} bytes", lang.name(), if minified { ", minified" } else { "" }, files.len(), total, bytes);
        if left_out > 0 {
            println!("({left_out} more files were not looked at, see --tokens)");
        }
        if o.fuzz > 0 {
            wrong |= programs::fuzz(&files, &mut designs, o.fuzz as u64, o.seed as u64, o.long, o.show);
        } else if o.check {
            if o.only.is_empty() || o.only.iter().any(|n| n == "leaves") {
                wrong |= leaves::check(&files, o.show);
            }
            designs.retain(|d| d.name() != "leaves");
            for (d, t) in designs.iter().map(|d| d.name()).collect::<Vec<_>>().into_iter().zip(check::check(&files, &mut designs, o.show)) {
                println!(
                    "  {d:<17} same tree {}, different {}, refuses more {}, accepts what oxc_parser refuses {}; {} nodes",
                    t.same, t.different, t.stricter, t.laxer, t.nodes
                );
                wrong |= t.different + t.stricter > 0;
            }
        } else {
            time(&files, &lengths, &mut designs, &o, quiet.next(), &rate, ns);
        }
    }
    if wrong {
        std::process::exit(1);
    }
}

const SIZES: [usize; 4] = [6_000, 60_000, 600_000, usize::MAX];
/// The lexer does the same in every round. One in which it takes so many times as long as at best was disturbed: there will be another.
const DISTURBED: f64 = 1.07;

/// Lexes and parses one file; what each of the two took. The rate of the clock is measured in front of the parser and behind it.
fn once(f: &File, d: &mut dyn Design, tokens: &mut Tokens, pad: &mut Vec<u8>, allocator: &mut Allocator, rate: &Rate) -> (Took, Took, bool) {
    allocator.reset();
    let t = tick();
    f.lex(tokens);
    let lexed = (tick() - t) as f64;
    let before = rate.now();
    let t = tick();
    // SAFETY: the file has zeros at its end, and these are its tokens.
    let input = unsafe { Input::new(f.text(), allocator, tokens, f.source_type, pad) };
    let ok = std::hint::black_box(&d.parse(&input)).is_ok();
    let parsed = (tick() - t) as f64;
    let mean = (before + rate.now()) / 2.0;
    (Took { ticks: lexed, cycles: lexed * before }, Took { ticks: parsed, cycles: parsed * mean }, ok)
}

fn time(files: &[File], lengths: &[usize], designs: &mut [Box<dyn Design>], o: &Options, quiet: Option<f64>, rate: &Rate, ns: f64) {
    let (mut tokens, mut pad) = (Tokens::new(), Vec::new());
    // The arena is used again for every file, so that its memory has been touched before.
    let mut allocator = Allocator::default();
    // Only what every design accepts; all of them know the file afterwards, which does not matter before the first round.
    let good: Vec<bool> = files.iter().map(|f| designs.iter_mut().all(|d| once(f, &mut **d, &mut tokens, &mut pad, &mut allocator, rate).2)).collect();
    let refused = good.iter().filter(|g| !**g).count();
    if refused > 0 {
        println!("({refused} files left out that not every design accepts)");
    }
    let mut class_tokens = [0; SIZES.len()];
    let class = |i: usize| SIZES.iter().position(|&s| files[i].len <= s).unwrap();
    let list: Vec<usize> = (0..files.len()).filter(|&i| good[i]).collect();
    for &i in &list {
        class_tokens[class(i)] += lengths[i];
    }
    let total: usize = class_tokens.iter().sum();
    // Core cycles by design, round and class of size, and the ticks of whole rounds.
    let mut times: Vec<Vec<[f64; SIZES.len()]>> = vec![Vec::new(); designs.len()];
    let mut ticks: Vec<Vec<f64>> = vec![Vec::new(); designs.len()];
    let mut lexing: Vec<Vec<f64>> = vec![Vec::new(); designs.len()];
    let mut round = 0;
    let start = std::time::Instant::now();
    let patience = if quiet.is_some() { 240 } else { 0 };
    let known = quiet.map_or(f64::MAX, |c| c * total as f64);
    let (quiet, loudest) = loop {
        for turn in 0..designs.len() {
            let at = (turn + round) % designs.len();
            let d = &mut designs[at];
            times[at].push([0.0; SIZES.len()]);
            let (mut lex, mut parse) = (Took::default(), Took::default());
            for &i in &list {
                let (a, b, ok) = once(&files[i], &mut **d, &mut tokens, &mut pad, &mut allocator, rate);
                assert!(ok);
                lex += a;
                parse += b;
                times[at][round][class(i)] += b.cycles;
            }
            lexing[at].push(lex.cycles);
            ticks[at].push(parse.ticks);
        }
        round += 1;
        // By design: how much longer than at best the lexer took next to it and next to the first design, the quietest rounds first.
        let best: Vec<f64> = lexing.iter().map(|l| l.iter().copied().fold(known, f64::min)).collect();
        let loud = |at: usize, r: usize| (lexing[at][r] / best[at]).max(lexing[0][r] / best[0]);
        let quietest = |at: usize| {
            let mut v: Vec<usize> = (0..round).collect();
            v.sort_by(|&a, &b| loud(at, a).total_cmp(&loud(at, b)));
            v.truncate(o.rounds);
            v
        };
        let quiet: Vec<Vec<usize>> = (0..designs.len()).map(quietest).collect();
        let loudest = quiet.iter().enumerate().map(|(at, v)| loud(at, v[v.len() - 1])).fold(1.0, f64::max);
        if round >= o.rounds && (loudest <= DISTURBED || round >= 4 * o.rounds && start.elapsed().as_secs() >= patience) {
            break (quiet, loudest);
        }
    };
    if round > o.rounds {
        println!("of {round} rounds the {} quietest count for each design; in these the lexer took up to {loudest:.2} times as long as at best", o.rounds);
    }
    let per = |cycles: f64, tokens: usize| cycles / tokens as f64;
    let sum = |c: &[f64; SIZES.len()]| c.iter().sum::<f64>();
    // What design `of` took in the rounds that count for design `at`.
    let lexer = |of: usize, at: usize| median(quiet[at].iter().map(|&r| lexing[of][r]).collect());
    let took = |of: usize, at: usize| -> Vec<f64> { quiet[at].iter().map(|&r| sum(&times[of][r])).collect() };
    println!("the lexer takes {:.1} cycles per token", per(median((0..designs.len()).map(|at| lexer(at, at)).collect()), total));
    println!("\n  {:<17} {:>12} {:>9} {:>7}   {:<22} {}", "", "cycles/token", "ns/token", "GHz", "speed (10% to 90%)", "lexer and parser");
    for (at, d) in designs.iter().enumerate() {
        let mid = median(took(at, at));
        let nanos = median(quiet[at].iter().map(|&r| ticks[at][r]).collect()) / ns;
        let r = ratios(&took(0, at), &took(at, at));
        println!(
            "  {:<17} {:>12.2} {:>9.2} {:>7.2}   {:<22} {}",
            d.name(),
            per(mid, total),
            nanos / total as f64,
            mid / nanos,
            format!("{:.2}x ({:.2} to {:.2})", r.1, r.0, r.2),
            format!("{:.1} + {:.1}, {:.2}x", per(lexer(at, at), total), per(mid, total), (median(took(0, at)) + lexer(0, at)) / (mid + lexer(at, at))),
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
                let column = |of: usize| quiet[at].iter().map(|&r| times[of][r][c]).collect::<Vec<_>>();
                print!(" {:>10.2} {:>5.2}x", per(median(column(at)), class_tokens[c]), ratios(&column(0), &column(at)).1);
            }
            println!();
        }
    }
    println!();
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The ratios of two series round by round: near the lowest, the middle, near the highest.
fn ratios(a: &[f64], b: &[f64]) -> (f64, f64, f64) {
    let mut v: Vec<f64> = a.iter().zip(b).map(|(a, b)| a / b).collect();
    v.sort_by(f64::total_cmp);
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    (at(0.1), at(0.5), at(0.9))
}
