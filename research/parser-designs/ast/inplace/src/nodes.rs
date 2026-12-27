//! Shapes and numbers of the nodes that this builder writes. The compiler checks all of them.
//!
//! Every node starts with its span (8 bytes), its id (4) and small fields (4); then come children of 16 bytes (an enum with a pointer) or 8 bytes (a pointer).
//! An enum of the tree is a tag in the lowest byte and a pointer in the upper half. Most enums share the tags of `Expression`.
//!
//! Ids: `id(token, which)`. 0 is a name, a literal or the property of a member expression; 1 a member expression, a second node for the same name, or the
//! statement around an expression, by its first token; 2 what stands at an operator, bracket or keyword; 3 a wrapper without a token of its own: declarators
//! and parameters by their first token, the function of a method by its parenthesis.
use ast_common::kinds::*;
use oxc_ast::ast::*;
use oxc_syntax::operator::{AssignmentOperator, BinaryOperator, LogicalOperator, UnaryOperator, UpdateOperator};
use std::mem::{MaybeUninit, offset_of, size_of};

macro_rules! layout {
    ($($t:ident $size:literal { $($f:ident $at:literal),* $(,)? })+) => { $(const _: () = {
        assert!(size_of::<$t>() == $size && offset_of!($t, span) == 0 && offset_of!($t, node_id) == 8);
        $(assert!(offset_of!($t, $f) == $at);)*
    };)+ };
}
// `ast_common::raw` checks the frequent ones.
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
    ExportDeclaration 32 { declaration 16 }
    ExportDefaultDeclaration 32 { declaration 16 }
}

