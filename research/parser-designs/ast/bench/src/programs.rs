//! Small programs instead of files: a list of cases, and damaged pieces of real files by the million.
use crate::check::{Verdict, verdicts};
use crate::input::File;
use ast_common::Design;
use oxc_allocator::Allocator;
use oxc_lexer::Tokens;
use oxc_span::SourceType;
use std::collections::BTreeMap;

/// js, jsx, ts, tsx, dts; a trailing `m` or `s` for module or script.
pub fn language(s: &str) -> Option<SourceType> {
    let (s, module) = match s.as_bytes().last()? {
        b'm' => (&s[..s.len() - 1], Some(true)),
        b's' if s.len() > 2 && !matches!(s, "js" | "ts" | "dts") => (&s[..s.len() - 1], Some(false)),
        _ => (s, None),
    };
    let ts = matches!(s, "ts" | "tsx" | "dts");
    if !ts && !matches!(s, "js" | "jsx") {
        return None;
    }
    let module = module.unwrap_or(ts);
    let t = match (ts, s == "dts", module) {
        (_, true, _) => SourceType::d_ts(),
        (true, ..) => SourceType::ts(),
        (_, _, true) => SourceType::mjs(),
        _ => SourceType::cjs(),
    };
    Some(t.with_jsx(matches!(s, "tsx" | "jsx")).with_module(module))
}

/// Whether `d` can be asked about this kind of program.
fn takes(designs: &[Box<dyn Design>], t: SourceType) -> bool {
    designs.iter().any(|d| d.takes(t))
}

/// Lines `<language> <ok|no|fb|?> <text with \n>`. True if something is not as it should be.
pub fn cases(path: &str, designs: &mut [Box<dyn Design>], show: usize) -> bool {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| crate::stop(&format!("{path}: {e}")));
    let mut wrong: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut n = 0;
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut parts = line.splitn(3, ' ');
        let (Some(lang), Some(expected), Some(program)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let Some(t) = language(lang) else { crate::stop(line) };
        if !takes(designs, t) {
            continue;
        }
        n += 1;
        let f = File::program(program.replace("\\n", "\n"), t);
        let all = verdicts(&f, designs, &mut Default::default());
        for (d, v) in designs.iter().zip(all) {
            let bad = match &v {
                Verdict::Same | Verdict::NotAsked => expected == "no",
                Verdict::Different(_) => true,
                // Where oxc_parser and the list do not agree, the list counts.
                Verdict::Laxer(_) => expected == "no",
                Verdict::Stricter(_) => matches!(expected, "ok" | "fb"),
                Verdict::BothRefuse => expected == "ok" || expected == "fb",
            };
            if bad && !matches!(v, Verdict::NotAsked) {
                wrong.entry(d.name().to_string()).or_default().push(format!("{lang} {expected} {program}\n      {v:?}"));
            }
        }
    }
    println!("{n} cases");
    for d in designs.iter() {
        let list = wrong.get(d.name()).map_or(&[][..], |v| &v[..]);
        println!("  {}: {} not as they should be", d.name(), list.len());
        for l in list.iter().take(show) {
            println!("    {l}");
        }
    }
    !wrong.is_empty()
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as usize * n >> 32
    }
}

const WORDS: &[&str] = &[
    "(", ")", "[", "]", "{", "}", "<", ">", ",", ";", ":", "?", "?.", ".", "...", "=>", "=", "+", "-", "++", "--", "!", "**", "??", "||", "&&", "|", "&", "+=", "??=",
    "*", "/", "%", "==", "@", "#a", "a", "b", "1", "'a'", "`a`", "`${", "}`", "\n", "/a/", "async", "await", "yield", "let", "const", "var", "of", "in", "instanceof",
    "function", "class", "extends", "static", "get", "set", "new", "typeof", "void", "delete", "this", "super", "null", "return", "throw", "if", "else", "for", "while",
    "do", "switch", "case", "default", "try", "catch", "finally", "break", "continue", "import", "export", "from", "as", "with", "debugger", "using", "accessor",
];
const TYPES: &[&str] = &[
    "type", "interface", "enum", "namespace", "declare", "abstract", "readonly", "keyof", "infer", "is", "asserts", "satisfies", "implements", "public", "private",
    "override", "unique", "any", "string", "object", "out", "module", "global", "undefined", "never",
];

