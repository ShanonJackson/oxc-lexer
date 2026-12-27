//! Where the automaton's state does not depend on what came before.
use super::classes as c;
use super::r#gen::Automaton;
use crate::roles::ERROR;

/// By the state a bracket body starts in and by class: the state behind that class, if it is the same wherever in the
/// body the token stands; `NEVER` if the class cannot stand there, `VARIES` otherwise.
pub struct Resets(pub Vec<Option<[u16; c::COLS]>>);
pub const NEVER: u16 = u16::MAX;
pub const VARIES: u16 = u16::MAX - 1;

pub fn opens(x: usize) -> bool {
    (c::LP as usize..=c::QUES as usize).contains(&x)
}
pub fn closes(x: usize) -> bool {
    (c::RP as usize..=c::COLC as usize).contains(&x)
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
