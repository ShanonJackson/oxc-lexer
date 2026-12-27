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
    let module = ts || path.ends_with(".mjs") || is_module(&bytes);
    Input { name, bytes, len, module, ts, jsx, dts }
}

/// Whether some line starts with an import or export declaration.
fn is_module(src: &[u8]) -> bool {
    src.split(|&c| c == b'\n').any(|line| {
        [&b"import "[..], b"import{", b"import\"", b"import'", b"export ", b"export{", b"export*"].iter().any(|w| line.starts_with(w))
    }) || src.windows(7).rev().take(4000).any(|w| w == b"export{" || w == b"export ")
        && src.windows(8).rev().take(4000).any(|w| w.starts_with(b";export") || w.starts_with(b"}export"))
}

/// Script files under the given files and directories, in a stable order. JavaScript unless the
/// environment says EXT=ts, so that the corpora of the original lab stay what they are.
pub fn collect(args: impl Iterator<Item = String>) -> Vec<String> {
    fn walk(arg: &str, out: &mut Vec<String>) {
        let p = std::path::Path::new(arg);
        if p.is_dir() {
            let mut v: Vec<_> = fs::read_dir(p).unwrap().map(|e| e.unwrap().path()).collect();
            v.sort();
            for e in v {
                walk(e.to_str().unwrap(), out);
            }
        } else if exts(arg) {
            out.push(arg.to_string());
        }
    }
    fn exts(arg: &str) -> bool {
        static TS_ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("EXT").is_ok_and(|v| v == "ts"));
        if *TS_ON { TS.iter().any(|x| arg.ends_with(x)) } else { [".js", ".mjs", ".cjs"].iter().any(|x| arg.ends_with(x)) }
    }
    let mut v = Vec::new();
    for a in args {
        walk(&a, &mut v);
    }
    v
}
