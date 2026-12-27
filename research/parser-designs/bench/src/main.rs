//! All designs in one program. Each round lexes every file and parses it once, the way a tool reads a project; the designs take turns, and each is
//! compared with the first one round by round, so that a machine that gets slower or faster does so for all of them.
//!
//! The lexer is timed for each design on its own: next to a parser that uses more of the caches it is slower.
//!
//! Do not measure a parser by parsing one small file in a loop: the branch predictor learns the file by heart, and recursive descent then looks up to
//! 1.7 times as fast as it is.
mod clock;
mod designs;
mod input;
use clock::{Rate, Took, clocked, measured, pin, processor, tick, ticks_per_ns};
use designs::{Design, all};
use input::{File, Lang, Tape, View, collect};
use oxc_lexer::Tokens;

const HELP: &str = "bench [options] <file or directory>...
  --check          compare all trees with that of recursive descent, token by token, instead of timing
  --cold           lex and parse every file once in a new process, for every design and round: all memory is new, no branch is known
  --between <KB>   read and write so much other memory in front of every tape, like a tool that does more with a file than parse it
  --rounds <n>     (default 9)
  --quiet <a,b>    for a machine that others use, too: the cycles per token that the lexer takes when it is quiet, for each kind of file in the
                   order in which they are printed. Rounds in which it takes 7 % more do not count, and there will be more for up to 4 minutes
  --only <a,b>     only these designs; the first one is what the others are compared with
  --join <tokens>  put files together until a tape has that many tokens, for the designs that can read such tapes
  --tokens <n>     at most this many tokens per kind of file, from files picked by a hash of their paths (default 20000000)
  --min <bytes>, --max <bytes>   only files of such sizes
  --core <n>       the core to run on (default 3)";

struct Options {
    check: bool,
    cold: bool,
    /// The number of a design: what a process started by `--cold` is told.
    child: Option<usize>,
    between: usize,
    rounds: usize,
    quiet: Vec<f64>,
    only: Vec<String>,
    join: usize,
    tokens: usize,
    min: usize,
    max: usize,
    core: usize,
    paths: Vec<String>,
}

