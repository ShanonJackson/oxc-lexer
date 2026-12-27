//! Whether the fast scan says what the plain one says, for every token.
use lab::input::{collect, load};
use lab::prep::Prep;
use lab::scan::Scan;
use lab::tape::{lex, pad_kinds, tape};
fn main() {
    let show: usize = std::env::var("SHOW").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let (mut files, mut same, mut bad, mut both) = (0, 0, 0, 0);
    let mut prep = Prep::default();
    let mut scan = Scan::default();
    let mut lanes: Vec<u8> = Vec::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut tokens = oxc_lexer::Tokens::new();
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        files += 1;
        let one = t.n + 512;
        if lanes.len() < 2 * one {
            lanes.resize(2 * one, 77);
        }
        let a = prep.run(&t);
        // SAFETY: 64 bytes in front and more than 256 behind.
        let (cl, dl) = unsafe { (lanes.as_mut_ptr().add(64), lanes.as_mut_ptr().add(one + 64)) };
        let e = unsafe { scan.run(&t, cl, dl) };
        let word = |i: usize| t.kinds.get(i).map_or(String::new(), |_| t.src[t.spans[i].start as usize..t.spans[i].end as usize].iter().map(|&c| c as char).take(20).collect::<String>());
        let near = |i: usize| (i.saturating_sub(6)..(i + 5).min(t.n)).map(|j| if j == i { format!("»{}«", word(j)) } else { word(j) }).collect::<Vec<_>>().join(" ");
        match (a, e) {
            (Ok(()), Ok(())) => {
                let at = |i: usize| unsafe { (*cl.add(i), *dl.add(i)) };
                let differ = (1..=t.n).find(|&i| at(i) != (prep.class[i], prep.depth[i]));
                if let Some(i) = differ {
                    bad += 1;
                    if bad <= show {
                        println!("{path} token {i}: {:?} instead of {:?}   {}", at(i), (prep.class[i], prep.depth[i]), near(i));
                    }
                } else {
                    same += 1;
                }
            }
            (Err(_), Err(_)) => both += 1,
            (a, e) => {
                bad += 1;
                if bad <= show {
                    let at = |i: usize| unsafe { (*cl.add(i), *dl.add(i)) };
                    if a.is_ok() && let Some(i) = (1..=t.n).find(|&i| at(i) != (prep.class[i], prep.depth[i])) {
                        println!("first at {i}: {:?} instead of {:?}   {}", at(i), (prep.class[i], prep.depth[i]), near(i));
                    }
                    let i = a.err().or(e.err()).unwrap().0;
                    println!("{path} plain {a:?} fast {e:?}   {}", near(i));
                }
            }
        }
    }
    println!("{files} files: same {same}, both refuse {both}, differ {bad}");
}
