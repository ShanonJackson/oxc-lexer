//! What each pass takes: cycles per token, the median of all rounds. Every file is lexed and parsed once per round, as in `ast-bench`, and the designs take
//! turns.
//!
//! `costs [--only <design>,..] [--rounds <n>] [--tokens <n>] [--blocks <n>,..] [--sizes <min> <max>] <file or directory>...`
//!
//! `--blocks` says how many tokens go through the passes behind the automaton at a time, `--sizes` how many bytes a file has.
#[allow(dead_code)]
#[path = "../../bench/src/clock.rs"]
mod clock;
#[allow(dead_code)]
#[path = "../../bench/src/input.rs"]
mod input;
use ast_common::{Design, Input};
use ast_inplace::{backward, ordered, uniform};
use clock::{cycles_per_tick, pin, tick};
use input::{File, Lang, collect};
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;

type Mark<'m> = &'m mut dyn FnMut(usize);
/// A design, its passes, and how it parses so many tokens at a time; the answer is whether it accepts the file.
type Runner = (&'static str, &'static [&'static str], Box<dyn FnMut(&Input, usize, Mark) -> bool>);

fn runners(only: &[String]) -> Vec<Runner> {
    let mut all: Vec<Runner> = vec![];
    macro_rules! add { ($($design:ty, $passes:expr;)+) => {$({
        let mut design = <$design>::default();
        all.push((design.name(), &$passes, Box::new(move |input, block, mark| std::hint::black_box(design.run(input, block, mark)).is_ok())));
    })+}; }
    add! {
        backward::Backward, backward::PASSES;
        ordered::Ordered, ordered::PASSES;
        uniform::Uniform, uniform::PASSES;
    }
    all.retain(|x| only.is_empty() || only.iter().any(|name| name == x.0));
    all
}

fn main() {
    let (mut rounds, mut limit, mut paths, mut blocks, mut only) = (5, 2_500_000, vec![], vec![4096usize], vec![]);
    let (mut least, mut most) = (0, usize::MAX);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().expect("a value");
        match a.as_str() {
            "--only" => only = next().split(',').map(String::from).collect(),
            "--rounds" => rounds = next().parse().unwrap(),
            "--tokens" => limit = next().parse().unwrap(),
            "--blocks" => blocks = next().split(',').map(|x| x.parse().unwrap()).collect(),
            "--sizes" => (least, most) = (next().parse().unwrap(), next().parse().unwrap()),
            _ => paths.push(a),
        }
    }
    pin(3);
    let cycles = cycles_per_tick();
    let (mut tokens, mut pad, mut allocator) = (Tokens::new(), Vec::new(), Allocator::default());
    let mut runners = runners(&only);
    // The ticks of each pass, and the number of tokens, or nothing if the file is refused
    let mut once = |f: &File, (_, passes, run): &mut Runner, block: usize| {
        allocator.reset();
        f.lex(&mut tokens);
        // SAFETY: the file has zeros at its end, and these are its tokens.
        let input = unsafe { Input::new(f.text(), &allocator, &tokens, f.source_type, &mut pad) };
        let mut sums = [0; 16];
        let (mut pass, mut last) = (passes.len(), tick());
        let accepted = run(&input, block, &mut |i| {
            let now = tick();
            sums[pass] += now - last;
            (pass, last) = (i, now);
        });
        accepted.then_some((input.n, sums))
    };
    let paths = collect(&paths);
    for minified in [false, true] {
        let (mut files, mut total) = (vec![], 0);
        for path in paths.iter().filter(|p| Lang::of(p) == Some(Lang::Js)) {
            if total >= limit {
                break;
            }
            let Some(f) = File::load(path).filter(|f| f.minified == minified && (least..most).contains(&f.text().len())) else { continue };
            if let Some((n, _)) = once(&f, &mut runners[0], blocks[0]) {
                total += n;
                files.push(f);
            }
        }
        if files.is_empty() {
            continue;
        }
        println!("{}: {} files, {total} tokens", if minified { "minified" } else { "plain" }, files.len());
        let mut times = vec![vec![]; runners.len() * blocks.len()];
        for _ in 0..rounds {
            for (j, times) in times.iter_mut().enumerate() {
                let mut sums = [0; 16];
                for f in &files {
                    let (_, ticks) = once(f, &mut runners[j / blocks.len()], blocks[j % blocks.len()]).expect("all designs accept the same files");
                    sums.iter_mut().zip(ticks).for_each(|(s, t)| *s += t);
                }
                times.push(sums);
            }
        }
        for (j, times) in times.iter().enumerate() {
            let (name, passes, _) = &runners[j / blocks.len()];
            println!("  {name}, {} tokens at a time", blocks[j % blocks.len()]);
            let mut all = 0.0;
            for (i, pass) in passes.iter().enumerate() {
                let mut v: Vec<u64> = times.iter().map(|sums| sums[i]).collect();
                v.sort_unstable();
                let c = |i: usize| v[i] as f64 * cycles / total as f64;
                all += c(rounds / 2);
                println!("    {pass:<10} {:>6.2}   ({:.2} to {:.2})", c(rounds / 2), c(0), c(rounds - 1));
            }
            println!("    {:<10} {all:>6.2}", "together");
        }
    }
}
