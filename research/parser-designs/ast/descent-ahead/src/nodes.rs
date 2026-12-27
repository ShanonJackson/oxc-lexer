//! The shapes of the nodes, as far as `ast_common::raw` does not know them, and what the parser knows about variants.
//!
//! The rules write nodes as bytes: the first 16 bytes hold the span, the id and the small fields, then come children of 16 bytes (an enum with a pointer) or
//! 8 bytes (a pointer). Every number that a rule writes to is checked by the compiler in this file or in `raw`. Rare nodes are made with the typed
//! constructors of `oxc_ast`.
//!
//! # Ids
//!
//! Every token has four ids, `id(token, 0..4)`. Which one belongs to which node follows from two rules: a node takes an id of a token that belongs to no other
//! node of its kind (the operator, the bracket, the keyword), and
//! * 0 is for names and literals,
//! * 1 for member expressions at the name behind the dot, for types and type names that are one token, and for the second node of a name (`{ a }`),
//! * 2 for what stands at an operator, bracket or keyword,
//! * 3 for what is around another node without a token of its own: statements of an expression, declarators, parameters, members of classes.
use crate::parser::Parser;
use ast_common::raw::Val;
use ast_common::tag;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use std::mem::{MaybeUninit, offset_of, size_of};

macro_rules! layout {
    ($($t:ident $size:literal { $($f:ident $at:literal),* $(,)? })+) => { $(const _: () = {
        assert!(size_of::<$t>() == $size && offset_of!($t, span) == 0 && offset_of!($t, node_id) == 8);
        $(assert!(offset_of!($t, $f) == $at);)*
    };)+ };
}
layout! {
    Super 16 {}
    Elision 16 {}
    EmptyStatement 16 {}
    DebuggerStatement 16 {}
    ImportMeta 16 {}
    NewTarget 16 {}
    PrivateInExpression 64 { left 16, right 48 }
    TaggedTemplateExpression 104 { tag 16, type_arguments 32, quasi 40 }
    ImportExpression 48 { phase 12, source 16, options 32 }
    ArrayAssignmentTarget 48 { elements 16, rest 40 }
    ObjectAssignmentTarget 48 { properties 16, rest 40 }
    AssignmentTargetRest 32 { target 16 }
    AssignmentTargetWithDefault 48 { binding 16, init 32 }
    AssignmentTargetPropertyIdentifier 64 { binding 16, init 48 }
    AssignmentTargetPropertyProperty 48 { name 16, binding 32 }
    ArrayPattern 48 { elements 16, rest 40 }
    ObjectPattern 48 { properties 16, rest 40 }
    BindingRestElement 32 { argument 16 }
    AssignmentPattern 48 { left 16, right 32 }
    BindingProperty 48 { shorthand 12, key 16, value 32 }
    Directive 80 { expression 16, directive 64 }
    StaticBlock 40 { scope_id 12, body 16 }
    DoWhileStatement 48 { body 16, test 32 }
    WhileStatement 48 { test 16, body 32 }
    ForStatement 80 { scope_id 12, init 16, test 32, update 48, body 64 }
    ForInStatement 64 { scope_id 12, left 16, right 32, body 48 }
    ForOfStatement 72 { scope_id 12, left 16, right 32, body 48, r#await 64 }
    BreakStatement 48 { label 16 }
    ContinueStatement 48 { label 16 }
    WithStatement 48 { scope_id 12, object 16, body 32 }
    SwitchStatement 56 { scope_id 12, discriminant 16, cases 32 }
    SwitchCase 56 { test 16, consequent 32 }
    LabeledStatement 64 { label 16, body 48 }
    TryStatement 40 { block 16, handler 24, finalizer 32 }
    CatchClause 64 { scope_id 12, param 16, body 56 }
    CatchParameter 40 { pattern 16, type_annotation 32 }
    Function 96 { scope_id 12, id 16, type_parameters 48, this_param 56, params 64, return_type 72, body 80, r#type 88, generator 89, r#async 90, declare 91,
        pure 92, pife 93 }
    FormalParameterRest 80 { decorators 16, rest 40, type_annotation 72 }
    ArrowFunctionExpression 64 { scope_id 12, type_parameters 16, params 24, return_type 32, body 40, r#async 56, pure 57, pife 58 }
    Class 144 { scope_id 12, decorators 16, id 40, type_parameters 72, heritage 80, implements 104, body 128, r#type 136, r#abstract 137, declare 138 }
    ClassBody 40 { body 16 }
    MethodDefinition 72 { r#type 12, kind 13, r#static 14, r#override 15, decorators 16, key 40, value 56, optional 64, accessibility 65 }
    PropertyDefinition 88 { r#type 12, r#static 13, declare 14, r#override 15, decorators 16, key 40, type_annotation 56, value 64, optional 80, definite 81,
        readonly 82, accessibility 83 }
    AccessorProperty 88 { r#type 12, r#static 13, r#override 14, definite 15, decorators 16, key 40, type_annotation 56, value 64, accessibility 80 }
    Decorator 32 { expression 16 }
    ImportSpecifier 104 { import_kind 12, imported 16, local 72 }
    ExportSpecifier 128 { export_kind 12, local 16, exported 72 }
    ExportDeclaration 32 { declaration 16 }
    ExportDefaultDeclaration 32 { declaration 16 }
    JSXElement 56 { opening_element 16, children 24, closing_element 48 }
    JSXOpeningElement 64 { name 16, type_arguments 32, attributes 40 }
    JSXClosingElement 32 { name 16 }
    JSXFragment 72 { opening_fragment 16, children 32, closing_fragment 56 }
    JSXOpeningFragment 16 {}
    JSXClosingFragment 16 {}
    JSXNamespacedName 80 { namespace 16, name 48 }
    JSXMemberExpression 64 { object 16, property 32 }
    JSXExpressionContainer 32 { expression 16 }
    JSXEmptyExpression 16 {}
    JSXSpreadAttribute 32 { argument 16 }
    JSXSpreadChild 32 { expression 16 }
    JSXAttribute 48 { name 16, value 32 }
    JSXIdentifier 32 { name 16 }
    JSXText 48 { value 16, raw 32 }
    TSTypeAnnotation 32 { type_annotation 16 }
    TSTypeReference 40 { type_name 16, type_arguments 32 }
    TSQualifiedName 64 { left 16, right 32 }
    TSTypeParameterInstantiation 40 { params 16 }
    TSTypeParameterDeclaration 40 { params 16 }
    TSTypeParameter 80 { r#in 12, out 13, r#const 14, name 16, constraint 48, default 64 }
    TSUnionType 40 { types 16 }
    TSIntersectionType 40 { types 16 }
    TSTupleType 40 { element_types 16 }
    TSTypeLiteral 40 { members 16 }
    TSInterfaceBody 40 { body 16 }
    TSArrayType 32 { element_type 16 }
    TSParenthesizedType 32 { type_annotation 16 }
    TSLiteralType 32 { literal 16 }
    TSOptionalType 32 { type_annotation 16 }
    TSRestType 32 { type_annotation 16 }
    JSDocNullableType 32 { postfix 12, type_annotation 16 }
    TSTypeOperator 32 { operator 12, type_annotation 16 }
    TSIndexedAccessType 48 { object_type 16, index_type 32 }
    TSConditionalType 80 { scope_id 12, check_type 16, extends_type 32, true_type 48, false_type 64 }
    TSFunctionType 48 { scope_id 12, type_parameters 16, this_param 24, params 32, return_type 40 }
    TSPropertySignature 40 { optional 12, readonly 13, key 16, type_annotation 32 }
    TSMethodSignature 72 { scope_id 12, key 16, type_parameters 32, this_param 40, params 48, return_type 56, optional 64, kind 65 }
    TSNonNullExpression 32 { expression 16 }
    TSAsExpression 48 { expression 16, type_annotation 32 }
    TSSatisfiesExpression 48 { expression 16, type_annotation 32 }
    TSTypeAssertion 48 { type_annotation 16, expression 32 }
    TSInstantiationExpression 40 { expression 16, type_arguments 32 }
    TSAnyKeyword 16 {}
    TSInferType 24 { type_parameter 16 }
    TSTypePredicate 40 { asserts 12, parameter_name 16, type_annotation 32 }
    TSNamedTupleMember 64 { optional 12, label 16, element_type 48 }
    TSTypeQuery 40 { expr_name 16, type_arguments 32 }
    TSImportType 96 { source 16, options 64, qualifier 72, type_arguments 88 }
    TSImportTypeQualifiedName 64 { left 16, right 32 }
    TSConstructorType 48 { scope_id 12, type_parameters 16, params 24, return_type 32, r#abstract 40 }
    TSTemplateLiteralType 64 { quasis 16, types 40 }
    TSIndexSignature 64 { readonly 12, r#static 13, parameter 16, type_annotation 56 }
    TSIndexSignatureName 40 { name 16, type_annotation 32 }
    TSThisParameter 32 { this_span 16, type_annotation 24 }
    TSCallSignatureDeclaration 48 { scope_id 12, type_parameters 16, this_param 24, params 32, return_type 40 }
    TSConstructSignatureDeclaration 40 { scope_id 12, type_parameters 16, params 24, return_type 32 }
    TSInterfaceDeclaration 96 { scope_id 12, id 16, type_parameters 48, extends 56, body 80, declare 88 }
    TSTypeAliasDeclaration 80 { scope_id 12, id 16, type_parameters 48, type_annotation 56, declare 72 }
    TSEnumDeclaration 88 { r#const 12, declare 13, id 16, body 48 }
    TSEnumBody 40 { scope_id 12, members 16 }
    TSEnumMember 48 { id 16, initializer 32 }
    TSInterfaceHeritage 40 { type_name 16, type_arguments 32 }
    TSClassImplements 40 { expression 16, type_arguments 32 }
}
/// `declare` in front of a declaration: where the flag lies that says so.
const _: () = assert!(
    offset_of!(VariableDeclaration, declare) == 13
        && offset_of!(TSTypeAliasDeclaration, declare) == 72
        && offset_of!(TSInterfaceDeclaration, declare) == 88
        && offset_of!(TSEnumDeclaration, declare) == 13
        && offset_of!(TSExternalModuleDeclaration, declare) == 80
        && offset_of!(TSNamespaceDeclaration, declare) == 65
        && offset_of!(TSGlobalDeclaration, declare) == 88
);

// Variants that the rules have to recognize.
pub const STRING: u8 = tag!(Expression::StringLiteral);
pub const TEMPLATE: u8 = tag!(Expression::TemplateLiteral);
pub const NAME: u8 = tag!(Expression::Identifier);
pub const ARRAY: u8 = tag!(Expression::ArrayExpression);
pub const OBJECT: u8 = tag!(Expression::ObjectExpression);
pub const ARROW: u8 = tag!(Expression::ArrowFunctionExpression);
pub const FUNCTION: u8 = tag!(Expression::FunctionExpression);
pub const ASSIGNMENT: u8 = tag!(Expression::AssignmentExpression);
pub const AWAITED: u8 = tag!(Expression::AwaitExpression);
pub const CALL: u8 = tag!(Expression::CallExpression);
pub const CHAIN: u8 = tag!(Expression::ChainExpression);
pub const LOGICAL: u8 = tag!(Expression::LogicalExpression);
pub const BINARY: u8 = tag!(Expression::BinaryExpression);
pub const PRIVATE_IN: u8 = tag!(Expression::PrivateInExpression);
pub const NEW: u8 = tag!(Expression::NewExpression);
pub const PAREN: u8 = tag!(Expression::ParenthesizedExpression);
pub const SEQUENCE_NODE: u8 = tag!(Expression::SequenceExpression);
pub const TAGGED: u8 = tag!(Expression::TaggedTemplateExpression);
pub const UNARY: u8 = tag!(Expression::UnaryExpression);
pub const UPDATE: u8 = tag!(Expression::UpdateExpression);
pub const YIELDED: u8 = tag!(Expression::YieldExpression);
pub const AS: u8 = tag!(Expression::TSAsExpression);
pub const SATISFIES: u8 = tag!(Expression::TSSatisfiesExpression);
pub const ASSERTION: u8 = tag!(Expression::TSTypeAssertion);
pub const NON_NULL: u8 = tag!(Expression::TSNonNullExpression);
pub const INSTANTIATION: u8 = tag!(Expression::TSInstantiationExpression);
pub const COMPUTED: u8 = tag!(Expression::ComputedMemberExpression);
pub const STATIC: u8 = tag!(Expression::StaticMemberExpression);
pub const PRIVATE: u8 = tag!(Expression::PrivateFieldExpression);
/// `...a` among the elements of an array, the arguments of a call.
pub const SPREAD: u8 = tag!(ArrayExpressionElement::SpreadElement);
pub const HOLE: u8 = tag!(ArrayExpressionElement::Elision);
/// A name as a target or a binding.
pub const BOUND: u8 = tag!(BindingPattern::BindingIdentifier);
pub const ARRAY_PATTERN: u8 = tag!(BindingPattern::ArrayPattern);
pub const OBJECT_PATTERN: u8 = tag!(BindingPattern::ObjectPattern);
pub const DEFAULT_PATTERN: u8 = tag!(BindingPattern::AssignmentPattern);
pub const ARRAY_TARGET: u8 = tag!(AssignmentTarget::ArrayAssignmentTarget);
pub const OBJECT_TARGET: u8 = tag!(AssignmentTarget::ObjectAssignmentTarget);
pub const DEFAULT_TARGET: u8 = tag!(AssignmentTargetMaybeDefault::AssignmentTargetWithDefault);
/// The name in front of a colon.
pub const KEY_NAME: u8 = tag!(PropertyKey::StaticIdentifier);
pub const KEY_PRIVATE: u8 = tag!(PropertyKey::PrivateIdentifier);
pub const KEY_STRING: u8 = tag!(PropertyKey::StaticStringLiteral);
pub const KEY_NUMBER: u8 = tag!(PropertyKey::StaticNumericLiteral);
pub const KEY_BIGINT: u8 = tag!(PropertyKey::StaticBigIntLiteral);
// Statements, which have the same numbers as declarations.
pub const EXPRESSION_STATEMENT: u8 = tag!(Statement::ExpressionStatement);
pub const VARIABLES: u8 = tag!(Statement::VariableDeclaration);
pub const FUNCTION_DECLARATION: u8 = tag!(Statement::FunctionDeclaration);
pub const CLASS_DECLARATION: u8 = tag!(Statement::ClassDeclaration);
pub const EXPORT_DECLARATION: u8 = tag!(Statement::ExportDeclaration);
pub const EXPORT_DEFAULT: u8 = tag!(Statement::ExportDefaultDeclaration);
pub const ALIAS: u8 = tag!(Statement::TSTypeAliasDeclaration);
pub const INTERFACE: u8 = tag!(Statement::TSInterfaceDeclaration);
pub const ENUM: u8 = tag!(Statement::TSEnumDeclaration);
pub const EXTERNAL_MODULE: u8 = tag!(Statement::TSExternalModuleDeclaration);
pub const NAMESPACE: u8 = tag!(Statement::TSNamespaceDeclaration);
pub const GLOBAL: u8 = tag!(Statement::TSGlobalDeclaration);
pub const IMPORT_EQUALS: u8 = tag!(Statement::TSImportEqualsDeclaration);

// The parser changes expressions into targets and bindings, and moves them between enums, by the number of the variant alone.
macro_rules! same {
    ($($a:ident :: $x:ident == $b:ident :: $y:ident)+) => { $(const _: () = assert!(tag!($a::$x) == tag!($b::$y));)+ };
}
same! {
    ArrayExpressionElement::SpreadElement == Argument::SpreadElement
    ArrayExpressionElement::Identifier == Expression::Identifier
    Argument::Identifier == Expression::Identifier
    PropertyKey::Identifier == Expression::Identifier
    ArrowFunctionBody::Identifier == Expression::Identifier
    ForStatementInit::Identifier == Expression::Identifier
    ArrayExpressionElement::Elision == ArrayAssignmentTargetElement::Elision
    ArrayExpressionElement::Elision == ArrayPatternElement::Elision
    AssignmentTarget::AssignmentTargetIdentifier == BindingPattern::BindingIdentifier
    AssignmentTarget::AssignmentTargetIdentifier == SimpleAssignmentTarget::AssignmentTargetIdentifier
    AssignmentTarget::AssignmentTargetIdentifier == AssignmentTargetMaybeDefault::AssignmentTargetIdentifier
    AssignmentTarget::AssignmentTargetIdentifier == ArrayAssignmentTargetElement::AssignmentTargetIdentifier
    AssignmentTarget::AssignmentTargetIdentifier == ForStatementLeft::AssignmentTargetIdentifier
    AssignmentTargetMaybeDefault::AssignmentTargetWithDefault == ArrayAssignmentTargetElement::AssignmentTargetWithDefault
    BindingPattern::ArrayPattern == ArrayPatternElement::ArrayPattern
    BindingPattern::BindingIdentifier == ArrayPatternElement::BindingIdentifier
    BindingPattern::AssignmentPattern == ArrayPatternElement::AssignmentPattern
    AssignmentTarget::ComputedMemberExpression == Expression::ComputedMemberExpression
    AssignmentTarget::StaticMemberExpression == Expression::StaticMemberExpression
    AssignmentTarget::PrivateFieldExpression == Expression::PrivateFieldExpression
    ChainElement::ComputedMemberExpression == Expression::ComputedMemberExpression
    ChainElement::StaticMemberExpression == Expression::StaticMemberExpression
    ChainElement::PrivateFieldExpression == Expression::PrivateFieldExpression
    Statement::FunctionDeclaration == Declaration::FunctionDeclaration
    Statement::VariableDeclaration == Declaration::VariableDeclaration
    Statement::ClassDeclaration == Declaration::ClassDeclaration
    Statement::TSGlobalDeclaration == Declaration::TSGlobalDeclaration
}

/// The number that says `None`.
macro_rules! none {
    ($enum:ident) => {{
        let x: Option<$enum<'static>> = None;
        // SAFETY: the first byte is the number of the variant, or one that none has.
        unsafe { *(&raw const x).cast::<u8>() }
    }};
}
pub const NONE_EXPRESSION: u8 = none!(Expression);
pub const NONE_STATEMENT: u8 = none!(Statement);
pub const NONE_INIT: u8 = none!(ForStatementInit);
pub const NONE_ATTRIBUTE: u8 = none!(JSXAttributeValue);
pub const NONE_TYPE: u8 = none!(TSType);
pub const NONE_QUALIFIER: u8 = none!(TSImportTypeQualifier);
const _: () = assert!(size_of::<Option<Expression>>() == 16 && size_of::<Option<Statement>>() == 16);
/// `None` for one of the modifiers `public`, `private` and `protected`.
// SAFETY: one byte.
pub const NO_ACCESS: u8 = unsafe { std::mem::transmute::<Option<TSAccessibility>, u8>(None) };

/// `None` of things that lie inside of their node and are no enums. Only their own code knows how it looks.
#[repr(align(32))]
pub struct Blank {
    pub name: [u64; 4],
    pub label: [u64; 4],
    pub catch: [u64; 5],
    pub heritage: [u64; 3],
}
/// The bytes of a value.
fn bytes<T, const N: usize>(x: T) -> [u64; N] {
    const { assert!(size_of::<T>() == 8 * N) };
    let mut y = MaybeUninit::<T>::zeroed();
    // SAFETY: all bytes that writing `x` leaves out are zeros.
    unsafe {
        (&raw const x).cast::<T>().copy_to_nonoverlapping(y.as_mut_ptr(), 1);
        std::mem::forget(x);
        y.as_ptr().cast::<[u64; N]>().read()
    }
}
impl Default for Blank {
    fn default() -> Self {
        Self {
            name: bytes(None::<BindingIdentifier>),
            label: bytes(None::<LabelIdentifier>),
            catch: bytes(None::<CatchParameter>),
            heritage: bytes(None::<ClassHeritage>),
        }
    }
}

/// The elements of a vector that lies at `vector`.
#[inline(always)]
pub unsafe fn items(vector: *const u8) -> (*mut u8, usize) {
    (*vector.cast::<*mut u8>(), *vector.add(8).cast::<u32>() as usize)
}
/// Copies `words` words.
#[inline(always)]
pub unsafe fn copy(from: *const u8, to: *mut u8, words: usize) {
    std::ptr::copy_nonoverlapping(from.cast::<u64>(), to.cast::<u64>(), words);
}

/// The first 16 bytes of a node whose end nobody knows yet.
#[inline(always)]
pub(crate) unsafe fn begin(node: *mut u8, start: u32, id: u32, small: u32) {
    *node.cast::<u64>() = start as u64;
    *node.cast::<u64>().add(1) = id as u64 | (small as u64) << 32;
}

impl<'a> Parser<'a, '_> {
    /// A node with one child: 32 bytes.
    #[inline(always)]
    pub(crate) unsafe fn one(&mut self, tag: u8, p: usize, q: usize, id: u32, small: u32, child: Val) -> Val {
        let node = self.node(32, p, q, id, small);
        child.write(node.add(16));
        Val::new(tag, node)
    }
    /// A node with two children: 48 bytes.
    #[inline(always)]
    pub(crate) unsafe fn two(&mut self, tag: u8, p: usize, q: usize, id: u32, small: u32, a: Val, b: Val) -> Val {
        let node = self.node(48, p, q, id, small);
        a.write(node.add(16));
        b.write(node.add(32));
        Val::new(tag, node)
    }
    /// A node that starts where `first` does and ends in front of token `q`.
    #[inline(always)]
    pub(crate) unsafe fn node_from(&mut self, size: usize, first: Val, q: usize, id: u32, small: u32) -> *mut u8 {
        let node = self.take(size);
        *node.cast::<u64>() = first.start() as u64 | (self.end(q - 1) as u64) << 32;
        *node.cast::<u64>().add(1) = id as u64 | (small as u64) << 32;
        node
    }
    /// The start of a node whose end nobody knows yet, up to the first child. `set_end` has to follow.
    #[inline(always)]
    pub(crate) unsafe fn open_node(&mut self, size: usize, start: u32, id: u32, small: u32) -> *mut u8 {
        let node = self.take(size);
        begin(node, start, id, small);
        node
    }
    /// `a` and something behind it that has no node of its own: 32 bytes.
    #[inline(always)]
    pub(crate) unsafe fn one_from(&mut self, tag: u8, a: Val, q: usize, id: u32, small: u32) -> Val {
        let node = self.node_from(32, a, q, id, small);
        a.write(node.add(16));
        Val::new(tag, node)
    }
    /// `a` and `b` with an operator between them: 48 bytes.
    #[inline(always)]
    pub(crate) unsafe fn two_from(&mut self, tag: u8, a: Val, q: usize, id: u32, small: u32, b: Val) -> Val {
        let node = self.node_from(48, a, q, id, small);
        a.write(node.add(16));
        b.write(node.add(32));
        Val::new(tag, node)
    }
    /// A node without children: 16 bytes.
    #[inline(always)]
    pub(crate) unsafe fn bare(&mut self, tag: u8, p: usize, q: usize, id: u32) -> Val {
        Val::new(tag, self.node(16, p, q, id, 0))
    }
    /// A node that a typed constructor has made.
    pub(crate) unsafe fn put<T>(&mut self, tag: u8, x: T) -> Val {
        let node = self.take(size_of::<T>());
        node.cast::<T>().write(x);
        Val::new(tag, node)
    }
    /// The builder that gives a node this id. An id lies in memory as its complement, and the nodes that are written as bytes have the plain number there.
    #[inline(always)]
    pub(crate) fn with(&self, id: u32) -> ast_common::build::WithId<'a> {
        ast_common::build::WithId { allocator: self.input.allocator, id: !id }
    }
    /// The elements on the stack from `base` on as a vector for a typed constructor.
    pub(crate) unsafe fn vec<T>(&mut self, base: *mut u64) -> AVec<'a, T> {
        const { assert!(size_of::<T>() == 16) };
        let mut v = MaybeUninit::<AVec<'a, T>>::uninit();
        self.list(base, v.as_mut_ptr().cast());
        v.assume_init()
    }
}
