//! Conventional recursive descent, a function for every rule.
use ast_common::{Design, Input};
use oxc_ast::ast::Program;
use oxc_span::SourceType;

#[derive(Default)]
pub struct Descent {}

impl Design for Descent {
    fn name(&self) -> &'static str {
        "descent"
    }
    fn about(&self) -> &'static str {
        "conventional recursive descent, a function for every rule"
    }
    fn takes(&self, _: SourceType) -> bool {
        true
    }
    fn parse<'a>(&mut self, _: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        Err(0)
    }
}
