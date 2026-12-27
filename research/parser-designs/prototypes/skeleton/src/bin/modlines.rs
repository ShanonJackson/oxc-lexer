//! How often module lines occur and how many tokens they have.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::roles as r;
use lab::tape::{Out, lex, pad_kinds, tape};
use oxc_lexer::Tokens;
fn main() {
    let mut tokens = Tokens::new();
    let (mut total, mut imports, mut tok, mut exports, mut named, mut from) = (0, 0, 0, 0, 0, 0);
    let mut shapes = std::collections::BTreeMap::new();
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        lex(&input, &mut tokens);
        let pad = pad_kinds(&tokens);
        let t = tape(&input, &tokens, &pad);
        let mut o = Out::with_len(t.n);
        if lab::rd::parse(&t, &mut o).is_err() {
            continue;
        }
        total += t.n;
        for i in 0..t.n {
            if o.role[i] == r::IMPORT {
                imports += 1;
                let mut j = i + 1;
                let mut shape = String::new();
                while j < t.n && t.kinds[j] != k::Semi && o.role[j] != r::IMPORT && j < i + 200 {
                    match t.kinds[j] {
                        k::LBrace => shape.push('{'),
                        k::RBrace => shape.push('}'),
                        k::Comma => {}
                        k::Star => shape.push('*'),
                        k::KwFrom => shape.push('f'),
                        k::KwAs => shape.push('a'),
                        k::String => {
                            shape.push('s');
                            j += 1;
                            break;
                        }
                        _ => {
                            if !shape.ends_with("ii") {
                                shape.push('i')
                            }
                        }
                    }
                    j += 1;
                }
                tok += j - i;
                *shapes.entry(shape).or_insert(0usize) += 1;
            } else if o.role[i] == r::EXPORT {
                exports += 1;
                named += (t.kinds[i + 1] == k::LBrace) as usize;
                from += (t.kinds[i + 1] == k::Star) as usize;
            }
        }
    }
    let per = |x: usize| x as f64 * 1000.0 / total as f64;
    println!("per 1000 tokens: imports {:.2} ({:.1} tokens each), exports {:.2}, of these with braces {:.2}, with a star {:.2}", per(imports), tok as f64 / imports as f64, per(exports), per(named), per(from));
    let mut v: Vec<_> = shapes.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{:?}", &v[..v.len().min(14)]);
}
