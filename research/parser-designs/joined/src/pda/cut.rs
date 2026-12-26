//! Where the automaton's state does not depend on what came before.
//!
//! Let `s` be the state of a frame somewhere. What the frame goes through from there on is limited to the states that can
//! be reached from `s` without leaving the frame. If all of those that can read a token at all go on in the same state,
//! that token fixes the state: behind it, the state is known without knowing anything in between. Behind the last such
//! token fewer states are possible, because no more of them come, and among those others may fix the state: `,` in a list
//! of variables. The same holds if there is none.
//!
//! Three sorts of tokens in front are told apart: a dot, behind which every word is a name; `}` and `)`, behind which a
//! name begins a statement; and all others.
use super::classes::*;
use super::r#gen::{ASI, Automaton, LOOSE, SPECIAL};
use crate::roles::ERROR;
use std::collections::HashMap;

pub const VARIES: u16 = u16::MAX;

/// For one set of states: the columns that fix the state, the state behind each, and what is to be asked next.
#[derive(Clone, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct Reset {
    /// By low half of the column, a bit per high half: 0 to 7.
    pub low: [u8; 16],
    /// Bits 0 to 2: high halves 8 to 10. Bits 3 to 7: high halves 0, 5, 8, 9, 10 of columns that only count behind `}` and `)`.
    pub high: [u8; 16],
    pub to: [u16; COLUMNS],
    /// The table for what follows such a column.
    pub then: [u16; COLUMNS],
    /// The table if there is no such column. The table itself: nothing more to be found.
    pub none: u16,
}
impl Reset {
    /// As it lies in memory.
    pub fn bytes(&self) -> Vec<u8> {
        let words = self.to.iter().chain(&self.then).chain([&self.none]);
        self.low.iter().chain(&self.high).copied().chain(words.flat_map(|w| w.to_le_bytes())).collect()
    }
}
/// High half to bits of `low` and `high`.
pub const ROWS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
pub const HIGH: [u8; 16] = [8, 0, 0, 0, 0, 16, 0, 0, 1 | 32, 2 | 64, 4 | 128, 0, 0, 0, 0, 0];
/// The bits of `high` that count behind every token.
pub const ALWAYS: u8 = 7;

pub struct Resets {
    /// By state, an index into `tables`.
    pub of: Vec<u16>,
    pub tables: Vec<Reset>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Events {
    alone: u128,
    behind: u128,
}
/// What stands in front of a token.
const OTHER: usize = 0;
const DOTS: usize = 1;
const BRACE: usize = 2;
fn sort(class: u8) -> usize {
    match class {
        DOT | QDOT => DOTS,
        RC | RP => BRACE,
        _ => OTHER,
    }
}
fn closer_of(open: u8) -> u8 {
    match open {
        LP | LPA => RP,
        LB => RB,
        LC => RC,
        TH => TT,
        _ => COLC,
    }
}
#[derive(Clone, Copy)]
struct Go {
    class: u8,
    next: u16,
    /// Of the token that stands in front of the next one.
    sort: u8,
    opens: bool,
    weak: bool,
}
/// How often one asks again.
const LEVELS: usize = 2;

struct Maker<'a> {
    a: &'a Automaton,
    goes: Vec<Vec<Go>>,
    scale: u16,
    known: HashMap<(u16, [bool; 3], Events), u16>,
    tables: Vec<Reset>,
    same: HashMap<Reset, u16>,
}

