//! Cuts every file at STEP (301) token intervals and compares the slots with those of reading everything.
use lab::input::{collect, load};
use lab::tape::{Out, lex, pad_kinds, tape};
use lab::vpa::cut::Cuts;
use lab::vpa::*;
use oxc_lexer::Tokens;
fn main() {
    let step: usize = std::env::var("STEP").ok().and_then(|s| s.parse().ok()).unwrap_or(301);
    let a = machine();
    let cuts = Cuts::new(a);
    let arena = Arena::default();
    let table = unsafe { arena.0.add(T).cast::<u64>() };
    let mut tokens = Tokens::new();
    let (mut count, mut wrong, mut files) = (0, 0, 0);
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut out = Out::with_len(t.n);
        let l = lanes(&arena, &t, &mut out);
        if slow::classify(&t, l).is_err() {
            continue;
        }
        files += 1;
        let mut slot = [[0u16; 2]; 260];
        slot[0] = [0, row_of(a.start) as u16];
        let (mut from, mut base) = (0, slot);
        for i in 0..t.n {
            let d = unsafe { *l.d.add(i).sub(1) } as usize;
            if i > 0 && i % step == 0 {
                let mut to = [[0u16; 2]; 260];
                unsafe { cuts.resolve(table, l, from, base.as_ptr(), i, to.as_mut_ptr()) };
                count += 1;
                if (0..=d).any(|k| to[k][1] != slot[k][1]) {
                    wrong += 1;
                    if wrong < 5 {
                        println!("{path} token {i}: {:?} rather than {:?}", &to[..=d], &slot[..=d]);
                    }
                }
                from = i;
                base = slot;
            }
            let e = unsafe { *table.add(slot[d][1] as usize + *l.c.add(i) as usize) };
            slot[d] = [0, (e >> 16) as u16];
            slot[d + 1] = [0, (e >> 48) as u16];
        }
    }
    println!("{files} files, {count} cuts, {wrong} wrong");
}
