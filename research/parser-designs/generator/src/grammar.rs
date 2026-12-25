//! Programs built from the grammars of ECMAScript 2025, JSX and TypeScript, written from the specifications and not from
//! the parser's own grammar. All alternatives of a production are about equally likely, so that rare constructs stand in each
//! other as often as common ones. What stands between tokens is drawn at random as far as the grammar allows it.
use crate::check::Lang;
use crate::rng::Rng;

/// A token with what stands in front of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub gap: String,
    pub text: String,
}
impl Piece {
    pub fn new(gap: &str, text: &str) -> Self {
        Self { gap: gap.into(), text: text.into() }
    }
}

/// AVOID=a,b: constructs to leave out, because they are known to go wrong and would hide other things:
/// `implements` (two names behind it), `infer` (with a constraint), `typedefault` (defaults in patterns of function types), `newer` (import defer, source; using; export inside of blocks).
fn avoid(what: &str) -> bool {
    static LIST: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| std::env::var("AVOID").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default());
    LIST.iter().any(|x| x == what)
}

/// What may stand in front of a token.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gap {
    Any,
    /// No line terminator
    Same,
    /// At least one
    Line,
    Glue,
    /// White space only, as in the children of an element
    White,
}

/// The parameters of the productions and what the early errors ask for.
#[derive(Clone, Copy)]
pub struct Cx {
    y: bool,
    aw: bool,
    /// `await` may be a name.
    aname: bool,
    ret: bool,
    strict: bool,
    brk: bool,
    cont: bool,
    sup: bool,
    call: bool,
    newt: bool,
    /// Private names are declared.
    cls: bool,
    args: bool,
    amb: bool,
    in_: bool,
    /// At the top of the file or of a namespace
    top: bool,
}

/// What an expression must not start with.
const STMT: u8 = 1;
const DEFAULT: u8 = 2;
const ARROW: u8 = 4;
const FOR: u8 = 8;
const DECO: u8 = 16;

/// Types: no conditional type; `infer` may stand here.
const NOEXT: u8 = 1;
const INFER: u8 = 2;

const IDENTS: &[&str] = &["a", "b", "c", "d", "e", "f", "g", "x", "y", "z", "T", "U", "$", "_", "abc", "\\u0061b", "é", "𠮷", "a\\u{62}", "longIdentifierNameWithMoreThanThirtyTwoBytesInIt"];
const CONTEXTUAL: &[&str] = &[
    "async", "of", "get", "set", "from", "as", "type", "abstract", "any", "asserts", "bigint", "boolean", "declare", "global", "infer", "intrinsic", "is", "keyof",
    "module", "namespace", "never", "number", "object", "out", "override", "readonly", "require", "satisfies", "string", "symbol", "undefined", "unique", "unknown",
    "accessor", "using", "defer", "source", "target", "meta", "constructor", "assert",
];
const SLOPPY: &[&str] = &["let", "static", "implements", "interface", "package", "private", "protected", "public", "yield"];
const RESERVED: &[&str] = &[
    "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export", "extends", "false", "finally", "for", "function",
    "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with",
];
const STRINGS: &[&str] = &["'s'", "\"t\"", "''", "\"\"", "'a\\'b'", "\"\\u0041\\n\"", "'}'", "\"//\"", "'\\\n'", "\"é\"", "'`'", "\"use\"", "'\u{2028}'"];
const NUMBERS: &[&str] = &["0", "1", "42", "1.5", ".5", "5.", "1e3", "1E-3", "0x1F", "0b101", "0o17", "1_000", "0xabcdef"];
const REGEXES: &[&str] = &["/a/", "/a/g", "/[/]/u", "/\\//", "/=/", "/(?<n>a)\\k<n>/u", "/[a-z]{2,}/gi", "/\\)}]/"];
const TPL: &[&str] = &["", "a", "$", "{", "}", " \n ", "\\`", "\\${", "$$", "//", "é"];

pub struct Gen {
    pub r: Rng,
    pub lang: Lang,
    pub out: Vec<Piece>,
    fuel: i32,
    deep: usize,
    /// The next token has this in front of it.
    next: Gap,
    /// A semicolon was left out in front of the next token.
    asi: bool,
    labels: Vec<(String, bool)>,
    /// Weights of the gaps: nothing, a space, a line break, the rest.
    style: [usize; 4],
    /// `>` and `=` may stand right behind the `>` of a type list, `<` right behind `<`.
    pub tight: bool,
    pub semis: usize,
    /// How many namespaces and modules are open.
    inside: usize,
    /// Parameters may have decorators; the function is an arrow; a parameter before was optional.
    deco: bool,
    arrow: bool,
    optional: bool,
}

impl Gen {
    pub fn new(seed: u64, lang: Lang) -> Self {
        let mut r = Rng::new(seed);
        let style = match r.below(6) {
            0 => [92, 5, 2, 1],
            1 => [30, 60, 5, 5],
            2 => [40, 30, 25, 5],
            3 => [30, 20, 20, 30],
            4 => [20, 78, 1, 1],
            _ => [60, 30, 8, 2],
        };
        let semis = *r.pick(&[95, 70, 50, 20]);
        Self { r, lang, out: Vec::new(), fuel: 0, deep: 0, next: Gap::Any, asi: false, labels: Vec::new(), style, tight: false, semis, inside: 0, deco: false, arrow: false, optional: false }
    }

    /// A program with about `size` expansions.
    pub fn program(&mut self, size: i32) {
        let strict = self.lang.module;
        let cx = Cx {
            y: false,
            aw: self.lang.module && !self.lang.dts,
            aname: !self.lang.module,
            ret: false,
            strict,
            brk: false,
            cont: false,
            sup: false,
            call: false,
            newt: false,
            cls: false,
            args: true,
            amb: self.lang.dts,
            in_: true,
            top: true,
        };
        if self.r.chance(2) {
            self.out.push(Piece::new("", "#!/usr/bin/env node"));
            self.next = Gap::Line;
        }
        if self.r.chance(3) && !self.lang.dts {
            let s = *self.r.pick(&["'use strict'", "\"use strict\"", "'a'", "'use asm'"]);
            self.t(s);
            self.semi();
        }
        // The directive may have made the program strict. Everything below is generated as if it did not, except what is
        // an error then.
        let strict = strict || self.out.iter().any(|p| p.text.contains("use strict"));
        let cx = Cx { strict, ..cx };
        loop {
            self.fuel = self.fuel.max(0) + size.min(40);
            if self.lang.module && self.r.chance(35) { self.module_item(cx) } else { self.stmt(cx, false) }
            if self.out.len() as i32 >= size {
                break;
            }
        }
        // White space at the end
        if self.r.chance(20) {
            let g = self.gap(Gap::Any, false, "", "");
            self.out.push(Piece { gap: g, text: String::new() });
        }
    }

    /// Only an expression, for the reader of one.
    pub fn expression(&mut self, size: i32) {
        self.fuel = size;
    }

    // ------------------------------------------------------------------------------------------------ writing tokens

    fn gap(&mut self, want: Gap, space: bool, _before: &str, _next: &str) -> String {
        let total: usize = self.style.iter().sum();
        let mut x = self.r.below(total);
        let mut kind = 0;
        while x >= self.style[kind] {
            x -= self.style[kind];
            kind += 1;
        }
        let script = !self.lang.module;
        let g: &str = match (want, kind) {
            (Gap::Glue, _) => "",
            (Gap::White, 0) => "",
            (Gap::White, 1) => " ",
            (Gap::White, _) => *self.r.pick(&["\n", "\n  ", "\t", "\r\n"]),
            (Gap::Line, 0..=2) => *self.r.pick(&["\n", "\n", "\n    ", " \n"]),
            (Gap::Line, _) => {
                if script && self.r.chance(5) { "<!-- x\n" } else { *self.r.pick(&["// x\n", "/*\n*/", "\u{2028}", "\u{2029}", "\r", "\r\n", "/* a } ) > */ // b { ( <\n\n", "//\u{2028}"]) }
            }
            (_, 0) => "",
            (_, 1) => " ",
            (Gap::Any, 2) => "\n",
            (Gap::Same, 2) => "  ",
            (Gap::Any, _) => *self.r.pick(&["\t", "/**/", "/*\n*/", "//x\n", "\u{2028}", "\r\n", "\r", "\u{a0}", "\u{feff}", "/* a } ) > ' */", "\u{2029}", "\u{3000}", "\u{b}", "\u{c}", " // ` }\r"]),
            (Gap::Same, _) => *self.r.pick(&["\t", "/**/", "\u{a0}", "\u{feff}", "/* a } ) > ' */", "\u{b}", "\u{c}", "/*/*/"]),
        };
        if g.is_empty() && space { " ".into() } else { g.into() }
    }