/// Pieces of the files with some of their tokens damaged, for so many seconds. What is found is shortened first.
pub fn fuzz(files: &[File], designs: &mut [Box<dyn Design>], seconds: u64, seed: u64, show: usize) -> bool {
    let start = std::time::Instant::now();
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut tokens = Tokens::new();
    let mut found: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    let mut arenas: [Allocator; 2] = Default::default();
    let (mut n, mut valid) = (0usize, 0usize);
    while start.elapsed().as_secs() < seconds {
        let f = &files[random.below(files.len())];
        f.lex(&mut tokens);
        let count = tokens.token_count();
        if count < 2 {
            continue;
        }
        let pieces: Vec<&str> = {
            // Each token with what stands in front of it.
            let mut end = 0;
            tokens.spans()[..count]
                .iter()
                .map(|s| {
                    let piece = &f.text()[end as usize..s.end as usize];
                    end = s.end;
                    piece
                })
                .collect()
        };
        for _ in 0..200.min(count) {
            let most = if random.below(4) == 0 { 120 } else { 30 };
            let len = 2 + random.below(most);
            // Mostly from the start of a line on
            let mut from = random.below(count);
            for _ in 0..40 {
                if from == 0 || pieces[from].contains('\n') {
                    break;
                }
                from -= 1;
            }
            // .. and up to the end of one, where all brackets are closed again: most of these are programs.
            let mut to = (from + len).min(count);
            let mut depth = 0i32;
            for i in from..(from + 4 * len).min(count) {
                use oxc_lexer::TokenKind::*;
                match tokens.kinds()[i] {
                    LParen | LBracket | LBrace | TemplateHead => depth += 1,
                    RParen | RBracket | RBrace | TemplateTail => depth -= 1,
                    _ => {}
                }
                if depth < 0 {
                    break;
                }
                if depth == 0 && pieces.get(i + 1).is_none_or(|p| p.contains('\n')) {
                    to = i + 1;
                    if to >= from + len / 2 {
                        break;
                    }
                }
            }
            let mut program: Vec<&str> = pieces[from..to].to_vec();
            for _ in 0..random.below(4) {
                if program.is_empty() {
                    break;
                }
                let i = random.below(program.len());
                match random.below(6) {
                    0 => drop(program.remove(i)),
                    1 => {
                        let j = random.below(program.len());
                        program.swap(i, j);
                    }
                    2 => program.insert(i, pieces[random.below(count)]),
                    3 => program[i] = pieces[random.below(count)],
                    x => {
                        let words = if f.source_type.is_typescript() && random.below(3) == 0 { TYPES } else { WORDS };
                        let w = words[random.below(words.len())];
                        if x == 4 { program.insert(i, w) } else { program[i] = w }
                    }
                }
            }
            n += 1;
            for (at, key) in judge(&program, f.source_type, designs, &mut arenas, &mut valid) {
                let name = designs[at].name().to_string();
                let entry = found.entry((name, key.clone())).or_insert((0, String::new()));
                entry.0 += 1;
                if entry.0 == 1 {
                    let short = shorten(program.clone(), |p| judge(p, f.source_type, designs, &mut arenas, &mut 0).contains(&(at, key.clone())));
                    entry.1 = join(&short);
                }
            }
        }
    }
    println!("{n} pieces, {valid} of them valid");
    let mut list: Vec<_> = found.into_iter().collect();
    list.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    for ((name, key), (count, text)) in list.iter().take(show) {
        println!("  {name}: {count} times {key}\n      {text:?}");
    }
    list.iter().any(|((_, k), _)| !k.starts_with("accepts"))
}

fn join(program: &[&str]) -> String {
    let mut s = String::new();
    for p in program {
        // Two words must not grow together.
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '#' | '\\'));
        if word(s.chars().last()) && word(p.chars().next()) {
            s.push(' ');
        }
        s.push_str(p);
    }
    s
}

/// What is wrong with which design. The kind of the difference is the first line of it without its numbers.
fn judge(program: &[&str], t: SourceType, designs: &mut [Box<dyn Design>], arenas: &mut [Allocator; 2], valid: &mut usize) -> Vec<(usize, String)> {
    let f = File::program(join(program), t);
    // After a crash the last program is in this file, as a line for `--cases`.
    thread_local!(static KEEP: Option<String> = std::env::var("KEEP").ok());
    KEEP.with(|k| {
        if let Some(path) = k {
            let language = if t.is_typescript_definition() { "dts" } else { ["js", "jsx", "ts", "tsx"][t.is_typescript() as usize * 2 + t.is_jsx() as usize] };
            let module = if t.is_typescript_definition() || t.is_typescript() == t.is_module() { "" } else { ["s", "m"][t.is_module() as usize] };
            let _ = std::fs::write(path, format!("{language}{module} ? {}\n", f.text().replace('\n', "\\n")));
        }
    });
    let mut out = Vec::new();
    for (at, v) in verdicts(&f, designs, arenas).into_iter().enumerate() {
        *valid += (at == 0 && matches!(v, Verdict::Same | Verdict::Different(_) | Verdict::Stricter(_))) as usize;
        let key = match v {
            Verdict::Same | Verdict::BothRefuse | Verdict::NotAsked => continue,
            Verdict::Different(d) => {
                let words: Vec<&str> = d.split_whitespace().filter(|w| w.chars().all(|c| c.is_alphabetic() || c == ':')).take(7).collect();
                format!("another tree: {}", words.join(" "))
            }
            Verdict::Stricter(_) => "refuses what oxc_parser accepts".into(),
            Verdict::Laxer(why) => format!("accepts what oxc_parser refuses: {}", why.split('`').step_by(2).collect::<Vec<_>>().join("..")),
        };
        out.push((at, key));
    }
    out
}

fn shorten<'t>(mut program: Vec<&'t str>, mut still: impl FnMut(&[&'t str]) -> bool) -> Vec<&'t str> {
    let mut size = program.len() / 2;
    while size > 0 {
        let mut i = 0;
        while i + size <= program.len() {
            let mut less = program.clone();
            less.drain(i..i + size);
            if still(&less) { program = less } else { i += size.div_ceil(2) }
        }
        size /= 2;
    }
    program
}
