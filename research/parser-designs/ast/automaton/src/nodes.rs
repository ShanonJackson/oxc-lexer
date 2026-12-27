//! The numbers that the builder writes: variants of enums, operators, and where the fields of nodes lie. The compiler checks the latter.
use ast_common::kinds::*;
use ast_common::tag;
use oxc_allocator::Vec as AVec;
use oxc_ast::ast::*;
use std::mem::{offset_of, size_of, transmute};

macro_rules! layout {
    ($($t:ident $size:literal { $($f:ident $at:literal),* $(,)? })+) => { $(const _: () = {
        assert!(size_of::<$t>() == $size && offset_of!($t, span) == 0 && offset_of!($t, node_id) == 8);
        $(assert!(offset_of!($t, $f) == $at);)*
    };)+ };
}
layout! {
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
    ExportDeclaration 32 { declaration 16 }
    ExportDefaultDeclaration 32 { declaration 16 }
}
const _: () = assert!(size_of::<ClassHeritage>() == 24 && offset_of!(ClassHeritage, expression) == 0 && offset_of!(ClassHeritage, type_arguments) == 16);
const _: () = assert!(size_of::<Option<ClassHeritage>>() == 24 && size_of::<Option<CatchParameter>>() == 40 && size_of::<AVec<u64>>() == 24);
const _: () = assert!(size_of::<Option<BindingIdentifier>>() == 32 && size_of::<Option<LabelIdentifier>>() == 32);
const _: () = assert!(size_of::<Option<Expression>>() == 16 && size_of::<Option<Statement>>() == 16);

// Expressions
pub const STRING: u8 = tag!(Expression::StringLiteral);
pub const TEMPLATE: u8 = tag!(Expression::TemplateLiteral);
pub const IDENTIFIER: u8 = tag!(Expression::Identifier);
pub const ARRAY_EXPRESSION: u8 = tag!(Expression::ArrayExpression);
pub const ARROW_FUNCTION: u8 = tag!(Expression::ArrowFunctionExpression);
pub const ASSIGNMENT: u8 = tag!(Expression::AssignmentExpression);
pub const AWAIT_EXPRESSION: u8 = tag!(Expression::AwaitExpression);
pub const BINARY: u8 = tag!(Expression::BinaryExpression);
pub const CALL_EXPRESSION: u8 = tag!(Expression::CallExpression);
pub const CHAIN: u8 = tag!(Expression::ChainExpression);
pub const CLASS_EXPRESSION: u8 = tag!(Expression::ClassExpression);
pub const CONDITIONAL: u8 = tag!(Expression::ConditionalExpression);
pub const FUNCTION_EXPRESSION: u8 = tag!(Expression::FunctionExpression);
pub const IMPORT_EXPRESSION: u8 = tag!(Expression::ImportExpression);
pub const LOGICAL: u8 = tag!(Expression::LogicalExpression);
pub const NEW_EXPRESSION: u8 = tag!(Expression::NewExpression);
pub const OBJECT_EXPRESSION: u8 = tag!(Expression::ObjectExpression);
pub const PARENTHESIZED: u8 = tag!(Expression::ParenthesizedExpression);
pub const SEQUENCE_EXPRESSION: u8 = tag!(Expression::SequenceExpression);
pub const TAGGED_TEMPLATE: u8 = tag!(Expression::TaggedTemplateExpression);
pub const UNARY_EXPRESSION: u8 = tag!(Expression::UnaryExpression);
pub const UPDATE: u8 = tag!(Expression::UpdateExpression);
pub const YIELD_EXPRESSION: u8 = tag!(Expression::YieldExpression);
pub const PRIVATE_IN: u8 = tag!(Expression::PrivateInExpression);
pub const IMPORT_META: u8 = tag!(Expression::ImportMeta);
pub const NEW_TARGET: u8 = tag!(Expression::NewTarget);
pub const COMPUTED_MEMBER: u8 = tag!(Expression::ComputedMemberExpression);
pub const STATIC_MEMBER: u8 = tag!(Expression::StaticMemberExpression);
pub const PRIVATE_MEMBER: u8 = tag!(Expression::PrivateFieldExpression);
/// The same in arguments and in arrays.
pub const SPREAD_ELEMENT: u8 = tag!(Argument::SpreadElement);
pub const CHAIN_CALL: u8 = tag!(ChainElement::CallExpression);
pub const ARROW_BODY: u8 = tag!(ArrowFunctionBody::FunctionBody);
/// In arrays and both kinds of array patterns.
pub const NO_ELEMENT: u8 = tag!(ArrayExpressionElement::Elision);
const _: () = assert!(tag!(ArrayExpressionElement::SpreadElement) == SPREAD_ELEMENT);
const _: () = assert!(tag!(ArrayPatternElement::Elision) == NO_ELEMENT && tag!(ArrayAssignmentTargetElement::Elision) == NO_ELEMENT);