    fn put(&mut self, text: &str, want: Gap) {
        let mut want = match (want, self.next) {
            (Gap::Glue, _) | (_, Gap::Any) => want,
            (Gap::Same, _) | (_, Gap::Same) => Gap::Same,
            (_, x) => x,
        };
        self.next = Gap::Any;
        if self.asi {
            self.asi = false;
            if text != "}" {
                let hazard = text.starts_with(['(', '[', '`', '+', '-', '/', '*', ',', '.', '<', '>', '=', '?', '&', '|', '^', '%', ':', '!']) && !matches!(text, "++" | "--")
                    || matches!(text, "in" | "instanceof");
                if hazard && self.r.chance(85) {
                    let g = self.gap(Gap::Any, false, "", ";");
                    self.out.push(Piece { gap: g, text: ";".into() });
                } else {
                    want = Gap::Line;
                }
            }
        }
        let before = self.out.last().map_or("", |p| p.text.as_str()).to_string();
        let space = !before.is_empty() && self.together(&before, text);
        let gap = self.gap(want, space, &before, text);
        self.out.push(Piece { gap, text: text.into() });
    }
    /// Whether the two would be read as something else without anything between them.
    fn together(&self, a: &str, b: &str) -> bool {
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '\\' | '\u{200c}' | '\u{200d}');
        let (Some(x), Some(y)) = (a.chars().last(), b.chars().next()) else { return false };
        if a.starts_with("//") || a.starts_with("#!") {
            return true;
        }
        let number = a.as_bytes()[0].is_ascii_digit() || a.starts_with('.') && a.len() > 1 && a.as_bytes()[1].is_ascii_digit();
        let regex = a.starts_with('/') && a.len() > 1;
        if part(x) && (part(y) || y == '#') || number && (part(y) || y == '.') || regex && (part(y)) {
            return true;
        }
        match (x, y) {
            ('+', '+') | ('-', '-') | ('/', '/') | ('/', '*') | ('/', '=') | ('&', '&') | ('|', '|') | ('*', '*') | ('*', '=') | ('.', '.') | ('?', '?') | ('=', '=') | ('=', '>') => true,
            ('<', '!') | ('!', '=') | ('<', '=') => true,
            ('.', c) if c.is_ascii_digit() => true,
            ('?', '.') => true,
            ('<', '<') => !self.tight,
            ('>', '>' | '=') => !self.tight,
            ('-', '>') => true,
            ('/', '>') => false,
            _ => false,
        }
    }
    fn t(&mut self, s: &str) {
        self.put(s, Gap::Any);
    }
    /// On the same line as the token before
    fn same(&mut self, s: &str) {
        self.put(s, Gap::Same);
    }
    fn semi(&mut self) {
        if self.r.chance(self.semis) { self.t(";") } else { self.asi = true }
    }
    fn chance(&mut self, p: usize) -> bool {
        self.r.chance(p)
    }
    fn below(&mut self, n: usize) -> usize {
        self.r.below(n)
    }
    /// Whether to go on expanding.
    fn go(&mut self) -> bool {
        self.fuel -= 1;
        self.fuel > 0 && self.deep < 60
    }
    /// How many of something: few, sometimes none.
    fn few(&mut self) -> usize {
        if self.fuel <= 0 { self.below(2) } else { *self.r.pick(&[0, 1, 1, 1, 2, 2, 3, 4]) }
    }

    // ------------------------------------------------------------------------------------------------ names and literals

    fn ident_name(&mut self, cx: Cx) -> String {
        loop {
            let s = match self.below(10) {
                0..=5 => *self.r.pick(IDENTS),
                6 | 7 => *self.r.pick(CONTEXTUAL),
                8 if !cx.strict => *self.r.pick(SLOPPY),
                9 if cx.aname && !cx.aw && !cx.strict => "await",
                _ => *self.r.pick(IDENTS),
            };
            if s == "yield" && cx.y || s == "await" && (cx.aw || !cx.aname) {
                continue;
            }
            return s.into();
        }
    }
    fn reference(&mut self, cx: Cx, start: u8) {
        loop {
            let s = if cx.args && self.r.chance(2) { "arguments".into() } else { self.ident_name(cx) };
            // `let` and `async` start other things in places.
            if start & (STMT | FOR) != 0 && matches!(s.as_str(), "let" | "async" | "using") || start != 0 && matches!(s.as_str(), "let") {
                continue;
            }
            // Words that start declarations or could go on with one on the same line
            if start & (STMT | DEFAULT) != 0 && self.lang.ts && matches!(s.as_str(), "type" | "abstract" | "declare" | "global" | "module" | "namespace" | "interface") && self.r.chance(70) {
                continue;
            }
            if start & DECO != 0 && s == "constructor" {
                continue;
            }
            self.t(&s);
            return;
        }
    }
    fn bind(&mut self, cx: Cx) {
        loop {
            let s = self.ident_name(cx);
            // `let let` is an error in all modes.
            if s == "let" {
                continue;
            }
            self.t(&s);
            return;
        }
    }
    /// A name for a type
    fn type_bind(&mut self, cx: Cx) {
        loop {
            let s = self.ident_name(cx);
            if matches!(s.as_str(), "any" | "unknown" | "never" | "number" | "bigint" | "boolean" | "string" | "symbol" | "object" | "undefined" | "let" | "intrinsic") {
                continue;
            }
            self.t(&s);
            return;
        }
    }
    /// An IdentifierName: anything goes.
    fn any_name(&mut self) -> String {
        match self.below(8) {
            0..=3 => (*self.r.pick(IDENTS)).into(),
            4 => (*self.r.pick(CONTEXTUAL)).into(),
            5 => (*self.r.pick(SLOPPY)).into(),
            _ => (*self.r.pick(RESERVED)).into(),
        }
    }
    fn string(&mut self) {
        let s = *self.r.pick(STRINGS);
        self.t(s);
    }
    fn number(&mut self) {
        let s = *self.r.pick(NUMBERS);
        self.t(s);
    }
    fn template(&mut self, cx: Cx, tagged: bool) {
        let n = if self.go() { *self.r.pick(&[0, 0, 1, 1, 2, 3]) } else { 0 };
        let part = |g: &mut Self| {
            let s = *g.r.pick(TPL);
            // `$` in front of `{` would start an expression; `\u` is fine only in tagged templates.
            s.to_string()
        };
        let _ = tagged;
        if n == 0 {
            let p = part(self);
            self.t(&format!("`{p}`"));
            return;
        }
        let p = part(self);
        self.t(&format!("`{p}${{"));
        for i in 0..n {
            self.expr(Cx { in_: true, ..cx }, 0);
            let p = part(self);
            self.t(&if i + 1 < n { format!("}}{p}${{") } else { format!("}}{p}`") });
        }
    }
    fn literal(&mut self) {
        match self.below(9) {
            0 | 1 => self.number(),
            2 => self.string(),
            3 => self.t(if self.fuel % 2 == 0 { "true" } else { "false" }),
            4 => self.t("null"),
            5 => {
                let s = *self.r.pick(&["1n", "0x1Fn", "0n"]);
                self.t(s);
            }
            6 | 7 => {
                let s = *self.r.pick(REGEXES);
                self.t(s);
            }
            _ => self.t("this"),
        }
    }

    // ------------------------------------------------------------------------------------------------ expressions

    pub fn expr(&mut self, cx: Cx, start: u8) {
        self.assign(cx, start);
        while self.fuel > 0 && self.chance(6) {
            self.t(",");
            self.assign(cx, 0);
        }
    }
    pub fn assign(&mut self, cx: Cx, start: u8) {
        self.deep += 1;
        if !self.go() {
            self.simple(cx, start);
        } else {
            match self.below(100) {
                0..=54 => self.binary(cx, start, 0),
                55..=69 => {
                    self.binary(cx, start, 0);
                    self.t("?");
                    self.assign(Cx { in_: true, ..cx }, 0);
                    self.t(":");
                    self.assign(cx, 0);
                }
                70..=81 => self.arrow(cx, start),
                82..=94 => self.assignment(cx, start),
                _ if cx.y => {
                    self.t("yield");
                    if self.chance(75) {
                        self.next = Gap::Same;
                        if self.chance(40) {
                            self.same("*");
                            self.assign(cx, 0);
                        } else {
                            self.assign(cx, 0);
                        }
                    }
                }
                _ => self.binary(cx, start, 0),
            }
        }
        self.deep -= 1;
    }
    fn simple(&mut self, cx: Cx, start: u8) {
        if self.chance(65) { self.reference(cx, start) } else { self.literal() }
    }

    fn assignment(&mut self, cx: Cx, start: u8) {
        if self.chance(35) {
            // Destructuring
            let object = self.chance(50);
            if object && start & (STMT | ARROW) != 0 {
                self.t("(");
                self.object_target(cx);
                self.t("=");
                self.assign(Cx { in_: true, ..cx }, 0);
                self.t(")");
                return;
            }
            if object { self.object_target(cx) } else { self.array_target(cx) }
            self.t("=");
        } else {
            self.target(cx, start);
            let op = *self.r.pick(&["=", "=", "=", "+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>=", ">>>=", "&=", "|=", "^=", "&&=", "||=", "??="]);
            self.t(op);
        }
        self.assign(cx, 0);
    }
    fn target_name(&mut self, cx: Cx, start: u8) {
        loop {
            let s = self.ident_name(cx);
            if start != 0 && matches!(s.as_str(), "let" | "async" | "using" | "await" | "yield") || s == "undefined" && self.lang.ts {
                continue;
            }
            self.t(&s);
            return;
        }
    }
    /// What `++` and `+=` take.
    fn target(&mut self, cx: Cx, start: u8) {
        if !self.go() {
            return self.target_name(cx, start);
        }
        match self.below(10) {
            0..=2 => self.target_name(cx, start),
            3 => {
                self.t("(");
                self.target(Cx { in_: true, ..cx }, 0);
                self.t(")");
            }
            4 if self.lang.ts => {
                self.target_name(cx, start);
                self.same("!");
            }
            5 if self.lang.ts => {
                self.t("(");
                if self.lang.jsx || self.chance(60) {
                    self.target_name(cx, 0);
                    let s = *self.r.pick(&["as", "satisfies"]);
                    self.same(s);
                    self.ty(cx, 0);
                } else {
                    self.t("<");
                    self.ty(cx, 0);
                    self.t(">");
                    self.target_name(cx, 0);
                }
                self.t(")");
            }
            _ => {
                self.lhs(cx, start, false);
                match self.below(3) {
                    0 => {
                        self.t("[");
                        self.expr(Cx { in_: true, ..cx }, 0);
                        self.t("]");
                    }
                    1 if cx.cls => {
                        self.t(".");
                        self.t("#p");
                    }
                    _ => {
                        self.t(".");
                        let n = self.any_name();
                        self.t(&n);
                    }
                }
            }
        }
    }
    fn target_or_pattern(&mut self, cx: Cx) {
        let cx = Cx { in_: true, ..cx };
        match self.below(8) {
            0 if self.fuel > 0 => self.array_target(cx),
            1 if self.fuel > 0 => self.object_target(cx),
            _ => self.target(cx, 0),
        }
    }
    fn target_default(&mut self, cx: Cx) {
        self.target_or_pattern(cx);
        if self.chance(25) {
            self.t("=");
            self.assign(Cx { in_: true, ..cx }, 0);
        }
    }
    fn array_target(&mut self, cx: Cx) {
        self.fuel -= 1;
        self.t("[");
        let n = self.few();
        for _ in 0..n {
            if self.chance(85) {
                self.target_default(cx);
            }
            self.t(",");
        }
        if self.chance(30) {
            self.t("...");
            self.target_or_pattern(cx);
        } else if self.chance(50) {
            self.target_default(cx);
        }
        self.t("]");
    }
    fn object_target(&mut self, cx: Cx) {
        self.fuel -= 1;
        self.t("{");
        let n = self.few();
        for i in 0..n {
            if self.chance(45) {
                self.target_name(cx, 0);
                if self.chance(35) {
                    self.t("=");
                    self.assign(Cx { in_: true, ..cx }, 0);
                }
            } else {
                self.key(cx, false);
                self.t(":");
                self.target_default(cx);
            }
            if i + 1 < n || self.chance(20) {
                self.t(",");
            }
        }
        if self.chance(15) && (n == 0 || self.out.last().unwrap().text == ",") {
            self.t("...");
            self.target(Cx { in_: true, ..cx }, 0);
        }
        self.t("}");
    }

    /// Levels: 0 `??`, 1 `||`, 2 `&&`, 3 `|`, 4 `^`, 5 `&`, 6 equality, 7 relations, 8 shifts, 9 sums, 10 products, 11 powers, 12 the rest
    fn binary(&mut self, cx: Cx, start: u8, min: usize) {
        self.deep += 1;
        if min > 11 || self.chance(45) || !self.go() {
            self.unary(cx, start);
            self.deep -= 1;
            return;
        }
        let level = min + self.below(12 - min);
        match level {
            0 => {
                self.binary(cx, start, 3);
                let n = 1 + self.below(2);
                for _ in 0..n {
                    self.t("??");
                    self.binary(cx, 0, 3);
                }
            }
            11 => {
                self.update(cx, start);
                self.t("**");
                self.binary(cx, 0, 11);
            }
            7 if cx.cls && cx.in_ && self.chance(15) => {
                self.t("#p");
                self.t("in");
                self.binary(cx, 0, 8);
            }
            7 if self.lang.ts && self.chance(40) => {
                self.binary(cx, start, 7);
                let s = *self.r.pick(&["as", "satisfies"]);
                self.same(s);
                if self.chance(12) { self.t("const") } else { self.ty(cx, 0) }
            }
            _ => {
                let ops: &[&str] = match level {
                    1 => &["||"],
                    2 => &["&&"],
                    3 => &["|"],
                    4 => &["^"],
                    5 => &["&"],
                    6 => &["==", "!=", "===", "!=="],
                    7 if cx.in_ => &["<", ">", "<=", ">=", "instanceof", "in"],
                    7 => &["<", ">", "<=", ">=", "instanceof"],
                    8 => &["<<", ">>", ">>>"],
                    9 => &["+", "-"],
                    _ => &["*", "/", "%"],
                };
                self.binary(cx, start, level);
                let op = *self.r.pick(ops);
                self.t(op);
                self.binary(cx, 0, level + 1);
            }
        }
        self.deep -= 1;
    }
    fn unary(&mut self, cx: Cx, start: u8) {
        if self.fuel <= 0 || self.chance(70) {
            return self.update(cx, start);
        }
        self.fuel -= 1;
        match self.below(12) {
            0 => {
                self.t("delete");
                // A name is an error in strict code.
                if self.chance(50) && !cx.strict {
                    self.unary(cx, 0);
                } else {
                    self.lhs(cx, 0, false);
                    self.t(".");
                    let n = self.any_name();
                    self.t(&n);
                }
            }
            1 => {
                self.t("void");
                self.unary(cx, 0);
            }
            2 => {
                self.t("typeof");
                self.unary(cx, 0);
            }
            3 => {
                self.t("+");
                self.unary(cx, 0);
            }
            4 => {
                self.t("-");
                self.unary(cx, 0);
            }
            5 => {
                self.t("~");
                self.unary(cx, 0);
            }
            6 => {
                self.t("!");
                self.unary(cx, 0);
            }
            7..=9 if cx.aw => {
                self.t("await");
                self.unary(cx, 0);
            }
            10 if self.lang.ts && !self.lang.jsx && start & DECO == 0 => {
                self.t("<");
                self.ty(cx, 0);
                self.t(">");
                self.unary(cx, 0);
            }
            _ => self.update(cx, start),
        }
    }
    fn update(&mut self, cx: Cx, start: u8) {
        if self.fuel <= 0 || self.chance(85) {
            return self.lhs(cx, start, true);
        }
        let op = *self.r.pick(&["++", "--"]);
        if self.chance(50) {
            self.t(op);
            self.target(cx, 0);
        } else {
            self.target(cx, start);
            self.same(op);
        }
    }

    fn args(&mut self, cx: Cx) {
        let cx = Cx { in_: true, ..cx };
        self.t("(");
        let n = self.few();
        for i in 0..n {
            if self.chance(12) {
                self.t("...");
            }
            self.assign(cx, 0);
            if i + 1 < n || self.chance(10) {
                self.t(",");
            }
        }
        self.t(")");
    }
    fn type_args(&mut self, cx: Cx) {
        self.t("<");
        let n = 1 + self.below(3) / 2;
        for i in 0..n {
            if i > 0 {
                self.t(",");
            }
            self.ty(cx, 0);
        }
        self.t(">");
    }

    /// `chain`: optional chains and instantiations may stand here.
    fn lhs(&mut self, cx: Cx, start: u8, chain: bool) {
        self.deep += 1;
        let mut chain = chain;
        if !self.go() {
            self.simple(cx, start);
            self.deep -= 1;
            return;
        }
        match self.below(24) {
            0 | 1 => {
                self.new_expr(cx);
            }
            2 | 3 if cx.sup => {
                self.t("super");
                if self.chance(50) {
                    self.t(".");
                    let n = self.any_name();
                    self.t(&n);
                } else {
                    self.t("[");
                    self.expr(Cx { in_: true, ..cx }, 0);
                    self.t("]");
                }
            }
            4 | 5 if cx.call => {
                self.t("super");
                self.args(cx);
            }
            _ => self.primary(cx, start),
        }
        let n = *self.r.pick(&[0, 0, 0, 0, 1, 1, 1, 2, 3]);
        let mut optional = false;
        for _ in 0..n {
            self.fuel -= 1;
            match self.below(17) {
                0..=3 => {
                    self.t(".");
                    let n = self.any_name();
                    self.t(&n);
                }
                4 | 5 => {
                    self.t("[");
                    self.expr(Cx { in_: true, ..cx }, 0);
                    self.t("]");
                }
                6..=8 => self.args(cx),
                9 if !optional => self.template(cx, true),
                10 if chain => {
                    self.t("?.");
                    optional = true;
                    let n = self.any_name();
                    self.t(&n);
                }
                11 if chain => {
                    self.t("?.");
                    optional = true;
                    self.t("[");
                    self.expr(Cx { in_: true, ..cx }, 0);
                    self.t("]");
                }
                12 if chain => {
                    self.t("?.");
                    optional = true;
                    if self.lang.ts && self.chance(40) {
                        self.type_args(cx);
                    }
                    self.args(cx);
                }
                13 if cx.cls => {
                    if chain && self.chance(40) {
                        self.t("?.");
                        optional = true;
                    } else {
                        self.t(".");
                    }
                    self.t("#p");
                }
                14 if self.lang.ts => self.same("!"),
                15 if self.lang.ts => {
                    self.type_args(cx);
                    self.args(cx);
                }
                16 if self.lang.ts && !optional => {
                    self.type_args(cx);
                    if chain && self.chance(40) {
                        chain = false;
                        break;
                    }
                    self.template(cx, true);
                }
                _ => {
                    self.t(".");
                    let n = self.any_name();
                    self.t(&n);
                }
            }
        }
        let _ = chain;
        self.deep -= 1;
    }
    fn new_expr(&mut self, cx: Cx) {
        self.fuel -= 1;
        self.t("new");
        if self.fuel > 0 && self.chance(12) {
            self.new_expr(cx);
        } else if self.chance(65) || self.fuel <= 0 {
            self.reference(cx, 0);
        } else {
            self.primary(Cx { args: cx.args, ..cx }, 64);
        }
        let n = *self.r.pick(&[0, 0, 1, 2]);
        for _ in 0..n {
            match self.below(5) {
                0 => {
                    self.t("[");
                    self.expr(Cx { in_: true, ..cx }, 0);
                    self.t("]");
                }
                1 => self.template(cx, true),
                2 if cx.cls => {
                    self.t(".");
                    self.t("#p");
                }
                _ => {
                    self.t(".");
                    let n = self.any_name();
                    self.t(&n);
                }
            }
        }
        if self.lang.ts && self.chance(15) {
            self.type_args(cx);
        }
        if self.chance(75) {
            self.args(cx);
        }
    }

    fn primary(&mut self, cx: Cx, start: u8) {
        let inner = Cx { in_: true, ..cx };
        match self.below(26) {
            0..=4 => self.reference(cx, start),
            5 | 6 => self.literal(),
            7 => self.template(cx, false),
            8 | 9 => self.array(inner),
            10..=12 if start & (STMT | ARROW) == 0 => self.object(inner),
            13 | 14 if start & (STMT | DEFAULT) == 0 => self.function(inner, false),
            15 | 16 if start & (STMT | DEFAULT) == 0 => self.class(inner, false),
            17 | 18 | 10..=16 => {
                self.t("(");
                self.expr(inner, 0);
                self.t(")");
            }
            19 | 20 if self.lang.jsx => {
                if self.chance(90) {
                    self.t("(");
                    self.jsx(inner, false);
                    self.t(")");
                } else {
                    self.jsx(inner, false);
                }
            }
            21 if self.lang.module => {
                self.t("import");
                self.t(".");
                self.t("meta");
            }
            22 if start & 64 == 0 => {
                self.t("import");
                if self.chance(15) && !avoid("newer") {
                    self.t(".");
                    let s = *self.r.pick(&["defer", "source"]);
                    self.t(s);
                }
                self.t("(");
                self.assign(inner, 0);
                if self.chance(20) {
                    self.t(",");
                    if self.chance(60) {
                        self.assign(inner, 0);
                        if self.chance(20) {
                            self.t(",");
                        }
                    }
                }
                self.t(")");
            }
            23 if cx.newt => {
                self.t("new");
                self.t(".");
                self.t("target");
            }
            _ => self.reference(cx, start),
        }
    }
    fn array(&mut self, cx: Cx) {
        self.t("[");
        let n = self.few();
        for i in 0..n {
            match self.below(10) {
                0 => {
                    self.t(",");
                    continue;
                }
                1 => {
                    self.t("...");
                    self.assign(cx, 0);
                }
                _ => self.assign(cx, 0),
            }
            if i + 1 < n || self.chance(15) {
                self.t(",");
            }
        }
        self.t("]");
    }
    /// A property name; `class`: private names may stand here.
    fn key(&mut self, cx: Cx, class: bool) -> String {
        match self.below(12) {
            0 => {
                self.number();
                "0".into()
            }
            1 => {
                self.string();
                "''".into()
            }
            2 => {
                self.t("1n");
                "0".into()
            }
            3 | 4 if self.fuel > 0 => {
                self.t("[");
                self.assign(Cx { in_: true, ..cx }, 0);
                self.t("]");
                "[".into()
            }
            5 | 6 if class => {
                self.t("#p");
                "#p".into()
            }
            _ => {
                let n = self.any_name();
                self.t(&n);
                n
            }
        }
    }
    fn object(&mut self, cx: Cx) {
        self.t("{");
        let n = self.few();
        for i in 0..n {
            match self.below(10) {
                0 | 1 => self.reference(cx, 0),
                2 => {
                    self.t("...");
                    self.assign(cx, 0);
                }
                3..=6 => {
                    self.key(cx, false);
                    self.t(":");
                    self.assign(cx, 0);
                }
                _ => self.method(cx, false, false, false),
            }
            if i + 1 < n || self.chance(20) {
                self.t(",");
            }
        }
        self.t("}");
    }
    /// A method with its modifiers `get`, `set`, `async` and `*`
    fn method(&mut self, cx: Cx, class: bool, bodiless: bool, constructor: bool) {
        let kind = if constructor { 9 } else if bodiless { *self.r.pick(&[0, 1, 5, 6, 7]) } else { self.below(8) };
        let (mut is_async, mut generator) = (false, false);
        match kind {
            0 => self.t("get"),
            1 => self.t("set"),
            2 => {
                self.t("async");
                self.next = Gap::Same;
                is_async = true;
            }
            3 => {
                self.t("*");
                generator = true;
            }
            4 => {
                self.t("async");
                self.same("*");
                is_async = true;
                generator = true;
            }
            _ => {}
        }
        if constructor {
            self.t("constructor");
        } else {
            loop {
                let mark = self.out.len();
                let fuel = self.fuel;
                let k = self.key(cx, class);
                // `constructor` is special in a class.
                if class && (k == "constructor" || k == "''") {
                    let next = self.out[mark].gap.clone();
                    self.out.truncate(mark);
                    self.fuel = fuel;
                    let _ = next;
                    if kind == 2 {
                        self.next = Gap::Same;
                    }
                    continue;
                }
                break;
            }
            if self.lang.ts && class && kind > 1 && self.chance(6) {
                self.t("?");
            }
        }
        let inner = Cx { y: generator, aw: is_async, aname: cx.aname, ret: true, brk: false, cont: false, sup: true, call: constructor && cx.call, newt: true, args: true, in_: true, top: false, ..cx };
        let depth = std::mem::take(&mut self.labels);
        if self.lang.ts && kind > 1 && !constructor && self.chance(12) {
            self.type_params(inner, 0);
        }
        match kind {
            0 => {
                self.t("(");
                self.t(")");
            }
            1 => {
                self.t("(");
                self.deco = class;
                self.param(inner, false, false);
                self.deco = false;
                self.t(")");
            }
            _ => {
                self.deco = class;
                self.params(inner, constructor);
            }
        }
        if self.lang.ts && kind != 1 && !constructor && self.chance(30) {
            self.t(":");
            self.return_type(inner);
        }
        if bodiless { self.semi() } else { self.body(inner) }
        self.labels = depth;
    }

    fn function(&mut self, cx: Cx, declaration: bool) {
        self.fuel -= 1;
        let is_async = self.chance(35);
        let generator = self.chance(30);
        if is_async {
            self.t("async");
            self.same("function");
        } else {
            self.t("function");
        }
        if generator {
            self.t("*");
        }
        let inner = Cx { y: generator, aw: is_async, aname: cx.aname, ret: true, brk: false, cont: false, sup: false, call: false, newt: true, args: true, in_: true, top: false, ..cx };
        if declaration {
            self.bind(cx);
        } else if self.chance(45) {
            // The name of an expression is bound inside.
            self.bind(inner);
        }
        self.rest_of_function(inner);
    }
    fn rest_of_function(&mut self, inner: Cx) {
        let labels = std::mem::take(&mut self.labels);
        if self.lang.ts && self.chance(15) {
            self.type_params(inner, 0);
        }
        self.params(inner, false);
        if self.lang.ts && self.chance(25) {
            self.t(":");
            self.return_type(inner);
        }
        self.body(inner);
        self.labels = labels;
    }
    fn body(&mut self, cx: Cx) {
        self.t("{");
        self.deep += 1;
        if self.chance(4) {
            self.t("'d'");
            self.semi();
        }
        let n = if self.fuel > 0 { self.below(4) } else { self.below(2) };
        for _ in 0..n {
            self.stmt(cx, false);
        }
        self.deep -= 1;
        self.t("}");
    }
    fn params(&mut self, cx: Cx, constructor: bool) {
        // No yield or await in there
        let inner = Cx { y: false, aw: false, aname: cx.aname && !cx.aw, ..cx };
        let inner = if cx.y { Cx { strict: true, ..inner } } else { inner };
        self.t("(");
        let n = self.few();
        let deco = std::mem::take(&mut self.deco);
        let arrow = std::mem::take(&mut self.arrow);
        let before = std::mem::take(&mut self.optional);
        let this = self.lang.ts && !constructor && !arrow && self.chance(4) && !cx.amb;
        if this {
            self.t("this");
            if self.chance(70) {
                self.t(":");
                self.ty(inner, 0);
            }
            if n > 0 || self.chance(20) {
                self.t(",");
            }
        }
        for i in 0..n {
            self.deco = deco;
            self.param(inner, constructor, true);
            if i + 1 < n || self.chance(12) {
                self.t(",");
            }
        }
        if (n == 0 && !this || self.out.last().unwrap().text == ",") && self.chance(20) {
            if self.lang.ts && self.chance(3) && deco && !cx.amb {
                self.decorator(inner);
            }
            self.t("...");
            self.pattern(inner);
            if self.lang.ts && self.chance(30) {
                self.t(":");
                self.ty(inner, 0);
            }
        }
        self.optional = before;
        self.t(")");
    }
    fn param(&mut self, cx: Cx, constructor: bool, optional: bool) {
        let deco = std::mem::take(&mut self.deco);
        if self.lang.ts && !cx.amb && self.chance(6) && deco {
            self.decorator(cx);
        }
        let mut plain = false;
        if constructor && self.chance(25) && !cx.amb {
            plain = true;
            let s: &[&str] = *self.r.pick(&[&["public"][..], &["private"], &["protected"], &["readonly"], &["public", "readonly"], &["override"], &["private", "override", "readonly"]]);
            for s in s {
                self.t(s);
            }
        }
        if plain || self.chance(75) || self.fuel <= 0 { self.bind(cx) } else { self.pattern(cx) }
        if self.lang.ts {
            let was = self.optional;
            let question = optional && (self.chance(12) || was && self.chance(85));
            self.optional |= question;
            if question {
                self.t("?");
            }
            if self.chance(35) {
                self.t(":");
                self.ty(cx, 0);
            }
            if question {
                return;
            }
        }
        if !cx.amb && self.chance(20) && optional {
            self.t("=");
            self.assign(Cx { in_: true, ..cx }, 0);
        }
    }

    /// A binding: a name or a pattern
    fn pattern(&mut self, cx: Cx) {
        let cx = Cx { in_: true, ..cx };
        if !self.go() {
            return self.bind(cx);
        }
        match self.below(4) {
            0 | 1 => self.bind(cx),
            2 => {
                self.t("[");
                let n = self.few();
                for _ in 0..n {
                    if self.chance(85) {
                        self.pattern_default(cx);
                    }
                    self.t(",");
                }
                if self.chance(30) {
                    self.t("...");
                    self.pattern(cx);
                } else if self.chance(50) {
                    self.pattern_default(cx);
                }
                self.t("]");
            }
            _ => {
                self.t("{");
                let n = self.few();
                for i in 0..n {
                    if self.chance(45) {
                        self.bind(cx);
                        if self.chance(35) && !(cx.amb && avoid("typedefault")) {
                            self.t("=");
                            self.assign(cx, 0);
                        }
                    } else {
                        self.key(cx, false);
                        self.t(":");
                        self.pattern_default(cx);
                    }
                    if i + 1 < n || self.chance(20) {
                        self.t(",");
                    }
                }
                if self.chance(15) && (n == 0 || self.out.last().unwrap().text == ",") {
                    self.t("...");
                    self.bind(cx);
                }
                self.t("}");
            }
        }
    }
    fn pattern_default(&mut self, cx: Cx) {
        self.pattern(cx);
        if self.chance(25) && !(cx.amb && avoid("typedefault")) {
            self.t("=");
            self.assign(cx, 0);
        }
    }

    fn arrow(&mut self, cx: Cx, start: u8) {
        let is_async = self.chance(30) && start & (STMT | FOR | DEFAULT) == 0;
        let params = Cx { y: false, aw: false, aname: cx.aname && !cx.aw && !is_async, strict: cx.strict || cx.y || cx.aw, ..cx };
        if is_async {
            self.t("async");
            self.next = Gap::Same;
        }
        self.arrow = true;
        if self.chance(35) {
            self.arrow = false;
            if start != 0 {
                self.t("a");
            } else {
                self.bind(params);
            }
        } else {
            if self.lang.ts && self.chance(20) {
                self.type_params(params, if self.lang.jsx { 2 } else { 0 });
            }
            self.params(params, false);
            if self.lang.ts && self.chance(25) {
                self.t(":");
                self.return_type(params);
            }
        }
        self.same("=>");
        let labels = std::mem::take(&mut self.labels);
        if self.chance(35) {
            self.body(Cx { y: false, aw: is_async, aname: cx.aname, ret: true, brk: false, cont: false, in_: true, top: false, ..cx });
        } else {
            // `yield` and `await` of the function around are neither operators nor names here for some; leave them out.
            self.assign(Cx { y: false, aw: is_async, aname: cx.aname && !cx.aw, strict: cx.strict || cx.y, top: false, ..cx }, ARROW);
        }
        self.labels = labels;
    }

    fn decorator(&mut self, cx: Cx) {
        self.fuel -= 1;
        self.t("@");
        let cx = Cx { in_: true, ..cx };
        if self.chance(15) {
            self.t("(");
            self.expr(cx, 0);
            self.t(")");
            return;
        }
        let s = *self.r.pick(IDENTS);
        self.t(s);
        let n = self.below(3);
        for _ in 0..n {
            self.t(".");
            if cx.cls && self.chance(10) {
                self.t("#p");
            } else {
                let n = self.any_name();
                self.t(&n);
            }
        }
        if self.chance(45) {
            if self.lang.ts && self.chance(20) {
                self.type_args(cx);
            }
            self.args(cx);
        }
    }

    fn class(&mut self, cx: Cx, declaration: bool) {
        self.fuel -= 1;
        // All of it is strict.
        let cx = Cx { strict: true, aname: false, ..cx };
        if !declaration && self.chance(6) {
            self.decorator(cx);
        }
        self.t("class");
        if declaration || self.chance(50) {
            loop {
                let mark = self.out.len();
                self.type_bind(cx);
                // `class implements` is not a name.
                if matches!(self.out[mark].text.as_str(), "implements") {
                    self.out.truncate(mark);
                    continue;
                }
                break;
            }
        }
        self.class_rest(cx, false);
    }
    fn class_rest(&mut self, cx: Cx, is_abstract: bool) {
        if self.lang.ts && self.chance(20) {
            self.type_params(cx, 1);
        }
        let derived = self.chance(35);
        if derived {
            self.t("extends");
            self.lhs(Cx { in_: true, ..cx }, 0, false);
            if self.lang.ts && self.chance(20) {
                self.type_args(cx);
            }
        }
        if self.lang.ts && self.chance(15) {
            self.t("implements");
            let n = if avoid("implements") { 1 } else { 1 + self.below(2) };
            for i in 0..n {
                if i > 0 {
                    self.t(",");
                }
                self.type_ref(cx);
            }
        }
        self.t("{");
        self.deep += 1;
        let n = if self.fuel > 0 { self.below(5) } else { self.below(2) };
        let inner = Cx { cls: true, call: derived, ..cx };
        for _ in 0..n {
            self.member(inner, is_abstract);
        }
        self.deep -= 1;
        self.t("}");
    }
    /// Whether `public` or the like stands in front of what was written last.
    fn accessible(&self) -> bool {
        self.out.iter().rev().take(3).any(|p| matches!(p.text.as_str(), "public" | "private" | "protected" | "override" | "abstract"))
    }
    fn member(&mut self, cx: Cx, is_abstract: bool) {
        self.fuel -= 1;
        // Fields and blocks see no arguments and nothing of the function around.
        let field = Cx { y: false, aw: false, aname: false, ret: false, brk: false, cont: false, sup: true, call: false, newt: true, args: false, in_: true, top: false, ..cx };
        match self.below(12) {
            0 => {
                self.t(";");
                return;
            }
            1 if !cx.amb => {
                self.t("static");
                self.t("{");
                let labels = std::mem::take(&mut self.labels);
                let n = self.below(3);
                for _ in 0..n {
                    self.stmt(field, false);
                }
                self.labels = labels;
                self.t("}");
                return;
            }
            2 if !cx.amb => {
                if self.lang.ts && self.chance(30) {
                    let s = *self.r.pick(&["public", "private", "protected"]);
                    self.t(s);
                }
                self.method(cx, true, false, true);
                return;
            }
            3 if self.lang.ts => {
                if self.chance(25) {
                    self.t("static");
                }
                if self.chance(25) {
                    self.t("readonly");
                }
                self.t("[");
                self.bind(field);
                self.t(":");
                self.index_type(field);
                self.t("]");
                self.t(":");
                self.ty(field, 0);
                self.semi();
                return;
            }
            _ => {}
        }
        let decorated = self.chance(8) && !cx.amb;
        if decorated {
            self.decorator(cx);
        }
        let is_method = self.chance(50);
        let mut abstract_ = false;
        let mut modified = false;
        if self.lang.ts && self.chance(20) {
            let s = *self.r.pick(&["public", "private", "protected"]);
            self.t(s);
            modified = true;
        }
        if self.chance(25) {
            self.t("static");
            modified = true;
        } else if is_abstract && !decorated && self.chance(40) {
            self.t("abstract");
            abstract_ = true;
            modified = true;
        }
        if self.lang.ts && self.chance(8) && !abstract_ && !cx.amb && self.out.last().unwrap().text != "static" {
            self.t("override");
            modified = true;
        }
        if is_method {
            if modified && self.r.chance(100) {
                // A line break behind a modifier is fine for all but `async`.
            }
            if !abstract_ {
                let named = modified && self.lang.ts;
                return self.method(Cx { cls: cx.cls, ..cx }, !named || self.out.last().unwrap().text == "static" && !self.accessible(), cx.amb, false);
            }
            // Abstract members have no body and are no generators.
            let private = self.key(Cx { cls: false, ..cx }, false);
            let _ = private;
            self.params(Cx { amb: true, ..field }, false);
            if self.chance(50) {
                self.t(":");
                self.return_type(field);
            }
            self.semi();
            return;
        }
        let accessor = !cx.amb && self.chance(10);
        if self.lang.ts && self.chance(12) && !accessor {
            self.t("readonly");
        }
        if accessor {
            self.t("accessor");
            self.next = Gap::Same;
        }
        let mark = self.out.len();
        loop {
            let k = self.key(Cx { sup: false, ..cx }, !abstract_);
            if matches!(k.as_str(), "constructor" | "''") || k == "#p" && modified && self.lang.ts {
                self.out.truncate(mark);
                if accessor {
                    self.next = Gap::Same;
                }
                continue;
            }
            break;
        }
        let bare = self.out[mark..].len() == 1;
        let mut done = false;
        if self.lang.ts {
            let mut mark = 0;
            if self.chance(15) && !accessor {
                self.t("?");
                mark = 1;
            } else if self.chance(8) && !abstract_ && !cx.amb && !accessor {
                self.same("!");
                mark = 2;
            }
            if self.chance(50) || mark == 2 {
                self.t(":");
                self.ty(field, 0);
                done = true;
            }
            if mark == 2 {
                self.semi();
                return;
            }
        }
        if self.chance(45) && !abstract_ && !cx.amb {
            self.t("=");
            self.assign(field, 0);
            done = true;
        }
        // `get`, `static` and the like at the end of a line go on with the next member.
        let word = bare && !done;
        if word && self.chance(85) { self.t(";") } else { self.semi() }
    }

    // ------------------------------------------------------------------------------------------------ JSX

    fn jsx_name(&mut self) -> Vec<String> {
        let ident = |g: &mut Self| (*g.r.pick(&["a", "div", "A", "Foo", "a-b", "x1", "this", "data-x-y", "type", "async", "if", "in", "é", "$"])).to_string();
        match self.below(6) {
            0..=3 => vec![ident(self)],
            4 => {
                let n = 1 + self.below(3);
                let first = *self.r.pick(&["a", "A", "this", "Foo", "x"]);
                let mut v = vec![first.to_string()];
                for _ in 0..n {
                    v.push(".".into());
                    let s = *self.r.pick(&["b", "Bar", "default", "type", "if"]);
                    v.push(s.into());
                }
                v
            }
            _ => {
                let a = *self.r.pick(&["a", "xlink", "svg-x"]);
                let b = *self.r.pick(&["b", "href", "c-d", "for"]);
                vec![a.into(), ":".into(), b.into()]
            }
        }
    }
    /// `child`: it stands among the children of another one, where only white space is not text.
    fn jsx(&mut self, cx: Cx, child: bool) {
        self.deep += 1;
        self.fuel -= 1;
        self.put("<", if child { Gap::White } else { Gap::Any });
        let fragment = self.chance(12);
        let name = if fragment { Vec::new() } else { self.jsx_name() };
        for n in &name {
            self.t(n);
        }
        if !fragment {
            if self.lang.ts && self.chance(10) {
                self.type_args(cx);
            }
            let n = self.few();
            for _ in 0..n {
                if self.chance(15) {
                    self.t("{");
                    self.t("...");
                    self.assign(cx, 0);
                    self.t("}");
                    continue;
                }
                let s = *self.r.pick(&["a", "b", "class", "data-x", "for", "type", "on-click", "in", "é"]);
                self.t(s);
                if self.chance(12) {
                    self.t(":");
                    self.t("b");
                }
                if self.chance(70) {
                    self.t("=");
                    match self.below(6) {
                        0 | 1 => {
                            let s = *self.r.pick(&["\"x\"", "'y'", "\"\"", "\"a\nb\"", "'>'", "\"{}\"", "\"&amp;\"", "'\\'"]);
                            self.t(s);
                        }
                        2 if self.fuel > 0 => self.jsx(cx, false),
                        _ => {
                            self.t("{");
                            self.assign(cx, 0);
                            self.t("}");
                        }
                    }
                }
            }
            if self.chance(40) {
                self.t("/");
                self.t(">");
                self.deep -= 1;
                return;
            }
        }
        self.t(">");
        let n = if self.fuel > 0 { self.below(5) } else { 0 };
        for _ in 0..n {
            match self.below(8) {
                0 | 1 => {
                    let s = *self.r.pick(&["text", "it's", "a \"b\"", "&nbsp;", "1 + 2", "// x", "/* x */", "return", "é", "a;", "if (x)"]);
                    self.put(s, Gap::White);
                }
                2 => {
                    self.put("{", Gap::White);
                    self.t("}");
                }
                3 => {
                    self.put("{", Gap::White);
                    self.t("...");
                    self.assign(cx, 0);
                    self.t("}");
                }
                4 | 5 => {
                    self.put("{", Gap::White);
                    self.expr(cx, 0);
                    self.t("}");
                }
                _ => self.jsx(cx, true),
            }
        }
        self.put("<", Gap::White);
        self.t("/");
        for n in &name {
            self.t(n);
        }
        self.t(">");
        self.deep -= 1;
    }

    // ------------------------------------------------------------------------------------------------ statements

    fn block(&mut self, cx: Cx) {
        self.t("{");
        self.deep += 1;
        let cx = Cx { top: false, ..cx };
        let n = if self.fuel > 0 { self.below(4) } else { self.below(2) };
        for _ in 0..n {
            self.stmt(cx, false);
        }
        self.deep -= 1;
        self.t("}");
    }
    fn paren(&mut self, cx: Cx) {
        self.t("(");
        self.expr(Cx { in_: true, ..cx }, 0);
        self.t(")");
    }
    fn var(&mut self, cx: Cx, end: bool) {
        let kind = self.below(8);
        let using = match kind {
            0..=1 => {
                self.t("var");
                false
            }
            2..=3 => {
                self.t("let");
                false
            }
            6 if !self.lang.dts && !(cx.top && !self.lang.module) && (self.lang.ts || !avoid("newer")) => {
                if cx.aw && self.chance(50) {
                    self.t("await");
                    self.same("using");
                } else {
                    self.t("using");
                }
                self.next = Gap::Same;
                true
            }
            _ => {
                self.t("const");
                false
            }
        };
        let constant = kind >= 4;
        let n = 1 + self.below(4) / 2;
        for i in 0..n {
            if i > 0 {
                self.t(",");
            }
            let mark = self.out.len();
            if using {
                loop {
                    self.next = Gap::Same;
                    self.bind(cx);
                    // `using of`, `using in` and `using as` mean something else.
                    if matches!(self.out[mark].text.as_str(), "of" | "in" | "as" | "satisfies" | "await") {
                        self.out.truncate(mark);
                        continue;
                    }
                    break;
                }
            } else {
                self.pattern(cx);
            }
            let pattern = matches!(self.out[mark].text.as_str(), "[" | "{");
            let mut must = pattern || constant;
            if self.lang.ts {
                if !must && end && self.chance(8) {
                    self.same("!");
                    self.t(":");
                    self.ty(cx, 0);
                    continue;
                }
                if self.chance(30) {
                    self.t(":");
                    self.ty(cx, 0);
                }
            }
            if cx.amb {
                must = false;
            }
            if must || self.chance(60) && !cx.amb {
                self.t("=");
                self.assign(cx, 0);
            }
        }
        if end {
            self.semi();
        }
    }

    pub fn stmt(&mut self, cx: Cx, single: bool) {
        if cx.amb {
            return self.ambient(cx, true);
        }
        self.deep += 1;
        if !self.go() {
            match self.below(4) {
                0 => self.t(";"),
                1 => {
                    self.t("{");
                    self.t("}");
                }
                _ => {
                    self.simple(cx, STMT);
                    self.semi();
                }
            }
            self.deep -= 1;
            return;
        }
        let loops = Cx { brk: true, cont: true, ..cx };
        // Labels of loops may be continued.
        match self.below(if self.lang.ts { 46 } else { 38 }) {
            0 => self.block(cx),
            1..=4 if !single => self.var(cx, true),
            1 | 2 => {
                self.t("var");
                self.bind(cx);
                self.semi();
            }
            5 => self.t(";"),
            6..=13 => {
                self.expr(cx, STMT);
                self.semi();
            }
            14 | 15 => {
                self.t("if");
                self.paren(cx);
                let other = self.chance(45);
                if other {
                    // A dangling `else` goes to the inner one, which is fine too.
                    self.stmt(cx, true);
                    self.t("else");
                }
                self.stmt(cx, true);
            }
            16 => {
                self.t("do");
                self.stmt(loops, true);
                self.t("while");
                self.paren(cx);
                // No line break is needed here.
                if self.chance(60) {
                    self.t(";");
                }
            }
            17 => {
                self.t("while");
                self.paren(cx);
                self.stmt(loops, true);
            }
            18 | 19 => {
                self.t("for");
                self.t("(");
                match self.below(3) {
                    0 => self.var(Cx { in_: false, top: false, ..cx }, false),
                    1 => self.expr(Cx { in_: false, ..cx }, FOR),
                    _ => {}
                }
                self.t(";");
                if self.chance(60) {
                    self.expr(Cx { in_: true, ..cx }, 0);
                }
                self.t(";");
                if self.chance(60) {
                    self.expr(Cx { in_: true, ..cx }, 0);
                }
                self.t(")");
                self.stmt(loops, true);
            }
            20..=22 => {
                self.t("for");
                let of = self.chance(60);
                if of && cx.aw && self.chance(40) {
                    self.t("await");
                }
                self.t("(");
                if self.chance(65) {
                    let s = *self.r.pick(&["var", "let", "const"]);
                    self.t(s);
                    self.pattern(cx);
                } else {
                    match self.below(4) {
                        0 => self.array_target(cx),
                        1 => self.object_target(cx),
                        _ => self.target(Cx { in_: false, ..cx }, FOR),
                    }
                }
                let cx = Cx { in_: true, ..cx };
                if of {
                    self.t("of");
                    self.assign(cx, 0);
                } else {
                    self.t("in");
                    self.expr(cx, 0);
                }
                self.t(")");
                self.stmt(loops, true);
            }
            23 if cx.cont => {
                self.t("continue");
                let l: Vec<_> = self.labels.iter().filter(|l| l.1).cloned().collect();
                if !l.is_empty() && self.chance(50) {
                    let l = self.r.pick(&l).0.clone();
                    self.same(&l);
                }
                self.semi();
            }
            24 if cx.brk || !self.labels.is_empty() => {
                self.t("break");
                if !self.labels.is_empty() && (!cx.brk || self.chance(50)) {
                    let l = self.labels.clone();
                    let l = self.r.pick(&l).0.clone();
                    self.same(&l);
                }
                self.semi();
            }
            23..=25 if cx.ret => {
                self.t("return");
                if self.chance(75) {
                    self.next = Gap::Same;
                    self.expr(Cx { in_: true, ..cx }, 0);
                }
                self.semi();
            }
            26 if !cx.strict => {
                self.t("with");
                self.paren(cx);
                self.stmt(cx, true);
            }
            27 => {
                self.t("switch");
                self.paren(cx);
                self.t("{");
                let n = self.few();
                let default = self.below(6);
                for i in 0..n {
                    if i == default {
                        self.t("default");
                    } else {
                        self.t("case");
                        self.expr(Cx { in_: true, ..cx }, 0);
                    }
                    self.t(":");
                    let n = self.below(3);
                    for _ in 0..n {
                        self.stmt(Cx { brk: true, top: false, ..cx }, false);
                    }
                }
                self.t("}");
            }
            28 | 29 => {
                let name = loop {
                    let s = self.ident_name(cx);
                    if !matches!(s.as_str(), "let" | "await" | "yield") && !self.labels.iter().any(|l| l.0 == s) {
                        break s;
                    }
                };
                self.t(&name);
                self.t(":");
                let is_loop = self.chance(50);
                self.labels.push((name, is_loop));
                if is_loop {
                    if self.chance(50) {
                        self.t("while");
                        self.paren(cx);
                        self.stmt(loops, true);
                    } else {
                        self.t("do");
                        self.stmt(loops, true);
                        self.t("while");
                        self.paren(cx);
                        self.semi();
                    }
                } else if !cx.strict && !single && self.chance(20) {
                    self.t("function");
                    self.bind(cx);
                    self.rest_of_function(Cx { y: false, aw: false, ret: true, brk: false, cont: false, sup: false, call: false, newt: true, args: true, in_: true, top: false, ..cx });
                } else {
                    self.stmt(cx, true);
                }
                self.labels.pop();
            }
            30 => {
                self.t("throw");
                self.next = Gap::Same;
                self.expr(Cx { in_: true, ..cx }, 0);
                self.semi();
            }
            31 | 32 => {
                self.t("try");
                self.block(cx);
                let caught = self.chance(70);
                if caught {
                    self.t("catch");
                    if self.chance(75) {
                        self.t("(");
                        self.pattern(cx);
                        if self.lang.ts && self.chance(20) {
                            self.t(":");
                            let s = *self.r.pick(&["any", "unknown"]);
                            self.t(s);
                        }
                        self.t(")");
                    }
                    self.block(cx);
                }
                if !caught || self.chance(30) {
                    self.t("finally");
                    self.block(cx);
                }
            }
            33 => {
                self.t("debugger");
                self.semi();
            }
            34 | 35 if !single => self.function(cx, true),
            36 | 37 if !single => {
                if self.chance(8) {
                    self.decorator(cx);
                }
                self.class(cx, true);
            }
            38.. if !single => self.declaration(cx),
            _ => {
                self.expr(cx, STMT);
                self.semi();
            }
        }
        self.deep -= 1;
    }

    // ------------------------------------------------------------------------------------------------ declarations of TypeScript

    /// Declarations that only TypeScript has.
    fn declaration(&mut self, cx: Cx) {
        match self.below(10) {
            0 | 1 => self.alias(cx),
            2 | 3 => self.interface(cx),
            4 => {
                if self.chance(30) {
                    self.t("const");
                }
                self.enumeration(cx);
            }
            5 if cx.top => self.namespace(cx),
            6 => {
                if self.chance(10) {
                    self.decorator(cx);
                }
                self.t("abstract");
                self.same("class");
                self.type_bind(Cx { strict: true, aname: false, ..cx });
                self.class_rest(Cx { strict: true, aname: false, ..cx }, true);
            }
            7 if cx.top || self.chance(50) => {
                self.t("declare");
                self.next = Gap::Same;
                self.ambient(Cx { amb: true, ..cx }, false);
            }
            8 => {
                // Overloads
                let name = *self.r.pick(IDENTS);
                let n = 1 + self.below(2);
                let inner = Cx { y: false, aw: false, ret: true, brk: false, cont: false, sup: false, call: false, newt: true, args: true, in_: true, top: false, ..cx };
                for i in 0..=n {
                    self.t("function");
                    self.t(name);
                    if i == n {
                        self.rest_of_function(inner);
                    } else {
                        if self.chance(20) {
                            self.type_params(inner, 0);
                        }
                        self.params(Cx { amb: true, ..inner }, false);
                        if self.chance(60) {
                            self.t(":");
                            self.return_type(inner);
                        }
                        self.semi();
                    }
                }
            }
            _ => self.alias(cx),
        }
    }
    fn alias(&mut self, cx: Cx) {
        self.t("type");
        self.next = Gap::Same;
        self.type_bind(cx);
        if self.chance(35) {
            self.type_params(cx, 1);
        }
        self.t("=");
        if self.chance(3) { self.t("intrinsic") } else { self.ty(cx, 0) }
        self.semi();
    }
    fn interface(&mut self, cx: Cx) {
        self.t("interface");
        self.next = Gap::Same;
        self.type_bind(Cx { strict: true, ..cx });
        if self.chance(25) {
            self.type_params(cx, 1);
        }
        if self.chance(30) {
            self.t("extends");
            let n = 1 + self.below(2);
            for i in 0..n {
                if i > 0 {
                    self.t(",");
                }
                self.type_ref(cx);
            }
        }
        self.members(cx);
    }
    fn enumeration(&mut self, cx: Cx) {
        self.t("enum");
        self.type_bind(cx);
        self.t("{");
        let n = self.few();
        for i in 0..n {
            match self.below(6) {
                0 => self.t("'s'"),
                1 => {
                    self.t("[");
                    let s = *self.r.pick(&["'t'", "`u`"]);
                    self.t(s);
                    self.t("]");
                }
                _ => {
                    let n = self.any_name();
                    self.t(&n);
                }
            }
            if self.chance(45) {
                self.t("=");
                self.assign(Cx { in_: true, ..cx }, 0);
            }
            if i + 1 < n || self.chance(25) {
                self.t(",");
            }
        }
        self.t("}");
    }
    fn namespace(&mut self, cx: Cx) {
        let s = *self.r.pick(&["namespace", "module"]);
        self.t(s);
        self.next = Gap::Same;
        self.bind(cx);
        let n = self.below(3) / 2 * (1 + self.below(2));
        for _ in 0..n {
            self.t(".");
            let n = self.any_name();
            self.t(&n);
        }
        self.t("{");
        self.inside += 1;
        let inner = Cx { aw: false, y: false, ret: false, top: true, ..cx };
        let n = if self.fuel > 0 { self.below(4) } else { 0 };
        for _ in 0..n {
            if cx.amb {
                self.ambient(inner, true);
            } else {
                if self.chance(40) {
                    self.t("export");
                    self.exported(inner);
                } else {
                    self.stmt(inner, false);
                }
            }
        }
        self.inside -= 1;
        self.t("}");
    }
    /// What `export` stands in front of
    fn exported(&mut self, cx: Cx) {
        match self.below(if self.lang.ts { 9 } else { 4 }) {
            0 | 1 => self.var(cx, true),
            2 => self.function(cx, true),
            3 => self.class(cx, true),
            4 => self.alias(cx),
            5 => self.interface(cx),
            6 => self.enumeration(cx),
            7 => self.namespace(cx),
            _ => self.import_equals(cx),
        }
    }
    fn import_equals(&mut self, cx: Cx) {
        self.t("import");
        let only = self.chance(15);
        if only {
            self.t("type");
        }
        self.bind(cx);
        self.t("=");
        if only || self.inside == 0 && self.chance(40) {
            self.t("require");
            self.t("(");
            self.t("'m'");
            self.t(")");
        } else {
            let s = *self.r.pick(IDENTS);
            self.t(s);
            let n = self.below(3);
            for _ in 0..n {
                self.t(".");
                let n = self.any_name();
                self.t(&n);
            }
        }
        self.semi();
    }
    /// Declarations without anything that runs. `word`: `declare` or `export` may stand in front.
    fn ambient(&mut self, cx: Cx, word: bool) {
        self.deep += 1;
        self.fuel -= 1;
        let mut exported = false;
        if word {
            if self.chance(50) {
                self.t("export");
                exported = true;
            }
            if self.lang.dts && self.inside == 0 && self.chance(50) {
                self.t("declare");
                self.next = Gap::Same;
            }
        }
        let inner = Cx { ret: false, aw: false, y: false, ..cx };
        match self.below(11) {
            0 | 1 => self.ambient_var(cx),
            2 | 3 => {
                self.t("function");
                self.bind(cx);
                if self.chance(25) {
                    self.type_params(inner, 0);
                }
                self.params(inner, false);
                if self.chance(80) {
                    self.t(":");
                    self.return_type(inner);
                }
                self.semi();
            }
            4 | 5 => {
                let is_abstract = self.chance(30);
                if is_abstract {
                    self.t("abstract");
                    self.next = Gap::Same;
                }
                self.t("class");
                self.type_bind(Cx { strict: true, aname: false, ..cx });
                self.class_rest(Cx { strict: true, aname: false, ..cx }, is_abstract);
            }
            6 => self.alias(cx),
            7 => self.interface(cx),
            8 => {
                if self.chance(30) {
                    self.t("const");
                }
                self.enumeration(cx);
            }
            9 => self.namespace(cx),
            _ if !exported && cx.top && self.deep < 4 => {
                if self.chance(50) {
                    self.t("global");
                } else {
                    self.t("module");
                    self.t("'m'");
                    if self.chance(20) {
                        self.semi();
                        self.deep -= 1;
                        return;
                    }
                }
                self.t("{");
                self.inside += 1;
                let n = self.below(3);
                for _ in 0..n {
                    self.ambient(Cx { top: false, ..cx }, true);
                }
                self.inside -= 1;
                self.t("}");
            }
            _ => self.ambient_var(cx),
        }
        self.deep -= 1;
    }
    fn ambient_var(&mut self, cx: Cx) {
        let s = *self.r.pick(&["var", "let", "const"]);
        self.t(s);
        let n = 1 + self.below(3) / 2;
        for i in 0..n {
            if i > 0 {
                self.t(",");
            }
            self.bind(cx);
            if s == "const" && self.chance(20) {
                self.t("=");
                let v = *self.r.pick(&["1", "'a'", "true", "-1", "1n"]);
                if let Some(v) = v.strip_prefix('-') {
                    self.t("-");
                    self.t(v);
                } else {
                    self.t(v);
                }
            } else if self.chance(75) {
                self.t(":");
                if self.chance(8) {
                    self.t("unique");
                    self.next = Gap::Same;
                    self.t("symbol");
                } else {
                    self.ty(cx, 0);
                }
            }
        }
        self.semi();
    }

    // ------------------------------------------------------------------------------------------------ modules

    fn attributes(&mut self) {
        if !self.chance(12) {
            return;
        }
        self.t("with");
        self.t("{");
        let n = self.below(3);
        for i in 0..n {
            if self.chance(50) {
                let s = ["type", "a", "if"][i];
                self.t(s);
            } else {
                let s = ["'u'", "\"v\"", "'w'"][i];
                self.t(s);
            }
            self.t(":");
            self.t("'json'");
            if i + 1 < n || self.chance(20) {
                self.t(",");
            }
        }
        self.t("}");
    }
    fn module_name(&mut self) -> bool {
        // Whether it was a string
        if self.chance(15) {
            self.t("'e'");
            return true;
        }
        let n = self.any_name();
        self.t(&n);
        false
    }
    fn import_specs(&mut self, cx: Cx, only: bool) {
        self.t("{");
        let n = self.few();
        for i in 0..n {
            if self.lang.ts && !only && self.chance(20) {
                self.t("type");
            }
            match self.below(3) {
                0 => {
                    self.module_name();
                    self.t("as");
                    self.bind(cx);
                }
                1 => {
                    let s = *self.r.pick(&["type", "as", "of", "from", "async", "get"]);
                    self.t(s);
                    if self.chance(50) {
                        self.t("as");
                        let s = *self.r.pick(&["type", "as", "of", "from", "async", "x"]);
                        self.t(s);
                    }
                }
                _ => self.bind(cx),
            }
            if i + 1 < n || self.chance(20) {
                self.t(",");
            }
        }
        self.t("}");
    }
    fn module_item(&mut self, cx: Cx) {
        self.fuel -= 1;
        if self.r.chance(50) {
            // Imports
            if self.lang.ts && self.chance(20) {
                return self.import_equals(cx);
            }
            self.t("import");
            let only = self.lang.ts && self.chance(20);
            if only {
                self.t("type");
            }
            match self.below(8) {
                0 if !only => {}
                1 | 2 => {
                    self.bind(cx);
                    self.t("from");
                }
                3 => {
                    if !only && self.chance(20) && !avoid("newer") {
                        self.t("defer");
                    }
                    self.t("*");
                    self.t("as");
                    self.bind(cx);
                    self.t("from");
                }
                4 if !only => {
                    self.bind(cx);
                    self.t(",");
                    self.import_specs(cx, only);
                    self.t("from");
                }
                5 if !only => {
                    self.bind(cx);
                    self.t(",");
                    self.t("*");
                    self.t("as");
                    self.bind(cx);
                    self.t("from");
                }
                6 if !only && self.chance(30) && !avoid("newer") => {
                    self.t("source");
                    self.bind(cx);
                    self.t("from");
                }
                _ => {
                    self.import_specs(cx, only);
                    self.t("from");
                }
            }
            self.t("'m'");
            self.attributes();
            self.semi();
            return;
        }
        match self.below(if self.lang.ts { 12 } else { 9 }) {
            0 | 1 => {
                self.t("export");
                let only = self.lang.ts && self.chance(20);
                if only {
                    self.t("type");
                }
                self.t("{");
                let from = self.chance(50);
                let n = self.few();
                for i in 0..n {
                    if self.lang.ts && self.chance(10) && !only {
                        self.t("type");
                    }
                    if from {
                        self.module_name();
                    } else {
                        self.reference(Cx { args: false, ..cx }, 0);
                    }
                    if self.chance(50) {
                        self.t("as");
                        self.module_name();
                    }
                    if i + 1 < n || self.chance(20) {
                        self.t(",");
                    }
                }
                self.t("}");
                if from {
                    self.t("from");
                    self.t("'m'");
                    self.attributes();
                }
                self.semi();
            }
            2 => {
                self.t("export");
                if self.lang.ts && self.chance(20) {
                    self.t("type");
                }
                self.t("*");
                if self.chance(50) {
                    self.t("as");
                    self.module_name();
                }
                self.t("from");
                self.t("'m'");
                self.attributes();
                self.semi();
            }
            3 | 4 => {
                self.t("export");
                self.t("default");
                if cx.amb {
                    self.reference(cx, DEFAULT);
                    self.semi();
                    return;
                }
                match self.below(6) {
                    0 => {
                        let inner = Cx { ret: true, newt: true, aw: false, top: false, ..cx };
                        self.t("function");
                        self.rest_of_function(inner);
                    }
                    1 => self.function(cx, true),
                    2 => {
                        self.t("class");
                        self.class_rest(cx, false);
                    }
                    3 if self.lang.ts => {
                        if self.chance(50) {
                            self.t("abstract");
                            self.next = Gap::Same;
                            self.class(cx, true);
                        } else {
                            self.interface(cx);
                        }
                    }
                    _ => {
                        self.assign(cx, DEFAULT);
                        self.semi();
                    }
                }
            }
            5..=8 => {
                if cx.amb {
                    return self.ambient(cx, true);
                }
                if self.chance(5) {
                    self.decorator(cx);
                    self.t("export");
                    self.class(cx, true);
                    return;
                }
                self.t("export");
                if self.chance(5) {
                    self.decorator(cx);
                    self.class(cx, true);
                    return;
                }
                self.exported(cx);
            }
            9 => {
                self.t("export");
                self.t("declare");
                self.next = Gap::Same;
                self.ambient(Cx { amb: true, ..cx }, false);
            }
            10 => {
                self.t("export");
                self.t("=");
                if cx.amb { self.reference(cx, 0) } else { self.expr(cx, 0) }
                self.semi();
            }
            _ => {
                self.t("export");
                self.t("as");
                self.t("namespace");
                self.bind(cx);
                self.semi();
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ types

    /// `place` 0: of a function, 1: of a type or class, 2: of an arrow function in TSX
    fn type_params(&mut self, cx: Cx, place: u8) {
        self.t("<");
        let n = 1 + self.below(3) / 2;
        for i in 0..n {
            if i > 0 {
                self.t(",");
            }
            if place != 1 && place != 3 && self.chance(8) {
                self.t("const");
            }
            if place == 1 {
                match self.below(12) {
                    0 => self.t("in"),
                    1 => self.t("out"),
                    2 => {
                        self.t("in");
                        self.t("out");
                    }
                    _ => {}
                }
            }
            self.type_bind(cx);
            if self.chance(30) {
                self.t("extends");
                self.ty(cx, 0);
            }
            if self.chance(15) {
                self.t("=");
                self.ty(cx, 0);
            }
        }
        if place == 2 && n == 1 || self.chance(8) {
            self.t(",");
        }
        self.t(">");
    }
    pub fn return_type(&mut self, cx: Cx) {
        if self.chance(18) {
            let asserts = self.chance(40);
            if asserts {
                self.t("asserts");
                self.next = Gap::Same;
            }
            let this = self.chance(25);
            if this {
                self.t("this");
            } else {
                let s = *self.r.pick(&["a", "x", "T", "is", "asserts", "async", "of", "infer"]);
                self.t(s);
            }
            if !asserts || self.chance(60) {
                self.same("is");
                self.ty(cx, 0);
            }
            return;
        }
        self.ty(cx, 0);
    }
    pub fn ty(&mut self, cx: Cx, flags: u8) {
        self.deep += 1;
        if !self.go() {
            self.type_simple(cx);
            self.deep -= 1;
            return;
        }
        match self.below(20) {
            0..=2 if flags & NOEXT == 0 => {
                self.union(cx, flags);
                self.same("extends");
                self.ty(cx, NOEXT | INFER);
                self.t("?");
                self.ty(cx, 0);
                self.t(":");
                self.ty(cx, 0);
            }
            3 | 4 => {
                if self.chance(20) {
                    self.type_params(cx, 0);
                }
                self.function_type(cx, flags);
            }
            5 => {
                if self.chance(35) {
                    self.t("abstract");
                }
                self.t("new");
                if self.chance(20) {
                    self.type_params(cx, 0);
                }
                self.function_type(cx, flags);
            }
            _ => self.union(cx, flags),
        }
        self.deep -= 1;
    }
    fn function_type(&mut self, cx: Cx, flags: u8) {
        self.params(Cx { amb: true, ..cx }, false);
        self.t("=>");
        // The type behind the arrow is in the same place as the whole.
        if flags & NOEXT != 0 || self.chance(80) { self.ty(cx, flags) } else { self.return_type(cx) }
    }
    fn union(&mut self, cx: Cx, flags: u8) {
        if self.chance(6) {
            self.t("|");
        }
        self.intersection(cx, flags);
        while self.fuel > 0 && self.chance(18) {
            self.t("|");
            self.intersection(cx, flags);
        }
    }
    fn intersection(&mut self, cx: Cx, flags: u8) {
        if self.chance(4) {
            self.t("&");
        }
        self.operator(cx, flags);
        while self.fuel > 0 && self.chance(10) {
            self.t("&");
            self.operator(cx, flags);
        }
    }
    fn operator(&mut self, cx: Cx, flags: u8) {
        self.fuel -= 1;
        match self.below(16) {
            0 => {
                self.t("keyof");
                self.operator(cx, flags);
            }
            1 => {
                self.t("readonly");
                if self.chance(50) {
                    self.tuple(cx);
                } else {
                    self.type_simple(cx);
                    self.same("[");
                    self.t("]");
                }
            }
            2 | 3 if flags & INFER != 0 => {
                self.t("infer");
                self.type_bind(cx);
                if self.chance(35) && !avoid("infer") {
                    self.t("extends");
                    self.ty(cx, flags | NOEXT);
                }
            }
            _ => {
                self.type_primary(cx, flags);
                while self.fuel > 0 && self.chance(18) {
                    self.fuel -= 1;
                    self.same("[");
                    if self.chance(50) {
                        self.ty(cx, 0);
                    }
                    self.t("]");
                }
            }
        }
    }
    fn type_simple(&mut self, cx: Cx) {
        match self.below(6) {
            0 | 1 => {
                let s = *self.r.pick(&["any", "unknown", "never", "number", "bigint", "boolean", "string", "symbol", "object", "undefined", "void", "null", "this"]);
                self.t(s);
            }
            2 => match self.below(4) {
                0 => self.number(),
                1 => self.string(),
                2 => {
                    let s = *self.r.pick(&["true", "false", "1n"]);
                    self.t(s);
                }
                _ => {
                    self.t("-");
                    self.t("1");
                }
            },
            _ => self.type_name(cx),
        }
    }
    fn type_name(&mut self, cx: Cx) {
        // Words that mean something else in front of a type
        let s = loop {
            let s = self.ident_name(cx);
            if !matches!(s.as_str(), "asserts" | "infer" | "keyof" | "readonly" | "unique" | "abstract" | "let" | "yield" | "await" | "static" | "intrinsic") {
                break s;
            }
        };
        self.t(&s);
        while self.chance(12) {
            self.t(".");
            let n = self.any_name();
            self.t(&n);
        }
    }
    fn type_ref(&mut self, cx: Cx) {
        let s = *self.r.pick(IDENTS);
        self.t(s);
        if self.chance(20) {
            self.t(".");
            let n = self.any_name();
            self.t(&n);
        }
        if self.chance(35) {
            self.next = Gap::Same;
            self.type_args(cx);
        }
    }
    fn type_primary(&mut self, cx: Cx, flags: u8) {
        if !self.go() {
            return self.type_simple(cx);
        }
        match self.below(20) {
            0..=4 => self.type_simple(cx),
            5..=7 => self.type_ref(cx),
            8 | 9 => self.members(cx),
            10 | 11 => self.tuple(cx),
            12 => self.mapped(cx),
            13 => {
                self.t("(");
                // Conditional types may stand in parentheses, `infer` too.
                self.ty(cx, flags & INFER);
                self.t(")");
            }
            14 => {
                self.t("typeof");
                if self.chance(20) {
                    self.import_type(cx);
                } else {
                    if self.chance(10) {
                        self.t("this");
                    } else {
                        let s = *self.r.pick(IDENTS);
                        self.t(s);
                    }
                    let n = self.below(3) / 2;
                    for _ in 0..n {
                        self.t(".");
                        let n = self.any_name();
                        self.t(&n);
                    }
                    if self.chance(20) {
                        self.next = Gap::Same;
                        self.type_args(cx);
                    }
                }
            }
            15 => self.import_type(cx),
            16 => {
                // A template
                let n = self.below(3);
                if n == 0 {
                    self.t("`a`");
                } else {
                    self.t("`a${");
                    for i in 0..n {
                        self.ty(cx, 0);
                        self.t(if i + 1 < n { "}b${" } else { "}c`" });
                    }
                }
            }
            17 => {
                self.t("unique");
                self.t("symbol");
            }
            _ => self.type_ref(cx),
        }
    }
    fn import_type(&mut self, cx: Cx) {
        self.t("import");
        self.t("(");
        self.t("'m'");
        if self.chance(15) {
            self.t(",");
            self.t("{");
            self.t("with");
            self.t(":");
            self.t("{");
            self.t("'resolution-mode'");
            self.t(":");
            self.t("'import'");
            self.t("}");
            self.t("}");
        }
        self.t(")");
        let n = self.below(3);
        for _ in 0..n {
            self.t(".");
            let n = self.any_name();
            self.t(&n);
        }
        if self.chance(25) {
            self.next = Gap::Same;
            self.type_args(cx);
        }
    }
    fn tuple(&mut self, cx: Cx) {
        self.t("[");
        let n = self.few();
        let named = self.chance(35);
        let mut optional = false;
        for i in 0..n {
            let rest = self.chance(12) && !optional;
            if rest {
                self.t("...");
            }
            if named {
                let s = self.any_name();
                self.t(&s);
                if !rest && (optional || self.chance(15)) {
                    self.t("?");
                    optional = true;
                }
                self.t(":");
                self.ty(cx, 0);
            } else {
                if !rest && (optional || self.chance(12)) {
                    // Behind anything but an operand the mark would belong to its last part.
                    self.type_primary(cx, 0);
                    self.t("?");
                    optional = true;
                } else {
                    self.ty(cx, 0);
                }
            }
            if i + 1 < n || self.chance(15) {
                self.t(",");
            }
        }
        self.t("]");
    }
    fn mapped(&mut self, cx: Cx) {
        self.t("{");
        match self.below(6) {
            0 => self.t("readonly"),
            1 => {
                let s = *self.r.pick(&["+", "-"]);
                self.t(s);
                self.t("readonly");
            }
            _ => {}
        }
        self.t("[");
        self.type_bind(cx);
        self.t("in");
        self.ty(cx, 0);
        if self.chance(25) {
            self.t("as");
            self.ty(cx, 0);
        }
        self.t("]");
        match self.below(6) {
            0 => self.t("?"),
            1 => {
                let s = *self.r.pick(&["+", "-"]);
                self.t(s);
                self.t("?");
            }
            _ => {}
        }
        if self.chance(85) {
            self.t(":");
            self.ty(cx, 0);
        }
        if self.chance(30) {
            self.t(";");
        }
        self.t("}");
    }
    fn members(&mut self, cx: Cx) {
        self.t("{");
        self.deep += 1;
        let n = self.few();
        for i in 0..n {
            let mut word = false;
            match self.below(12) {
                0 => {
                    if self.chance(20) {
                        self.t("new");
                    }
                    if self.chance(25) {
                        self.type_params(cx, 0);
                    }
                    self.params(Cx { amb: true, ..cx }, false);
                    if self.chance(80) {
                        self.t(":");
                        self.return_type(cx);
                    }
                }
                1 => {
                    if self.chance(25) {
                        self.t("readonly");
                    }
                    self.t("[");
                    self.bind(cx);
                    self.t(":");
                    self.index_type(cx);
                    self.t("]");
                    self.t(":");
                    self.ty(cx, 0);
                }
                2..=4 => {
                    self.member_key(cx);
                    if self.chance(20) {
                        self.t("?");
                    }
                    if self.chance(20) {
                        self.type_params(cx, 0);
                    }
                    self.params(Cx { amb: true, ..cx }, false);
                    if self.chance(80) {
                        self.t(":");
                        self.return_type(cx);
                    }
                }
                5 => {
                    let get = self.chance(50);
                    self.t(if get { "get" } else { "set" });
                    self.member_key(cx);
                    self.t("(");
                    if !get {
                        self.bind(cx);
                        self.t(":");
                        self.ty(cx, 0);
                    }
                    self.t(")");
                    if get && self.chance(70) {
                        self.t(":");
                        self.ty(cx, 0);
                    }
                }
                _ => {
                    if self.chance(20) {
                        self.t("readonly");
                    }
                    self.member_key(cx);
                    let marked = self.chance(25);
                    if marked {
                        self.t("?");
                    }
                    if self.chance(85) {
                        self.t(":");
                        self.ty(cx, 0);
                    } else {
                        word = !marked;
                    }
                }
            }
            if i + 1 < n || self.chance(60) {
                if word && self.chance(80) || self.chance(self.semis) {
                    let s = *self.r.pick(&[";", ";", ","]);
                    self.t(s);
                } else {
                    self.asi = true;
                }
            }
        }
        self.deep -= 1;
        // A member may end without anything in front of the brace.
        self.asi = false;
        self.t("}");
    }
    fn index_type(&mut self, cx: Cx) {
        if self.chance(5) {
            return self.ty(cx, 0);
        }
        let s = *self.r.pick(&["string", "number", "symbol", "`a${"]);
        self.t(s);
        if s == "`a${" {
            self.ty(cx, 0);
            self.t("}`");
        }
    }
    fn member_key(&mut self, cx: Cx) {
        match self.below(10) {
            0 => self.number(),
            1 => self.string(),
            2 => {
                self.t("[");
                let s = *self.r.pick(IDENTS);
                self.t(s);
                let n = self.below(2);
                for _ in 0..n {
                    self.t(".");
                    let n = self.any_name();
                    self.t(&n);
                }
                self.t("]");
            }
            _ => {
                let n = self.any_name();
                self.t(&n);
            }
        }
        let _ = cx;
    }
}
