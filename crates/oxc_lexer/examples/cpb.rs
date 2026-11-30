//! Measure the lexer's throughput in TSC cycles per byte, with each CPU feature set
//! this CPU supports.
//!
//! ```sh
//! cargo run -p oxc_lexer --release --example cpb -- [--iters N] [--cpu NAME] [--ts|--js] FILE...
//! ```
//!
//! A `.ts`/`.tsx`/`.mts`/`.cts` file is lexed as TS, a `.jsx`/`.tsx` file as JSX,
//! unless `--ts` or `--js` overrides it. Each file is lexed `N` times (default 200)
//! with each CPU feature set, after a warm-up, with one [`Lexer`] and one [`Tokens`] reused
//! throughout, as a caller lexing many files would.
//!
//! `--cpu NAME` (e.g. `--cpu Avx2`, repeatable) measures only those feature sets.
//!
//! Prints the minimum and median cycles per byte, and how much faster the minimum is
//! than the last feature set's (the generic one, where it exists). The minimum is
//! the least disturbed by other work on the machine, so compare minimums.
//!
//! Cycles are the time-stamp counter's, which counts at a fixed rate, not the core's clock.
//! With frequency scaling, they're a measure of time, not of core cycles.
//! Pin the process to one core (e.g. `taskset -c 2`) for stable results.

#![expect(clippy::print_stdout, clippy::print_stderr, reason = "it's a benchmark's output")]
#![expect(clippy::cast_precision_loss, reason = "cycle counts are far below 2^52")]

use std::{env, fs, hint::black_box, path::Path};

use oxc_lexer::{LexOptions, PAD, Tokens, testing::lexer_with_cpu};
use oxc_simd::DynCpu;

fn main() {
    let mut iters = 200usize;
    let mut force_ts = None;
    let mut only = Vec::new();
    let mut files = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--iters" => iters = args.next().and_then(|n| n.parse().ok()).expect("--iters N"),
            "--cpu" => only.push(args.next().expect("--cpu NAME")),
            "--ts" => force_ts = Some(true),
            "--js" => force_ts = Some(false),
            _ => files.push(arg),
        }
    }
    assert!(!files.is_empty(), "usage: cpb [--iters N] [--cpu NAME] [--ts|--js] FILE...");

    let mut cpus = Vec::new();
    DynCpu::for_each_supported(|cpu| {
        if only.is_empty() || only.iter().any(|name| name == cpu.name()) {
            cpus.push(cpu);
        }
    });
    assert!(!cpus.is_empty(), "no supported CPU feature set matches --cpu");

    print!("{:<28} {:>9} {:>9}", "file", "bytes", "tokens");
    for cpu in &cpus {
        print!(" {:>15}", format!("{} min/med", cpu.name()));
    }
    println!(" {:>8}", "speedup");

    let mut total_bytes = 0u64;
    let mut total_min = vec![0u64; cpus.len()];
    for file in &files {
        let path = Path::new(file);
        let text = fs::read(path).unwrap_or_else(|err| panic!("{file}: {err}"));
        let options = options_for(path, force_ts);
        let n = text.len();
        let mut buf = text;
        buf.resize(n + PAD, 0);

        let mut token_count = None;
        let mut mins = Vec::new();
        let name = path.file_name().unwrap().to_string_lossy();
        print!("{name:<28} {n:>9}");
        let mut cells = Vec::new();
        for &cpu in &cpus {
            let (min, med, count) = measure(&buf, n, options, cpu, iters);
            // Every feature set must produce the same tokens, or the comparison is meaningless
            assert_eq!(*token_count.get_or_insert(count), count, "{name}: token count differs");
            mins.push(min);
            cells.push(format!("{:>7.3}/{:<7.3}", min as f64 / n as f64, med as f64 / n as f64));
        }
        print!(" {:>9}", token_count.unwrap());
        for cell in cells {
            print!(" {cell:>15}");
        }
        let speedup = *mins.last().unwrap() as f64 / mins[0] as f64;
        println!(" {speedup:>7.2}x");

        total_bytes += n as u64;
        for (total, min) in total_min.iter_mut().zip(&mins) {
            *total += min;
        }
    }

    if files.len() > 1 {
        print!("{:<28} {total_bytes:>9} {:>9}", "TOTAL (sum of mins)", "");
        for total in &total_min {
            print!(" {:>15}", format!("{:>7.3}", *total as f64 / total_bytes as f64));
        }
        let speedup = *total_min.last().unwrap() as f64 / total_min[0] as f64;
        println!(" {speedup:>7.2}x");
    }
}

fn options_for(path: &Path, force_ts: Option<bool>) -> LexOptions {
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let ts = force_ts.unwrap_or(matches!(ext, "ts" | "tsx" | "mts" | "cts"));
    let jsx = matches!(ext, "jsx" | "tsx");
    LexOptions { ts, jsx, emit_comments: true, ..LexOptions::default() }
}

/// Lex `buf[..n]` `iters` times with `cpu`. Returns min and median TSC cycles, and token count.
fn measure(
    buf: &[u8],
    n: usize,
    options: LexOptions,
    cpu: DynCpu,
    iters: usize,
) -> (u64, u64, usize) {
    let mut lexer = lexer_with_cpu(cpu);
    let mut tokens = Tokens::new();
    // Warm up caches, branch predictors and the lexer's buffers.
    for _ in 0..iters.div_ceil(10).max(3) {
        lexer.lex(black_box(buf), n, options, &mut tokens);
    }
    if !tokens.diagnostics().is_empty() {
        eprintln!("warning: {} diagnostics with {cpu:?}", tokens.diagnostics().len());
    }
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let start = rdtsc();
        lexer.lex(black_box(buf), n, options, &mut tokens);
        black_box(&tokens);
        samples.push(rdtsc() - start);
    }
    samples.sort_unstable();
    (samples[0], samples[iters / 2], tokens.token_count())
}

#[inline]
fn rdtsc() -> u64 {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: `rdtscp` exists on every x86_64 CPU this benchmark runs on.
        // It waits for earlier instructions to finish, so the lex is inside the measurement.
        unsafe {
            let mut aux = 0;
            std::arch::x86_64::__rdtscp(&raw mut aux)
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        // Nanoseconds elsewhere.
        use std::{sync::OnceLock, time::Instant};
        static START: OnceLock<Instant> = OnceLock::new();
        u64::try_from(START.get_or_init(Instant::now).elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}