// Properties and their keys
pub const PROPERTY: u8 = tag!(ObjectPropertyKind::ObjectProperty);
pub const PROPERTY_METHOD: u8 = tag!(ObjectPropertyKind::MethodProperty);
pub const PROPERTY_SPREAD: u8 = tag!(ObjectPropertyKind::SpreadProperty);
pub const NAME_KEY: u8 = tag!(PropertyKey::StaticIdentifier);
pub const PRIVATE_KEY: u8 = tag!(PropertyKey::PrivateIdentifier);
/// What a leaf is as a key. The others are words that are names here, for which the leaf pass has made something else or nothing.
pub static KEYS: [u8; 256] = {
    let mut t = [0; 256];
    t[IDENTIFIER as usize] = NAME_KEY;
    t[STRING as usize] = tag!(PropertyKey::StaticStringLiteral);
    t[tag!(Expression::NumericLiteral) as usize] = tag!(PropertyKey::StaticNumericLiteral);
    t[tag!(Expression::BigIntLiteral) as usize] = tag!(PropertyKey::StaticBigIntLiteral);
    t
};
/// No variant: the node is a property or a member of a class that has its computed key already.
pub const COMPUTED_KEY: u8 = 0x80;

// Patterns
pub const OBJECT_PATTERN: u8 = tag!(BindingPattern::ObjectPattern);
pub const ARRAY_PATTERN: u8 = tag!(BindingPattern::ArrayPattern);
pub const DEFAULT_PATTERN: u8 = tag!(BindingPattern::AssignmentPattern);
pub const ARRAY_TARGET: u8 = tag!(AssignmentTarget::ArrayAssignmentTarget);
pub const OBJECT_TARGET: u8 = tag!(AssignmentTarget::ObjectAssignmentTarget);
pub const DEFAULT_TARGET: u8 = tag!(AssignmentTargetMaybeDefault::AssignmentTargetWithDefault);
pub const TARGET_SHORT: u8 = tag!(AssignmentTargetProperty::AssignmentTargetPropertyIdentifier);
pub const TARGET_PROPERTY: u8 = tag!(AssignmentTargetProperty::AssignmentTargetPropertyProperty);
/// Names are the variant 0 of patterns and targets, and what is a target in an expression keeps its number.
const _: () = assert!(tag!(BindingPattern::BindingIdentifier) == 0 && tag!(AssignmentTarget::AssignmentTargetIdentifier) == 0);
const _: () = assert!(tag!(SimpleAssignmentTarget::AssignmentTargetIdentifier) == 0);
const _: () = assert!(tag!(AssignmentTargetMaybeDefault::ArrayAssignmentTarget) == ARRAY_TARGET);
const _: () = assert!(tag!(AssignmentTarget::ComputedMemberExpression) == COMPUTED_MEMBER && tag!(ChainElement::ComputedMemberExpression) == COMPUTED_MEMBER);
const _: () = assert!(tag!(SimpleAssignmentTarget::ComputedMemberExpression) == COMPUTED_MEMBER);

