//! The two branch predictor models of `tools/bpsim`, for experiments on streams of decisions instead of programs.

const HW: usize = 16;
#[derive(Clone, Default)]
pub struct Hist {
    w: [u64; HW],
}
impl Hist {
    fn push(&mut self, bits: u32, v: u64, words: usize) {
        for i in (1..words).rev() {
            self.w[i] = self.w[i] << bits | self.w[i - 1] >> (64 - bits);
        }
        self.w[0] = (self.w[0] << bits) ^ v;
    }
    fn prefixes(&self, len: &[u32], seed: u64, out: &mut [u64; 16]) {
        let mix = |h: u64, v: u64| {
            let h = (h ^ v).wrapping_mul(0x9E3779B97F4A7C15);
            h ^ (h >> 29)
        };
        let (mut acc, mut w) = (seed, 0usize);
        for (i, &l) in len.iter().enumerate() {
            while l as usize >= (w + 1) * 64 {
                acc = mix(acc, self.w[w]);
                w += 1;
            }
            let rest = l as usize - w * 64;
            let part = if rest > 0 { self.w[w] & ((1u64 << rest) - 1) } else { 0 };
            let x = mix(acc, part.wrapping_add(0x1234567 * (i as u64 + 1)));
            out[i] = x ^ (x >> 31);
        }
    }
}

#[derive(Clone, Copy, Default)]
struct IEnt {
    tag: u32,
    tgt: u64,
    conf: u8,
    u: u8,
    valid: bool,
}
struct Ittage {
    len: Vec<u32>,
    logsets: u32,
    ways: usize,
    t: Vec<Vec<IEnt>>,
    base: Vec<IEnt>,
    logbase: u32,
}
#[derive(Clone, Copy, Default)]
struct TEnt {
    tag: u16,
    ctr: i8,
    u: u8,
}
struct Tage {
    len: Vec<u32>,
    logsets: u32,
    ways: usize,
    tagbits: u32,
    t: Vec<Vec<TEnt>>,
    base: Vec<i8>,
    logbase: u32,
    use_alt: i32,
    tick: u32,
}
struct Rnd(u32);
impl Rnd {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 16
    }
}
fn ctr(c: &mut i8, t: bool, lim: i8) {
    if t {
        if *c < lim {
            *c += 1
        }
    } else if *c > -lim - 1 {
        *c -= 1
    }
}

