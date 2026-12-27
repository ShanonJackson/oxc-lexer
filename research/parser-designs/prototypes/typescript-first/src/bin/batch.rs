//! Many files at once: their tokens stand behind each other in one tape, with an end-of-file token between two files.
//! `batch <paths>`: the first parser of ONLY one by one, the last of ONLY one by one and in batches of at most BATCH tokens
//! (a longer file is a batch of its own). The tapes are put together outside of the measured time, as a lexer that appends
//! would do it. Before that every file of a batch is compared with the same file parsed alone: all roles and links.
//! Environment as in `project`.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{Input, collect, load};
use lab::parsers::all;
use lab::tape::{Out, Tape, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use oxc_span::Span;

fn env(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|c| c.parse().ok()).unwrap_or(default)
}

#[derive(Default)]
struct Batch {
    kinds: Vec<u8>,
    pad: Vec<u8>,
    spans: Vec<Span>,
    src: Vec<u8>,
    /// First token of each file, and one past the last.
    first: Vec<usize>,
}
impl Batch {
    fn fill(&mut self, files: &[&Input], tokens: &mut Tokens) {
        self.kinds.clear();
        self.spans.clear();
        self.src.clear();
        self.first.clear();
        self.pad.clear();
        self.pad.resize(64, 40);
        for f in files {
            lex(f, tokens);
            let n = tokens.token_count();
            self.first.push(self.kinds.len());
            let base = self.src.len() as u32;
            self.kinds.extend(tokens.kinds()[..n].iter().map(|&k| k as u8));
            self.kinds.push(0);
            self.spans.extend(tokens.spans()[..n].iter().map(|s| Span::new(s.start + base, s.end + base)));
            self.spans.push(Span::new(base + f.len as u32, base + f.len as u32));
            self.src.extend_from_slice(&f.bytes[..f.len]);
        }
        self.first.push(self.kinds.len());
        let n = self.kinds.len();
        self.pad.extend_from_slice(&self.kinds);
        self.pad.resize(n + 64 + 128, 0);
        self.kinds.resize(n + 16, 0);
        let end = self.src.len() as u32;
        self.spans.resize(n + 16, Span::new(end, end));
        self.src.resize(self.src.len() + 256, 0);
    }
    fn tape(&self, f: &Input) -> Tape<'_> {
        let n = self.first[self.first.len() - 1] - 1;
        Tape { kinds: &self.kinds, spans: &self.spans, src: &self.src, n, module: f.module, ts: f.ts, jsx: f.jsx, pad: &self.pad }
    }
}

