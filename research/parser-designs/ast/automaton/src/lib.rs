//! The automaton for JavaScript.
use ast_common::{Design, Input};
use oxc_ast::ast::Program;
use oxc_span::SourceType;

#[derive(Default)]
pub struct Automaton {}

impl Design for Automaton {
    fn name(&self) -> &'static str {
        "automaton"
    }
    fn about(&self) -> &'static str {
        "the automaton for JavaScript"
    }
    fn takes(&self, source_type: SourceType) -> bool {
        source_type.is_javascript()
    }
    fn parse<'a>(&mut self, _: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        Err(0)
    }
}
