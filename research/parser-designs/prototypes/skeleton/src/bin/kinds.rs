//! `kinds <parser> <file with one byte per token>`: parses a bare sequence of kinds (from the fuzzer) and prints it.
use lab::parsers::all;
use lab::tape::{Out, Tape};
use oxc_lexer::TokenKind;
use oxc_span::Span;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut k = std::fs::read(&a[2]).unwrap();
    let n = k.len();
    let mut pad = vec![TokenKind::Semi as u8; 64];
    pad.extend(&k);
    pad.resize(n + 192, TokenKind::Eof as u8);
    // Bytes that are no kind stay numbers.
    let mut known = vec![String::new(); 256];
    for x in [TokenKind::Eof, TokenKind::Hashbang, TokenKind::Ident, TokenKind::PrivateIdent, TokenKind::Number, TokenKind::BigInt, TokenKind::String, TokenKind::RegExp, TokenKind::TemplateNoSub, TokenKind::TemplateHead, TokenKind::TemplateMiddle, TokenKind::TemplateTail, TokenKind::StringCooked, TokenKind::IdentEscaped, TokenKind::PrivateIdentEscaped, TokenKind::TemplateNoSubCooked, TokenKind::TemplateHeadCooked, TokenKind::TemplateMiddleCooked, TokenKind::TemplateTailCooked, TokenKind::Decimal, TokenKind::Float, TokenKind::Binary, TokenKind::Octal, TokenKind::Hex, TokenKind::JsxText, TokenKind::JsxTagEnd, TokenKind::JsxLt, TokenKind::LBrace, TokenKind::RBrace, TokenKind::LParen, TokenKind::RParen, TokenKind::LBracket, TokenKind::RBracket, TokenKind::Dot, TokenKind::Ellipsis, TokenKind::Semi, TokenKind::Comma, TokenKind::Colon, TokenKind::Question, TokenKind::OptionalChain, TokenKind::Nullish, TokenKind::NullishEq, TokenKind::Arrow, TokenKind::Lt, TokenKind::Le, TokenKind::Gt, TokenKind::Ge, TokenKind::Eq, TokenKind::EqEq, TokenKind::EqEqEq, TokenKind::Bang, TokenKind::BangEq, TokenKind::BangEqEq, TokenKind::Plus, TokenKind::PlusPlus, TokenKind::PlusEq, TokenKind::Minus, TokenKind::MinusMinus, TokenKind::MinusEq, TokenKind::Star, TokenKind::StarStar, TokenKind::StarEq, TokenKind::StarStarEq, TokenKind::Slash, TokenKind::SlashEq, TokenKind::Percent, TokenKind::PercentEq, TokenKind::Amp, TokenKind::AmpAmp, TokenKind::AmpEq, TokenKind::AmpAmpEq, TokenKind::Pipe, TokenKind::PipePipe, TokenKind::PipeEq, TokenKind::PipePipeEq, TokenKind::Caret, TokenKind::CaretEq, TokenKind::Tilde, TokenKind::LShift, TokenKind::LShiftEq, TokenKind::RShift, TokenKind::RShiftEq, TokenKind::URShift, TokenKind::URShiftEq, TokenKind::At, TokenKind::KwBreak, TokenKind::KwCase, TokenKind::KwCatch, TokenKind::KwClass, TokenKind::KwConst, TokenKind::KwContinue, TokenKind::KwDebugger, TokenKind::KwDefault, TokenKind::KwDelete, TokenKind::KwDo, TokenKind::KwElse, TokenKind::KwEnum, TokenKind::KwExport, TokenKind::KwExtends, TokenKind::KwFalse, TokenKind::KwFinally, TokenKind::KwFor, TokenKind::KwFunction, TokenKind::KwIf, TokenKind::KwImport, TokenKind::KwIn, TokenKind::KwInstanceof, TokenKind::KwNew, TokenKind::KwNull, TokenKind::KwReturn, TokenKind::KwSuper, TokenKind::KwSwitch, TokenKind::KwThis, TokenKind::KwThrow, TokenKind::KwTrue, TokenKind::KwTry, TokenKind::KwTypeof, TokenKind::KwVar, TokenKind::KwVoid, TokenKind::KwWhile, TokenKind::KwWith, TokenKind::KwYield, TokenKind::KwLet, TokenKind::KwStatic, TokenKind::KwAsync, TokenKind::KwAwait, TokenKind::KwOf, TokenKind::KwFrom, TokenKind::KwAs, TokenKind::KwAccessor, TokenKind::KwUsing, TokenKind::Invalid] {
        known[x as usize] = format!("{x:?}");
    }
    let names: Vec<String> = k.iter().map(|&b| if known[b as usize].is_empty() { format!("#{b}") } else { known[b as usize].clone() }).collect();
    println!("{}", names.iter().enumerate().map(|(i, s)| format!("{i}:{s}")).collect::<Vec<_>>().join(" "));
    k.resize(n + 8, TokenKind::Eof as u8);
    let spans: Vec<Span> = (0..n as u32 + 8).map(|i| Span::new(2 * i, 2 * i + 1)).collect();
    let src = vec![b' '; 2 * n + 64];
    let t = Tape { kinds: &k, spans: &spans, src: &src, n, module: false, pad: &pad };
    let mut out = Out::with_len(n);
    let mut p = all().into_iter().find(|p| p.name() == a[1]).expect("parser");
    println!("accepted: {}", p.parse(&t, &mut out));
    // Cycles per token, for `tools/perf`.
    let ratio = lab::clock::core_per_tsc();
    let mut times = Vec::new();
    for _ in 0..9 {
        let s = lab::clock::tick();
        let own = p.parse(&t, &mut out);
        let m = lab::clock::tick();
        let rd = lab::rd::parse(&t, &mut out).is_ok();
        let e = lab::clock::tick();
        times.push(((m - s) as f64 * ratio / n as f64, (e - m) as f64 * ratio / n as f64, own, rd));
    }
    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("{n} tokens: {} {:.2} cycles per token (accepted {}), recursive descent {:.2} (accepted {})", a[1], times[4].0, times[4].2, times[4].1, times[4].3);
}
