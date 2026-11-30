//! Lexer TSC cycles/byte per CPU feature set: `cpb [--iters N] [--cpu NAME] [--counters] [--ts|--js] FILE...`

#![expect(clippy::print_stdout, clippy::print_stderr, reason = "it's a benchmark's output")]
#![expect(clippy::cast_precision_loss, reason = "cycle counts are far below 2^52")]

use std::{env, fs, hint::black_box, path::Path};

use oxc_lexer::{LexOptions, PAD, Tokens, testing::lexer_with_cpu};
use oxc_simd::DynCpu;

fn main() {
    let mut iters = 200usize;
    let mut force_ts = None;
    let mut only = Vec::new();
    let mut counters = false;
    let mut files = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--iters" => iters = args.next().and_then(|n| n.parse().ok()).expect("--iters N"),
            "--cpu" => only.push(args.next().expect("--cpu NAME")),
            "--counters" => counters = true,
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

    let mut counter_rows = Vec::new();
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
            let (min, med, count, counts) = measure(&buf, n, options, cpu, iters, counters);
            counter_rows.push((name.to_string(), cpu, n * iters, counts));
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

    if counters {
        print_counters(&counter_rows);
    }
}

fn options_for(path: &Path, force_ts: Option<bool>) -> LexOptions {
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let ts = force_ts.unwrap_or(matches!(ext, "ts" | "tsx" | "mts" | "cts"));
    let jsx = matches!(ext, "jsx" | "tsx");
    LexOptions { ts, jsx, emit_comments: true, ..LexOptions::default() }
}

/// Lex `buf[..n]` `iters` times with `cpu`. Returns min and median TSC cycles, token count,
/// and the counters' totals over the timed lexes.
fn measure(
    buf: &[u8],
    n: usize,
    options: LexOptions,
    cpu: DynCpu,
    iters: usize,
    counters: bool,
) -> (u64, u64, usize, Vec<Result<u64, String>>) {
    let mut lexer = lexer_with_cpu(cpu);
    let mut tokens = Tokens::new();
    for _ in 0..iters.div_ceil(10).max(3) {
        lexer.lex(black_box(buf), n, options, &mut tokens);
    }
    if !tokens.diagnostics().is_empty() {
        eprintln!("warning: {} diagnostics with {cpu:?}", tokens.diagnostics().len());
    }
    let group: Vec<_> = if counters {
        perf::EVENTS.iter().map(|&(_, ty, config)| perf::open(ty, config)).collect()
    } else {
        vec![]
    };
    for counter in group.iter().flatten() {
        counter.start();
    }
    let mut samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let start = rdtsc();
        lexer.lex(black_box(buf), n, options, &mut tokens);
        black_box(&tokens);
        samples.push(rdtsc() - start);
    }
    let counts = group
        .iter()
        .map(|counter| counter.as_ref().map(perf::Counter::stop).map_err(Clone::clone))
        .collect();
    samples.sort_unstable();
    (samples[0], samples[iters / 2], tokens.token_count(), counts)
}

