//! oxc's own AST, for comparison. The parser is never timed.
use crate::input::Input;
use oxc_allocator::Allocator;
use oxc_ast::ast::Program;
use oxc_ast::ast_kind::{AstKind, AstType};
use oxc_ast_visit::Visit;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::{GetSpan, SourceType};

pub fn source_type(module: bool) -> SourceType {
    if module { SourceType::mjs().with_jsx(false) } else { SourceType::script().with_jsx(false) }
}

/// Source text of an input.
pub fn text(input: &Input) -> Option<&str> {
    std::str::from_utf8(&input.bytes[..input.len]).ok()
}

/// oxc's AST, or what the parser had to say.
pub fn parse<'a>(alloc: &'a Allocator, src: &'a str, module: bool) -> Result<Program<'a>, String> {
    let options = ParseOptions { allow_return_outside_function: true, ..ParseOptions::default() };
    let r = Parser::new(alloc, src, source_type(module)).with_options(options).parse();
    if r.fatal_error || !r.diagnostics.is_empty() {
        return Err(r.diagnostics.into_iter().next().map_or("?".into(), |d| d.to_string()));
    }
    Ok(r.program)
}

/// The lab guesses from the text whether a file is a module and is wrong for a few; asks the parser.
pub fn fix_module(input: &mut Input) {
    let other = |module: bool| {
        let alloc = Allocator::default();
        text(input).is_some_and(|s| parse(&alloc, s, module).is_ok())
    };
    if !other(input.module) && other(!input.module) {
        input.module = !input.module;
    }
}

/// A node with its parent: start, end, type of both.
pub type Rec = (u32, u32, u8, u32, u32, u8);

#[derive(Default)]
pub struct Collect {
    pub nodes: Vec<Rec>,
    stack: Vec<(u32, u32, u8)>,
}
impl<'a> Visit<'a> for Collect {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let s = kind.span();
        let me = (s.start, s.end, kind.ty() as u8);
        let p = self.stack.last().copied().unwrap_or((0, 0, 255));
        self.nodes.push((me.0, me.1, me.2, p.0, p.1, p.2));
        self.stack.push(me);
    }
    fn leave_node(&mut self, _: AstKind<'a>) {
        self.stack.pop();
    }
}

pub fn type_name(t: u8) -> String {
    if t == 255 {
        return "-".into();
    }
    assert!(t < 200);
    // SAFETY: only numbers that came from an `AstType` get here.
    format!("{:?}", unsafe { std::mem::transmute::<u8, AstType>(t) })
}
