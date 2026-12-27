//! `dispatch <steps.bin>`: what the sequence of steps that a recursive descent takes on real code costs on the real branch predictor, by the
//! way it jumps. Generates machine code: per step a place with next to no work that reads the next step from the list and goes there.
//!   ind          one indirect jump through a table at the end of every step (`threaded code`, as in `rz`)
//!   one          the same, but all steps share one indirect jump
//!   top<k>       compare with the k most frequent successors of this step first
//!   cum<q>       compare with successors until q per cent are covered
//!   all          compares only
//!   tree         a search tree of compares, frequent ones near the root
//! `+<n>` clones a step for each of the n most frequent (step, next step) pairs, so that the place of the jump knows two steps.
use lab::clock::{core_per_tsc, pin, tick};
use std::arch::asm;

struct Code { buf: *mut u8, at: usize, fix: Vec<(usize, usize)>, labels: Vec<usize> }
impl Code {
    fn new(size: usize) -> Code {
        let mut p: usize;
        unsafe {
            asm!("syscall", inout("rax") 9usize => p, in("rdi") 0usize, in("rsi") size, in("rdx") 7usize, in("r10") 0x22usize, in("r8") usize::MAX, in("r9") 0usize,
                out("rcx") _, out("r11") _);
        }
        assert!(p < usize::MAX - 4096, "mmap {p:x}");
        Code { buf: p as *mut u8, at: 0, fix: Vec::new(), labels: Vec::new() }
    }
    fn b(&mut self, bytes: &[u8]) { for &x in bytes { unsafe { *self.buf.add(self.at) = x }; self.at += 1 } }
    fn label(&mut self) -> usize { self.labels.push(usize::MAX); self.labels.len() - 1 }
    fn here(&mut self, l: usize) { self.labels[l] = self.at }
    /// A jump with opcode bytes `op` and a 32 bit distance.
    fn jump(&mut self, op: &[u8], l: usize) { self.b(op); self.fix.push((self.at, l)); self.b(&[0; 4]) }
    fn align(&mut self, n: usize) { while self.at % n != 0 { self.b(&[0xCC]) } }
    fn done(&mut self) {
        for &(at, l) in &self.fix {
            assert!(self.labels[l] != usize::MAX);
            let d = self.labels[l] as i64 - at as i64 - 4;
            unsafe { self.buf.add(at).cast::<i32>().write_unaligned(d as i32) }
        }
    }
}

const END: usize = 255;
struct Stat { n: usize, pair: Vec<u64>, triple: std::collections::HashMap<(u8, u8, u8), u64> }

