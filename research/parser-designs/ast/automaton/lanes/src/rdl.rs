//! Recursive descent that writes this tree: it reads assignment patterns again that were taken for expressions.
use crate::kinds::*;
use crate::tape::{Out, Tape};

/// The parser itself. By the last letter of its name it decides which lanes to write: here only the roles matter.
#[path = "../../../../descent/src/rd.rs"]
#[allow(dead_code, reason = "all but `patch` is for whole programs")]
mod full;

/// How many tokens may wait at once for what is on their right. Each takes 100 to 200 bytes of the stack.
const DEEP: usize = 4000;
/// Tokens that wait. What binary operators other than `**` need is limited by their levels, and what brackets need by the depth that the automaton takes.
static WAITS: [bool; 256] = {
    let mut t = [false; 256];
    let kinds = [
        Question, Colon, Arrow, Eq, NullishEq, PlusEq, MinusEq, StarEq, StarStarEq, SlashEq, PercentEq, AmpEq, AmpAmpEq, PipeEq, PipePipeEq, CaretEq, LShiftEq,
        RShiftEq, URShiftEq, StarStar, Bang, Tilde, Plus, Minus, PlusPlus, MinusMinus, KwTypeof, KwVoid, KwDelete, KwNew, KwIf, KwElse, KwDo, KwWhile, KwFor,
        KwWith,
    ];
    let mut i = 0;
    while i < kinds.len() {
        t[kinds[i] as usize] = true;
        i += 1;
    }
    t
};

/// Reads the pattern that begins at token `i` and gives its tokens the roles they have there. The error is the token where it is none.
pub fn patch(t: &Tape, out: &mut Out, i: usize) -> Result<(), usize> {
    let (mut depth, mut waiting) = (0, 0);
    // By depth, how many waited in front of the bracket. The automaton takes no more than 120.
    let mut around = [0; 128];
    for j in i..t.n {
        match t.kinds[j] {
            LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => {
                depth += 1;
                around[depth & 127] = waiting;
            }
            RParen | RBracket | RBrace | TemplateTail | TemplateTailCooked => {
                waiting = around[depth & 127];
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Comma => waiting = around[depth & 127],
            Semi if t.kinds[j + 1] != KwElse => waiting = around[depth & 127],
            k => {
                waiting += WAITS[k as usize] as usize;
                if waiting > DEEP {
                    return Err(j);
                }
            }
        }
    }
    full::patch(t, out, i)
}