// Statements
pub const BLOCK_STATEMENT: u8 = tag!(Statement::BlockStatement);
pub const BREAK_STATEMENT: u8 = tag!(Statement::BreakStatement);
pub const CONTINUE_STATEMENT: u8 = tag!(Statement::ContinueStatement);
pub const DEBUGGER_STATEMENT: u8 = tag!(Statement::DebuggerStatement);
pub const DO_WHILE_STATEMENT: u8 = tag!(Statement::DoWhileStatement);
pub const EMPTY_STATEMENT: u8 = tag!(Statement::EmptyStatement);
pub const EXPRESSION_STATEMENT: u8 = tag!(Statement::ExpressionStatement);
pub const FOR_IN_STATEMENT: u8 = tag!(Statement::ForInStatement);
pub const FOR_OF_STATEMENT: u8 = tag!(Statement::ForOfStatement);
pub const FOR_STATEMENT: u8 = tag!(Statement::ForStatement);
pub const IF_STATEMENT: u8 = tag!(Statement::IfStatement);
pub const LABELED_STATEMENT: u8 = tag!(Statement::LabeledStatement);
pub const RETURN_STATEMENT: u8 = tag!(Statement::ReturnStatement);
pub const SWITCH_STATEMENT: u8 = tag!(Statement::SwitchStatement);
pub const THROW_STATEMENT: u8 = tag!(Statement::ThrowStatement);
pub const TRY_STATEMENT: u8 = tag!(Statement::TryStatement);
pub const WHILE_STATEMENT: u8 = tag!(Statement::WhileStatement);
pub const WITH_STATEMENT: u8 = tag!(Statement::WithStatement);
pub const VARIABLE_DECLARATION: u8 = tag!(Statement::VariableDeclaration);
pub const FUNCTION_DECLARATION: u8 = tag!(Statement::FunctionDeclaration);
pub const CLASS_DECLARATION: u8 = tag!(Statement::ClassDeclaration);
const _: () = assert!(tag!(Declaration::VariableDeclaration) == VARIABLE_DECLARATION && tag!(Declaration::FunctionDeclaration) == FUNCTION_DECLARATION);
const _: () = assert!(tag!(Declaration::ClassDeclaration) == CLASS_DECLARATION);
pub const FOR_INIT_DECLARATION: u8 = tag!(ForStatementInit::VariableDeclaration);
pub const FOR_LEFT_DECLARATION: u8 = tag!(ForStatementLeft::VariableDeclaration);
pub const NO_FOR_INIT: u8 = {
    let x: Option<ForStatementInit<'static>> = None;
    // SAFETY: the first byte of these enums is the number of the variant, and `None` is one that no variant has.
    unsafe { *(&raw const x).cast::<u8>() }
};
pub const EXPORT_STATEMENT: u8 = tag!(Statement::ExportDeclaration);
pub const EXPORT_DEFAULT_STATEMENT: u8 = tag!(Statement::ExportDefaultDeclaration);
pub const DEFAULT_FUNCTION: u8 = tag!(ExportDefaultDeclarationKind::FunctionDeclaration);
pub const DEFAULT_CLASS: u8 = tag!(ExportDefaultDeclarationKind::ClassDeclaration);

// Members of classes
pub const MEMBER_BLOCK: u8 = tag!(ClassElement::StaticBlock);
pub const MEMBER_METHOD: u8 = tag!(ClassElement::MethodDefinition);
pub const MEMBER_PROPERTY: u8 = tag!(ClassElement::PropertyDefinition);

/// The numbers of variants without fields.
pub const FORMAL: u32 = FormalParameterKind::FormalParameter as u32;
pub const UNIQUE: u32 = FormalParameterKind::UniqueFormalParameters as u32;
pub const ARROW_FORMAL: u32 = FormalParameterKind::ArrowFormalParameters as u32;
pub const IS_DECLARATION: u64 = FunctionType::FunctionDeclaration as u64;
pub const IS_EXPRESSION: u64 = FunctionType::FunctionExpression as u64;
const _: () = assert!(ClassType::ClassDeclaration as u64 == IS_DECLARATION && ClassType::ClassExpression as u64 == IS_EXPRESSION);
const _: () = assert!(MethodDefinitionType::MethodDefinition as u32 == 0 && PropertyDefinitionType::PropertyDefinition as u32 == 0);
// SAFETY: enums of one byte with a niche.
pub const NO_ACCESS: u8 = unsafe { transmute::<Option<TSAccessibility>, u8>(None) };
pub const NO_PHASE: u8 = unsafe { transmute::<Option<ImportPhase>, u8>(None) };
/// The small fields of a parameter: it is not optional, has no accessibility, is not readonly and overrides nothing.
pub const PLAIN_PARAMETER: u32 = (NO_ACCESS as u32) << 8;

