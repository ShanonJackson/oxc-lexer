use lab::clock::{core_per_tsc, pin, tick};
use lab::input::load;
use oxc_lexer::{LexOptions, Lexer, Tokens};

fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let ratio = core_per_tsc();
    println!("core cycles per tsc tick {ratio:.3}");
    println!("{:<34} {:>9} {:>8} {:>6} {:>8} {:>8}", "file", "bytes", "tokens", "B/tok", "cyc/tok", "cyc/B");
    for path in std::env::args().skip(1) {
        let input = load(&path);
        let mut lexer = Lexer::new();
        let mut tokens = Tokens::new();
        let opts = LexOptions { source_type_module: input.module, ..Default::default() };
        let mut best = u64::MAX;
        for _ in 0..30 {
            let t0 = tick();
            lexer.lex(&input.bytes, input.len, opts, &mut tokens);
            best = best.min(tick() - t0);
        }
        let n = tokens.token_count();
        let cyc = best as f64 * ratio;
        println!(
            "{:<34} {:>9} {:>8} {:>6.2} {:>8.2} {:>8.2}  diags {}",
            input.name, input.len, n, input.len as f64 / n as f64, cyc / n as f64, cyc / input.len as f64,
            tokens.diagnostics().len()
        );
    }
}