#[inline]
fn rdtsc() -> u64 {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: `rdtscp` exists on every x86_64 CPU this benchmark runs on.
        unsafe {
            let mut aux = 0;
            std::arch::x86_64::__rdtscp(&raw mut aux)
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        use std::{sync::OnceLock, time::Instant};
        static START: OnceLock<Instant> = OnceLock::new();
        u64::try_from(START.get_or_init(Instant::now).elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}

/// File, CPU feature set, bytes lexed, and each counter's total or why it's unavailable.
type CounterRow = (String, DynCpu, usize, Vec<Result<u64, String>>);

/// Print each counter per byte lexed, or why it's unavailable.
fn print_counters(rows: &[CounterRow]) {
    println!();
    print!("{:<28} {:>8}", "counters per byte", "cpu");
    for (name, _, _) in perf::EVENTS {
        print!(" {name:>15}");
    }
    println!(" {:>6}", "IPC");
    for (file, cpu, bytes, counts) in rows {
        print!("{file:<28} {:>8}", cpu.name());
        for count in counts {
            match count {
                Ok(count) => print!(" {:>15.4}", *count as f64 / *bytes as f64),
                Err(_) => print!(" {:>15}", "-"),
            }
        }
        match (&counts[1], &counts[2]) {
            (Ok(cycles), Ok(instructions)) if *cycles > 0 => {
                println!(" {:>6.2}", *instructions as f64 / *cycles as f64);
            }
            _ => println!(" {:>6}", "-"),
        }
    }
    let unavailable: Vec<_> =
        rows.iter().flat_map(|row| &row.3).filter_map(|c| c.as_ref().err()).collect();
    if let Some(reason) = unavailable.first() {
        println!("(- = unavailable: {reason})");
    }
}

/// Counting events with Linux `perf_event_open`, for this process in user mode only.
mod perf {
    /// Name, `perf_event_attr.type` and `.config` of each event.
    pub const EVENTS: [(&str, u32, u64); 5] = [
        ("task-clock ns", 1, 1),
        ("cycles", 0, 0),
        ("instructions", 0, 1),
        ("branch-misses", 0, 5),
        ("L1D read misses", 3, 0x1_0000),
    ];

    pub struct Counter(i64);

    pub fn open(ty: u32, config: u64) -> Result<Counter, String> {
        let mut attr = [0u64; 16];
        attr[0] = u64::from(ty) | ((size_of_val(&attr) as u64) << 32);
        attr[1] = config;
        // disabled, exclude_kernel, exclude_hv
        attr[5] = 1 | (1 << 5) | (1 << 6);
        let fd = sys(SYS_PERF_EVENT_OPEN, [attr.as_ptr() as i64, 0, -1, -1, 0]);
        if fd < 0 { Err(format!("perf_event_open errno {}", -fd)) } else { Ok(Counter(fd)) }
    }

    impl Counter {
        pub fn start(&self) {
            sys(SYS_IOCTL, [self.0, IOC_RESET, 0, 0, 0]);
            sys(SYS_IOCTL, [self.0, IOC_ENABLE, 0, 0, 0]);
        }

        pub fn stop(&self) -> u64 {
            sys(SYS_IOCTL, [self.0, IOC_DISABLE, 0, 0, 0]);
            let mut count = 0u64;
            let read = sys(SYS_READ, [self.0, (&raw mut count) as i64, 8, 0, 0]);
            if read == 8 { count } else { 0 }
        }
    }

    impl Drop for Counter {
        fn drop(&mut self) {
            sys(SYS_CLOSE, [self.0, 0, 0, 0, 0]);
        }
    }

    const IOC_ENABLE: i64 = 0x2400;
    const IOC_DISABLE: i64 = 0x2401;
    const IOC_RESET: i64 = 0x2403;
    const SYS_READ: i64 = 0;
    const SYS_CLOSE: i64 = 3;
    const SYS_IOCTL: i64 = 16;
    const SYS_PERF_EVENT_OPEN: i64 = 298;

    #[cfg(all(target_arch = "x86_64", target_os = "linux"))]
    fn sys(number: i64, args: [i64; 5]) -> i64 {
        let ret;
        // SAFETY: these syscalls only read `attr` and write `count`, which outlive the call
        unsafe {
            std::arch::asm!(
                "syscall",
                inlateout("rax") number => ret,
                in("rdi") args[0], in("rsi") args[1], in("rdx") args[2],
                in("r10") args[3], in("r8") args[4],
                lateout("rcx") _, lateout("r11") _,
                options(nostack),
            );
        }
        ret
    }

    #[cfg(not(all(target_arch = "x86_64", target_os = "linux")))]
    fn sys(_number: i64, _args: [i64; 5]) -> i64 {
        -38 // ENOSYS
    }
}