fn options() -> Options {
    let mut o =
        Options { check: false, cold: false, child: None, between: 0, rounds: 9, quiet: vec![], only: vec![], join: 0, tokens: 20_000_000, min: 0, max: usize::MAX, core: 3, paths: vec![] };
    let mut args = std::env::args().skip(1);
    let number = |v: Option<String>| -> usize { v.and_then(|v| v.replace('_', "").parse().ok()).unwrap_or_else(|| stop(HELP)) };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" => o.check = true,
            "--cold" => o.cold = true,
            "--child" => o.child = Some(number(args.next())),
            "--between" => o.between = number(args.next()),
            "--rounds" => o.rounds = number(args.next()).max(1),
            "--quiet" => o.quiet = args.next().unwrap_or_default().split(',').map(|x| x.parse().unwrap_or_else(|_| stop(HELP))).collect(),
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
    if o.paths.is_empty() && o.child.is_none() {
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
    if let Some(design) = o.child {
        return child(design);
    }
    let (rate, ns) = (Rate::new(), ticks_per_ns());
    println!("{}, {:.2} GHz{}", processor(), rate.best * ns, if pinned { "" } else { ", not tied to a core" });
    let paths = collect(&o.paths);
    let mut quiet = o.quiet.iter().copied();
    for (lang, minified) in Lang::ALL.into_iter().flat_map(|l| [(l, false), (l, true)]) {
        let mut designs: Vec<Box<dyn Design>> = all().into_iter().map(|make| make()).filter(|d| d.takes(lang)).collect();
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
        if o.cold {
            let names: Vec<&str> = designs.iter().map(|d| d.name()).collect();
            cold(&files, &names, &o, ns);
            continue;
        }
        for d in &mut designs {
            d.reserve(most);
        }
        if o.check {
            // The plainest parser is the judge.
            let judge = if lang == Lang::Js { "descent" } else { "descent-ts" };
            if let Some(i) = designs.iter().position(|d| d.name() == judge) {
                designs[..=i].rotate_right(1);
            }
            check(&files, &mut designs, o.join, &lengths);
        } else {
            time(&files, &lengths, &mut designs, &o, quiet.next(), &rate, ns);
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
        let ok = first.run(v);
        refused += !ok as usize;
        let tree = if ok { first.tree(v) } else { Vec::new() };
        for (d, c) in others.iter_mut().zip(&mut counts) {
            let taken = d.run(v);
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
        println!(
            "  {:<17} same tree {}, different {}, accepts what {} refuses {}, refuses more {}; needed recursive descent {}",
            d.name(),
            c[0],
            c[1],
            first.name(),
            c[2],
            c[3],
            c[4]
        );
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
            let lexed: Vec<Tokens> = list
                .iter()
                .map(|f| {
                    let mut t = Tokens::new();
                    f.lex(&mut t);
                    t
                })
                .collect();
            tape.fill(&list, &lexed);
            let v = View::tape(&tape);
            let fine = trees[g.clone()].iter().all(|t| t.is_some());
            let taken = d.run(v);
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
/// The lexer does the same in every round. One in which it takes so many times as long as at best was disturbed: there will be another.
const DISTURBED: f64 = 1.07;

fn time(files: &[File], lengths: &[usize], designs: &mut [Box<dyn Design>], o: &Options, quiet: Option<f64>, rate: &Rate, ns: f64) {
    let (mut tokens, mut pad) = (Tokens::new(), Vec::new());
    // Only what every design accepts; all of them know the file afterwards, which does not matter before the first round.
    let mut good = vec![true; files.len()];
    let mut fell = vec![0; designs.len()];
    for (f, good) in files.iter().zip(&mut good) {
        f.lex(&mut tokens);
        let v = View::file(f, &tokens, &mut pad);
        for (d, fell) in designs.iter_mut().zip(&mut fell) {
            *good &= d.run(v);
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
    let groups: Vec<Vec<usize>> = groups(files, lengths, o.join).into_iter().map(|g| g.filter(|&i| good[i]).collect::<Vec<_>>()).filter(|g| !g.is_empty()).collect();
    if o.join > 0 {
        println!("{} tapes", groups.len());
    }
    let most = groups.iter().map(Vec::len).max().unwrap();
    let mut lexed: Vec<Tokens> = (0..most).map(|_| Tokens::new()).collect();
    let mut tape = Tape::default();
    // Core cycles by design, round and class of size, and the ticks of whole rounds.
    let mut times: Vec<Vec<[f64; SIZES.len()]>> = vec![Vec::new(); designs.len()];
    let mut ticks: Vec<Vec<f64>> = vec![Vec::new(); designs.len()];
    let mut lexing: Vec<Vec<f64>> = vec![Vec::new(); designs.len()];
    let mut other = vec![1u8; o.between * 1024];
    let mut round = 0;
    let start = std::time::Instant::now();
    let patience = if quiet.is_some() { 240 } else { 0 };
    let known = quiet.map_or(f64::MAX, |c| c * total as f64);
    let (quiet, loudest) = loop {
        for turn in 0..designs.len() {
            let at = (turn + round) % designs.len();
            let d = &mut designs[at];
            times[at].push([0.0; SIZES.len()]);
            let (mut lex, mut parse) = (0.0, Took::default());
            for g in &groups {
                for line in other.chunks_mut(64) {
                    line[0] = line[0].wrapping_add(1);
                }
                std::hint::black_box(&mut other);
                let t = tick();
                for (&i, l) in g.iter().zip(&mut lexed) {
                    files[i].lex(l);
                }
                let spent = (tick() - t) as f64;
                lex += spent * rate.now();
                if g.len() > 1 && d.joins_files() {
                    let list: Vec<&File> = g.iter().map(|&i| &files[i]).collect();
                    tape.fill(&list, &lexed);
                    let (t, ok) = measured(rate, || d.run(View::tape(&tape)));
                    parse += t;
                    // By tokens, since nobody can say which file the time went to.
                    let all: usize = g.iter().map(|&i| lengths[i]).sum();
                    for &i in g {
                        times[at][round][class(i)] += t.cycles * lengths[i] as f64 / all as f64;
                    }
                    if ok {
                        continue;
                    }
                }
                for (&i, l) in g.iter().zip(&lexed) {
                    let (t, ok) = measured(rate, || d.run(View::file(&files[i], l, &mut pad)));
                    assert!(ok);
                    parse += t;
                    times[at][round][class(i)] += t.cycles;
                }
            }
            lexing[at].push(lex);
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
    println!("\n  {:<17} {:>12} {:>9} {:>7}   {:<22} {:<19} {}", "", "cycles/token", "ns/token", "GHz", "speed (10% to 90%)", "lexer and parser", "fell back");
    for (at, d) in designs.iter().enumerate() {
        let mid = median(took(at, at));
        let nanos = median(quiet[at].iter().map(|&r| ticks[at][r]).collect()) / ns;
        let r = ratios(&took(0, at), &took(at, at));
        println!(
            "  {:<17} {:>12.2} {:>9.2} {:>7.2}   {:<22} {:<19} {}",
            d.name(),
            per(mid, total),
            nanos / total as f64,
            mid / nanos,
            format!("{:.2}x ({:.2} to {:.2})", r.1, r.0, r.2),
            format!("{:.1} + {:.1}, {:.2}x", per(lexer(at, at), total), per(mid, total), (median(took(0, at)) + lexer(0, at)) / (mid + lexer(at, at))),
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
                let column = |of: usize| quiet[at].iter().map(|&r| times[of][r][c]).collect::<Vec<_>>();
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

/// What a process started by `--cold` does: lexes and parses the files it is told of, one after the other, and prints how many ticks the lexer,
/// creating the parser and parsing took.
fn child(design: usize) {
    let list = std::io::read_to_string(std::io::stdin()).unwrap();
    let files: Vec<File> = list.lines().map(|l| l.split_once(' ').unwrap()).map(|(module, path)| File::read(path, Some(module == "module")).unwrap()).collect();
    let (mut lexing, mut creating, mut parsing) = (0, 0, 0);
    let mut tokens = Tokens::new();
    let mut pad = Vec::new();
    let mut parser: Option<(Box<dyn Design>, usize)> = None;
    for f in &files {
        let start = tick();
        f.lex(&mut tokens);
        let lexed = tick();
        let n = tokens.token_count() + 16;
        let (d, room) = parser.get_or_insert_with(|| (all()[design](), 0));
        if *room < n {
            *room = n.max(2 * *room);
            d.reserve(*room);
        }
        creating += tick() - lexed;
        lexing += lexed - start;
        parsing += clocked(|| d.run(View::file(f, &tokens, &mut pad))).0;
    }
    println!("{lexing} {creating} {parsing}");
}

/// A tool that is started, reads every file once and ends. The files are in memory before the clock starts.
fn cold(files: &[File], names: &[&str], o: &Options, ns: f64) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let everything: Vec<&str> = all().into_iter().map(|make| make().name()).collect();
    let numbers: Vec<usize> = names.iter().map(|n| everything.iter().position(|e| e == n).unwrap()).collect();
    let list: String = files.iter().map(|f| format!("{} {}\n", if f.module { "module" } else { "script" }, f.path)).collect();
    let me = std::env::current_exe().unwrap();
    let mut times = vec![vec![Vec::new(); 4]; names.len()];
    for round in 0..o.rounds {
        for turn in 0..names.len() {
            let at = (turn + round) % names.len();
            let mut p = Command::new(&me).args(["--child", &numbers[at].to_string(), "--core", &o.core.to_string()]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
            p.stdin.take().unwrap().write_all(list.as_bytes()).unwrap();
            let out = p.wait_with_output().unwrap();
            let v: Vec<f64> = String::from_utf8_lossy(&out.stdout).split_whitespace().filter_map(|x| x.parse().ok()).collect();
            if v.len() != 3 {
                stop(&format!("{} failed", names[at]));
            }
            for (t, x) in times[at].iter_mut().zip([v[0], v[1], v[2], v.iter().sum()]) {
                t.push(x / ns / 1000.0);
            }
        }
    }
    println!("every file read once by each of {} new processes; microseconds", o.rounds);
    println!("\n  {:<17} {:>10} {:>10} {:>10} {:>10}   {:<22} together", "", "lexer", "creating", "parsing", "together", "creating and parsing");
    let work = |t: &Vec<Vec<f64>>| t[1].iter().zip(&t[2]).map(|(a, b)| a + b).collect::<Vec<_>>();
    for (n, t) in names.iter().zip(&times) {
        let v: Vec<f64> = t.iter().map(|t| median(t.clone())).collect();
        let (r, whole) = (ratios(&work(&times[0]), &work(t)), ratios(&times[0][3], &t[3]));
        println!("  {n:<17} {:>10.0} {:>10.0} {:>10.0} {:>10.0}   {:<22} {:.2}x", v[0], v[1], v[2], v[3], format!("{:.2}x ({:.2} to {:.2})", r.1, r.0, r.2), whole.1);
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
