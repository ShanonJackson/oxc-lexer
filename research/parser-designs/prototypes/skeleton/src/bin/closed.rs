//! Checks all triples of token classes: do the pair rules ever turn a token into a bracket or a bracket into something else,
//! so that the depth lane and the list of brackets would disagree? Prints what it finds.
use lab::gen6::{P_COL, P_ROW, R_COL, R_ROW, W_COL, W_ROW, bit, c6};
use lab::skel6_tables::{DELTA6, KC6, OPEN_MIN};
fn main() {
    let flip = bit::A | bit::B | bit::C | bit::D | bit::E | bit::I;
    let set = |cols: &[u8; 16], rows: &[u8; 16], c: u8| cols[(c & 15) as usize] & rows[(c >> 4) as usize];
    let step = |c: u8| if c >= OPEN_MIN { 1 } else if c < 16 { DELTA6[c as usize] as i8 } else { 0 };
    let mut classes: Vec<u8> = KC6.iter().copied().filter(|&c| c != 0).chain([c6::ID, c6::KCOLON]).collect();
    classes.sort_unstable();
    classes.dedup();
    let (mut triples, mut bad) = (0, 0);
    for &a in &classes {
        for &b in &classes {
            for &c in &classes {
                triples += 1;
                let h2 = set(&P_COL, &P_ROW, a) & set(&R_COL, &R_ROW, b);
                let h3 = set(&P_COL, &P_ROW, b) & set(&R_COL, &R_ROW, c);
                let v = c ^ ((h3 | h2 & set(&W_COL, &W_ROW, c)) & flip);
                let colon = |x: u8| x == c6::COLON || x == c6::KCOLON;
                if step(v) != step(c) && !(colon(v) && colon(c)) || (v == c6::QUES) != (c == c6::QUES) {
                    bad += 1;
                    if bad <= 20 {
                        println!("classes {a} {b} {c}: {c} becomes {v}, depth step {} becomes {}", step(c), step(v));
                    }
                }
            }
        }
    }
    println!("{} classes, {triples} triples, {bad} change the depth", classes.len());
}
