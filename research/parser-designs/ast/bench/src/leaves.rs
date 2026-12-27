//! `common::leaves` on its own: as something to time, and against the nodes that `oxc_parser` makes.
use ast_common::leaves::{Leaves, most};
use ast_common::raw::Val;
use ast_common::{Design, Input, comments::comments, kinds, program::program, tag};
use oxc_allocator::{Allocator, Vec as AVec};
use oxc_ast::AstKind;
use oxc_ast::ast::*;
use oxc_ast_visit::Visit;
use oxc_lexer::Tokens;
use oxc_span::{ContentEq, GetSpan, SourceType, Span};

use crate::input::File;

/// The comments and the leaves alone, which every parser has in it, in one way or another.
#[derive(Default)]
pub struct Only {
    val: Vec<Val>,
    illegal: Vec<u32>,
}
impl Only {
    fn run(&mut self, input: &Input) {
        if self.val.len() < input.n + 130 {
            self.val = vec![Val(0); input.n + 130];
        }
        let block = input.allocator.alloc_layout(std::alloc::Layout::from_size_align(most(input), 64).unwrap());
        // SAFETY: there is room for all of them.
        unsafe {
            let mut l = Leaves::new(input, self.val.as_mut_ptr().add(2), block.as_ptr(), std::mem::take(&mut self.illegal));
            l.all(input);
            self.illegal = l.illegal;
        }
    }
}
impl Design for Only {
    fn name(&self) -> &'static str {
        "leaves"
    }
    fn about(&self) -> &'static str {
        "not a parser: only the nodes of names and literals"
    }
    fn takes(&self, _: SourceType) -> bool {
        true
    }
    fn parse<'a>(&mut self, input: &Input<'a, '_>) -> Result<Program<'a>, usize> {
        let mut marks = Default::default();
        let comments = comments(input, &mut marks);
        self.run(input);
        Ok(program(input, comments, AVec::new_in(&input.allocator), AVec::new_in(&input.allocator)))
    }
}

