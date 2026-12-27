//! How much of the automaton's table is used: cache lines by the share of steps they serve. EXT=ts for TypeScript.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
fn main() {
    let mut tokens = oxc_lexer::Tokens::new();
    let mut v = lab::ta::auto::Ta::default();
    let m = lab::ta::auto::machine();
    let mut uses = vec![0u64; m.table.len() / 8 + 1];
    let (mut steps, mut files, mut distinct) = (0u64, 0u64, 0u64);
    let mut seen = vec![0u64; uses.len()];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if t.n < 8 || v.parse(&t, &mut o).is_err() {
            continue;
        }
        files += 1;
        let a = v.ast(&t, o.role.as_ptr());
        let mut slot = vec![0u16; 300];
        slot[0] = m.a.start * lab::ta::auto::ROW as u16;
        for i in 0..t.n {
            let d = if i == 0 { 0 } else { a.frame(i) as usize };
            let at = 8 * slot[d] as usize + a.class(i) as usize;
            let e = m.table[at];
            assert!((e >> 32) as u8 != 255, "{path}: token {i} leads nowhere");
            slot[d] = e as u16;
            slot[d + 1] = (e >> 16) as u16;
            uses[at / 8] += 1;
            if seen[at / 8] != files {
                seen[at / 8] = files;
                distinct += 1;
            }
            steps += 1;
        }
    }
    let mut u: Vec<u64> = uses.into_iter().filter(|&x| x != 0).collect();
    u.sort_by_key(|&x| std::cmp::Reverse(x));
    println!("{files} files, {steps} steps, table {} KB; {} lines used = {} KB; {:.0} distinct lines per file, a new one every {:.1} tokens", m.table.len() * 8 / 1024, u.len(), u.len() / 16, distinct as f64 / files as f64, steps as f64 / distinct as f64);
    for share in [0.5, 0.9, 0.95, 0.99, 0.999] {
        let (mut sum, mut n) = (0, 0);
        while (sum as f64) < share * steps as f64 {
            sum += u[n];
            n += 1;
        }
        println!("{:>6.1}% of the steps: {n} lines = {:.1} KB", share * 100.0, n as f64 / 16.0);
    }
}
