//! The first pass of the automaton parser on bit planes: the kinds of 256 (AVX2) or 512 (AVX-512) tokens become eight
//! planes, everything that depends on neighbours and on line breaks is a boolean equation, and seven planes go back as one
//! code per token (see `pcodes`). The eighth says which tokens change the depth, so that one shuffle gives the summands.
use crate::kinds as k;
use crate::planes::*;
use crate::simd::*;

/// What goes from block to block.
pub struct State {
    run: Run,
    pub deepest: V,
    bad: P,
    dotq: P,
    comma: P,
    lbrace: P,
    lead: P,
    key: P,
    colon: P,
    odd: P,
    brk: P,
}
impl State {
    pub fn start() -> Self {
        let no = P::none();
        // As if a `;` stood in front of the file.
        Self { run: run0(), deepest: zero(), bad: no, dotq: no, comma: no, lbrace: no, lead: P::last(), key: no, colon: no, odd: no, brk: no }
    }
    pub fn bad(&self) -> bool {
        self.bad.any()
    }
}
/// Places to write to. The masks have a bit per token.
#[derive(Clone, Copy)]
pub struct Lanes {
    pub code: *mut u8,
    pub depth: *mut u8,
    /// `)` in front of `=>`.
    pub params: *mut u64,
    /// `async` and `of`, which may be names.
    pub words: *mut u64,
}

/// By kind of the token behind a block: colon, `(`, `=>`, string.
static AFTER: [u8; 256] = {
    let mut t = [0; 256];
    t[k::Colon as usize] = 1;
    t[k::LParen as usize] = 2;
    t[k::Arrow as usize] = 4;
    t[k::String as usize] = 8;
    t[k::StringCooked as usize] = 8;
    t
};
/// By the low four bits of the code of a bracket: up or down. Zero where bit 7 is set.
static DELTA: [u8; 16] = {
    let mut t = [0; 16];
    let (up, down) = ([0, 2, 4, 8, 11], [1, 3, 5, 10]);
    let mut i = 0;
    while i < 5 {
        t[up[i]] = 1;
        if i < 4 {
            t[down[i]] = 0xFF;
        }
        i += 1;
    }
    t
};

/// `WIDE` tokens. `at` and `lines` point to the kinds and to the bits of the block's first token, with one more token
/// readable; `kinds` and `i` are for looking back.
#[inline(always)]
unsafe fn block(kinds: *const u8, i: usize, at: *const u8, lines: *const u8, to: Lanes, s: &mut State) {
    unsafe {
        let [b0, b1, b2, b3, b4, b5, b6, kw] = s2p(at).map(P);
        let u = b6 | kw;
        let (o, p) = (b0 | b1, b2 | b3);
        let (a01, x01) = (b0 & b1, b0 ^ b1);

        // Kinds below 32: variants take the number of what they are a variant of.
        let r01 = !(u | b5);
        let r1 = r01 & b4;
        let t = r1 & b3;
        let z = r1 & !p;
        let c0 = b0 | t | z & !o;
        let c1 = b1 | t;
        let c2 = b2 & !r1 | z & !x01;
        let c3 = b3 & !r1 | r1 & b2 & !a01;

        // 32 to 47
        let r2 = b5 & !(u | b4);
        let (h, g) = (r2 & !b3, r2 & b3);
        let a12 = b1 & b2;
        let bracket = h & !a12;
        let closer = bracket & b0;
        let lbrace = bracket & !(o | b2);
        let g0 = g & !b2;
        let g1 = g & b2;
        let dotq = h & a12 & !b0 | g1 & !o;
        let cq = g0 & b1;
        let colon = cq & !b0;
        let semicomma = g0 & !b1;
        let comma = semicomma & b0;
        let arrow = g1 & a01;
        let lparen = bracket & !b0 & b1;

        let behind = AFTER[*at.add(WIDE) as usize];
        let after = |bit: u8| _mm256_set1_epi64x((behind >> bit & 1) as i64);
        let nc = colon.back(after(0));
        let np = lparen.back(after(1));
        let na = arrow.back(after(2));

        // Keywords are names behind a dot and as keys. `{default: 1}` may be a switch clause.
        let q = b2 & !b3 & a01;
        let default = kw & q & !(b4 | b5);
        let high = b3 & !b2;
        let is_as = b5 & high & a01;
        let name = kw & (dotq.next(&mut s.dotq) | is_as | nc & (comma.next(&mut s.comma) | lbrace.next(&mut s.lbrace) & !default));
        let word = kw & !name;

        // The colon of a key, a label or `default` closes nothing.
        let plain = r01 & c0 & !(c1 | c2 | c3);
        let ident = plain | name;
        let key = name | r01 & !c3 & (c0 & !c2 | c2 & !c1);
        let lead = r01 | name | lbrace | closer | semicomma | word & (b3 & x01 | a01 & (b2 ^ b3));
        let mut free = colon & (key & lead.next(&mut s.lead) | default & !name).next(&mut s.key);
        let odd = colon & (closer & b2 | key & colon.next(&mut s.colon)).next(&mut s.odd);
        if unlikely(odd.any()) {
            free = free | P::load(colons(kinds, i, odd).as_ptr());
        }

        // Line breaks
        let nl = P::load(lines.cast());
        let nlb = next_bits(lines);
        let k10 = word & b5;
        let from = k10 & high & x01 & b1;
        let string = r01 & c0 & !c1 & c2 & !c3;
        let from_name = from & !string.back(after(3));
        let id = ident | from_name;
        let nx = id & (nc | np | na);
        let brk = word & !(b5 | b4 | b3 | b1) & !(b0 ^ b2);
        let label = plain & !nx & !nl & brk.next(&mut s.brk);
        let inc0 = b5 & b4 & !u & b3 & b1 & (b0 ^ b2) & nl;
        let rt = word & b4 & b3 & !o & nlb;
        let ret0 = rt & !b2;
        let yield0 = k10 & b2 & !b3 & !o & nlb;

        s.bad = s.bad
            | arrow & nl
            | rt & b2
            | t & b2
            | b6 & !kw & (b5 | b4 & b3 & (o | b2))
            | kw & (b6 | b5 & (b4 | b3 & b2));
        (closer & b1 & na).store(to.params);
        (k10 & b0 & (q | high & !b1)).store(to.words);

        let first = word & !(b5 | b4 | b3 | b2 | b1);
        let nest = bracket | cq & !free | r01 & c3 & !(c2 | c0) | first & b0;
        let codes = [
            (c0 | name) ^ first ^ free ^ (id & (nc | np)) ^ from_name,
            (c1 & !name) ^ (id & (np | na)) ^ ret0 ^ from_name,
            (c2 & !name) ^ nx ^ label,
            (c3 & !name) ^ nx ^ label ^ yield0 ^ from_name,
            ((b4 & !r1 | kw & b5) & !name) ^ label ^ from_name,
            ((b5 ^ kw) & !name) ^ free ^ inc0 ^ ret0,
            ((b6 | kw & !b5) & !name) ^ inc0,
            !nest,
        ];
        p2depth(codes.map(|x| x.0), to.code, to.depth, &DELTA, &mut s.run, &mut s.deepest);
    }
}

