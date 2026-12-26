//! The files, and what the lexer makes of them.
use oxc_lexer::{LexOptions, Lexer, PAD, TokenKind, Tokens};
use oxc_span::Span;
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
    pub lang: Lang,
    pub module: bool,
    /// JavaScript with lines of more than 200 bytes on average. In the other languages these are a few files full of data.
    pub minified: bool,
}
impl File {
    pub fn load(path: &str) -> Option<Self> {
        Self::read(path, None)
    }
    /// `module` saves finding that out, for which the file has to be lexed.
    pub fn read(path: &str, module: Option<bool>) -> Option<Self> {
        let lang = Lang::of(path)?;
        let mut bytes = std::fs::read(path).ok()?;
        let len = bytes.len();
        bytes.resize(len + PAD, 0);
        let minified = matches!(lang, Lang::Js) && len > 200 * (1 + bytes.iter().filter(|&&b| b == b'\n').count());
        let mut file = File { path: path.to_string(), bytes, len, lang, module: false, minified };
        file.module = module.unwrap_or_else(|| !matches!(lang, Lang::Js | Lang::Jsx) || path.ends_with(".mjs") || file.has_module_syntax());
        Some(file)
    }

    /// Lexes with a lexer that is kept between files, as a tool working on a project would.
    pub fn lex(&self, tokens: &mut Tokens) {
        thread_local!(static LEXER: RefCell<Lexer> = RefCell::new(Lexer::new()));
        let options = LexOptions {
            source_type_module: self.module,
            ts: matches!(self.lang, Lang::Ts | Lang::Tsx | Lang::Dts),
            jsx: matches!(self.lang, Lang::Jsx | Lang::Tsx),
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

/// The lexer's output for one file, or for several with an `Eof` between them, as a lexer that appends to its lanes would leave it.
#[derive(Default)]
pub struct Tape {
    pub src: Vec<u8>,
    pub spans: Vec<Span>,
    /// The kinds with 64 bytes in front and at least 128 times `Eof` behind them.
    pub pad: Vec<u8>,
    pub n: usize,
    pub eofs: Vec<u32>,
    pub module: bool,
    pub lang: Option<Lang>,
}
impl Tape {
    pub fn fill(&mut self, files: &[&File], tokens: &[Tokens]) {
        self.src.clear();
        self.spans.clear();
        self.eofs.clear();
        self.pad.clear();
        self.pad.resize(64, TokenKind::Semi as u8);
        (self.module, self.lang) = (files[0].module, Some(files[0].lang));
        for (at, (f, t)) in files.iter().zip(tokens).enumerate() {
            let base = self.src.len() as u32;
            if at > 0 {
                self.eofs.push(self.pad.len() as u32 - 64);
                self.pad.push(TokenKind::Eof as u8);
                self.spans.push(Span::new(base, base));
            }
            let n = t.token_count();
            self.pad.extend(t.kinds()[..n].iter().map(|&k| k as u8));
            self.spans.extend(t.spans()[..n].iter().map(|s| Span::new(s.start + base, s.end + base)));
            self.src.extend_from_slice(&f.bytes[..f.len]);
            self.src.push(b'\n');
        }
        self.n = self.pad.len() - 64;
        self.pad.resize(self.n + 64 + 128, TokenKind::Eof as u8);
        let end = self.src.len() as u32;
        self.spans.resize(self.n + 16, Span::new(end, end));
        self.src.resize(self.src.len() + 256, 0);
    }
}

/// What a design is given: one file or a tape of several.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub src: &'a [u8],
    pub spans: &'a [Span],
    pub pad: &'a [u8],
    pub n: usize,
    pub eofs: &'a [u32],
    pub module: bool,
    pub lang: Lang,
    pub tokens: Option<&'a Tokens>,
}
impl<'a> View<'a> {
    /// Copies the kinds, since all designs but `descent` want room in front of them. The clock is running.
    pub fn file(file: &'a File, tokens: &'a Tokens, pad: &'a mut Vec<u8>) -> Self {
        let n = tokens.token_count();
        pad.clear();
        pad.resize(64, TokenKind::Semi as u8);
        pad.extend(tokens.kinds()[..n].iter().map(|&k| k as u8));
        pad.resize(n + 64 + 128, TokenKind::Eof as u8);
        Self { src: &file.bytes, spans: tokens.spans(), pad, n, eofs: &[], module: file.module, lang: file.lang, tokens: Some(tokens) }
    }
    pub fn tape(t: &'a Tape) -> Self {
        Self { src: &t.src, spans: &t.spans, pad: &t.pad, n: t.n, eofs: &t.eofs, module: t.module, lang: t.lang.unwrap(), tokens: None }
    }
    pub fn kinds(&self) -> &'a [u8] {
        &self.pad[64..]
    }
    pub fn text(&self, i: usize) -> &str {
        let s = self.spans[i];
        std::str::from_utf8(&self.src[s.start as usize..s.end as usize]).unwrap_or("?")
    }
}
