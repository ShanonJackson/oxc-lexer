//! Many files at once: their tokens stand behind each other in one tape, with an end-of-file token between two files, and
//! the eight streams are cut wherever they come to lie. Against the same files one by one, by recursive descent and by the
//! automaton. The tapes are put together outside of the measured time, as a lexer that appends would do it.
//! `many <paths>`; MIN_BYTES, MAX_BYTES, ROUNDS, BATCH=<tokens per batch>.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{Input, collect, load};
use lab::lean::Nodes;
use lab::pda::auto::{Pda, STEP};
use lab::roles::{HAS_LINK, NORM};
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
    /// First token of each file.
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
    fn tape(&self, module: bool) -> Tape<'_> {
        Tape { kinds: &self.kinds, spans: &self.spans, src: &self.src, n: self.first[self.first.len() - 1] - 1, module, pad: &self.pad }
    }
}

fn main() {
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let sizes = env("MIN_BYTES", 0)..=env("MAX_BYTES", usize::MAX);
    let limit = env("BATCH", STEP - 1);
    let mut tokens = Tokens::new();
    let mut inputs: Vec<(Input, usize)> = Vec::new();
    for n in collect(std::env::args().skip(1)) {
        if sizes.contains(&(std::fs::metadata(&n).unwrap().len() as usize)) {
            let input = load(&n);
            lex(&input, &mut tokens);
            let n = tokens.token_count();
            if n >= 8 {
                inputs.push((input, n));
            }
        }
    }
    // Scripts and modules apart: `await` depends on it.
    let mut batches: Vec<(bool, Vec<&Input>)> = Vec::new();
    for module in [false, true] {
        let mut count = usize::MAX;
        for (f, n) in inputs.iter().filter(|x| x.0.module == module) {
            if count.saturating_add(n + 1) > limit {
                batches.push((module, Vec::new()));
                count = 0;
            }
            count += n + 1;
            batches.last_mut().unwrap().1.push(f);
        }
    }
    let total: usize = inputs.iter().map(|x| x.1).sum();
    let longest = inputs.iter().map(|x| x.1).max().unwrap_or(0).max(limit) + 64;
    let mut p = Pda::default();
    p.reserve(longest);
    let mut b = Batch::default();
    // The trees must be those of recursive descent.
    let (mut wrong, mut refused) = (0, 0);
    let mut all = Out::with_len(longest);
    for (module, files) in &batches {
        b.fill(files, &mut tokens);
        let t = b.tape(*module);
        if p.parse(&t, &mut all).is_err() {
            refused += 1;
            continue;
        }
        let a = p.ast(&t, all.role.as_ptr());
        for (f, &at) in files.iter().zip(&b.first) {
            lex(f, &mut tokens);
            let pad = pad_kinds(&tokens);
            let one = tape(f, &tokens, &pad);
            let mut out = Out::with_len(one.n);
            lab::rd::parse(&one, &mut out).unwrap();
            for i in 0..one.n {
                let (r, q) = (NORM[out.role[i] as usize], NORM[all.role[at + i] as usize]);
                wrong += (r != q || HAS_LINK[r as usize] && a.full_link(at + i) != out.link[i] as usize + at) as usize;
            }
        }
    }
    println!("{} files, {total} tokens, {} batches; {refused} batches refused, {wrong} tokens differ from rd", inputs.len(), batches.len());
    let rounds = env("ROUNDS", 5);
    let mut samples = [const { Vec::new() }; 3];
    for _ in 0..rounds {
        for (mode, sample) in samples.iter_mut().enumerate() {
            let mut cycles = 0;
            if mode < 2 {
                for (f, _) in &inputs {
                    lex(f, &mut tokens);
                    let pad = pad_kinds(&tokens);
                    let t = tape(f, &tokens, &pad);
                    let t0 = tick();
                    if mode == 0 {
                        let _ = std::hint::black_box(lab::rd::parse(&t, &mut all));
                    } else {
                        let _ = std::hint::black_box(p.parse(&t, &mut all));
                    }
                    cycles += tick() - t0;
                }
            } else {
                for (module, files) in &batches {
                    b.fill(files, &mut tokens);
                    let t = b.tape(*module);
                    let t0 = tick();
                    let _ = std::hint::black_box(p.parse(&t, &mut all));
                    cycles += tick() - t0;
                }
            }
            sample.push(cycles as f64 * ratio / total as f64);
        }
    }
    let median = |v: &[f64]| {
        let mut v = v.to_vec();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    for (name, s) in ["rd, one by one", "pda, one by one", "pda, in batches"].iter().zip(&samples) {
        let speed: Vec<f64> = samples[0].iter().zip(s).map(|(a, b)| a / b).collect();
        println!("  {name:<16} {:>6.2} cycles/token  {:.2}x", median(s), median(&speed));
    }
}
