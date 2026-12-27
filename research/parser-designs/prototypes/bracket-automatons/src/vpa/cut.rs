//! Finds the automaton's state in front of any token without reading everything before it.
//!
//! What follows a bracket's closer was decided at its opener, so nested pairs can be jumped over. Inside a frame most
//! tokens need no history either: behind a `;` between statements or a `,` between arguments the state is always the
//! same. So for every frame that is open at the cut, from the outermost in: go back to such a token, then a few steps
//! forward. Nothing is guessed.
use super::classes::*;
use super::generator::Automaton;
use super::{L, opens, row_of};
use crate::roles::ERROR;
use crate::simd::*;

pub struct Cuts {
    /// By state: a bracket body it occurs in.
    home: Vec<u8>,
    /// By body and class: the row behind that class wherever in the body it stands, or `NONE`.
    after: Vec<[u16; COLS]>,
}
const NONE: u16 = u16::MAX;

impl Cuts {
    pub fn new(a: &Automaton) -> Self {
        let mut starts = vec![a.start];
        for row in &a.steps {
            for (x, e) in row.iter().enumerate() {
                if opens(x as u8) && e.role != ERROR && !starts.contains(&e.next) {
                    starts.push(e.next);
                }
            }
        }
        assert!(starts.len() < 255);
        let mut home = vec![0u8; a.steps.len()];
        // Body 0 belongs to the error state, where nothing is known.
        let mut after = vec![[NONE; COLS]];
        for (k, &b) in starts.iter().enumerate() {
            let mut seen = vec![false; a.steps.len()];
            let mut todo = vec![b];
            seen[b as usize] = true;
            let (mut to, mut varies) = ([NONE; COLS], [false; COLS]);
            while let Some(s) = todo.pop() {
                home[s as usize] = k as u8 + 1;
                for (x, e) in a.steps[s as usize].iter().enumerate() {
                    if e.role == ERROR || (RP..=COLC).contains(&(x as u8)) {
                        continue;
                    }
                    let n = if opens(x as u8) { e.cont } else { e.next };
                    varies[x] |= to[x] != NONE && to[x] != row_of(n) as u16;
                    to[x] = row_of(n) as u16;
                    if !std::mem::replace(&mut seen[n as usize], true) {
                        todo.push(n);
                    }
                }
            }
            for x in 0..COLS {
                if varies[x] {
                    to[x] = NONE;
                }
            }
            after.push(to);
        }
        Self { home, after }
    }

    /// Fills `to` with the slots in front of token `p`, given those in front of token `from <= p`.
    ///
    /// # Safety
    /// Classes and depths are known up to `p`; `table` is the packed table.
    pub unsafe fn resolve(&self, table: *const u64, l: L, from: usize, base: *const [u16; 2], p: usize, to: *mut [u16; 2]) {
        unsafe {
            let front = |i: usize| *l.d.add(i).sub(1) as usize;
            // Last token in `from..j` with a depth of less than `d` in front of it.
            let below = |j: usize, d: usize| -> Option<usize> {
                let mut at = j as isize - 32;
                loop {
                    let m = mask(gt(b(d as u8), ld(l.d.offset(at - 1))));
                    if m != 0 {
                        let k = at + 31 - m.leading_zeros() as isize;
                        return if k >= from as isize { Some(k as usize) } else { None };
                    }
                    at -= 32;
                    if at + 32 <= from as isize {
                        return None;
                    }
                }
            };
            let f = front(p);
            // The openers around `p`, innermost first.
            let mut around = [0u32; 256];
            let mut count = 0;
            let mut j = p;
            while count < f {
                let Some(k) = below(j, f - count) else { break };
                around[count] = k as u32;
                count += 1;
                j = k;
            }
            let m = f - count;
            for d in 0..m {
                *to.add(d) = *base.add(d);
            }
            let mut start = from;
            let mut state = (*base.add(m))[1];
            let mut row = [0u8; 512];
            for d in m..=f {
                let end = if d == f { p } else { around[f - 1 - d] as usize };
                // Back to a token that fixes the state.
                let fixed = &self.after[self.home[state as usize / COLS] as usize];
                let mut j = end;
                let mut steps = 0;
                while j > start {
                    let mut k = j - 1;
                    if front(k) > d {
                        // Over a nested pair. One that was open at `from` already is behind the base's state.
                        match below(k, d + 1) {
                            Some(o) if o >= start => k = o,
                            _ => break,
                        }
                    }
                    let x = *l.c.add(k);
                    let known = fixed[x as usize];
                    if known != NONE {
                        state = known;
                        break;
                    }
                    j = k;
                    if steps == row.len() {
                        // Rather long; start over from the front with a list.
                        return self.long(table, l, from, base, p, to);
                    }
                    row[steps] = x;
                    steps += 1;
                }
                while steps > 0 {
                    steps -= 1;
                    state = (*table.add(state as usize + row[steps] as usize) >> 16) as u16;
                }
                if d < f {
                    let e = *table.add(state as usize + *l.c.add(end) as usize);
                    *to.add(d) = [0, (e >> 16) as u16];
                    state = (e >> 48) as u16;
                    start = end + 1;
                } else {
                    *to.add(d) = [0, state];
                }
            }
        }
    }

    /// Token by token.
    #[cold]
    unsafe fn long(&self, table: *const u64, l: L, from: usize, base: *const [u16; 2], p: usize, to: *mut [u16; 2]) {
        unsafe {
            let mut slots = [[0u16; 2]; 258];
            for d in 0..=*l.d.add(from).sub(1) as usize {
                slots[d] = *base.add(d);
            }
            for i in from..p {
                let d = *l.d.add(i).sub(1) as usize;
                let e = *table.add(slots[d][1] as usize + *l.c.add(i) as usize);
                slots[d] = [0, (e >> 16) as u16];
                slots[d + 1] = [0, (e >> 48) as u16];
            }
            for d in 0..=*l.d.add(p).sub(1) as usize {
                *to.add(d) = slots[d];
            }
        }
    }
}
