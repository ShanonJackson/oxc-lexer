//! The files, and what the lexer makes of them.
use ast_common::PAD;
use oxc_lexer::{LexOptions, Lexer, TokenKind, Tokens};
use oxc_span::SourceType;
use std::cell::RefCell;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Js,
    Jsx,
    Ts,
    Tsx,
    Dts,
}
impl Lang {
    pub const ALL: [Lang; 5] = [Lang::Js, Lang::Jsx, Lang::Ts, Lang::Tsx, Lang::Dts];
    pub fn name(self) -> &'static str {
        ["JavaScript", "JSX", "TypeScript", "TSX", "TypeScript declarations"][self as usize]
    }
    pub fn of(path: &str) -> Option<Self> {
        let ends = |x: &[&str]| x.iter().any(|x| path.ends_with(x));
        Some(match () {
            _ if ends(&[".d.ts", ".d.mts", ".d.cts"]) => Lang::Dts,
            _ if ends(&[".tsx"]) => Lang::Tsx,
            _ if ends(&[".ts", ".mts", ".cts"]) => Lang::Ts,
            _ if ends(&[".jsx"]) => Lang::Jsx,
            _ if ends(&[".js", ".mjs", ".cjs"]) => Lang::Js,
            _ => return None,
        })
    }
}

pub struct File {
    pub path: String,
    /// With `PAD` zeros at the end.
    pub bytes: Vec<u8>,
    pub len: usize,
    pub source_type: SourceType,
    /// JavaScript with lines of more than 200 bytes on average. In the other languages these are a few files full of data.
    pub minified: bool,
}
impl File {
    pub fn load(path: &str) -> Option<Self> {
        Self::new(path, std::fs::read(path).ok()?)
    }
    /// None if this is no script file or no UTF-8.
    pub fn new(path: &str, mut bytes: Vec<u8>) -> Option<Self> {
        let lang = Lang::of(path)?;
        std::str::from_utf8(&bytes).ok()?;
        let len = bytes.len();
        bytes.resize(len + PAD, 0);
        let minified = matches!(lang, Lang::Js) && len > 200 * (1 + bytes.iter().filter(|&&b| b == b'\n').count());
        let mut file = File { path: path.to_string(), bytes, len, source_type: SourceType::cjs(), minified };
        file.source_type = match lang {
            Lang::Js if path.ends_with(".mjs") || file.has_module_syntax() => SourceType::mjs(),
            // A script may be a CommonJS module, where `return` can stand on the top level.
            Lang::Js => SourceType::cjs(),
            Lang::Jsx => SourceType::jsx(),
            Lang::Ts => SourceType::ts(),
            Lang::Tsx => SourceType::tsx(),
            Lang::Dts => SourceType::d_ts(),
        };
        Some(file)
    }
    /// A text that is not in a file.
    pub fn program(text: String, source_type: SourceType) -> Self {
        let mut bytes = text.into_bytes();
        let len = bytes.len();
        bytes.resize(len + PAD, 0);
        File { path: String::new(), bytes, len, source_type, minified: false }
    }
    pub fn text(&self) -> &str {
        // SAFETY: `new` looked.
        unsafe { std::str::from_utf8_unchecked(&self.bytes[..self.len]) }
    }

    /// Lexes with a lexer that is kept between files, as a tool working on a project would.
    pub fn lex(&self, tokens: &mut Tokens) {
        thread_local!(static LEXER: RefCell<Lexer> = RefCell::new(Lexer::new()));
        let options = LexOptions {
            source_type_module: self.source_type.is_module(),
            ts: self.source_type.is_typescript(),
            jsx: self.source_type.is_jsx(),
            // They are a part of `Program`, and `/* @__PURE__ */` sets a flag in the tree.
            emit_comments: true,
            ..Default::default()
        };
        LEXER.with_borrow_mut(|l| l.lex(&self.bytes, self.len, options, tokens));
    }

    /// Whether an import or export declaration stands outside of all brackets.
    fn has_module_syntax(&self) -> bool {
        use TokenKind::*;
        if !self.bytes.windows(6).any(|w| w == b"import" || w == b"export") {
            return false;
        }
        let mut tokens = Tokens::new();
        self.lex(&mut tokens);
        let k = &tokens.kinds()[..tokens.token_count()];
        let mut depth = 0i32;
        for i in 0..k.len() {
            match k[i] {
                LParen | LBracket | LBrace | TemplateHead | TemplateHeadCooked => depth += 1,
                RParen | RBracket | RBrace | TemplateTail | TemplateTailCooked => depth -= 1,
                KwExport if depth == 0 && !(i > 0 && matches!(k[i - 1], Dot | OptionalChain)) => {
                    return true;
                }
                KwImport if depth == 0 && !(i > 0 && matches!(k[i - 1], Dot | OptionalChain)) => {
                    if !matches!(k.get(i + 1), Some(LParen | Dot | Colon)) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }
}

/// All script files under the given paths, in a fixed order that has nothing to do with their names.
pub fn collect(paths: &[String]) -> Vec<String> {
    fn walk(path: &Path, out: &mut Vec<String>) {
        if path.is_dir() {
            for e in std::fs::read_dir(path).into_iter().flatten().flatten() {
                if !e.file_type().is_ok_and(|t| t.is_symlink()) {
                    walk(&e.path(), out);
                }
            }
        } else if let Some(p) = path.to_str()
            && Lang::of(p).is_some()
        {
            out.push(p.to_string());
        }
    }
    let mut files = Vec::new();
    for p in paths {
        assert!(Path::new(p).exists(), "{p} does not exist");
        walk(Path::new(p), &mut files);
    }
    let hash = |s: &str| s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    files.sort_by_cached_key(|f| (hash(f), f.clone()));
    files.dedup();
    files
}
