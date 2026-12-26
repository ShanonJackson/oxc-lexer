//! The tree of recursive descent in the lanes of the automaton, for what the automaton refuses.
use crate::auto::MAX_DEPTH;
use crate::kinds as k;
use crate::roles::*;
use crate::tape::{Out, Tape};
use crate::vpa::classes as c;

/// Whether the brackets alone go deeper than the lanes can say. Recursive descent would need its stack to find out.
pub fn too_deep(t: &Tape) -> bool {
    let mut depth = 0i32;
    t.kinds[..t.n].iter().any(|&x| {
        depth += match x {
            k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked => 1,
            k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => -1,
            _ => 0,
        };
        depth > MAX_DEPTH as i32
    })
}

/// Parses a file and writes the final roles to `out`, the depths behind the tokens to `depths` (one more in front) and what the
/// automaton would say of each token's level and limit to `levels`; the end of file has an entry, too. The error is the token
/// it stopped at.
pub unsafe fn lanes(t: &Tape, out: &mut Out, depths: *mut u8, levels: &mut [u8]) -> Result<(), usize> {
    assert!(t.eofs.is_empty() && t.kinds.len() >= t.n + 8 && t.spans.len() >= t.n + 8 && out.role.len() >= t.n + 64 && levels.len() > t.n);
    let mut marks = vec![0u8; t.n + 256];
    // SAFETY: room for all tokens, see above.
    unsafe {
        crate::rdtm::parse_marking(t, out, marks.as_mut_ptr())?;
        *depths.sub(1) = 0;
        let role = &mut out.role;
        let mut depth = 0u8;
        // Last tokens of brackets that no closer ends.
        let mut shut: Vec<usize> = Vec::new();
        // By depth, whether a type ends in front of the `?` of a conditional type; and what holds behind that.
        let mut asks = [false; MAX_DEPTH as usize + 2];
        let mut outer: Vec<(u8, bool)> = Vec::new();
        for i in 0..=t.n {
            let x = if i < t.n { role[i] } else { EMPTY };
            let class = match t.kinds[i] {
                k::Colon => match x {
                    COND_C | TCOND_C => c::COLC,
                    CASE_COLON if role[i - 1] != DEFAULT_CASE => c::COLC,
                    ANNOT if t.kinds[i - 1] == k::RParen => c::RTO,
                    _ => c::COLON,
                },
                k::Question if matches!(x, COND_Q | TCOND_Q) => c::QUES,
                k::Question => c::OPT,
                k::Lt if matches!(x, TARGS | TPARAMS | TASSERT) => c::LT,
                k::Gt if x == CLOSE => c::GTC,
                k::KwAs | k::KwSatisfies if matches!(x, TAS | MAP_AS) => c::ASOF,
                k::KwExtends if x == TBOUND => c::BOUND,
                k::KwCase if x != CASE => c::ID,
                k::JsxLt if x != JSX_ELEM => c::JCL,
                k::JsxTagEnd if x != CLOSE => c::GT,
                x => c::KC[x as usize],
            };
            let level = c::level(class, if x == HASHBANG { EMPTY } else { x });
            let level = if marks[i] != 0 { level.min(1) } else { level };
            match class {
                c::RP..=c::GTC => depth -= 1,
                c::LP..=c::BOUND if depth == MAX_DEPTH => return Err(i),
                c::LP..=c::BOUND => {
                    depth += 1;
                    asks[depth as usize] = false;
                }
                // Something else in this frame
                _ if level < 4 => asks[depth as usize] = false,
                _ => {}
            }
            let here = &mut asks[depth as usize];
            let x = match x {
                TEXTENDS => {
                    outer.push((depth, *here));
                    *here = true;
                    x
                }
                TCOND_C => {
                    *here = outer.pop().is_some_and(|o| o.0 == depth && o.1);
                    if *here { TCOND_C_X } else { x }
                }
                TARROW..=TASSERTS if *here => x + (TARROW_X - TARROW),
                _ => x,
            };
            role[i] = x;
            match class {
                c::RTO | c::ASOF | c::BOUND => shut.push(out.link[i] as usize - 1),
                _ => {}
            }
            let open = shut.len();
            while shut.last() == Some(&i) {
                shut.pop();
                depth -= 1;
            }
            // More of them than the keys can count, see `constraint` in scan.rs.
            if open - shut.len() > 7 {
                return Err(i);
            }
            *depths.add(i) = depth;
            levels[i] = level | (14 - c::bound(class, if x == HASHBANG { EMPTY } else { x })) << 4;
        }
    }
    Ok(())
}
