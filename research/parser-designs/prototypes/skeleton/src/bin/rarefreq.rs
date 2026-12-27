//! How often the parser leaves its straight paths, per 1000 tokens.
use lab::count3::{Count3, N};
use lab::input::{collect, load};
use lab::skel2_tables::cls::*;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
use std::sync::atomic::Ordering::Relaxed;
fn main() {
    let mut tokens = Tokens::new();
    let mut total = 0;
    let mut p = Count3::default();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        total += t.n;
        let _ = p.parse(&t, &mut o);
    }
    let names = [(48, "R_CLASS"), (49, "R_COMMA"), (50, "R_NSTAR"), (51, "R_STAR"), (52, "R_KW"), (53, "R_TGT_ARR"), (54, "R_TGT_OBJ"), (55, "R_FORHEAD"), (56, "R_KWNAME"), (57, "R_GETSET"), (58, "R_CASE"),
        (100 + FNG as usize, "kw function*"), (100 + DO as usize, "kw do"), (100 + ASYNC as usize, "kw async"), (100 + STATIC as usize, "kw static"), (100 + IMPORT as usize, "kw import"), (100 + EXPORT as usize, "kw export"), (100 + DEFAULT as usize, "kw default"), (100 + AWAIT as usize, "kw await"), (100 + YIELD as usize, "kw yield"),
        (200, "gaps"), (201, "colons (calls)"), (202, "far"), (203, "far steps"), (204, "operators"), (205, "declarators"), (206, "declarator commas"), (207, "openers loop"),
        (300 + VAR as usize, "mark var"), (300 + RETURN as usize, "mark return"), (300 + THROW as usize, "mark throw"), (300 + NEW as usize, "mark new"), (300 + DWHILE as usize, "mark do-while"), (300 + YIELD as usize, "mark yield"), (300 + COLON as usize, "mark label"),
        (400 + UNOP as usize, "op unary"), (400 + ADD as usize, "op +-"), (400 + EQ as usize, "op ="), (400 + ASOP as usize, "op +="), (400 + ARROW as usize, "op =>"), (400 + COLON as usize, "op cond :"), (400 + INCDEC as usize, "op ++ prefix"), (400 + OROR as usize, "op ||"), (400 + ANDAND as usize, "op &&"), (400 + EQL as usize, "op ==="), (400 + REL as usize, "op <"), (400 + BOR as usize, "op |"), (400 + MUL as usize, "op /%"), (400 + STAR as usize, "op *"), (400 + SHIFT as usize, "op <<"), (400 + BAND as usize, "op &")];
    println!("{total} tokens");
    for (i, n) in names {
        println!("{n:<18} {:>8.3}", 1000.0 * N[i].load(Relaxed) as f64 / total as f64);
    }
}
