//! `tokens <file>`: the tokens oxc_lexer makes of programs, and what oxc_parser, with its own lexer, says about them. A line of the file is
//! `<language> <program>` with `\n` for line breaks; `#` starts a comment. See ../lexer-bugs.txt
use generator::check::Lang;
use oxc_lexer::{LexOptions, Lexer, PAD, Tokens};
use oxc_span::SourceType;
fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).expect("a file")).unwrap();
    let mut lexer = Lexer::new();
    for line in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let (lang, program) = line.split_once(' ').unwrap();
        let l = Lang::from(lang).expect("a language");
        let program = program.replace("\\n", "\n");
        let mut bytes = program.clone().into_bytes();
        let len = bytes.len();
        bytes.resize(len + PAD, 0);
        let mut t = Tokens::new();
        lexer.lex(&bytes, len, LexOptions { source_type_module: l.module, ts: l.ts, jsx: l.jsx, ..Default::default() }, &mut t);
        let list = (0..t.token_count()).map(|i| {
            let s = t.spans()[i];
            format!("{:?}`{}`", t.kinds()[i], program.get(s.start as usize..s.end as usize).unwrap_or("?").replace('\n', "\\n"))
        });
        let st = SourceType::default().with_module(l.module).with_script(!l.module).with_typescript(l.ts).with_jsx(l.jsx);
        let a = oxc_allocator::Allocator::default();
        let r = oxc_parser::Parser::new(&a, &program, st).parse();
        let says = r.diagnostics.first().map_or("accepts it".to_string(), |e| format!("refuses it: {e}"));
        println!("{line}\n    oxc_parser {says}; oxc_lexer: {} errors\n    {}", t.diagnostics().len(), list.collect::<Vec<_>>().join(" "));
    }
}
