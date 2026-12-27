//! The automaton for JavaScript, with a builder that writes every value where it belongs at once.
use ast_common::{Design, Input};
use oxc_ast::ast::Program;
use oxc_span::SourceType;

#[derive(Default)]
pub struct Inplace {}

impl Design for Inplace {
    fn name(&self) -> &'static str {
        "inplace"
    }
    fn about(&self) -> &'static str {
        "the automaton for JavaScript, every value written where it belongs at once"
    }
    fn takes(&self, source_type: SourceType) -> bool {
        source_type.is_javascript()
    }
    fn parse<'a>(&mut self, _: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        Err(0)
    }
}

/// The variants to compare, the best one first.
pub fn all() -> Vec<Box<dyn Design>> {
    vec![Box::new(Inplace::default())]
}
