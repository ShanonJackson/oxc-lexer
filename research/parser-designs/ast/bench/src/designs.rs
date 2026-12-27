//! All parsers that write `oxc_ast`.
use ast_common::Design;

/// `oxc_parser` itself, only to see that the checker finds nothing wrong with it. It is not timed.
#[derive(Default)]
pub struct Judge;
impl Design for Judge {
    fn name(&self) -> &'static str {
        "oxc_parser"
    }
    fn about(&self) -> &'static str {
        "the judge"
    }
    fn takes(&self, _: oxc_span::SourceType) -> bool {
        true
    }
    fn parse<'a>(&mut self, input: &ast_common::Input<'a, '_>) -> Result<oxc_ast::ast::Program<'a>, usize> {
        let mut program = ast_oracle::oxc(input.allocator, input.text, input.source_type).map_err(|_| 0usize)?;
        if std::env::var_os("COMMENTS").is_some() {
            // Whether the lexer's comments and `common::comments` give the same, apart from what only a parser knows.
            use oxc_ast::ast::CommentContent;
            let mut marks = Default::default();
            let mut mine = ast_common::comments::comments(input, &mut marks);
            for (a, b) in mine.iter_mut().zip(&program.comments) {
                match (a.content, b.content) {
                    (CommentContent::PureNotApplied, CommentContent::Pure) | (CommentContent::NoSideEffectsNotApplied, CommentContent::NoSideEffects) => a.content = b.content,
                    _ => {}
                }
            }
            program.comments = mine;
        }
        Ok(program)
    }
}

/// The automaton, and conventional recursive descent for the few programs that it refuses.
#[cfg(all(feature = "automaton", feature = "descent"))]
struct Both(Box<dyn Design>, Box<dyn Design>);
#[cfg(all(feature = "automaton", feature = "descent"))]
impl Design for Both {
    fn name(&self) -> &'static str {
        "automaton+descent"
    }
    fn about(&self) -> &'static str {
        "the automaton, and conventional recursive descent for what it refuses"
    }
    fn takes(&self, source_type: oxc_span::SourceType) -> bool {
        self.0.takes(source_type) && self.1.takes(source_type)
    }
    fn parse<'a>(&mut self, input: &ast_common::Input<'a, '_>) -> Result<oxc_ast::ast::Program<'a>, usize> {
        self.0.parse(input).or_else(|_| self.1.parse(input))
    }
}

/// The first one is what the others are compared with.
pub fn all() -> Vec<Box<dyn Design>> {
    #[allow(unused_mut)]
    let mut all: Vec<Box<dyn Design>> = vec![];
    #[cfg(feature = "descent")]
    all.extend(ast_descent::all());
    #[cfg(feature = "descent-ahead")]
    all.extend(ast_descent_ahead::all());
    #[cfg(feature = "threaded")]
    all.extend(ast_threaded::all());
    #[cfg(feature = "automaton")]
    all.extend(ast_automaton::all());
    #[cfg(all(feature = "automaton", feature = "descent"))]
    all.push(Box::new(Both(ast_automaton::all().swap_remove(0), ast_descent::all().swap_remove(0))));
    #[cfg(feature = "inplace")]
    all.extend(ast_inplace::all());
    all
}