struct Compare<'a, 't> {
    input: &'t Input<'a, 't>,
    val: &'t [Val],
    seen: usize,
    wrong: Vec<String>,
}
impl Compare<'_, '_> {
    /// The leaf that ends where `span` ends.
    fn at(&self, span: Span) -> Option<Val> {
        let i = self.input.spans[..self.input.n].partition_point(|s| s.end < span.end);
        (self.input.spans[i].end == span.end).then(|| self.val[i + 2])
    }
    fn check(&mut self, span: Span, what: &str, same: impl Fn(Val) -> bool) {
        self.seen += 1;
        if !self.at(span).is_some_and(|v| !v.node().is_null() && same(v)) {
            self.wrong.push(format!("{what} {}..{} {:?}", span.start, span.end, &self.input.text[span.start as usize..span.end as usize]));
        }
    }
    fn name(&mut self, span: Span, name: oxc_str::Ident, what: &str) {
        // A reserved word that serves as the name of a property is left to the parser.
        let i = self.input.spans[..self.input.n].partition_point(|s| s.end < span.end);
        let k = self.input.kinds[i];
        let behind_dot = i > 0 && matches!(self.input.kinds[i - 1], kinds::Dot | kinds::OptionalChain);
        if (kinds::KwBreak..kinds::KwYield).contains(&k) && !behind_dot || k == kinds::JsxText {
            return;
        }
        let bits = |n: oxc_str::Ident| {
            // SAFETY: address, length and hash.
            let b = unsafe { std::mem::transmute::<oxc_str::Ident, [u64; 2]>(n) };
            (n.as_str().to_string(), b[1])
        };
        self.check(span, what, |v| {
            // SAFETY: the tag says what it is, and all kinds of names have the same layout.
            let id = unsafe {
                let member = behind_dot || v.tag() == tag!(Expression::StaticMemberExpression) || v.tag() == tag!(Expression::PrivateFieldExpression);
                &*v.node().add(32 * member as usize).cast::<IdentifierName>()
            };
            let whole = Span::new(self.input.spans[i].start, span.end);
            bits(id.name) == bits(name) && id.span == whole && (span == whole)
        });
    }
}
impl<'a> Visit<'a> for Compare<'_, '_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        let span = kind.span();
        macro_rules! literal { ($x:ident $variant:ident) => {
            // SAFETY: the tag says what it is.
            self.check(span, stringify!($variant), |v| v.tag() == tag!(Expression::$variant) && unsafe { &*v.node().cast::<$variant>() }.span == span && same(unsafe { &*v.node().cast::<$variant>() }, $x))
        }; }
        fn same<T: ContentEq>(a: &T, b: &T) -> bool {
            a.content_eq(b)
        }
        match kind {
            AstKind::IdentifierReference(x) => self.name(span, x.name, "reference"),
            AstKind::BindingIdentifier(x) => self.name(span, x.name, "binding"),
            AstKind::IdentifierName(x) => self.name(span, x.name, "name"),
            AstKind::LabelIdentifier(x) => self.name(span, x.name, "label"),
            AstKind::PrivateIdentifier(x) => self.name(span, x.name, "private name"),
            AstKind::NumericLiteral(x) => literal!(x NumericLiteral),
            AstKind::StringLiteral(x) if !self.input.jsx() => literal!(x StringLiteral),
            AstKind::BooleanLiteral(x) => literal!(x BooleanLiteral),
            AstKind::NullLiteral(x) => literal!(x NullLiteral),
            AstKind::ThisExpression(x) => literal!(x ThisExpression),
            AstKind::Super(x) => literal!(x Super),
            AstKind::BigIntLiteral(x) => literal!(x BigIntLiteral),
            AstKind::RegExpLiteral(x) => literal!(x RegExpLiteral),
            AstKind::TemplateLiteral(x) if x.expressions.is_empty() && x.quasis[0].value.cooked.is_some() => literal!(x TemplateLiteral),
            AstKind::StaticMemberExpression(x) if leaf(&x.object) => literal!(x StaticMemberExpression),
            AstKind::PrivateFieldExpression(x) if leaf(&x.object) => literal!(x PrivateFieldExpression),
            _ => {}
        }
    }
}
/// Whether the pass makes the whole of it.
fn leaf(x: &Expression) -> bool {
    match x {
        Expression::StaticMemberExpression(x) => leaf(&x.object),
        Expression::PrivateFieldExpression(x) => leaf(&x.object),
        Expression::TemplateLiteral(x) => x.expressions.is_empty(),
        Expression::Identifier(_) | Expression::ThisExpression(_) | Expression::Super(_) | Expression::NullLiteral(_) | Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_) | Expression::StringLiteral(_) | Expression::BigIntLiteral(_) | Expression::RegExpLiteral(_) => true,
        _ => false,
    }
}

/// How many leaves were compared, and which are wrong.
pub fn check(files: &[File], show: usize) -> bool {
    let (mut tokens, mut pad, mut seen, mut wrong) = (Tokens::new(), Vec::new(), 0, 0);
    let (mut mine, mut theirs) = (Allocator::default(), Allocator::default());
    let mut only = Only::default();
    for f in files {
        mine.reset();
        theirs.reset();
        let Ok(want) = ast_oracle::oxc(&theirs, f.text(), f.source_type) else { continue };
        f.lex(&mut tokens);
        // SAFETY: as in `once`.
        let input = unsafe { Input::new(f.text(), &mine, &tokens, f.source_type, &mut pad) };
        only.val.iter_mut().for_each(|v| *v = Val(0));
        only.run(&input);
        let mut c = Compare { input: &input, val: &only.val, seen: 0, wrong: vec![] };
        c.visit_program(&want);
        seen += c.seen;
        if !c.wrong.is_empty() {
            if wrong < show {
                println!("  {}: {} wrong, first {}", f.path, c.wrong.len(), c.wrong[0]);
            }
            wrong += 1;
        }
    }
    println!("  leaves: {seen} compared, wrong in {wrong} files");
    wrong > 0
}