macro_rules! tags {
    ($($name:ident = $enum:ident :: $variant:ident $(= $enum2:ident :: $variant2:ident)*;)+) => { $(
        pub const $name: u8 = ast_common::tag!($enum::$variant);
        $(const _: () = assert!(ast_common::tag!($enum2::$variant2) == $name);)*
    )+ };
}
/// Tags of `Expression`, and of the enums that contain it.
pub mod expression {
    use oxc_ast::ast::*;
    tags! {
        NAME = Expression::Identifier = Argument::Identifier = ArrayExpressionElement::Identifier = PropertyKey::Identifier = ArrowFunctionBody::Identifier
            = ForStatementInit::Identifier = ExportDefaultDeclarationKind::Identifier;
        BOOLEAN = Expression::BooleanLiteral;
        NUMBER = Expression::NumericLiteral;
        BIGINT = Expression::BigIntLiteral;
        STRING = Expression::StringLiteral;
        TEMPLATE = Expression::TemplateLiteral;
        ARRAY = Expression::ArrayExpression;
        ARROW = Expression::ArrowFunctionExpression;
        ASSIGNMENT = Expression::AssignmentExpression;
        AWAIT = Expression::AwaitExpression;
        BINARY = Expression::BinaryExpression;
        CALL = Expression::CallExpression;
        CHAIN = Expression::ChainExpression;
        CLASS = Expression::ClassExpression;
        CONDITIONAL = Expression::ConditionalExpression;
        FUNCTION = Expression::FunctionExpression;
        IMPORT = Expression::ImportExpression;
        LOGICAL = Expression::LogicalExpression;
        NEW = Expression::NewExpression;
        OBJECT = Expression::ObjectExpression;
        PAREN = Expression::ParenthesizedExpression;
        SEQUENCE = Expression::SequenceExpression;
        TAGGED = Expression::TaggedTemplateExpression;
        UNARY = Expression::UnaryExpression;
        UPDATE = Expression::UpdateExpression;
        YIELD = Expression::YieldExpression;
        PRIVATE_IN = Expression::PrivateInExpression;
        IMPORT_META = Expression::ImportMeta;
        NEW_TARGET = Expression::NewTarget;
        COMPUTED = Expression::ComputedMemberExpression = AssignmentTarget::ComputedMemberExpression = ChainElement::ComputedMemberExpression
            = SimpleAssignmentTarget::ComputedMemberExpression = AssignmentTargetMaybeDefault::ComputedMemberExpression
            = ArrayAssignmentTargetElement::ComputedMemberExpression = ForStatementLeft::ComputedMemberExpression;
        STATIC = Expression::StaticMemberExpression = AssignmentTarget::StaticMemberExpression = ChainElement::StaticMemberExpression
            = SimpleAssignmentTarget::StaticMemberExpression = AssignmentTargetMaybeDefault::StaticMemberExpression
            = ArrayAssignmentTargetElement::StaticMemberExpression = ForStatementLeft::StaticMemberExpression;
        PRIVATE = Expression::PrivateFieldExpression = AssignmentTarget::PrivateFieldExpression = ChainElement::PrivateFieldExpression
            = SimpleAssignmentTarget::PrivateFieldExpression = AssignmentTargetMaybeDefault::PrivateFieldExpression
            = ArrayAssignmentTargetElement::PrivateFieldExpression = ForStatementLeft::PrivateFieldExpression;
        // Only in lists
        SPREAD = Argument::SpreadElement = ArrayExpressionElement::SpreadElement;
        ELISION = ArrayExpressionElement::Elision = ArrayPatternElement::Elision = ArrayAssignmentTargetElement::Elision;
        // Only behind `=>`
        BODY = ArrowFunctionBody::FunctionBody;
        // Only in a chain
        CHAIN_CALL = ChainElement::CallExpression;
        // Only in the head of a `for`
        INIT_VARIABLES = ForStatementInit::VariableDeclaration;
        // Only behind `export default`
        DEFAULT_FUNCTION = ExportDefaultDeclarationKind::FunctionDeclaration;
        DEFAULT_CLASS = ExportDefaultDeclarationKind::ClassDeclaration;
    }
}
/// What stands on the left of `=`, or is declared.
pub mod target {
    use oxc_ast::ast::*;
    tags! {
        NAME = AssignmentTarget::AssignmentTargetIdentifier = SimpleAssignmentTarget::AssignmentTargetIdentifier
            = AssignmentTargetMaybeDefault::AssignmentTargetIdentifier = ArrayAssignmentTargetElement::AssignmentTargetIdentifier
            = ForStatementLeft::AssignmentTargetIdentifier;
        ARRAY = AssignmentTarget::ArrayAssignmentTarget = AssignmentTargetMaybeDefault::ArrayAssignmentTarget
            = ArrayAssignmentTargetElement::ArrayAssignmentTarget = ForStatementLeft::ArrayAssignmentTarget;
        OBJECT = AssignmentTarget::ObjectAssignmentTarget = AssignmentTargetMaybeDefault::ObjectAssignmentTarget
            = ArrayAssignmentTargetElement::ObjectAssignmentTarget = ForStatementLeft::ObjectAssignmentTarget;
        WITH_DEFAULT = AssignmentTargetMaybeDefault::AssignmentTargetWithDefault = ArrayAssignmentTargetElement::AssignmentTargetWithDefault;
        VARIABLES = ForStatementLeft::VariableDeclaration;
        SHORT = AssignmentTargetProperty::AssignmentTargetPropertyIdentifier;
        PROPERTY = AssignmentTargetProperty::AssignmentTargetPropertyProperty;
        BOUND_NAME = BindingPattern::BindingIdentifier = ArrayPatternElement::BindingIdentifier;
        BOUND_ARRAY = BindingPattern::ArrayPattern = ArrayPatternElement::ArrayPattern;
        BOUND_OBJECT = BindingPattern::ObjectPattern = ArrayPatternElement::ObjectPattern;
        BOUND_WITH_DEFAULT = BindingPattern::AssignmentPattern = ArrayPatternElement::AssignmentPattern;
    }
}
/// Properties of objects, members of classes, and their keys.
pub mod member {
    use oxc_ast::ast::*;
    tags! {
        PROPERTY = ObjectPropertyKind::ObjectProperty;
        METHOD = ObjectPropertyKind::MethodProperty;
        SPREAD = ObjectPropertyKind::SpreadProperty;
        KEY_NAME = PropertyKey::StaticIdentifier;
        KEY_STRING = PropertyKey::StaticStringLiteral;
        KEY_NUMBER = PropertyKey::StaticNumericLiteral;
        KEY_BIGINT = PropertyKey::StaticBigIntLiteral;
        KEY_PRIVATE = PropertyKey::PrivateIdentifier;
        CLASS_BLOCK = ClassElement::StaticBlock;
        CLASS_METHOD = ClassElement::MethodDefinition;
        CLASS_PROPERTY = ClassElement::PropertyDefinition;
    }
}
/// Tags of `Statement` and `Declaration`.
pub mod statement {
    use oxc_ast::ast::*;
    tags! {
        BLOCK = Statement::BlockStatement;
        BREAK = Statement::BreakStatement;
        CONTINUE = Statement::ContinueStatement;
        DEBUGGER = Statement::DebuggerStatement;
        DO_WHILE = Statement::DoWhileStatement;
        EMPTY = Statement::EmptyStatement;
        EXPRESSION = Statement::ExpressionStatement;
        FOR_IN = Statement::ForInStatement;
        FOR_OF = Statement::ForOfStatement;
        FOR = Statement::ForStatement;
        IF = Statement::IfStatement;
        LABELED = Statement::LabeledStatement;
        RETURN = Statement::ReturnStatement;
        SWITCH = Statement::SwitchStatement;
        THROW = Statement::ThrowStatement;
        TRY = Statement::TryStatement;
        WHILE = Statement::WhileStatement;
        WITH = Statement::WithStatement;
        VARIABLES = Statement::VariableDeclaration = Declaration::VariableDeclaration;
        FUNCTION = Statement::FunctionDeclaration = Declaration::FunctionDeclaration;
        CLASS = Statement::ClassDeclaration = Declaration::ClassDeclaration;
        EXPORT = Statement::ExportDeclaration;
        EXPORT_DEFAULT = Statement::ExportDefaultDeclaration;
    }
}
pub use ast_common::raw::{NONE_EXPRESSION, NONE_STATEMENT};
// `None` of the enums around `Expression` is the same number.
const _: () = {
    let x: Option<ForStatementInit<'static>> = None;
    // SAFETY: the first byte is the number of the variant, or one that none has.
    assert!(unsafe { *(&raw const x).cast::<u8>() } == NONE_EXPRESSION);
};

