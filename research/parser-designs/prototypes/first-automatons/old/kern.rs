//! The automaton's inner loop on the real table and real code: cycles per token by number of streams.
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::kinds as k;
use lab::parsers::{Parser, Rd, V3};
use lab::roles::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::classes as c;
use lab::vpa::cut::*;
use lab::vpa::r#gen::{GRAMMAR, automaton};
use oxc_lexer::Tokens;

core::arch::global_asm!(include_str!("kernels.s"));

#[repr(C)]
struct Ctx {
    w: *const u16,
    r: *mut u8,
    t: *const u64,
    count: u64,
    slots: *mut u8,
    pos: [u64; 8],
}
type K = unsafe extern "C" fn(*const Ctx);
macro_rules! ks { ($($n:ident)+) => { unsafe extern "C" { $(fn $n(c: *const Ctx);)+ } const KS: &[(&str, K)] = &[$((stringify!($n), $n)),+]; } }
ks!(k_m_1_1 k_m_2_1 k_m_3_1 k_m_4_1 k_m_5_1 k_m_6_1 k_m_8_1 k_m_4_2 k_m_4_4 k_m_6_2 k_m_6_4 k_m_8_2 k_m_8_4);
const SLOT: usize = 1024;

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let reps = env("REPS", 9);
    let a = automaton(GRAMMAR);
    let resets = Resets::new(&a);
    let cols = c::COLS as u64;
    let mut table = vec![0u64; a.steps.len() * c::COLS];
    for (s, row) in a.steps.iter().enumerate() {
        for (x, e) in row.iter().enumerate() {
            let opener = (c::LP as usize..=c::CASE as usize).contains(&x) || x == c::QUES as usize;
            let here = if opener { e.cont } else { e.next } as u64 * cols;
            let below = if opener { e.next } else { 0 } as u64 * cols;
            table[s * c::COLS + x] = e.role as u64 * 0x0101_0101 | here << 32 | below << 48;
        }
    }
    let mut arena = vec![0u8; 1 << 17];
    let slots = unsafe { arena.as_mut_ptr().add(1 << 16) };
    let slots = unsafe { slots.add(slots.align_offset(4096)) };
    let mut v3 = V3::default();
    println!("{} states; cycles per token, streams_group", a.steps.len());
    println!("{:<20} {:>8} {}", "file", "tokens", KS.iter().map(|k| format!("{:>6}", &k.0[4..])).collect::<String>());
    let mut sum = vec![0f64; KS.len()];
    let mut total = vec![0f64; KS.len()];
    let (mut files, mut n_all, mut wrong) = (0, 0, 0);
    let quiet = std::env::var("QUIET").is_ok();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let n = t.n;
        let mut r = Out::with_len(n);
        let mut o = Out::with_len(n);
        if n < 64 || t.kinds[0] == k::Hashbang || !Rd.parse(&t, &mut r) || !v3.parse(&t, &mut o) {
            continue;
        }
        let class = classes(&t, &r.role.iter().map(|&x| NORM[x as usize]).collect::<Vec<_>>());
        let depth = v3.lanes().unwrap().0;
        let x = Text { a: &a, resets: &resets, class: &class, depth };
        let mut w: Vec<u16> = (0..n).map(|i| (class[i] as u16) << 8 | x.front(i) as u16 * 2).collect();
        w.resize(n + 64, 0);
        // Sequentially, as the reference
        let mut slot = [0u16; 300];
        slot[0] = a.start;
        let mut want = vec![0u8; n];
        for i in 0..n {
            let f = x.front(i) as usize;
            let e = table[slot[f] as usize * c::COLS + class[i] as usize];
            want[i] = e as u8;
            slot[f] = ((e >> 32) as u16) / cols as u16;
            slot[f + 1] = ((e >> 48) as u16) / cols as u16;
        }
        if want.contains(&ERROR) {
            continue;
        }
        let mut got = vec![0u8; n + 64];
        let mut best = vec![u64::MAX; KS.len()];
        for ((name, f), b) in KS.iter().zip(&mut best) {
            let streams = name.as_bytes()[4] as usize - b'0' as usize;
            let each = n / streams / 4 * 4;
            let mut ctx = Ctx { w: w.as_ptr(), r: got.as_mut_ptr(), t: table.as_ptr(), count: each as u64 / 4, slots, pos: [0; 8] };
            let mut starts = Vec::new();
            for j in 0..streams {
                ctx.pos[j] = (j * each) as u64;
                let (s, stack) = if j == 0 { (a.start, Vec::new()) } else { x.resolve(j * each, &mut Cost::default()) };
                starts.push(stack.into_iter().chain([s]).map(|s| s * cols as u16).collect::<Vec<u16>>());
            }
            got.fill(0);
            for _ in 0..reps {
                for (j, s) in starts.iter().enumerate() {
                    unsafe { slots.add(j * SLOT).cast::<u16>().copy_from(s.as_ptr(), s.len()) };
                }
                let t0 = tick();
                unsafe { f(&ctx) };
                *b = (*b).min(tick() - t0);
            }
            if got[..each * streams] != want[..each * streams] {
                wrong += 1;
            }
        }
        let per: Vec<f64> = best.iter().map(|&b| b as f64 * ratio / n as f64).collect();
        for ((s, u), v) in sum.iter_mut().zip(&mut total).zip(&per) {
            *s += v.ln();
            *u += v * n as f64;
        }
        files += 1;
        n_all += n;
        if !quiet {
            println!("{:<20} {:>8} {}", &input.name[..input.name.len().min(20)], n, per.iter().map(|v| format!("{v:>6.2}")).collect::<String>());
        }
    }
    println!("{:<20} {:>8} {}", "geomean", files, sum.iter().map(|s| format!("{:>6.2}", (s / files as f64).exp())).collect::<String>());
    println!("{:<20} {:>8} {}", "all tokens", n_all, total.iter().map(|s| format!("{:>6.2}", s / n_all as f64)).collect::<String>());
    println!("{wrong} runs with a wrong role");
}
