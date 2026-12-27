use lab::clock::{core_per_tsc, pin, tick};
use lab::input::load;
use lab::roles;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    let stats = std::env::var("STATS").is_ok();
    println!("{:<34} {:>8} {:>8}", "file", "tokens", "rd c/t");
    for path in std::env::args().skip(1) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let r = lab::rd::parse(&t, &mut out);
        if let Err(e) = r {
            let s = t.spans[e].start as usize;
            let line = input.bytes[..s].iter().filter(|&&b| b == b'\n').count() + 1;
            println!("{:<34} error at token {e} line {line}: {:?}", input.name, (e.saturating_sub(6)..(e + 4).min(t.n)).map(|i| t.text(i)).collect::<Vec<_>>());
            continue;
        }
        let unset = (0..t.n).filter(|&i| out.role[i] == roles::NONE).count();
        let mut best = u64::MAX;
        for _ in 0..30 {
            let t0 = tick();
            let _ = lab::rd::parse(&t, &mut out);
            best = best.min(tick() - t0);
        }
        println!("{:<34} {:>8} {:>8.2}  unset {unset}", input.name, t.n, best as f64 * ratio / t.n as f64);
        if stats {
            let mut h = [0usize; 256];
            for i in 0..t.n { h[out.role[i] as usize] += 1; }
            let mut v: Vec<_> = (0..256).filter(|&r| h[r] > 0).collect();
            v.sort_by_key(|&r| std::cmp::Reverse(h[r]));
            println!("   {}", v.iter().map(|&r| format!("{} {:.2}%", roles::NAMES[r], h[r] as f64 * 100.0 / t.n as f64)).collect::<Vec<_>>().join(", "));
        }
    }
}
