//! Finds the first place where the depth lane disagrees with the baseline's nesting.
use lab::input::load;
use lab::roles::*;
use lab::skel::Skel;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    for path in std::env::args().skip(1) {
        let input = load(&path);
        let mut tokens = Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&input, &tokens);
        let t = tape(&input, &tokens, &pad);
        let mut a = Out::with_len(t.n);
        let mut b = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut a).is_err() { continue; }
        let mut sk = Skel::default();
        let _ = sk.parse(&t, &mut b);
        let s = sk.depth_lane();
        let mut d = 0i32;
        let mut shown = 0;
        for i in 0..t.n {
            let r = a.role[i];
            let open = matches!(r, CALL|NEWARGS|INDEX|GROUP|ARRAY|OBJECT|ARRAY_BIND|OBJECT_BIND|ARRAY_TGT|OBJECT_TGT|TPL_HEAD|TAG_HEAD|COMPUTED|PARAMS|ARROW_PARAMS|HEAD|FOR_HEAD|CATCH_HEAD|BLOCK|FNBODY|CLASS_BODY|SWITCH_BODY|STATIC_BLOCK|IMPORT_SPECS|EXPORT_SPECS|ATTRS|COND_Q|CASE);
            let mut close = matches!(r, CLOSE|TPL_TAIL|COND_C|CASE_COLON);
            if r == CASE_COLON && a.role[i-1] == DEFAULT_CASE { close = false; }
            d += open as i32 - close as i32;
            if s[i] as i32 != d {
                let ctx = (i.saturating_sub(8)..(i + 5).min(t.n)).map(|j| if j == i { format!("»{}«", t.text(j)) } else { t.text(j).chars().take(14).collect() }).collect::<Vec<_>>().join(" ");
                println!("{:<28} {i}: lane {} real {d}  {} : {ctx}", input.name, s[i], NAMES[r as usize]);
                d = s[i] as i32;
                shown += 1;
                if shown == 4 { break; }
            }
        }
    }
}
