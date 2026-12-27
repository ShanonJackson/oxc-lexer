//! Recursive descent in steps that jump to each other.
use ast_common::{Design, Input};
use oxc_ast::ast::Program;
use oxc_span::SourceType;

#[derive(Default)]
pub struct Threaded {}

impl Design for Threaded {
    fn name(&self) -> &'static str {
        "threaded"
    }
    fn about(&self) -> &'static str {
        "recursive descent in steps that jump to each other"
    }
    fn takes(&self, _: SourceType) -> bool {
        true
    }
    fn parse<'a>(&mut self, _: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        Err(0)
    }
}