/// `glc`: calibrated on this machine. `big`: more than real cores have.
pub struct Model {
    d: Tage,
    i: Ittage,
    h: Hist,
    words: usize,
    big: bool,
    rnd: Rnd,
}
impl Model {
    pub fn new(big: bool) -> Self {
        let mk = |len: &[u32], ls: u32, ways: usize, tb: u32, lb: u32| Tage {
            len: len.to_vec(), logsets: ls, ways, tagbits: tb, t: vec![vec![TEnt::default(); ways << ls]; len.len()], base: vec![0; 1 << lb], logbase: lb, use_alt: 0, tick: 0,
        };
        let mi = |len: &[u32], ls: u32, ways: usize, lb: u32| Ittage {
            len: len.to_vec(), logsets: ls, ways, t: vec![vec![IEnt::default(); ways << ls]; len.len()], base: vec![IEnt::default(); 1 << lb], logbase: lb,
        };
        let (d, i) = if big {
            (mk(&[4, 7, 12, 19, 30, 46, 72, 111, 172, 267, 413, 640], 12, 2, 13, 14), mi(&[6, 12, 22, 40, 72, 128, 230, 400, 640], 11, 2, 13))
        } else {
            (mk(&[16, 68, 132, 388], 10, 4, 12, 13), mi(&[16, 68, 132, 388], 8, 2, 12))
        };
        let words = (*d.len.last().unwrap() as usize + 63) / 64 + 1;
        Self { d, i, h: Hist::default(), words, big, rnd: Rnd(0x12345) }
    }
    fn taken(&mut self, pc: u64, tgt: u64) {
        if !self.big {
            let fp = (pc ^ (pc >> 3) ^ (pc >> 7)) & 0xFFFF;
            self.h.push(2, (fp & 0x3FF) ^ ((tgt ^ (tgt >> 4)) & 0x3F), self.words);
        }
    }
    /// A conditional branch; whether it was mispredicted.
    pub fn cond(&mut self, pc: u64, tgt: u64, taken: bool) -> bool {
        let p = &mut self.d;
        let mut hs = [0u64; 16];
        self.h.prefixes(&p.len, pc.wrapping_mul(0x2545F4914F6CDD1D), &mut hs);
        let nt = p.len.len();
        let mut hit = [usize::MAX; 16];
        let (mut prov, mut alt) = (usize::MAX, usize::MAX);
        for i in (0..nt).rev() {
            let set = hs[i] as usize & ((1 << p.logsets) - 1);
            let tag = (hs[i] >> 40) as u16 & ((1 << p.tagbits) - 1);
            for w in 0..p.ways {
                let e = &p.t[i][set * p.ways + w];
                if e.tag == tag && e.u & 0x80 != 0 {
                    hit[i] = set * p.ways + w;
                    break;
                }
            }
            if hit[i] != usize::MAX {
                if prov == usize::MAX { prov = i } else { alt = i; break; }
            }
        }
        let b = ((pc ^ (pc >> p.logbase)) & ((1 << p.logbase) - 1)) as usize;
        let bp = p.base[b] >= 0;
        let has = prov != usize::MAX;
        let altp = if alt != usize::MAX { p.t[alt][hit[alt]].ctr >= 0 } else { bp };
        let pe = if has { p.t[prov][hit[prov]] } else { TEnt::default() };
        let pp = if has { pe.ctr >= 0 } else { bp };
        let weak = has && (pe.ctr == 0 || pe.ctr == -1) && pe.u & 3 == 0;
        let pred = if weak && p.use_alt >= 0 { altp } else { pp };
        let miss = pred != taken;
        if weak && pp != altp {
            p.use_alt = (p.use_alt + if altp == taken { 1 } else { -1 }).clamp(-8, 7);
        }
        let first = if has { prov + 1 } else { 0 };
        if miss && first < nt && !(weak && pp == taken) {
            let mut start = first;
            if start + 1 < nt && self.rnd.next() & 1 != 0 { start += 1 }
            let (mut left, mut failed) = (2, 0);
            let mut i = start;
            while i < nt && left > 0 {
                let set = hs[i] as usize & ((1 << p.logsets) - 1);
                let tag = (hs[i] >> 40) as u16 & ((1 << p.tagbits) - 1);
                let mut v = usize::MAX;
                for w in 0..p.ways {
                    let e = &p.t[i][set * p.ways + w];
                    if e.u & 3 == 0 {
                        v = set * p.ways + w;
                        if e.u & 0x80 == 0 { break; }
                    }
                }
                if v != usize::MAX {
                    p.t[i][v] = TEnt { tag, ctr: if taken { 0 } else { -1 }, u: 0x80 };
                    left -= 1;
                    i += 1;
                } else {
                    failed += 1;
                    for w in 0..p.ways {
                        if self.rnd.next() & 1 != 0 && p.t[i][set * p.ways + w].u & 3 != 0 { p.t[i][set * p.ways + w].u -= 1 }
                    }
                }
                i += 1;
            }
            p.tick += failed;
            if p.tick > 1 << (p.logsets + 1) {
                p.tick = 0;
                for t in &mut p.t { for e in t { if e.u & 3 != 0 { e.u -= 1 } } }
            }
        }
        if has {
            ctr(&mut p.t[prov][hit[prov]].ctr, taken, 3);
            if p.t[prov][hit[prov]].u & 3 == 0 {
                if alt != usize::MAX { ctr(&mut p.t[alt][hit[alt]].ctr, taken, 3) } else { ctr(&mut p.base[b], taken, 1) }
            }
            if pp != altp {
                let u = &mut p.t[prov][hit[prov]].u;
                if pp == taken { if *u & 3 < 3 { *u += 1 } } else if *u & 3 != 0 { *u -= 1 }
            }
        } else {
            ctr(&mut p.base[b], taken, 1);
        }
        if self.big { self.h.push(1, taken as u64, self.words) } else if taken { self.taken(pc, tgt) }
        miss
    }
    /// An indirect jump.
    pub fn jump(&mut self, pc: u64, tgt: u64) -> bool {
        let p = &mut self.i;
        let mut hs = [0u64; 16];
        self.h.prefixes(&p.len, pc.wrapping_mul(0xD6E8FEB86659FD93), &mut hs);
        let nt = p.len.len();
        let mut hit = [usize::MAX; 16];
        let (mut prov, mut alt) = (usize::MAX, usize::MAX);
        for i in (0..nt).rev() {
            let set = hs[i] as usize & ((1 << p.logsets) - 1);
            let tag = (hs[i] >> 40) as u32 & 0x1FFF;
            for w in 0..p.ways {
                let e = &p.t[i][set * p.ways + w];
                if e.valid && e.tag == tag {
                    hit[i] = set * p.ways + w;
                    break;
                }
            }
            if hit[i] != usize::MAX {
                if prov == usize::MAX { prov = i } else { alt = i; break; }
            }
        }
        let b = ((pc ^ (pc >> p.logbase)) & ((1 << p.logbase) - 1)) as usize;
        let has = prov != usize::MAX;
        let altt = if alt != usize::MAX { p.t[alt][hit[alt]].tgt } else { p.base[b].tgt };
        let pt = if has { p.t[prov][hit[prov]].tgt } else { p.base[b].tgt };
        let pred = if has && p.t[prov][hit[prov]].conf == 0 { altt } else { pt };
        let miss = pred != tgt;
        let first = if has { prov + 1 } else { 0 };
        if miss && first < nt && pt != tgt {
            let mut start = first;
            if start + 1 < nt && self.rnd.next() & 1 != 0 { start += 1 }
            for i in start..nt {
                let set = hs[i] as usize & ((1 << p.logsets) - 1);
                let tag = (hs[i] >> 40) as u32 & 0x1FFF;
                let mut v = usize::MAX;
                for w in 0..p.ways {
                    let e = &p.t[i][set * p.ways + w];
                    if !e.valid || e.u == 0 {
                        v = set * p.ways + w;
                        if !e.valid { break; }
                    }
                }
                if v != usize::MAX {
                    p.t[i][v] = IEnt { tag, tgt, conf: 0, u: 0, valid: true };
                    break;
                }
                for w in 0..p.ways { if self.rnd.next() & 1 != 0 { p.t[i][set * p.ways + w].u = 0 } }
            }
        }
        if has {
            let e = &mut p.t[prov][hit[prov]];
            if e.tgt == tgt {
                if e.conf < 3 { e.conf += 1 }
                if altt != tgt { e.u = 1 }
            } else if e.conf > 0 { e.conf -= 1 } else { e.tgt = tgt; e.u = 0 }
            if e.conf == 0 && alt != usize::MAX {
                let a = &mut p.t[alt][hit[alt]];
                if a.tgt == tgt { if a.conf < 3 { a.conf += 1 } } else if a.conf > 0 { a.conf -= 1 } else { a.tgt = tgt }
            }
        }
        let e = &mut p.base[b];
        if e.tgt == tgt { if e.conf < 3 { e.conf += 1 } } else if e.conf > 0 { e.conf -= 1 } else { e.tgt = tgt }
        if self.big { self.h.push(4, tgt.wrapping_mul(0x9E3779B97F4A7C15) >> 60, self.words) } else { self.taken(pc, tgt) }
        miss
    }
}
