//! Events per 100 tokens in each scalar loop, and how far links reach.
use lab::input::{collect, load};
use lab::roles::NAMES;
use lab::skel2::Skel2;
use lab::skel2_tables::cls;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    println!("{:<30} {:>8} | brackets openers func ends operators statements | link distance <=1 <=2 <=4 <=8 <=16 <=32: brackets | ends | operators", "file", "tokens");
    let mut kw = [0usize; 256];
    let mut all = 0;
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        let mut s = Skel2::default();
        if s.parse(&t, &mut o).is_err() {
            continue;
        }
        let e = s.events().map(|x| 100.0 * x as f64 / t.n as f64);
        let mut dist = [[0usize; 7]; 3];
        for i in 0..t.n {
            let c = s.class(i);
            let r = o.role[i];
            kw[r as usize] += 1;
            all += 1;
            let g = match c {
                cls::LP | cls::LB | cls::LC | cls::TH => 0,
                14..=17 | cls::COMMA | cls::COLON | 71 => 1,
                18..=33 => 2,
                _ => continue,
            };
            let d = (o.link[i] as usize).wrapping_sub(i);
            for (k, lim) in [1, 2, 4, 8, 16, 32, usize::MAX].iter().enumerate() {
                dist[g][k] += (d <= *lim) as usize;
            }
        }
        let f = |g: usize| (0..6).map(|k| format!("{:>3.0}", 100.0 * dist[g][k] as f64 / dist[g][6].max(1) as f64)).collect::<Vec<_>>().join("");
        println!("{:<30} {:>8} | {:>8.1} {:>7.1} {:>4.1} {:>4.1} {:>9.1} {:>10.1} | {} | {} | {}", input.name, t.n, e[0], e[1], e[2], e[3], e[4], e[5], f(0), f(1), f(2));
    }
    let mut v: Vec<_> = (0..256).filter(|&r| kw[r] > 0).collect();
    v.sort_by_key(|&r| std::cmp::Reverse(kw[r]));
    println!("roles per 1000 tokens: {}", v.iter().map(|&r| format!("{} {:.1}", NAMES[r], 1000.0 * kw[r] as f64 / all as f64)).collect::<Vec<_>>().join(", "));
}