impl Maker<'_> {
    /// The table for state `s` with one of the sorts `sorts` in front, if `without` do not occur.
    fn table(&mut self, s: u16, sorts: [bool; 3], without: Events, level: usize) -> u16 {
        let key = (s, sorts, without);
        if let Some(&id) = self.known.get(&key) {
            return id;
        }
        let (exact, all) = self.reach(s, sorts, without, true);
        let mut to = exact;
        if level > 0 {
            // A comma separates variables if they are not ended by a line break alone. This is a guess; the end of the
            // stream before tells.
            let (bold, _) = self.reach(s, sorts, without, false);
            to[COMMA as usize] = bold[COMMA as usize];
        }
        let _ = all;
        let mut events = without;
        let mut r = Reset { low: [0; 16], high: [0; 16], to: [VARIES; COLUMNS], then: [0; COLUMNS], none: 0 };
        for k in 0..COLUMNS {
            let class = CLASS_OF[k];
            let (alone, behind) = to[class as usize];
            let (row, column) = (k / 16, k % 16);
            if alone != VARIES {
                r.to[k] = alone;
                if row < 8 {
                    r.low[column] |= 1 << row;
                } else {
                    r.high[column] |= HIGH[row] & ALWAYS;
                }
                assert!(row < 8 || HIGH[row] & ALWAYS != 0);
            } else if behind != VARIES && HIGH[row] & !ALWAYS != 0 {
                r.to[k] = behind;
                r.high[column] |= HIGH[row] & !ALWAYS;
            }
        }
        // A class counts as excluded only if all of its columns are.
        for class in 0..COLS {
            let mut columns = (0..COLUMNS).filter(|&k| CLASS_OF[k] as usize == class);
            let (alone, behind) = to[class];
            if alone != VARIES {
                events.alone |= 1 << class;
            } else if behind != VARIES && columns.all(|k| r.to[k] != VARIES) {
                events.behind |= 1 << class;
            }
        }
        let fixed: Vec<(usize, u16)> = (0..COLUMNS).filter(|&k| r.to[k] != VARIES).map(|k| (k, r.to[k])).collect();
        if level + 1 < LEVELS && !fixed.is_empty() {
            for &(k, s) in &fixed {
                let mut sorts = [false; 3];
                sorts[sort(CLASS_OF[k])] = true;
                r.then[k] = self.table(s, sorts, events, level + 1);
            }
            r.none = self.table(s, sorts, events, level + 1);
        } else {
            // Nothing follows: `EMPTY` finds nothing.
            r.none = 0;
        }
        for v in &mut r.to {
            if *v != VARIES {
                *v *= self.scale;
            }
        }
        let next = self.tables.len() as u16;
        let id = *self.same.entry(r.clone()).or_insert(next);
        if id == next {
            self.tables.push(r);
        }
        self.known.insert(key, id);
        id
    }

    /// By class, the state behind it if it is the same from everywhere: behind any token but a dot, and behind `}` or `)`.
    fn reach(&self, s: u16, sorts: [bool; 3], without: Events, weak: bool) -> ([(u16, u16); COLS], usize) {
        const NONE: u16 = VARIES - 1;
        let mut seen = vec![[false; 3]; self.a.steps.len()];
        let mut todo = Vec::new();
        for f in 0..3 {
            if sorts[f] {
                seen[s as usize][f] = true;
                todo.push((s, f));
            }
        }
        let mut to = [(NONE, NONE); COLS];
        let mut count = 0;
        let put = |v: &mut u16, next: u16| *v = if *v == NONE || *v == next { next } else { VARIES };
        while let Some((q, f)) = todo.pop() {
            count += 1;
            for g in &self.goes[q as usize] {
                if g.weak && !weak {
                    continue;
                }
                let x = g.class as usize;
                if f != DOTS && without.alone >> x & 1 != 0 || f == BRACE && without.behind >> x & 1 != 0 {
                    continue;
                }
                // A bracket does not count: what is asked for is a token behind which the frame goes on at once.
                let next = if g.opens { VARIES } else { g.next };
                if f != DOTS {
                    put(&mut to[x].0, next);
                }
                if f == BRACE {
                    put(&mut to[x].1, next);
                }
                if !std::mem::replace(&mut seen[g.next as usize][g.sort as usize], true) {
                    todo.push((g.next, g.sort as usize));
                }
            }
        }
        for v in &mut to {
            if v.0 == NONE {
                v.0 = VARIES;
            }
            if v.1 == NONE {
                v.1 = VARIES;
            }
        }
        (to, count)
    }
}

impl Resets {
    /// `scale` is applied to the states in the tables.
    pub fn new(a: &Automaton, scale: u16) -> Self {
        let goes = a
            .steps
            .iter()
            .map(|row| {
                (0..COLS as u8)
                    .filter(|&x| row[x as usize].role != ERROR && !closes(x))
                    .map(|x| {
                        let e = row[x as usize];
                        let weak = e.role >= SPECIAL && a.special[(e.role - SPECIAL) as usize].1 & (ASI | LOOSE) != 0;
                        let last = if e.opens { closer_of(x) } else { x };
                        Go { class: x, next: if e.opens { e.cont } else { e.next }, sort: sort(last) as u8, opens: e.opens, weak }
                    })
                    .collect()
            })
            .collect();
        // Table 0 finds nothing and leads to itself.
        let empty = Reset { low: [0; 16], high: [0; 16], to: [VARIES; COLUMNS], then: [0; COLUMNS], none: 0 };
        let mut m = Maker { a, goes, scale, known: HashMap::new(), tables: vec![empty.clone()], same: HashMap::from([(empty, 0)]) };
        let of = (0..a.steps.len() as u16).map(|s| if s == 0 { 0 } else { m.table(s, [true; 3], Events::default(), 0) }).collect();
        Self { of, tables: m.tables }
    }
}