/// Which of the colons `odd`, all behind `]` or behind a key and another colon, close nothing.
#[cold]
#[inline(never)]
unsafe fn colons(kinds: *const u8, i: usize, odd: P) -> [u64; WORDS] {
    unsafe {
        let mut m = [0u64; WORDS];
        odd.store(m.as_mut_ptr());
        for (w, m) in m.iter_mut().enumerate() {
            let mut left = *m;
            while left != 0 {
                let at = left.trailing_zeros() as usize;
                left &= left - 1;
                let colon = i + 64 * w + at;
                let free = if *kinds.add(colon - 1) == k::RBracket { computed(kinds, colon - 1) } else { !conditional(kinds, colon) };
                *m &= !((!free as u64) << at);
            }
        }
        m
    }
}
fn nest(x: u8) -> i32 {
    matches!(x, k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked) as i32
        - matches!(x, k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked) as i32
}
/// Whether the bracket that ends at token `close` is a computed key, `[key]: value` and not `a ? b[c] : d`.
#[inline(always)]
unsafe fn computed(kinds: *const u8, close: usize) -> bool {
    unsafe {
        let mut open = 0;
        let mut j = close;
        loop {
            open += nest(*kinds.add(j));
            if open == 0 || j == 0 {
                break;
            }
            j -= 1;
        }
        j > 0 && matches!(*kinds.add(j - 1), k::LBrace | k::Comma)
    }
}
/// Whether the colon before the name in front of token `colon` belongs to a conditional. Then so does this one.
unsafe fn conditional(kinds: *const u8, colon: usize) -> bool {
    unsafe {
        let (mut open, mut pending) = (0, 0);
        let mut j = colon - 2;
        while j > 0 {
            j -= 1;
            let x = *kinds.add(j);
            open += nest(x);
            if open < 0 {
                break;
            }
            if open > 0 {
                continue;
            }
            match x {
                k::Colon => pending += 1,
                k::Question if pending == 0 => return true,
                k::Question => pending -= 1,
                k::Semi | k::KwCase | k::KwDefault | k::Comma => break,
                _ => {}
            }
        }
        false
    }
}

/// Tokens `from..to` of a file of `n`, `from` a multiple of `WIDE`; writes whole blocks. `lines` has a bit per token.
#[inline(never)]
pub unsafe fn planes(kinds: *const u8, lines: *const u8, n: usize, from: usize, to: usize, lanes: Lanes, state: &mut State) {
    unsafe {
        let mut i = from;
        let place = |i: usize| Lanes {
            code: lanes.code.add(i),
            depth: lanes.depth.add(i),
            params: lanes.params.add((i - from) / 64),
            words: lanes.words.add((i - from) / 64),
        };
        // There are 128 kinds behind the last token and as many bits as tokens and 64 more.
        while i < to && i + WIDE + 64 <= n {
            block(kinds, i, kinds.add(i), lines.add(i / 8), place(i), state);
            i += WIDE;
        }
        while i < to {
            let mut kb = [k::Eof; WIDE + 64];
            let mut lb = [0u8; WIDE / 8 + 16];
            let left = (n - i).min(WIDE + 1);
            kb.as_mut_ptr().copy_from_nonoverlapping(kinds.add(i), left);
            lb.as_mut_ptr().copy_from_nonoverlapping(lines.add(i / 8), left / 8 + 1);
            block(kinds, i, kb.as_ptr(), lb.as_ptr(), place(i), state);
            i += WIDE;
        }
    }
}
