use std::fs;
use oxc_lexer::PAD;

pub struct Input {
    pub name: String,
    pub bytes: Vec<u8>,
    pub len: usize,
    pub module: bool,
    pub ts: bool,
    pub jsx: bool,
    /// A declaration file.
    pub dts: bool,
}

const TS: [&str; 4] = [".ts", ".tsx", ".mts", ".cts"];

pub fn load(path: &str) -> Input {
    let mut bytes = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let len = bytes.len();
    bytes.resize(len + PAD, 0);
    let name = path.rsplit('/').next().unwrap().to_string();
    let ts = TS.iter().any(|x| path.ends_with(x));
    let jsx = path.ends_with(".tsx") || path.ends_with(".jsx");
    let dts = [".d.ts", ".d.mts", ".d.cts"].iter().any(|x| path.ends_with(x));
    let mut input = Input { name, bytes, len, module: ts || path.ends_with(".mjs"), ts, jsx, dts };
    input.module |= !ts && is_module(&input);
    input
}

/// Whether an import or export declaration stands outside of all brackets.
fn is_module(input: &Input) -> bool {
    use oxc_lexer::TokenKind::*;
    if !input.bytes.windows(6).any(|w| w == b"import" || w == b"export") {
        return false;
    }
    let mut tokens = oxc_lexer::Tokens::new();
    crate::tape::lex(input, &mut tokens);
    let k = &tokens.kinds()[..tokens.token_count()];
    let mut depth = 0i32;
    for i in 0..k.len() {
        match k[i] {
            LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => depth += 1,
            RParen | RBracket | RBrace | TemplateTail | TemplateTailCooked => depth -= 1,
            KwExport | KwImport if depth == 0 && !(i > 0 && matches!(k[i - 1], Dot | OptionalChain)) => {
                if k[i] == KwExport || !matches!(k.get(i + 1), Some(LParen | Dot | Colon)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// Script files under the given files and directories, in a stable order. JavaScript unless the
/// environment says EXT=ts or EXT=jsx, so that the corpora of the original lab stay what they are.
pub fn collect(args: impl Iterator<Item = String>) -> Vec<String> {
    collect_as(std::env::var("EXT").is_ok_and(|v| v == "ts"), args)
}

fn jsx() -> bool {
    std::env::var("EXT").is_ok_and(|v| v == "jsx")
}

pub fn collect_as(ts: bool, args: impl Iterator<Item = String>) -> Vec<String> {
    fn walk(ts: bool, arg: &str, out: &mut Vec<String>) {
        let p = std::path::Path::new(arg);
        if p.is_dir() {
            let mut v: Vec<_> = fs::read_dir(p).unwrap().map(|e| e.unwrap().path()).collect();
            v.sort();
            for e in v {
                walk(ts, e.to_str().unwrap(), out);
            }
        } else if if ts { &TS[..] } else if jsx() { &[".jsx"][..] } else { &[".js", ".mjs", ".cjs"][..] }.iter().any(|x| arg.ends_with(x)) {
            out.push(arg.to_string());
        }
    }
    let mut v = Vec::new();
    for a in args {
        walk(ts, &a, &mut v);
    }
    v
}
