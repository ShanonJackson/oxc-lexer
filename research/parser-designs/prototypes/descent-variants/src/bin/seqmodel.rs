//! `seqmodel <files of u16>`: what the software predictors say about the jump sequences of `dispatch16` (second half, cold), for comparison with
//! the real one. DELAY=<n>: tables learn n jumps late.
use std::collections::VecDeque;

#[derive(Clone, Copy, Default)]
struct Ent { tag: u64, tgt: u16, conf: u8, u: u8, valid: bool }
struct Cfg { name: &'static str, lens: Vec<usize>, sets: usize, ways: usize, delay: usize, base: bool, conf_need: u8 }

fn mix(h: u64, v: u64) -> u64 { let h = (h ^ v).wrapping_mul(0x9E3779B97F4A7C15); h ^ (h >> 29) }

/// Misprediction rate, history of `lens` jumps back, hashed perfectly.
fn run(seq: &[u16], c: &Cfg) -> f64 {
    let nt = c.lens.len();
    let mut t = vec![vec![Ent::default(); c.sets * c.ways]; nt];
    let mut base = vec![(u16::MAX, 0u8); 4096];
    let mut miss = 0u64;
    let mut rnd = 12345u32;
    let max = *c.lens.iter().max().unwrap();
    // Incremental hashes: polynomial over the last L ids
    const B: u64 = 0x100000001B3 | 1;
    let pw: Vec<u64> = c.lens.iter().map(|&l| (0..l).fold(1u64, |a, _| a.wrapping_mul(B))).collect();
    let mut h = vec![0u64; nt];
    let mut pending: VecDeque<(usize, Vec<u64>)> = VecDeque::new();
    let id = |x: u16| mix(0x77, x as u64 + 1);
    for i in max + 1..seq.len() - 1 {
        // history = the last l jumps before the one at i: sources seq[i-1], seq[i-2]...
        if i == max + 1 {
            for k in 0..nt { h[k] = 0; for j in (1..=c.lens[k]).rev() { h[k] = h[k].wrapping_mul(B).wrapping_add(id(seq[i - j])); } }
        } else {
            for k in 0..nt {
                h[k] = h[k].wrapping_mul(B).wrapping_add(id(seq[i - 1])).wrapping_sub(id(seq[i - 1 - c.lens[k]]).wrapping_mul(pw[k]));
            }
        }
        let cur = seq[i];
        let keys: Vec<u64> = (0..nt).map(|k| mix(h[k], (cur as u64) << 8 | k as u64)).collect();
        let look = |t: &Vec<Vec<Ent>>, keys: &Vec<u64>| {
            let (mut prov, mut alt) = (None, None);
            for k in (0..nt).rev() {
                let set = (keys[k] % c.sets as u64) as usize;
                let tag = keys[k] >> 40 & 0x1FFF;
                for w in 0..c.ways {
                    let e = &t[k][set * c.ways + w];
                    if e.valid && e.tag == tag {
                        if prov.is_none() { prov = Some((k, set * c.ways + w)) } else if alt.is_none() { alt = Some((k, set * c.ways + w)) }
                        break;
                    }
                }
                if alt.is_some() { break }
            }
            (prov, alt)
        };
        let (prov, alt) = look(&t, &keys);
        let b = if c.base { base[cur as usize].0 } else { u16::MAX };
        let altt = alt.map_or(b, |(k, x)| t[k][x].tgt);
        let pred = prov.map_or(b, |(k, x)| if t[k][x].conf < c.conf_need { altt } else { t[k][x].tgt });
        if pred != seq[i + 1] { miss += 1 }
        pending.push_back((i, keys));
        while pending.len() > c.delay {
            let (j, keys) = pending.pop_front().unwrap();
            let (cur, tgt) = (seq[j], seq[j + 1]);
            let (prov, alt) = look(&t, &keys);
            let b = base[cur as usize].0;
            let altt = alt.map_or(b, |(k, x)| t[k][x].tgt);
            let pt = prov.map_or(b, |(k, x)| t[k][x].tgt);
            let pred = prov.map_or(b, |(k, x)| if t[k][x].conf < c.conf_need { altt } else { t[k][x].tgt });
            let first = prov.map_or(0, |(k, _)| k + 1);
            if pred != tgt && first < nt && pt != tgt {
                rnd = rnd.wrapping_mul(1664525).wrapping_add(1013904223);
                let mut start = first;
                if start + 1 < nt && rnd >> 16 & 1 != 0 { start += 1 }
                for k in start..nt {
                    let set = (keys[k] % c.sets as u64) as usize;
                    let tag = keys[k] >> 40 & 0x1FFF;
                    let mut v = None;
                    for w in 0..c.ways {
                        let e = &t[k][set * c.ways + w];
                        if !e.valid || e.u == 0 { v = Some(set * c.ways + w); if !e.valid { break } }
                    }
                    if let Some(v) = v { t[k][v] = Ent { tag, tgt, conf: 0, u: 0, valid: true }; break }
                    for w in 0..c.ways { rnd = rnd.wrapping_mul(1664525).wrapping_add(1013904223); if rnd >> 16 & 1 != 0 { t[k][set * c.ways + w].u = 0 } }
                }
            }
            if let Some((k, x)) = prov {
                let e = &mut t[k][x];
                if e.tgt == tgt { if e.conf < 3 { e.conf += 1 } if altt != tgt { e.u = 1 } }
                else if e.conf > 0 { e.conf -= 1 } else { e.tgt = tgt; e.u = 0 }
            }
            let e = &mut base[cur as usize];
            if e.0 == tgt { if e.1 < 3 { e.1 += 1 } } else if e.1 > 0 { e.1 -= 1 } else { e.0 = tgt }
        }
    }
    miss as f64 / (seq.len() - max - 2) as f64
}

fn main() {
    let mk = |name, lens: &[usize], sets, ways, delay, base, conf_need| Cfg { name, lens: lens.to_vec(), sets, ways, delay, base, conf_need };
    let cfgs = [
        mk("glc 8/34/66/194 x512", &[8, 34, 66, 194], 256, 2, 0, true, 1),
        mk("17/33/194 3x1K", &[17, 33, 194], 512, 2, 0, true, 1),
        mk("17/33/194 delay 30", &[17, 33, 194], 512, 2, 30, true, 1),
        mk("8/34/66/194 delay 30", &[8, 34, 66, 194], 256, 2, 30, true, 1),
        mk("4/8/16/32/64 x4K", &[4, 8, 16, 32, 64], 2048, 2, 0, true, 1),
        mk("2/4/8/16/32/64 x4K", &[2, 4, 8, 16, 32, 64], 2048, 2, 0, true, 1),
        mk("1/2/4/8/16/32/64x64K", &[1, 2, 4, 8, 16, 32, 64], 32768, 2, 0, true, 1),
        mk("same, delay 30", &[1, 2, 4, 8, 16, 32, 64], 32768, 2, 30, true, 1),
        mk("8 x64K", &[8], 32768, 2, 0, true, 0),
        mk("4 x64K", &[4], 32768, 2, 0, true, 0),
        mk("2 x64K", &[2], 32768, 2, 0, true, 0),
        mk("1 x64K", &[1], 32768, 2, 0, true, 0),
        mk("1 x64K, only last", &[1], 1, 1, 0, true, 3),
    ];
    for f in std::env::args().skip(1) {
        let raw = std::fs::read(&f).unwrap();
        let seq: Vec<u16> = raw.chunks(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
        let half = &seq[seq.len() / 2..];
        println!("{f}: {} jumps", half.len());
        for c in &cfgs { println!("  {:26} {:.3}", c.name, run(half, c)); }
    }
}
