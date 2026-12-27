//! An index for upward questions, built when somebody asks for the first time.
//!
//! The tape answers questions about what lies to the right or inside from its links. What lies
//! around a token it only finds by searching backwards ([`Ast::enclosing_function`]). For many such
//! questions this list of all functions is the better tool: 16 bytes per function, one scan to build.
use crate::roles::*;
use super::scope::{scan, set};
use super::view::Ast;

#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// First and last token, from the parameters to the end of the body.
    pub start: u32,
    pub last: u32,
    /// The `{`, or the first token of an arrow function's expression.
    pub body: u32,
    /// Number of the function around this one; `u32::MAX` for none.
    pub parent: u32,
}
#[derive(Default)]
pub struct Functions {
    pub list: Vec<Function>,
}
impl Functions {
    pub fn build(&mut self, a: &Ast) {
        const ROLES: [[u8; 16]; 2] = set(&[PARAMS, ARROW_PARAMS, ARROW]);
        self.list.clear();
        let mut open = u32::MAX;
        assert!(a.raw.len() >= a.n + 32);
        for at in (0..a.n).step_by(32) {
            // SAFETY: 32 readable bytes, see above.
            let mut m = unsafe { scan(a.raw.as_ptr(), at, &ROLES) };
            while m != 0 {
                let i = at + m.trailing_zeros() as usize;
                m &= m - 1;
                let (start, body) = match a.raw[i] {
                    PARAMS => (i, a.link(i) + 1),
                    ARROW_PARAMS => (i, a.link(i) + 2),
                    // `x => …`; with parentheses it is already in the list.
                    _ if a.raw[i - 1] == BIND => (i - 1, i + 1),
                    _ => continue,
                };
                let last = if a.raw[body] == FNBODY { a.link(body) } else { a.link(body - 1) - 1 };
                while open != u32::MAX && self.list[open as usize].last < i as u32 {
                    open = self.list[open as usize].parent;
                }
                self.list.push(Function { start: start as u32, last: last as u32, body: body as u32, parent: open });
                open = self.list.len() as u32 - 1;
            }
        }
    }
    /// The innermost function around token `i`.
    #[inline]
    pub fn around(&self, i: usize) -> Option<&Function> {
        let mut at = self.list.partition_point(|f| f.start <= i as u32).wrapping_sub(1);
        loop {
            let f = self.list.get(at)?;
            if f.last >= i as u32 {
                return Some(f);
            }
            at = f.parent as usize;
        }
    }
}
