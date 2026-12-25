//! `oxc <language> <file|->`: only oxc_parser, for texts on which it does not come back.
use attack::check::Lang;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lang = Lang::from(&a[1]).expect("a language");
    let text = if a[2] == "-" { std::io::read_to_string(std::io::stdin()).unwrap() } else { std::fs::read_to_string(&a[2]).unwrap() };
    let alloc = oxc_allocator::Allocator::default();
    let r = oxc_parser::Parser::new(&alloc, &text, lang.source_type()).parse();
    println!("{:?} {:?}", r.fatal_error, r.diagnostics.iter().next().map(|d| d.message.to_string()));
}
