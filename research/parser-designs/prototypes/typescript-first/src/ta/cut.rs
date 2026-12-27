//! Where the automaton's state does not depend on what came before.
//!
//! Let `s` be the state of a frame somewhere. What the frame goes through from there on is limited to the states that can
//! be reached from `s` without leaving the frame. If all of those that can read a token at all go on in the same state,
//! that token fixes the state: behind it, the state is known without knowing anything in between. Behind the last such
//! token fewer states are possible, because no more of them come, and among those others may fix the state: `,` in a list
//! of variables. The same holds if there is none.
//!
//! Two sorts of tokens in front are told apart: `}` and `)`, behind which a name begins a statement; and all others.
//! From ../../vpa/src/pda/cut.rs, for columns that are classes.
use super::classes::*;
use super::r#gen::{ASI, Automaton, LOOSE};
use crate::roles::ERROR;
use std::collections::HashMap;

pub const VARIES: u16 = u16::MAX;

/// For one set of states: the columns that fix the state, the state behind each, and what is to be asked next.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Reset {
    /// Columns that fix the state behind any token, by low half, a bit per high half.
    pub alone: [u8; 16],
    /// Those that do it behind `}` and `)` only.
    pub behind: [u8; 16],
    pub to: [u16; COLS],
    /// The table for what follows such a column.
    pub then: [u16; COLS],
    /// The table if there is no such column. The table itself: nothing more to be found.
    pub none: u16,
}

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
const OTHERS: usize = 0;
const BRACE: usize = 1;
const SORTS: usize = 2;
fn sort(class: u8) -> usize {
    if matches!(class, RC | RP) { BRACE } else { OTHERS }
}
fn closer_of(open: u8) -> u8 {
    match open {
        LP | LPA => RP,
        LB..=LBM => RB,
        LC => RC,
        TH => TT,
        LA | LA0 | LAG => RA,
        JLT => JTE,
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
    known: HashMap<(u16, [bool; SORTS], Events), u16>,
    tables: Vec<Reset>,
    same: HashMap<Reset, u16>,
}

impl Maker<'_> {
    /// The table for state `s` with one of the sorts `sorts` in front, if `without` do not occur.
    fn table(&mut self, s: u16, sorts: [bool; SORTS], without: Events, level: usize) -> u16 {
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
        let mut r = Reset { alone: [0; 16], behind: [0; 16], to: [VARIES; COLS], then: [0; COLS], none: 0 };
        for k in 0..COLS {
            let (alone, behind) = to[k];
            let (row, column) = (k / 16, k % 16);
            if alone != VARIES {
                r.to[k] = alone;
                r.alone[column] |= 1 << row;
            } else if behind != VARIES {
                r.to[k] = behind;
                r.behind[column] |= 1 << row;
            }
        }
        for class in 0..COLS {
            let (alone, behind) = to[class];
            if alone != VARIES {
                events.alone |= 1 << class;
            } else if behind != VARIES {
                events.behind |= 1 << class;
            }
        }
        let fixed: Vec<(usize, u16)> = (0..COLS).filter(|&k| r.to[k] != VARIES).map(|k| (k, r.to[k])).collect();
        if level + 1 < LEVELS && !fixed.is_empty() {
            for &(k, s) in &fixed {
                let mut sorts = [false; SORTS];
                sorts[sort(k as u8)] = true;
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
    fn reach(&self, s: u16, sorts: [bool; SORTS], without: Events, weak: bool) -> ([(u16, u16); COLS], usize) {
        const NONE: u16 = VARIES - 1;
        let mut seen = vec![[false; SORTS]; self.a.steps.len()];
        let mut todo = Vec::new();
        for f in 0..SORTS {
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
                if without.alone >> x & 1 != 0 || f == BRACE && without.behind >> x & 1 != 0 {
                    continue;
                }
                // A bracket does not count: what is asked for is a token behind which the frame goes on at once.
                let next = if g.opens { VARIES } else { g.next };
                put(&mut to[x].0, next);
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
                let mut v = Vec::new();
                for x in (0..COLS as u8).filter(|&x| row[x as usize].role != ERROR && !closes(x)) {
                    let e = row[x as usize];
                    let weak = e.why & (ASI | LOOSE) != 0;
                    let next = if e.opens { e.cont } else { e.next };
                    let last = if e.opens { closer_of(x) } else { x };
                    v.push(Go { class: x, next, sort: sort(last) as u8, opens: e.opens, weak });
                    if unclosed(x) {
                        v.push(Go { class: x, next, sort: BRACE as u8, opens: true, weak });
                    }
                }
                v
            })
            .collect();
        // Table 0 finds nothing and leads to itself.
        let empty = Reset { alone: [0; 16], behind: [0; 16], to: [VARIES; COLS], then: [0; COLS], none: 0 };
        let mut m = Maker { a, goes, scale, known: HashMap::new(), tables: vec![empty.clone()], same: HashMap::from([(empty, 0)]) };
        let of = (0..a.steps.len() as u16).map(|s| if s == 0 { 0 } else { m.table(s, [true; SORTS], Events::default(), 0) }).collect();
        Self { of, tables: m.tables }
    }
}
