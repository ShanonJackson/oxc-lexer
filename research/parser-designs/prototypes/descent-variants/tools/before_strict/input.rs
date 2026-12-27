use std::fs;
use oxc_lexer::PAD;

pub struct Input {
    pub name: String,
    pub bytes: Vec<u8>,
    pub len: usize,
    pub module: bool,
}

pub fn load(path: &str) -> Input {
    let mut bytes = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let len = bytes.len();
    bytes.resize(len + PAD, 0);
    let name = path.rsplit('/').next().unwrap().to_string();
    let module = path.ends_with(".mjs") || is_module(&bytes);
    Input { name, bytes, len, module }
}

/// Whether some line starts with an import or export declaration.
fn is_module(src: &[u8]) -> bool {
    src.split(|&c| c == b'\n').any(|line| {
        [&b"import "[..], b"import{", b"import\"", b"import'", b"export ", b"export{", b"export*"].iter().any(|w| line.starts_with(w))
    }) || src.windows(7).rev().take(4000).any(|w| w == b"export{" || w == b"export ")
        && src.windows(8).rev().take(4000).any(|w| w.starts_with(b";export") || w.starts_with(b"}export"))
}

/// Script files under the given files and directories, in a stable order.
pub fn collect(args: impl Iterator<Item = String>) -> Vec<String> {
    fn walk(arg: &str, out: &mut Vec<String>) {
        let p = std::path::Path::new(arg);
        if p.is_dir() {
            let mut v: Vec<_> = fs::read_dir(p).unwrap().map(|e| e.unwrap().path()).collect();
            v.sort();
            for e in v {
                walk(e.to_str().unwrap(), out);
            }
        } else if [".js", ".mjs", ".cjs"].iter().any(|x| arg.ends_with(x)) {
            out.push(arg.to_string());
        }
    }
    let mut v = Vec::new();
    for a in args {
        walk(&a, &mut v);
    }
    v
}