/// The variant of the node for an operator and, above it, the number of the operator: for one between two operands.
pub static OPERATORS: [u16; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($tag:ident $of:ident: $($k:ident $op:ident)+) => { $(t[$k as usize] = expression::$tag as u16 | ($of::$op as u16) << 8;)+ }; }
    all!(BINARY BinaryOperator: EqEq Equality BangEq Inequality EqEqEq StrictEquality BangEqEq StrictInequality Lt LessThan Le LessEqualThan Gt GreaterThan
        Ge GreaterEqualThan Plus Addition Minus Subtraction Star Multiplication Slash Division Percent Remainder StarStar Exponential LShift ShiftLeft
        RShift ShiftRight URShift ShiftRightZeroFill Pipe BitwiseOR Caret BitwiseXOR Amp BitwiseAnd KwIn In KwInstanceof Instanceof);
    all!(LOGICAL LogicalOperator: PipePipe Or AmpAmp And Nullish Coalesce);
    all!(ASSIGNMENT AssignmentOperator: Eq Assign PlusEq Addition MinusEq Subtraction StarEq Multiplication SlashEq Division PercentEq Remainder
        StarStarEq Exponential LShiftEq ShiftLeft RShiftEq ShiftRight URShiftEq ShiftRightZeroFill PipeEq BitwiseOR CaretEq BitwiseXOR AmpEq BitwiseAnd
        PipePipeEq LogicalOr AmpAmpEq LogicalAnd NullishEq LogicalNullish);
    t
};
/// The small fields of the node for an operator in front of its operand. `++` and `--` have a second one that says so; it is not there behind the operand.
pub static PREFIXES: [u16; 256] = {
    let mut t = [0; 256];
    macro_rules! all { ($($k:ident $op:ident)+) => { $(t[$k as usize] = UnaryOperator::$op as u16;)+ }; }
    all!(Bang LogicalNot Tilde BitwiseNot Plus UnaryPlus Minus UnaryNegation KwTypeof Typeof KwVoid Void KwDelete Delete);
    t[PlusPlus as usize] = UpdateOperator::Increment as u16 | 1 << 8;
    t[MinusMinus as usize] = UpdateOperator::Decrement as u16 | 1 << 8;
    t
};
/// As the left side of an assignment, by the tag as an expression. The rest is what can be one, or stays as it is: patterns have got their numbers already.
pub static TARGETS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = i as u8;
        i += 1;
    }
    t[expression::NAME as usize] = target::NAME;
    t
};
const _: () = assert!(target::ARRAY != expression::NAME && target::OBJECT != expression::NAME && target::WITH_DEFAULT != expression::NAME);
/// As the key of a property, by the tag as an expression; 0 if it needs a node of its own.
pub static KEYS: [u8; 256] = {
    let mut t = [0; 256];
    t[expression::NAME as usize] = member::KEY_NAME;
    t[expression::STRING as usize] = member::KEY_STRING;
    t[expression::NUMBER as usize] = member::KEY_NUMBER;
    t[expression::BIGINT as usize] = member::KEY_BIGINT;
    t
};
/// `var`, `let`, `const`
pub fn variable_kind(k: u8) -> u32 {
    (match k {
        KwVar => VariableDeclarationKind::Var,
        KwLet => VariableDeclarationKind::Let,
        _ => VariableDeclarationKind::Const,
    }) as u32
}
/// No `public`, `private` or `protected`.
// SAFETY: one byte.
pub const NO_ACCESS: u8 = unsafe { std::mem::transmute::<Option<TSAccessibility>, u8>(None) };
/// The small fields of a parameter.
pub const PARAMETER: u32 = (NO_ACCESS as u32) << 8;
// SAFETY: one byte.
pub const NO_PHASE: u8 = unsafe { std::mem::transmute::<Option<ImportPhase>, u8>(None) };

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