/// Builds one variant; returns its entry point and the table.
fn build(kind: &str, clones: usize, work: usize, s: &Stat) -> (usize, Vec<u64>, usize) {
    let mut c = Code::new(8 << 20);
    let n = s.n;
    let single: Vec<usize> = (0..n).map(|_| c.label()).collect();
    let end = c.label();
    let shared = c.label();
    let mut pairs: Vec<(u64, usize)> = s.pair.iter().enumerate().map(|(i, &x)| (x, i)).filter(|x| x.0 > 0).collect();
    pairs.sort_by(|a, b| b.cmp(a));
    pairs.truncate(clones);
    let mut clone = vec![usize::MAX; n * n];
    for &(_, i) in &pairs { clone[i] = c.label() }
    let own_tables = kind == "ind" && clones > 0;
    let mut tables: Vec<u64> = vec![0; 256 * if own_tables { 1 + n } else { 1 }];
    let mut sites: Vec<(usize, usize, usize)> = (0..n).map(|i| (usize::MAX, i, single[i])).collect();
    for &(_, i) in &pairs { sites.push((i / n, i % n, clone[i])) }
    for &(prev, cur, l) in &sites {
        // Successors of this place by frequency
        let mut next: Vec<(u64, usize)> = (0..n).map(|x| {
            let f = if prev == usize::MAX { s.pair[cur * n + x] } else { *s.triple.get(&(prev as u8, cur as u8, x as u8)).unwrap_or(&0) };
            (f, x)
        }).filter(|x| x.0 > 0).collect();
        next.sort_by(|a, b| b.cmp(a));
        let sum: u64 = next.iter().map(|x| x.0).sum();
        let to = |x: usize| if clone[cur * n + x] != usize::MAX { clone[cur * n + x] } else { single[x] };
        c.align(32);
        c.here(l);
        c.b(&[0x48, 0x83, 0xC1, (cur & 127) as u8]); // add rcx, imm8
        for i in 0..work { let r = [0xC2u8, 0xC3, 0xC4, 0xC5][i % 4]; c.b(&[0x49, 0x83, r - 0x02 + 0, 1]) } // add r8..r11, 1
        c.b(&[0x0F, 0xB6, 0x04, 0x3E]); // movzx eax, byte ptr [rsi + rdi]
        c.b(&[0x48, 0xFF, 0xC7]); // inc rdi
        let mut take = 0;
        if let Some(k) = kind.strip_prefix("top") { take = k.parse::<usize>().unwrap() }
        if let Some(q) = kind.strip_prefix("cum") {
            let q = q.parse::<u64>().unwrap();
            let mut have = 0;
            while take < next.len() && have * 100 < sum * q { have += next[take].0; take += 1 }
        }
        if kind == "all" { take = next.len() }
        if kind == "tree" {
            // A search tree over ranges of step numbers, split where the weights balance.
            next.sort_by_key(|x| x.1);
            fn node(c: &mut Code, next: &[(u64, usize)], to: &dyn Fn(usize) -> usize) {
                if next.len() == 1 {
                    // Something else than ever before goes through the table.
                    c.b(&[0x3C, next[0].1 as u8]);
                    c.jump(&[0x0F, 0x84], to(next[0].1));
                    c.b(&[0xFF, 0x24, 0xC3]);
                    return;
                }
                let sum: u64 = next.iter().map(|x| x.0).sum();
                // One heavy step first
                let heavy = next.iter().enumerate().max_by_key(|x| x.1.0).unwrap();
                if heavy.1.0 * 3 >= sum {
                    c.b(&[0x3C, heavy.1.1 as u8]);
                    c.jump(&[0x0F, 0x84], to(heavy.1.1));
                    let rest: Vec<_> = next.iter().copied().filter(|x| x.1 != heavy.1.1).collect();
                    return node(c, &rest, to);
                }
                let (mut i, mut a) = (0, 0);
                while i + 1 < next.len() - 1 && (a + next[i].0) * 2 < sum { a += next[i].0; i += 1 }
                let i = i.max(1);
                let right = c.label();
                c.b(&[0x3C, next[i].1 as u8]);
                c.jump(&[0x0F, 0x83], right);
                node(c, &next[..i], to);
                c.here(right);
                node(c, &next[i..], to);
            }
            if next.is_empty() { c.b(&[0xFF, 0x24, 0xC3]) } else {
                if next.last().unwrap().1 < END { c.b(&[0x3C, 0xFF]); c.jump(&[0x0F, 0x84], end) }
                node(&mut c, &next, &to)
            }
            continue;
        }
        for x in next.iter().take(take) {
            c.b(&[0x3C, x.1 as u8]); // cmp al, imm8
            c.jump(&[0x0F, 0x84], to(x.1)); // je
        }
        if kind == "one" { c.jump(&[0xE9], shared) } else {
            let t = if own_tables { (1 + cur) * 256 } else { 0 };
            c.b(&[0xFF, 0xA4, 0xC3]); // jmp [rbx + rax * 8 + disp32]
            c.b(&((t * 8) as u32).to_le_bytes());
        }
    }
    c.align(32);
    c.here(shared);
    c.b(&[0xFF, 0x24, 0xC3]);
    c.align(32);
    c.here(end);
    c.b(&[0x48, 0x89, 0xC8, 0xC3]); // mov rax, rcx; ret
    let size = c.at;
    c.done();
    let base = c.buf as u64;
    let blocks = tables.len() / 256;
    for t in 0..blocks {
        for x in 0..256 {
            let l = if x >= n { end } else if t > 0 && clone[(t - 1) * n + x] != usize::MAX { clone[(t - 1) * n + x] } else { single[x] };
            tables[t * 256 + x] = base + c.labels[l] as u64;
        }
    }
    (c.buf as usize, tables, size)
}
#[inline(never)]
unsafe fn run(entry: usize, table: *const u64, p: *const u8) -> u64 {
    let s: u64;
    unsafe {
        asm!("push rbx", "mov rbx, {t}", "xor ecx, ecx", "xor edi, edi", "movzx eax, byte ptr [rsi]", "inc rdi", "call {e}", "pop rbx",
            t = in(reg) table, e = in(reg) entry, in("rsi") p, out("rax") s, out("rdi") _, out("rcx") _, out("r8") _, out("r9") _, out("r10") _, out("r11") _);
    }
    s
}
fn main() {
    pin(std::env::var("CORE").ok().and_then(|c| c.parse().ok()).unwrap_or(3));
    let mut args = std::env::args().skip(1);
    let mut seq = std::fs::read(args.next().unwrap()).unwrap();
    let names: Vec<String> = std::env::var("KINDS").unwrap_or("ind one top1 top2 top3 cum50 cum70 cum90 all tree".into()).split_whitespace().map(|x| x.to_string()).collect();
    let rounds: usize = std::env::var("ROUNDS").ok().and_then(|c| c.parse().ok()).unwrap_or(7);
    let work: usize = std::env::var("WORK").ok().and_then(|c| c.parse().ok()).unwrap_or(0);
    let n = *seq.iter().max().unwrap() as usize + 1;
    let len = seq.len();
    // Statistics from the first half, measured on the second half
    let half = len / 2;
    let mut s = Stat { n, pair: vec![0; n * n], triple: Default::default() };
    for w in seq[..half].windows(2) { s.pair[w[0] as usize * n + w[1] as usize] += 1 }
    for w in seq[..half].windows(3) { *s.triple.entry((w[0], w[1], w[2])).or_default() += 1 }
    seq.extend([END as u8; 64]);
    let steps = (len - half) as f64;
    // The same steps in an order that is easy to predict: what the jumps cost without mispredictions
    let easy: Vec<u8> = { let a = seq[half..half + 64].to_vec(); let mut e: Vec<u8> = a.iter().copied().cycle().take(len - half).collect(); e.extend([END as u8; 64]); e };
    let built: Vec<(String, (usize, Vec<u64>, usize))> = names.iter().map(|k| {
        let (kind, clones) = k.split_once('+').map(|(a, b)| (a, b.parse().unwrap())).unwrap_or((k, 0));
        (k.clone(), build(kind, clones, work, &s))
    }).collect();
    let mut best = vec![vec![]; built.len()];
    let mut best_easy = vec![vec![]; built.len()];
    let mut check = Vec::new();
    for r in 0..rounds {
        for (i, (_, (e, t, _))) in built.iter().enumerate() {
            unsafe {
                let entry = t[seq[half] as usize] as usize;
                let _ = e;
                let a = tick();
                let x = run(entry, t.as_ptr(), seq.as_ptr().add(half));
                let b = tick();
                best[i].push((b - a) as f64);
                let entry = t[easy[0] as usize] as usize;
                let a = tick();
                run(entry, t.as_ptr(), easy.as_ptr());
                let b = tick();
                best_easy[i].push((b - a) as f64);
                if r == 0 { check.push(x) }
            }
        }
    }
    assert!(check.iter().all(|&x| x == check[0]), "{check:?}");
    let k = core_per_tsc();
    println!("{} steps, {n} sorts", len - half);
    println!("{:<14} {:>12} {:>10} {:>12} {:>10}", "", "cycles/step", "easy", "difference", "code");
    for (i, (name, (_, _, size))) in built.iter().enumerate() {
        best[i].sort_by(|a, b| a.total_cmp(b));
        best_easy[i].sort_by(|a, b| a.total_cmp(b));
        let m = best[i][rounds / 2] * k / steps;
        let e = best_easy[i][rounds / 2] * k / steps;
        println!("{name:<14} {m:12.2} {e:10.2} {:12.2} {size:10}", m - e);
    }
}
