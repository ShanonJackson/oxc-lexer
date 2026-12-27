//! Small programs instead of files: a list of cases, programs made from the grammar, and damaged pieces of real files by the million.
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

/// Pieces of the files with some of their tokens damaged, for so many seconds. What is found is shortened first, but not if the pieces are `long`.
pub fn fuzz(files: &[File], designs: &mut [Box<dyn Design>], seconds: u64, seed: u64, long: bool, show: usize) -> bool {
    let start = std::time::Instant::now();
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut tokens = Tokens::new();
    let mut found = Found { whole: long, ..Default::default() };
    let mut arenas: [Allocator; 2] = Default::default();
    let (mut n, mut valid) = (0usize, 0usize);
    while start.elapsed().as_secs() < seconds {
        let f = &files[random.below(files.len())];
        f.lex(&mut tokens);
        let count = tokens.token_count();
        if count < 2 {
            continue;
        }
        let pieces = pieces(f, &tokens);
        for _ in 0..(if long { 20 } else { 200 }).min(count) {
            // Making what was found short can take a while
            if start.elapsed().as_secs() >= seconds {
                break;
            }
            let most = if long { 3000 } else if random.below(4) == 0 { 120 } else { 30 };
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
            found.look(&program, f.source_type, designs, &mut arenas, &mut valid);
        }
    }
    println!("{n} pieces, {valid} of them valid");
    found.print(show)
}

/// What `generator/src/bin/gram.rs` writes with DUMP=1: programs behind lines `--- <language> <number>`. A crash is one of the findings here.
pub fn generated(path: &str, designs: &mut [Box<dyn Design>], long: bool, show: usize) -> bool {
    let bytes = std::fs::read(path).unwrap_or_else(|e| crate::stop(&format!("{path}: {e}")));
    let mut programs: Vec<(SourceType, String)> = Vec::new();
    for line in String::from_utf8_lossy(&bytes).split_inclusive('\n') {
        let mut words = line.strip_prefix("--- ").into_iter().flat_map(|l| l.trim_end().split(' '));
        if let (Some(t), Some(number), None) = (words.next().and_then(language), words.next(), words.next())
            && number.bytes().all(|b| b.is_ascii_digit())
        {
            programs.push((t, String::new()));
        } else if let Some((_, text)) = programs.last_mut() {
            text.push_str(line);
        }
    }
    programs.retain(|(t, _)| takes(designs, *t));
    let mut tokens = Tokens::new();
    let mut found = Found { whole: long, ..Default::default() };
    let mut arenas: [Allocator; 2] = Default::default();
    let mut valid = 0;
    for some in programs.chunks_mut(64) {
        let some: Vec<(SourceType, File)> = some
            .iter_mut()
            .map(|(t, text)| {
                // The line break in front of the next headline
                text.pop();
                (*t, File::program(std::mem::take(text), *t))
            })
            .collect();
        let mut look = |f: &File, t: SourceType, alone: bool, found: &mut Found, valid: &mut usize| {
            f.lex(&mut tokens);
            let all = pieces(f, &tokens);
            if alone && !survives(|| drop(judge(&all, t, designs, &mut arenas, &mut 0))) {
                let entry = found.list.entry(("one of them".into(), "crashes".into())).or_default();
                entry.0 += 1;
                let short = if found.whole { all } else { shorten(all, |p| !survives(|| drop(judge(p, t, designs, &mut arenas, &mut 0)))) };
                if entry.0 == 1 || short.len() < entry.1.len() {
                    entry.1 = join(&short);
                }
                return;
            }
            found.look(&all, t, designs, &mut arenas, valid);
        };
        let crash = !survives(|| some.iter().for_each(|(t, f)| look(f, *t, false, &mut Default::default(), &mut 0)));
        some.iter().for_each(|(t, f)| look(f, *t, crash, &mut found, &mut valid));
    }
    println!("{} programs, {valid} of them valid", programs.len());
    found.print(show)
}

/// Whether `work` comes to its end, tried in a copy of this process.
fn survives(work: impl FnOnce()) -> bool {
    unsafe extern "C" {
        fn fork() -> i32;
        fn alarm(seconds: u32) -> u32;
        fn waitpid(id: i32, status: *mut i32, options: i32) -> i32;
        fn _exit(code: i32) -> !;
    }
    // SAFETY: this process has one thread, so that its copy can do whatever it can.
    unsafe {
        let id = fork();
        if id == 0 {
            alarm(20);
            work();
            _exit(0);
        }
        let mut status = 0;
        waitpid(id, &mut status, 0) == id && status == 0
    }
}

/// Each token with what stands in front of it.
fn pieces<'t>(f: &'t File, tokens: &Tokens) -> Vec<&'t str> {
    let mut end = 0;
    let piece = |s: &oxc_span::Span| {
        let piece = &f.text()[end as usize..s.end as usize];
        end = s.end;
        piece
    };
    tokens.spans()[..tokens.token_count()].iter().map(piece).collect()
}

