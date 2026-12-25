//! Where the automaton's state does not depend on what came before.
use super::classes as c;
use super::r#gen::Automaton;
use super::r#gen::ERROR;

/// By the state a bracket body starts in and by class: the state behind that class, if it is the same wherever in the
/// body the token stands; `NEVER` if the class cannot stand there, `VARIES` otherwise.
pub struct Resets(pub Vec<Option<[u16; c::COLS]>>);
pub const NEVER: u16 = u16::MAX;
pub const VARIES: u16 = u16::MAX - 1;

pub fn opens(x: usize) -> bool {
    c::OPENERS.contains(&(x as u8))
}
pub fn closes(x: usize) -> bool {
    c::CLOSERS.contains(&(x as u8))
}

impl Resets {
    pub fn new(a: &Automaton) -> Self {
        let mut starts = a.starts.to_vec();
        for row in &a.steps {
            for (x, e) in row.iter().enumerate() {
                if opens(x) && e.role != ERROR && !starts.contains(&e.next) {
                    starts.push(e.next);
                }
            }
        }
        let mut out = vec![None; a.steps.len()];
        for &b in &starts {
            let mut seen = vec![false; a.steps.len()];
            let mut todo = vec![b];
            seen[b as usize] = true;
            let mut to = [NEVER; c::COLS];
            while let Some(s) = todo.pop() {
                for (x, e) in a.steps[s as usize].iter().enumerate() {
                    if e.role == ERROR || closes(x) {
                        continue;
                    }
                    let n = if opens(x) { e.cont } else { e.next };
                    to[x] = if opens(x) { VARIES } else if to[x] == NEVER || to[x] == n { n } else { VARIES };
                    if !std::mem::replace(&mut seen[n as usize], true) {
                        todo.push(n);
                    }
                }
            }
            out[b as usize] = Some(to);
        }
        Self(out)
    }
    pub fn get(&self, body: u16, class: u8) -> Option<u16> {
        self.0[body as usize].as_ref().map(|v| v[class as usize]).filter(|&x| x < VARIES)
    }
}

/// What `Resets` says, but from any state on instead of from the start of a bracket's body: what a frame that is in state `s`
/// can still go through is less than all of its body. Many states have the same table.
pub struct Fixed {
    /// By state, an index into `tables`.
    pub of: Vec<u16>,
    pub tables: Vec<[u16; c::COLS]>,
}
impl Fixed {
    pub fn new(a: &Automaton) -> Self {
        let n = a.steps.len();
        // By state, what one step does, and where the frame goes from there.
        let mut to = vec![[NEVER; c::COLS]; n];
        let mut next: Vec<Vec<u16>> = Vec::with_capacity(n);
        for (s, row) in a.steps.iter().enumerate() {
            let mut v = Vec::new();
            for (x, e) in row.iter().enumerate() {
                if e.role != ERROR && !closes(x) {
                    to[s][x] = if opens(x) { VARIES } else { e.next };
                    v.push(if opens(x) { e.cont } else { e.next });
                }
            }
            v.sort_unstable();
            v.dedup();
            next.push(v);
        }
        // Everything that can happen later is added until nothing changes.
        let mut again = true;
        while again {
            again = false;
            for s in (0..n).rev() {
                let mut mine = to[s];
                for &q in &next[s] {
                    let other = &to[q as usize];
                    for x in 0..c::COLS {
                        let (a, b) = (mine[x], other[x]);
                        let either = if a == NEVER { b } else { a };
                        mine[x] = if b == NEVER || either == b { either } else { VARIES };
                    }
                }
                again |= mine != to[s];
                to[s] = mine;
            }
        }
        let mut known = std::collections::HashMap::new();
        let mut tables = Vec::new();
        let of = to
            .iter()
            .map(|t| {
                *known.entry(*t).or_insert_with(|| {
                    tables.push(*t);
                    tables.len() as u16 - 1
                })
            })
            .collect();
        Self { of, tables }
    }
}