fn main() {
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let sizes = env("MIN_BYTES", 0)..=env("MAX_BYTES", usize::MAX);
    let limit = env("BATCH", 16384);
    let mut parsers = all();
    let last = parsers.len() - 1;
    let mut tokens = Tokens::new();
    let mut inputs: Vec<(Input, usize)> = Vec::new();
    let mut refused = 0;
    let mut o = Out::with_len(1 << 19);
    for n in collect(std::env::args().skip(1)) {
        if sizes.contains(&(std::fs::metadata(&n).unwrap().len() as usize)) {
            let input = load(&n);
            lex(&input, &mut tokens);
            let pad = pad_kinds(&tokens);
            let t = tape(&input, &tokens, &pad);
            if t.n < 8 {
                continue;
            }
            // Only files that every parser accepts, as in `project`.
            if parsers.iter_mut().all(|p| p.parse(&t, &mut o)) {
                let n = t.n;
                inputs.push((input, n));
            } else {
                refused += 1;
            }
        }
    }
    let mut batches: Vec<Vec<&Input>> = Vec::new();
    for key in [(false, false), (false, true), (true, false), (true, true)] {
        let mut count = usize::MAX;
        for (f, n) in inputs.iter().filter(|x| (x.0.module, x.0.jsx) == key) {
            if count.saturating_add(n + 1) > limit {
                batches.push(Vec::new());
                count = 0;
            }
            count += n + 1;
            batches.last_mut().unwrap().push(f);
        }
    }
    let total: usize = inputs.iter().map(|x| x.1).sum();
    let longest = inputs.iter().map(|x| x.1).max().unwrap_or(0).max(limit) + 64;
    for p in &mut parsers {
        p.reserve(longest);
    }
    let mut b = Batch::default();
    let (mut wrong, mut bad) = (0, 0);
    let mut out = Out::with_len(longest);
    for files in &batches {
        b.fill(files, &mut tokens);
        let t = b.tape(files[0]);
        if !parsers[last].parse(&t, &mut out) {
            bad += 1;
            continue;
        }
        parsers[last].finish(&t, &mut out);
        for (f, &at) in files.iter().zip(&b.first) {
            lex(f, &mut tokens);
            let pad = pad_kinds(&tokens);
            let one = tape(f, &tokens, &pad);
            assert!(parsers[last].parse(&one, &mut o));
            parsers[last].finish(&one, &mut o);
            for i in 0..one.n {
                let link = if out.link[at + i] == 0 { 0 } else { out.link[at + i] - at as u32 };
                wrong += (o.role[i] != out.role[at + i] || o.link[i] != link) as usize;
            }
        }
    }
    println!(
        "{} files, {total} tokens, {} batches of at most {limit} tokens; {refused} files left out, {bad} batches refused, {wrong} tokens differ",
        inputs.len(),
        batches.len()
    );
    let rounds = env("ROUNDS", 5);
    let names = [format!("{}, one by one", parsers[0].name()), format!("{}, one by one", parsers[last].name()), format!("{}, in batches", parsers[last].name())];
    let mut samples = [const { Vec::new() }; 3];
    for _ in 0..rounds {
        for (mode, sample) in samples.iter_mut().enumerate() {
            let mut cycles = 0;
            if mode < 2 {
                let p = &mut parsers[mode * last];
                for (f, _) in &inputs {
                    lex(f, &mut tokens);
                    let pad = pad_kinds(&tokens);
                    let t = tape(f, &tokens, &pad);
                    let t0 = tick();
                    std::hint::black_box(p.parse(&t, &mut out));
                    cycles += tick() - t0;
                }
            } else {
                for files in &batches {
                    b.fill(files, &mut tokens);
                    let t = b.tape(files[0]);
                    let t0 = tick();
                    std::hint::black_box(parsers[last].parse(&t, &mut out));
                    cycles += tick() - t0;
                }
            }
            sample.push(cycles as f64 * ratio / total as f64);
        }
    }
    for (name, s) in names.iter().zip(&samples) {
        let mut speed: Vec<f64> = samples[0].iter().zip(s).map(|(a, b)| a / b).collect();
        speed.sort_by(f64::total_cmp);
        let mut v = s.clone();
        v.sort_by(f64::total_cmp);
        println!("  {name:<20} {:>6.2} cycles/token  {:.2}x ({:.2}-{:.2})", v[v.len() / 2], speed[speed.len() / 2], speed[0], speed[speed.len() - 1]);
    }
    if std::env::var("PASSES").is_err() {
        return;
    }
    let p = &mut parsers[last];
    let passes = p.passes();
    let mut best = vec![Vec::new(); passes.len()];
    for _ in 0..rounds {
        let mut sum = vec![0u64; passes.len()];
        for files in &batches {
            b.fill(files, &mut tokens);
            let t = b.tape(files[0]);
            let mut before = 0;
            p.parse_timed(&t, &mut out, &mut |at| {
                let now = tick();
                if at > 0 {
                    sum[at - 1] += now - before;
                }
                before = now;
            });
        }
        for (v, s) in best.iter_mut().zip(&sum) {
            v.push(*s);
        }
    }
    for (name, v) in passes.iter().zip(&mut best) {
        v.sort();
        print!("{name} {:.2} ", v[v.len() / 2] as f64 * ratio / total as f64);
    }
    println!();
}
