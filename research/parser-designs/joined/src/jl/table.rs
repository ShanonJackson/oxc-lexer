//! The automaton over joined entries, made from the one over tokens by taking two steps at once.
use super::columns::*;
use crate::pda::classes::{self as c, bound, closes, level, opens};
use crate::pda::r#gen::{ASI, Automaton, SPECIAL};
use crate::roles::ERROR;
use std::collections::HashMap;

/// Reasons beyond those of `gen`: the operand cannot be a string, a number, or `null`, `true` or `false`.
pub const NOT: [u8; 3] = [8, 16, 32];
/// Operands' roles from here on are numbers of (role, reasons).
pub const MARKED: u8 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Step {
    /// State of this frame, state of the frame a bracket opens.
    pub here: u16,
    pub below: u16,
    /// Role of the main token or, from `SPECIAL` on, a number.
    pub main: u8,
    /// Level | (14 - bound) << 4.
    pub x4: u8,
    /// Role of the operand, 0 if there is none; from `MARKED` on a number.
    pub operand: u8,
}
pub const NO: Step = Step { here: 0, below: 0, main: ERROR, x4: 0, operand: 0 };

pub struct Joined {
    pub steps: Vec<[Step; COLUMNS]>,
    pub start: u16,
    /// (role, reasons).
    pub mains: Vec<(u8, u8)>,
    pub operands: Vec<(u8, u8)>,
    /// States before minimisation.
    pub raw: usize,
}

pub fn join(a: &Automaton) -> Joined {
    let mains: Vec<(u8, u8)> = a.special.clone();
    let mut operands: Vec<(u8, u8)> = Vec::new();
    let plain = |r: u8| if r >= SPECIAL && r != ERROR { a.special[(r - SPECIAL) as usize] } else { (r, 0) };
    let number = |v: &mut Vec<(u8, u8)>, x: (u8, u8)| {
        v.iter().position(|y| *y == x).unwrap_or_else(|| {
            v.push(x);
            v.len() - 1
        }) as u8
    };
    // States from here on are those behind `break` and `continue`, where a name is a label.
    let label = a.steps.len();
    let mut row = |s: usize| -> [Step; COLUMNS] {
        std::array::from_fn(|q| {
            let (mut xs, mut y) = classes(q as u8);
            let s = if s >= label {
                match (q as u8, &mut xs[..]) {
                    (IDENT, _) => y = c::LBL,
                    (_, [x]) => *x = c::LBL,
                    _ => return NO,
                }
                s - label
            } else {
                s
            };
            let one = |s: usize, op: (u8, u8)| -> Option<((u8, u8), Step)> {
                let e = a.steps[s][y as usize];
                if e.role == ERROR || y == c::CASE && e.opens == (q as u8 == CASEN) {
                    return None;
                }
                let (role, why) = plain(e.role);
                assert!(op.0 == 0 || why & ASI == 0 || !closes(y));
                let (here, below) = if e.opens { (e.cont, e.next) } else { (e.next, 0) };
                assert!(e.opens == opens(y) || y == c::CASE);
                let here = if matches!(q as u8, BREAKL | CONTINUEL) { here as usize + label } else { here as usize };
                // A closer closes the frame even if a statement begins in front of it.
                let level = level(y, role).min(if (op.1 | why) & ASI != 0 { 1 } else { 15 });
                Some((op, Step { here: here as u16, below, main: e.role, x4: if role == ERROR { 0 } else { level | (14 - bound(y, role)) << 4 }, operand: 0 }))
            };
            let r = if xs.is_empty() {
                one(s, (0, 0))
            } else {
                let v: Vec<Option<((u8, u8), Step)>> = xs
                    .iter()
                    .map(|&x| {
                        let e = a.steps[s][x as usize];
                        if e.role == ERROR { None } else { one(e.next as usize, plain(e.role)) }
                    })
                    .collect();
                let some: Vec<_> = v.iter().flatten().copied().collect();
                assert!(some.iter().all(|x| *x == some[0]), "operands of one sort differ: {some:?}");
                let not = v.iter().zip(NOT).filter(|x| x.0.is_none() && v.len() > 1).fold(0, |a, x| a | x.1);
                some.first().map(|&((role, why), step)| ((role, why | not), step))
            };
            let Some((op, mut step)) = r else { return NO };
            step.operand = if op.1 == 0 { op.0 } else { MARKED + number(&mut operands, op) };
            step
        })
    };
    // States that occur.
    let mut ids: Vec<u16> = vec![u16::MAX; 2 * label];
    let mut order = vec![0usize, a.start as usize];
    ids[0] = 0;
    ids[a.start as usize] = 1;
    let mut steps = vec![[NO; COLUMNS]];
    let mut at = 1;
    while at < order.len() {
        let mut r = row(order[at]);
        for e in &mut r {
            for t in [&mut e.here, &mut e.below] {
                if ids[*t as usize] == u16::MAX {
                    ids[*t as usize] = order.len() as u16;
                    order.push(*t as usize);
                }
                *t = ids[*t as usize];
            }
        }
        steps.push(r);
        at += 1;
    }
    let raw = steps.len();
    // Merge states that cannot be told apart.
    let mut block = vec![0usize; raw];
    let mut count = 0;
    loop {
        let mut keys: HashMap<Vec<(usize, usize, u32)>, usize> = HashMap::new();
        let mut fresh = vec![0; raw];
        for (s, r) in steps.iter().enumerate() {
            let mut key: Vec<_> = r.iter().map(|e| (block[e.here as usize], block[e.below as usize], u32::from_le_bytes([e.main, e.x4, e.operand, 0]))).collect();
            key.push((block[s], (s == 0) as usize, 0));
            let n = keys.len();
            fresh[s] = *keys.entry(key).or_insert(n);
        }
        let n = keys.len();
        block = fresh;
        if n == count {
            break;
        }
        count = n;
    }
    let mut out = Vec::new();
    for s in 0..raw {
        if block[s] == out.len() {
            out.push(steps[s].map(|e| Step { here: block[e.here as usize] as u16, below: block[e.below as usize] as u16, ..e }));
        }
    }
    Joined { steps: out, start: block[1] as u16, mains, operands, raw }
}
