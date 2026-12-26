//! Where the automaton's state does not depend on what came before; see `pda::cut`. Entries say more than tokens, so the
//! token in front needs no special treatment.
use super::columns::{COLUMNS, classes, main};
use super::table::{Joined, MARKED, Step};
use crate::pda::classes::{closes, opens};
use crate::pda::r#gen::{ASI, LOOSE, SPECIAL};
use crate::roles::ERROR;
use std::collections::HashMap;

pub const VARIES: u16 = u16::MAX;

/// For one set of states: the columns that fix the state, the state behind each, and what is to be asked next.
#[derive(Clone, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct Reset {
    /// By low half of the column, a bit per high half: 0 to 7, 8 to 15.
    pub low: [u8; 16],
    pub high: [u8; 16],
    pub to: [u16; COLUMNS],
    /// The table for what follows such a column.
    pub then: [u16; COLUMNS],
    /// The table if there is no such column. 0: nothing more to be found.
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
pub const LOWER: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
pub const UPPER: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 64, 128];

pub struct Resets {
    /// By state, an index into `tables`.
    pub of: Vec<u16>,
    pub tables: Vec<Reset>,
}
type Set = [u128; 2];
const LEVELS: usize = 2;

#[derive(Clone, Copy)]
struct Go {
    column: u8,
    next: u16,
    opens: bool,
    weak: bool,
}
struct Maker {
    goes: Vec<Vec<Go>>,
    scale: u16,
    known: HashMap<(u16, Set), u16>,
    tables: Vec<Reset>,
    same: HashMap<Reset, u16>,
}
impl Maker {
    fn table(&mut self, s: u16, without: Set, level: usize) -> u16 {
        if let Some(&id) = self.known.get(&(s, without)) {
            return id;
        }
        let mut to = self.reach(s, without, true);
        if level > 0 {
            // A comma separates variables if they are not ended by a line break alone. This is a guess; the end of the stream
            // before tells.
            let bold = self.reach(s, without, false);
            for sort in 0..3 {
                let q = (sort * 32 + main::COMMA) as usize;
                to[q] = bold[q];
            }
        }
        let mut events = without;
        let mut r = Reset { low: [0; 16], high: [0; 16], to: [VARIES; COLUMNS], then: [0; COLUMNS], none: 0 };
        for q in 0..COLUMNS {
            if to[q] != VARIES {
                r.to[q] = to[q];
                if q < 128 { r.low[q % 16] |= 1 << (q / 16) } else { r.high[q % 16] |= 1 << (q / 16 - 8) }
                events[q / 128] |= 1 << (q % 128);
            }
        }
        if level + 1 < LEVELS && events != without {
            for q in 0..COLUMNS {
                if to[q] != VARIES {
                    r.then[q] = self.table(to[q], events, level + 1);
                }
            }
            r.none = self.table(s, events, level + 1);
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
        self.known.insert((s, without), id);
        id
    }
    /// By column, the state behind it if it is the same from everywhere.
    fn reach(&self, s: u16, without: Set, weak: bool) -> [u16; COLUMNS] {
        const NONE: u16 = VARIES - 1;
        let mut seen = vec![false; self.goes.len()];
        seen[s as usize] = true;
        let mut todo = vec![s];
        let mut to = [NONE; COLUMNS];
        while let Some(p) = todo.pop() {
            for g in &self.goes[p as usize] {
                let q = g.column as usize;
                if g.weak && !weak || without[q / 128] >> (q % 128) & 1 != 0 {
                    continue;
                }
                let next = if g.opens { VARIES } else { g.next };
                to[q] = if to[q] == NONE || to[q] == next { next } else { VARIES };
                if !std::mem::replace(&mut seen[g.next as usize], true) {
                    todo.push(g.next);
                }
            }
        }
        to.map(|x| if x == NONE { VARIES } else { x })
    }
}
impl Resets {
    /// `scale` is applied to the states in the tables.
    pub fn new(j: &Joined, scale: u16) -> Self {
        let mains: Vec<u8> = (0..COLUMNS).map(|q| classes(q as u8).1).collect();
        let weak = |e: &Step| {
            e.main >= SPECIAL && j.mains[(e.main - SPECIAL) as usize].1 & (ASI | LOOSE) != 0
                || e.operand >= MARKED && j.operands[(e.operand - MARKED) as usize].1 & ASI != 0
        };
        let goes = j
            .steps
            .iter()
            .map(|row| {
                (0..COLUMNS)
                    .filter(|&q| row[q].main != ERROR && !closes(mains[q]))
                    .map(|q| Go { column: q as u8, next: row[q].here, opens: opens(mains[q]) && row[q].below != 0, weak: weak(&row[q]) })
                    .collect()
            })
            .collect();
        let empty = Reset { low: [0; 16], high: [0; 16], to: [VARIES; COLUMNS], then: [0; COLUMNS], none: 0 };
        let mut m = Maker { goes, scale, known: HashMap::new(), tables: vec![empty.clone()], same: HashMap::from([(empty, 0)]) };
        let of = (0..j.steps.len() as u16).map(|s| if s == 0 { 0 } else { m.table(s, [0; 2], 0) }).collect();
        Self { of, tables: m.tables }
    }
}