/// What went wrong, by design and kind: how often, and the first such program after it was shortened.
#[derive(Default)]
struct Found {
    list: BTreeMap<(String, String), (usize, String)>,
    /// Programs that would take minutes to shorten
    whole: bool,
}
impl Found {
    fn look(&mut self, program: &[&str], t: SourceType, designs: &mut [Box<dyn Design>], arenas: &mut [Allocator; 2], valid: &mut usize) {
        for (at, key) in judge(program, t, designs, arenas, valid) {
            let entry = self.list.entry((designs[at].name().to_string(), key.clone())).or_default();
            entry.0 += 1;
            if entry.0 == 1 {
                let mut program = program.to_vec();
                if !self.whole {
                    program = shorten(program, |p| judge(p, t, designs, arenas, &mut 0).contains(&(at, key.clone())));
                }
                entry.1 = join(&program);
            }
        }
    }
    /// True if a tree was wrong or a valid program refused. Wrong trees and crashes come first, and all of them.
    fn print(self, show: usize) -> bool {
        let kind = |key: &str| ["accepts", "refuses"].iter().position(|k| key.starts_with(k)).map_or(0, |i| 2 - i);
        let mut list: Vec<_> = self.list.into_iter().collect();
        list.sort_by_key(|((_, key), (count, _))| (kind(key), std::cmp::Reverse(*count)));
        let shown = list.iter().filter(|((_, key), _)| kind(key) == 0).count().max(show);
        for ((name, key), (count, text)) in list.iter().take(shown) {
            println!("  {name}: {count} times {key}\n      {text:?}");
        }
        if list.len() > shown {
            println!("  and {} more kinds, see --show", list.len() - shown);
        }
        list.iter().any(|((_, k), _)| !k.starts_with("accepts"))
    }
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
    // After a crash the last program is in this file, for `--programs`.
    thread_local!(static KEEP: Option<std::fs::File> = std::env::var("KEEP").ok().and_then(|path| std::fs::File::create(path).ok()));
    KEEP.with(|k| {
        if let Some(file) = k {
            let language = if t.is_typescript_definition() { "dts" } else { ["js", "jsx", "ts", "tsx"][t.is_typescript() as usize * 2 + t.is_jsx() as usize] };
            let module = if t.is_typescript_definition() || t.is_typescript() == t.is_module() { "" } else { ["s", "m"][t.is_module() as usize] };
            let text = format!("--- {language}{module} 0\n{}\n", f.text());
            let _ = std::os::unix::fs::FileExt::write_all_at(file, text.as_bytes(), 0);
            let _ = file.set_len(text.len() as u64);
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
            Verdict::Stricter(d) => format!("refuses what oxc_parser accepts, at {}", place(&d)),
            Verdict::Laxer(why) => format!("accepts what oxc_parser refuses: {}", why.split('`').step_by(2).collect::<Vec<_>>().join("..")),
        };
        out.push((at, key));
    }
    out
}

/// The first two tokens of the text where a design stopped, `refused at token 7, line 1: "= > b"`, with the same letter for all names.
fn place(refusal: &str) -> String {
    let text = refusal.split_once(": \"").map_or("", |(_, rest)| rest).replace("\\n", " ").replace('\\', "");
    let mut words = Vec::new();
    let mut rest = text.trim_start();
    while words.len() < 2 && !rest.is_empty() {
        let first = rest.chars().next().unwrap();
        let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
        let end = if is_word(first) { rest.find(|c| !is_word(c)).unwrap_or(rest.len()) } else { first.len_utf8() };
        let word = &rest[..end];
        words.push(match first {
            '0'..='9' => "0",
            '"' | '\'' | '`' => "''",
            _ if is_word(first) && !WORDS.contains(&word) && !TYPES.contains(&word) => "a",
            _ => word,
        });
        rest = rest[end..].trim_start();
    }
    if words.is_empty() { "the end".into() } else { words.join(" ") }
}

/// Less of the program, as long as it is `still` wrong.
fn shorten<'t>(mut program: Vec<&'t str>, mut still: impl FnMut(&[&'t str]) -> bool) -> Vec<&'t str> {
    loop {
        let before = program.clone();
        // Pieces of any length ..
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
        // .. what is in brackets, with them or without, and only the brackets, ..
        let mut i = 0;
        while i < program.len() {
            if let Some(end) = closer(&program, i) {
                for (from, to, inside) in [(i, end + 1, false), (i + 1, end, false), (i, end, true)] {
                    let mut less = program.clone();
                    if inside {
                        less.remove(to);
                        less.remove(from);
                    } else {
                        less.drain(from..to);
                    }
                    if less.len() < program.len() && still(&less) {
                        program = less;
                        break;
                    }
                }
            }
            i += 1;
        }
        // .. and simpler tokens.
        for i in 0..program.len() {
            let bare = program[i].trim_start();
            let is_name = bare.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$' || c == '\\');
            for simple in [if is_name { "a" } else { bare }, bare] {
                if simple != program[i] {
                    let mut other = program.clone();
                    other[i] = simple;
                    if still(&other) {
                        program = other;
                        break;
                    }
                }
            }
        }
        if program == before {
            return program;
        }
    }
}

/// The bracket that closes the one which piece `i` ends with.
fn closer(program: &[&str], i: usize) -> Option<usize> {
    let open = |p: &str| p.ends_with(['(', '[', '{']);
    let mut depth = 0;
    for (at, p) in program.iter().enumerate().skip(i) {
        if open(p) {
            depth += 1;
        } else if p.trim_start().starts_with([')', ']', '}']) {
            depth -= 1;
        }
        if depth <= 0 {
            return if at > i { Some(at) } else { None };
        }
    }
    None
}
