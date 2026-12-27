//! What a bit per token "a line ends in front of it" costs if it is made next to the lexer: from the text and two bitmaps
//! a lexer has in some form, the first bytes of tokens and the bytes between tokens (white space and comments). 64 bytes
//! of text at a time. The result is compared with the bits made from the spans. The text is read a second time here, so
//! this is more than it would cost inside the lexer.
//! One pass over all files per round, median and least over ROUNDS; cycles per token.
use core::arch::x86_64::*;
use lab::clock::{core_per_tsc, pin, tick};
use lab::input::{collect, load};
use lab::tape::{lex, pad_kinds, tape};

#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,popcnt")]
unsafe fn lines(text: *const u8, starts: &[u64], gaps: &[u64], out: *mut u64) -> usize {
    unsafe {
        let (lf, cr) = (_mm256_set1_epi8(b'\n' as i8), _mm256_set1_epi8(b'\r' as i8));
        let (mut carry, mut at, mut word) = (0u8, 0usize, 0u64);
        for w in 0..starts.len() {
            let half = |j: usize| {
                let v = _mm256_loadu_si256(text.add(64 * w + 32 * j).cast());
                _mm256_movemask_epi8(_mm256_or_si256(_mm256_cmpeq_epi8(v, lf), _mm256_cmpeq_epi8(v, cr))) as u32 as u64
            };
            let nl = half(0) | half(1) << 32;
            let (start, gap) = (*starts.get_unchecked(w), *gaps.get_unchecked(w));
            // A line break carries through the rest of its gap onto the token behind it.
            let mut sum = 0;
            carry = _addcarry_u64(carry, nl & gap, gap, &mut sum);
            let bits = _pext_u64(sum & !gap, start);
            let n = start.count_ones() as usize;
            word |= bits << (at % 64);
            *out.add(at / 64) = word;
            let next = at + n;
            // Into the next word, if this one is full. Without the branch, through bytes, it is slower (0.77 for 0.68).
            if next / 64 != at / 64 {
                word = if at % 64 == 0 { 0 } else { bits >> (64 - at % 64) };
                *out.add(next / 64) = word;
            }
            at = next;
        }
        at
    }
}

fn main() {
    let env = |n: &str, d: usize| std::env::var(n).ok().and_then(|c| c.parse().ok()).unwrap_or(d);
    pin(env("CORE", 3));
    let ratio = core_per_tsc();
    let rounds = env("ROUNDS", 9);
    let mut tokens = oxc_lexer::Tokens::new();
    let mut files = Vec::new();
    let (mut total, mut bytes) = (0, 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        // Characters of more than one byte that end a line: a lexer has a path of its own for these.
        if input.bytes.windows(3).any(|w| w == [0xE2, 0x80, 0xA8] || w == [0xE2, 0x80, 0xA9]) {
            continue;
        }
        let words = input.len / 64 + 1;
        let (mut starts, mut gaps) = (vec![0u64; words], vec![!0u64; words]);
        for i in 0..=t.n {
            let s = t.spans[i];
            let (a, z) = (s.start as usize, s.end as usize);
            starts[a / 64] |= 1 << (a % 64);
            for j in a..z {
                gaps[j / 64] &= !(1 << (j % 64));
            }
        }
        // The end of file is no gap.
        for j in input.len..words * 64 {
            gaps[j / 64] &= !(1 << (j % 64));
        }
        let mut text = input.bytes[..input.len].to_vec();
        text.resize(words * 64 + 64, 0);
        let want: Vec<u8> = (0..=t.n).map(|i| unsafe { *t.lines().add(i / 8) } >> (i % 8) & 1).collect();
        total += t.n;
        bytes += input.len;
        files.push((text, starts, gaps, want));
    }
    let max = files.iter().map(|f| f.3.len()).max().unwrap();
    let mut out = vec![0u64; max / 64 + 1100];
    for (text, starts, gaps, want) in &files {
        // SAFETY: a word per 64 bytes of text, a bit per token.
        let n = unsafe { lines(text.as_ptr(), starts, gaps, out.as_mut_ptr()) };
        assert_eq!(n, want.len());
        for (i, &b) in want.iter().enumerate().skip(1) {
            assert_eq!((out[i / 64] >> (i % 64) & 1) as u8, b, "token {i}");
        }
    }
    let mut times: Vec<u64> = (0..rounds)
        .map(|_| {
            // Pieces of 64 KB of text, each once untimed, so that it lies in the caches as it does while it is lexed.
            let mut sum = 0;
            for (text, starts, gaps, _) in &files {
                for w in (0..starts.len()).step_by(1024) {
                    let to = (w + 1024).min(starts.len());
                    for timed in [false, true] {
                        let t0 = tick();
                        // SAFETY: as above.
                        std::hint::black_box(unsafe { lines(text.as_ptr().add(64 * w), &starts[w..to], &gaps[w..to], out.as_mut_ptr()) });
                        sum += if timed { tick() - t0 } else { 0 };
                    }
                }
            }
            sum
        })
        .collect();
    times.sort();
    let per = |t: u64| t as f64 * ratio / total as f64;
    println!("{} files, {total} tokens, {bytes} bytes, all bits right: median {:.3}, least {:.3} cycles per token", files.len(), per(times[rounds / 2]), per(times[0]));
}
