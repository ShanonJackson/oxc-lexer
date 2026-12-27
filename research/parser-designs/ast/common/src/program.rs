//! The `Program` around the statements.
use crate::Input;
use crate::build::WithId;
use crate::kinds::Hashbang;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use oxc_span::Span;
use oxc_str::Str;

/// Id 0 belongs to the program, `u32::MAX - 1` to the hashbang: no token has them.
pub fn program<'a>(input: &Input<'a, '_>, comments: AVec<'a, Comment>, directives: AVec<'a, Directive<'a>>, body: AVec<'a, Statement<'a>>) -> Program<'a> {
    let hashbang = (input.kinds[0] == Hashbang).then(|| {
        let span = input.spans[0];
        let with = WithId { allocator: input.allocator, id: u32::MAX - 1 };
        oxc_ast::ast::Hashbang::new(span, Str::from(&input.text[span.start as usize + 2..span.end as usize]), &with)
    });
    let with = WithId { allocator: input.allocator, id: 0 };
    Program::new(Span::new(0, input.text.len() as u32), input.source_type, input.text, comments, hashbang, directives, body, &with)
}
