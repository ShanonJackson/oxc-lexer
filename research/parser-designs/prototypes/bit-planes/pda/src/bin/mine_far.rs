//! How many brackets are left for a scalar loop if the closers of near pairs are dropped, by height of the pair.
//! Counts `(`, `[`, `{` and templates; conditionals and `case` come on top in the parsers.
use lab::input::{collect, load};
use lab::kinds as k;
use lab::tape::lex;
use oxc_lexer::Tokens;
fn main() {
    let (mut tokens, mut opens) = (0usize, 0usize);
    let mut near = [[0usize; 8]; 4];
    for path in collect(std::env::args().skip(1)) {
        let input = load(&path);
        let mut t = Tokens::new();
        lex(&input, &mut t);
        tokens += t.kinds().len();
        let mut stack: Vec<(usize, usize)> = vec![];
        for (i, &x) in t.kinds().iter().enumerate() {
            let x = x as u8;
            match x {
                k::LParen | k::LBracket | k::LBrace | k::TemplateHead | k::TemplateHeadCooked => {
                    stack.push((i, 0));
                    opens += 1;
                }
                k::RParen | k::RBracket | k::RBrace | k::TemplateTail | k::TemplateTailCooked => {
                    let Some((o, h)) = stack.pop() else { break };
                    let d = i - o;
                    let c = if d <= 12 { 0 } else if d <= 24 { 1 } else if d <= 31 { 2 } else { 3 };
                    near[c][h.min(7)] += 1;
                    if let Some(p) = stack.last_mut() {
                        p.1 = p.1.max(h + 1)
                    }
                }
                _ => {}
            }
        }
    }
    let f = |x: usize| 1000.0 * x as f64 / tokens as f64;
    println!("{tokens} tokens, {opens} brackets, {:.1} per 1000 tokens", f(opens));
    for (c, n) in ["<= 12", "13-24", "25-31", "more"].iter().zip(near) {
        println!("{c:6} {:6.1}: by height {}", f(n.iter().sum()), n.iter().map(|&x| format!("{:6.2}", f(x))).collect::<Vec<_>>().join(" "));
    }
}