/// `None` for the inline fields of functions, classes, jumps and `catch`.
#[repr(C)]
pub struct Blank {
    pub name: [u64; 4],
    pub label: [u64; 4],
    pub catch: [u64; 5],
    /// The last word is not a part of it.
    pub heritage: [u64; 4],
}
impl Default for Blank {
    fn default() -> Self {
        let mut x = Self { name: [0; 4], label: [0; 4], catch: [0; 5], heritage: [0; 4] };
        // SAFETY: the sizes are asserted above. What a `None` leaves undefined stays zero.
        unsafe {
            (&raw mut x.name).cast::<Option<BindingIdentifier>>().write(None);
            (&raw mut x.label).cast::<Option<LabelIdentifier>>().write(None);
            (&raw mut x.catch).cast::<Option<CatchParameter>>().write(None);
            (&raw mut x.heritage).cast::<Option<ClassHeritage>>().write(None);
        }
        x
    }
}

/// `**` and `in`, which need a closer look.
pub const RARE: u32 = 0x80;
/// By kind: how tightly an infix operator holds, as the automaton counts, the variant of its node and its own number.
pub static INFIX: [u32; 256] = {
    let mut t = [0; 256];
    macro_rules! level { ($level:literal $tag:ident $of:ident: $($kind:ident $op:ident),+) => {
        $(t[$kind as usize] = $level | ($tag as u32) << 8 | ($of::$op as u32) << 16;)+
    }; }
    level!(4 LOGICAL LogicalOperator: PipePipe Or, Nullish Coalesce);
    level!(5 LOGICAL LogicalOperator: AmpAmp And);
    level!(6 BINARY BinaryOperator: Pipe BitwiseOR);
    level!(7 BINARY BinaryOperator: Caret BitwiseXOR);
    level!(8 BINARY BinaryOperator: Amp BitwiseAnd);
    level!(9 BINARY BinaryOperator: EqEq Equality, BangEq Inequality, EqEqEq StrictEquality, BangEqEq StrictInequality);
    level!(10 BINARY BinaryOperator: Lt LessThan, Le LessEqualThan, Gt GreaterThan, Ge GreaterEqualThan, KwIn In, KwInstanceof Instanceof);
    level!(11 BINARY BinaryOperator: LShift ShiftLeft, RShift ShiftRight, URShift ShiftRightZeroFill);
    level!(12 BINARY BinaryOperator: Plus Addition, Minus Subtraction);
    level!(13 BINARY BinaryOperator: Star Multiplication, Slash Division, Percent Remainder);
    level!(14 BINARY BinaryOperator: StarStar Exponential);
    t[KwIn as usize] |= RARE;
    t[StarStar as usize] |= RARE;
    t
};
/// By kind: the numbers of all other operators.
pub static OPERATOR: [u8; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($of:ident: $($kind:ident $op:ident),+) => { $(t[$kind as usize] = $of::$op as u8;)+ }; }
    all!(UnaryOperator: Plus UnaryPlus, Minus UnaryNegation, Bang LogicalNot, Tilde BitwiseNot, KwTypeof Typeof, KwVoid Void, KwDelete Delete);
    all!(UpdateOperator: PlusPlus Increment, MinusMinus Decrement);
    all!(AssignmentOperator: Eq Assign, PlusEq Addition, MinusEq Subtraction, StarEq Multiplication, SlashEq Division, PercentEq Remainder,
        StarStarEq Exponential, LShiftEq ShiftLeft, RShiftEq ShiftRight, URShiftEq ShiftRightZeroFill, PipeEq BitwiseOR, CaretEq BitwiseXOR, AmpEq BitwiseAnd,
        PipePipeEq LogicalOr, AmpAmpEq LogicalAnd, NullishEq LogicalNullish);
    t
};
