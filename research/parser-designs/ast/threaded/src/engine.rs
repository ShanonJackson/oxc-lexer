//! The engine: what the parser is in the middle of lies in nine registers, and every place in the grammar has a table that says what to do about the
//! next event, by its class. A step ends with a jump through that table (`become`, a guaranteed tail call), so no step asks where it is, and the
//! processor predicts each jump from the way that led to it.
//!
//! * Names and literals are finished when the first step runs (`ast_common::leaves`), chains like `a.b.c` included. A pass of its own has noted for every
//!   token what follows if it starts such an operand, and how far that is. So operands are never visited, only the tokens around them.
//! * The value of an operand lies in the lane `val` at its last token: for `f(a)` at the parenthesis. A step finds what stands in front of it at `p - 1`,
//!   whatever it was.
//! * A node gets its place when its first token that says so is reached, an operator or an opening bracket, and everything on its left is written at once. What it
//!   waits for is on the right: an entry on the stack with the address, the tag and the level of the node. Whatever ends the operand writes it there.
//! * Elements of a list wait on the same stack. Finished values have level 0, where all operators stop, so that no other mark is needed. The bracket
//!   that closes the list copies them into the arena.
//!
//! Types, patterns, JSX and what is rare are read by functions that the steps call. Declaration files consist of little else, see `ambient.rs`.
//!
//! The grammar and what is refused are those of the crate `threaded-ts`, which writes a flat tree.
use crate::lists::{LONG, Paren, parameter};
use crate::rare::{Member, TS_ASSERTION, TS_INSTANTIATION, What};
use crate::types::{AGAIN, CONST_ALLOWED};
use crate::simd::{V, and, b, eq, gt, ld, likely, lut, min, or, sel, sub, unlikely};
use ast_common::comments::Marks;
use ast_common::kinds::*;
use ast_common::leaves::{Leaves, STRETCH, Turn, most, most_of};
use ast_common::{Input, raw::Val};
use ast_common::raw::{NONE_EXPRESSION, NONE_STATEMENT};
use ast_common::tag;
use core::arch::x86_64::*;
use oxc_ast::ast::*;
use std::alloc::Layout;
use std::mem::{MaybeUninit, offset_of, transmute};

pub(crate) const IN: u32 = 1;
pub(crate) const YIELD_CTX: u32 = 2;
pub(crate) const AWAIT_CTX: u32 = 4;
/// Inside a function, where `return` may stand.
pub(crate) const RETURN_CTX: u32 = 8;
/// The top level of a module, the only place for `import` and `export`.
pub(crate) const OUTER: u32 = 16;
/// The body of `if`, a loop, `with` or a label: a statement, not a declaration.
pub(crate) const ALONE: u32 = 32;
/// Added to `ALONE` where a plain function may stand all the same: behind `if (..)`, `else` and a label.
pub(crate) const FN_OK: u32 = 64;
/// Set in every context, see `RESERVED`.
pub(crate) const ANY: u32 = 128;
/// In the middle of a conditional, where `(a): b => c` is an arrow function only if a `:` follows.
pub(crate) const TERN: u32 = 256;
/// Behind `declare`, where a pattern needs no value.
pub(crate) const AMBIENT: u32 = 512;
/// Where a `:` can follow an expression, so that `(a): b` need not be the start of an arrow function.
pub(crate) const MAYBE: u32 = 1024;
/// Outside of functions and namespaces, in a source that can be a script or a module.
pub(crate) const UNDECIDED: u32 = 1 << 16;

/// Token classes, less than 64 of them. What ends an expression comes first, `TPL` to `NAME` are complete operands.
pub(crate) mod c {
    macro_rules! consts { ($($n:ident = $v:expr),+ $(,)?) => { $(pub const $n: u8 = $v;)+ } }
    consts! {
        ERR = 0, COMMA = 1, RP = 2, SEMI = 3, COLON = 4, RC = 5, RB = 6, TT = 7, TM = 8, EOF = 9, CLAUSE = 10,
        LP = 11, EQ = 12, LB = 13, ADD = 14, ARROW = 15, QUES = 16, EQL = 17, ANDAND = 18, OROR = 19, DOT = 20, REL = 21, MUL = 22,
        LT = 23, GT = 24, BOR = 25, BAND = 26, NULLISH = 27, AS = 28, BANG = 29, ASOP = 30, QDOT = 31, TH = 32, INCDEC = 33, SHIFT = 34,
        POW = 35, XOR = 36,
        TPL = 37, ID = 38, LIT = 39, THIS = 40, NAME = 41,
        LC = 42, UNOP = 43, FN = 44, NEW = 45, SPREAD = 46, AWAIT = 47, ASYNC = 48, CLASS = 49, IMPORT = 50, JSX = 51, ODD = 52,
        VAR = 53, LET = 54, IF = 55, RETURN = 56, ELSE = 57, FOR = 58, WHILE = 59, EXPORT = 60, THROW = 61, JUMP = 62, RARE = 63,
        // `keyof`, `readonly`, `unique` and `infer`, which can be names as well
        TW = 64,
        SWITCH = 73, TRY = 116, DO = 121,
        // A parenthesis that is known to open the parameters of an arrow function, because it has been read as a group before
        KNOWN = 125,
        // An operand with a comment `/* @__PURE__ */` in front of it
        MARK = 126,
    }
}

const fn classes(ts: bool) -> [u8; 256] {
    let mut t = [c::ERR; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = c::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | IdentEscaped | KwOf | KwFrom | KwAs | KwStatic | KwUsing => ID,
        String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex | RegExp | KwNull | KwTrue | KwFalse => LIT,
        TemplateNoSub | TemplateNoSubCooked => TPL, TemplateHead | TemplateHeadCooked => TH, TemplateMiddle | TemplateMiddleCooked => TM,
        TemplateTail | TemplateTailCooked => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => NULLISH, PipePipe => OROR, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof | KwIn => REL,
        Eq => EQ, EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP,
        Plus | Minus => ADD, PlusPlus | MinusMinus => INCDEC, Star | Slash | Percent => MUL, StarStar => POW, Amp => BAND,
        AmpAmp => ANDAND, Pipe => BOR, Caret => XOR, LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwThis => THIS, KwNew => NEW, KwFunction => FN, KwClass => CLASS, KwAsync => ASYNC, KwAwait => AWAIT, KwImport => IMPORT,
        KwExport => EXPORT, KwVar | KwConst => VAR, KwLet => LET, KwIf => IF, KwElse => ELSE, KwFor => FOR, KwWhile | KwWith => WHILE,
        KwReturn => RETURN, KwThrow => THROW, KwBreak | KwContinue => JUMP, KwCase | KwDefault => CLAUSE,
        KwDebugger | KwEnum | KwCatch | KwFinally => RARE, KwSwitch => SWITCH, KwTry => TRY, KwDo => DO,
        KwSuper | KwYield | PrivateIdent | PrivateIdentEscaped | At => ODD, JsxLt => JSX,
    }
    if ts {
        let mut i = KwAbstract;
        while i <= KwUnknown {
            t[i as usize] = c::ID;
            i += 1;
        }
        // A regular expression is an operand but no type.
        m! { Lt => LT, Gt => GT, Bang => BANG, KwAs | KwSatisfies => AS, KwKeyof | KwReadonly | KwUnique | KwInfer => TW, RegExp => ODD, }
    }
    t
}
static CLASS: [[u8; 256]; 2] = [classes(false), classes(true)];

/// Kinds that can stand as an identifier reference or binding in some context.
const fn is_ident_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || matches!(k, KwLet | KwStatic | KwAsync | KwAwait | KwOf | KwFrom | KwAs | KwYield | KwUsing) || (k >= KwAbstract && k <= KwUnknown)
}
/// Kinds with a name: identifiers and every keyword.
const fn is_name_kind(k: u8) -> bool {
    k == Ident || k == IdentEscaped || (k >= KwBreak && k != Invalid)
}
pub(crate) const fn is_private(k: u8) -> bool {
    matches!(k, PrivateIdent | PrivateIdentEscaped)
}
pub(crate) const IDENT: u8 = 1;
pub(crate) const NAMED: u8 = 2;
/// Names, strings and numbers.
pub(crate) const KEYED: u8 = 4;
/// Names and private names, what can stand behind a dot.
pub(crate) const DOTTED: u8 = 8;
/// Names of properties whose leaf is what the property needs. That of `true` is a literal.
pub(crate) const LEAF_KEY: u8 = 16;
/// Names in every context.
pub(crate) const FREE: u8 = 64;
/// What can follow `declare`.
pub(crate) const DECLARED: u8 = 32;
pub(crate) static IS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let k = i as u8;
        if is_ident_kind(k) {
            t[i] |= IDENT;
            if !matches!(k, KwLet | KwAwait | KwYield) {
                t[i] |= FREE;
            }
        }
        if is_name_kind(k) {
            t[i] |= NAMED | KEYED | DOTTED;
            if !matches!(k, KwTrue | KwFalse | KwNull | KwThis | KwSuper) {
                t[i] |= LEAF_KEY;
            }
        }
        if matches!(k, String | StringCooked | Number | BigInt | Decimal | Float | Binary | Octal | Hex) {
            t[i] |= KEYED | LEAF_KEY;
        }
        if is_private(k) {
            t[i] |= DOTTED;
        }
        if matches!(k, KwConst | KwVar | KwLet | KwFunction | KwClass | KwEnum | KwAbstract | KwType | KwInterface | KwNamespace | KwModule | KwGlobal | KwAsync | KwImport) {
            t[i] |= DECLARED;
        }
        i += 1;
    }
    t
};
/// The contexts in which a kind cannot be a name: `yield` in generators, `await` in async code and at the top
/// of modules, anything that is no identifier in all of them.
static RESERVED: [u8; 256] = {
    let mut t = [ANY as u8; 256];
    let mut i = 0;
    while i < 256 {
        if is_ident_kind(i as u8) {
            t[i] = match i as u8 {
                KwYield => YIELD_CTX as u8,
                KwAwait => AWAIT_CTX as u8,
                _ => 0,
            };
        }
        i += 1;
    }
    t
};
/// Whether kind `k` can be a name in `ctx`.
#[inline(always)]
pub(crate) fn is_name(k: u8, ctx: u32) -> bool {
    RESERVED[k as usize] as u32 & ctx == 0
}

/// Set in a class of the `info` lane: the token is not a simple operand but this itself.
pub(crate) const SELF: u8 = 0x80;

// ---------------------------------------------------------------------------------------------- memory

/// Bytes between the start of the lanes' memory, where `Core` lies, and `info`.
pub(crate) const FRONT: usize = 512;
/// Bytes between `info` and `val`, so that one register serves both. This is the limit for the length of a program: 16 million tokens. Most of it is never touched.
pub(crate) const VALUES: usize = 1 << 25;

/// Everything that is not in a register. It lies in front of `info`, so that the same register leads to it. For `LEAVES` see names.rs.
#[repr(C)]
pub(crate) struct Core<const LEAVES: bool = true> {
    /// For the feature `checks`: the ends of what is reserved for nodes, for the stack and for the values in `lost`.
    #[cfg(feature = "checks")]
    pub ends: (*const u8, *const u64, *const u64),
    pub k: *const u8,
    /// The third word of every vector.
    pub arena: u64,
    pub spans: *const u64,
    pub src: *const u8,
    pub n: usize,
    /// `OWN_CTX` of the code at hand. The other bits belong to a place and follow from the table.
    pub ctx: u32,
    pub module: bool,
    pub found: u32,
    pub ts: bool,
    pub jsx: bool,
    pub dts: bool,
    /// There are comments `/* @__PURE__ */` or `/* @__NO_SIDE_EFFECTS__ */`.
    pub marked: bool,
    /// What the next arrow function has in front of its parameters and behind them. `inside` is the context of its body.
    pub arrow_start: u32,
    pub arrow_types: u64,
    pub arrow_returns: u64,
    pub arrow_async: bool,
    pub inside: u32,
    /// The declaration behind `export default`, which needs no name.
    pub nameless: usize,
    /// The first token of a member of an object with a key in brackets.
    pub first: usize,
    /// Type parameters that were read before there was a node for them, or type arguments.
    pub slot: u64,
    /// The parameter `this` of the parameters that were read last.
    pub this: u64,
    pub member: Member,
    /// How many `{ a = 1 }` no pattern has claimed yet, which they need to be legal, and the place of the last one read.
    pub covers: u32,
    pub cover: usize,
    /// The first token that was wrong, or `NO`.
    pub err: usize,
    /// What the engine has in registers, while one of the functions for rare things runs.
    pub bump: *mut u8,
    pub top: *mut u64,
    /// The last thing that a program consists of has ended here.
    pub end: *mut u64,
    /// The values of leaves that others have taken the place of, each with its token, in case that the same tokens are read once more.
    pub lost: *mut u64,
    pub base: *mut u8,
    pub marks: *mut Marks,
    pub comments: *mut Comment,
    pub comment_count: usize,
    /// There are templates with escapes that only a tag allows. Those that have one are noted.
    pub escapes: bool,
    pub tagged: *mut Vec<u32>,
    /// The comments `/* @__PURE__ */` and the like that something has been found for: from one up to another, and the kind.
    pub applied: *mut Vec<((u32, u32), CommentContent)>,
    /// Attempts that failed, in order: the token and what was tried there. `reached` is the last token that one of them has seen.
    pub vain: *mut Vec<(u32, u32)>,
    pub reached: usize,
    /// Functions may use the stack of the processor down to this address.
    pub floor: usize,
    /// `info` is there for the tokens in front of this one, `val` for `NEAR` more: a long program gets both in stretches, just before the engine needs them.
    /// `NO` when all of it is there.
    pub ready: usize,
    /// The tokens in front of this one have their leaves.
    pub made: usize,
    pub leaves: *mut Leaves,
    pub input: *const Input<'static, 'static>,
    /// The first of the marks that `info` does not have yet.
    pub next_mark: usize,
    /// The first token that the lanes still have, and how many they have room for.
    pub low: usize,
    pub room: usize,
    /// The tokens in front of this one have had leaves at some time.
    pub far: usize,
    /// Where each stretch has begun.
    pub turns: *mut Vec<Turned>,
    /// The parentheses that are known to open parameters, in order.
    pub known: *mut Vec<u32>,
    /// What `closing` has found out, in order.
    pub parens: *mut Vec<Paren>,
    /// So many tokens get their leaves at once.
    pub ahead: usize,
    /// A function without leaves has met something that only the steps can read.
    pub unusual: bool,
    /// The steps have refused something that such a function has left to them.
    pub refused: bool,
}
/// The start of a stretch: the token, the two values in front of it and what the leaf pass knew.
pub(crate) type Turned = (usize, [u64; 2], Turn);
const _: () = assert!(size_of::<Core>() <= FRONT - 64);
/// What of the context goes with the code and not with the place.
pub(crate) const OWN_CTX: u32 = YIELD_CTX | AWAIT_CTX | RETURN_CTX | ANY | AMBIENT | UNDECIDED;
/// The context for the parameters of an arrow function: `await` and `yield` mean there what they do around it.
pub(crate) const fn arrow_ctx(ctx: u32, is_async: bool) -> u32 {
    if is_async { AWAIT_CTX | ctx & (YIELD_CTX | AMBIENT) } else { ctx & (YIELD_CTX | AWAIT_CTX | UNDECIDED | AMBIENT) }
}
// On the stack a context lies between entries, where nothing may take it for an operator that waits.
const _: () = assert!((OWN_CTX >> 8) as u8 & 0xFF < LOW);

// What `Core::found` tells about a source that can be a script or a module: it is a module, or there is an `await` that can also be a name.
pub(crate) const MODULE: u32 = 1;
pub(crate) const AWAITS: u32 = 2;

// `None` of some fields, by the numbers that the compiler has chosen
/// SAFETY: these enums are one byte.
pub(crate) const NO_ACCESS: u64 = unsafe { transmute::<Option<TSAccessibility>, u8>(None) } as u64;
pub(crate) const NO_PHASE: u8 = unsafe { transmute::<Option<ImportPhase>, u8>(None) };
/// The number in the first word of the pattern of a `catch` without a parameter.
pub(crate) const NO_PARAM: u64 = {
    // SAFETY: a pattern has the number of its variant in the first byte.
    let x = unsafe { transmute::<Option<CatchParameter<'static>>, [MaybeUninit<u8>; size_of::<CatchParameter>()]>(None) };
    unsafe { x[offset_of!(CatchParameter, pattern)].assume_init() as u64 }
};
/// The same for `export *` without a name.
pub(crate) const NO_NAME: u64 = {
    // SAFETY: as above.
    let x = unsafe { transmute::<Option<ModuleExportName<'static>>, [MaybeUninit<u8>; size_of::<ModuleExportName>()]>(None) };
    unsafe { x[0].assume_init() as u64 }
};

pub(crate) const NO: usize = usize::MAX;

/// A node on the stack or in the lane `val`: the tag of the enum that its place has, one byte for the level, then the address.
#[inline(always)]
pub(crate) fn entry(node: *const u8, level: u8, tag: u8) -> u64 {
    (node as u64) << 16 | (level as u64) << 8 | tag as u64
}
#[inline(always)]
pub(crate) fn node(v: u64) -> *mut u8 {
    (v >> 16) as *mut u8
}
/// The first byte of the text of a node.
#[inline(always)]
pub(crate) unsafe fn start(v: u64) -> u32 {
    *node(v).cast::<u32>()
}
const LEVEL: u64 = 0xFF00;
#[inline(always)]
pub(crate) unsafe fn w8(node: *mut u8, at: usize, x: u8) {
    *node.add(at) = x
}
#[inline(always)]
pub(crate) unsafe fn w32(node: *mut u8, at: usize, x: u32) {
    *node.add(at).cast::<u32>() = x
}
#[inline(always)]
pub(crate) unsafe fn w64(node: *mut u8, at: usize, x: u64) {
    *node.add(at).cast::<u64>() = x
}
/// Writes the enum that the value at `from` is. One load, one shift, one store.
#[inline(always)]
pub(crate) unsafe fn put(from: *const u64, to: *mut u8) {
    let x = _mm_castpd_si128(_mm_loaddup_pd(from.cast()));
    _mm_storeu_si128(to.cast(), _mm_srlv_epi64(x, _mm_set_epi64x(16, 0)));
}
/// The same with the tag of another enum.
#[inline(always)]
pub(crate) unsafe fn put_as(v: u64, to: *mut u8, tag: u8) {
    *to.cast::<u64>() = tag as u64;
    *to.cast::<u64>().add(1) = v >> 16;
}
#[inline(always)]
pub(crate) unsafe fn copy32(from: *const u8, to: *mut u8) {
    _mm256_storeu_si256(to.cast(), _mm256_loadu_si256(from.cast()))
}
#[inline(always)]
pub(crate) const fn id(token: usize, which: u32) -> u32 {
    ast_common::leaves::id(token, which)
}
/// The `n` values up to `last` as enums of 16 bytes in front of `end`, always at least four of them, so that most lists need no branch: nothing is there yet.
/// Each value is loaded for itself, since the last ones have just been written, and a load that takes several stores together has to wait until they are in
/// the cache.
#[inline(always)]
pub(crate) unsafe fn spread(last: *const u64, end: *mut u8, n: usize) {
    let mut i = 0;
    loop {
        for k in i..i + 4 {
            put(last.sub(k), end.sub(16 * (k + 1)));
        }
        i += 4;
        if likely(i >= n) {
            break;
        }
    }
}

/// Tags. Those from 200 on are no variants of anything but say what a place on the stack belongs to.
pub(crate) mod t {
    use super::*;
    macro_rules! tags { ($($n:ident = $e:ident::$v:ident)+) => { $(pub const $n: u8 = tag!($e::$v);)+ }; }
    tags! {
        NUMERIC = Expression::NumericLiteral BIGINT = Expression::BigIntLiteral
        STRING = Expression::StringLiteral TEMPLATE = Expression::TemplateLiteral IDENT = Expression::Identifier ARRAY = Expression::ArrayExpression
        ARROW = Expression::ArrowFunctionExpression ASSIGN = Expression::AssignmentExpression AWAIT = Expression::AwaitExpression
        BINARY = Expression::BinaryExpression CALL = Expression::CallExpression CHAIN = Expression::ChainExpression CLASS = Expression::ClassExpression
        CONDITIONAL = Expression::ConditionalExpression FUNCTION = Expression::FunctionExpression LOGICAL = Expression::LogicalExpression
        NEW = Expression::NewExpression OBJECT = Expression::ObjectExpression PAREN = Expression::ParenthesizedExpression
        SEQUENCE = Expression::SequenceExpression TAGGED = Expression::TaggedTemplateExpression THIS = Expression::ThisExpression
        UNARY = Expression::UnaryExpression UPDATE = Expression::UpdateExpression YIELD = Expression::YieldExpression
        NONNULL = Expression::TSNonNullExpression SUPER = Expression::Super
        COMPUTED = Expression::ComputedMemberExpression STATIC = Expression::StaticMemberExpression PRIVATE = Expression::PrivateFieldExpression
        PRIVATE_IN = Expression::PrivateInExpression SPREAD = Argument::SpreadElement
        PROPERTY = ObjectPropertyKind::ObjectProperty METHOD = ObjectPropertyKind::MethodProperty OBJECT_SPREAD = ObjectPropertyKind::SpreadProperty
        KEY = PropertyKey::StaticIdentifier
        TO_IDENT = AssignmentTarget::AssignmentTargetIdentifier
        BIND = BindingPattern::BindingIdentifier
        CHAIN_CALL = ChainElement::CallExpression CHAIN_NONNULL = ChainElement::TSNonNullExpression
        S_BLOCK = Statement::BlockStatement S_BREAK = Statement::BreakStatement S_CONTINUE = Statement::ContinueStatement S_DEBUGGER = Statement::DebuggerStatement
        S_DO = Statement::DoWhileStatement S_EMPTY = Statement::EmptyStatement S_EXPR = Statement::ExpressionStatement S_FOR_IN = Statement::ForInStatement
        S_FOR_OF = Statement::ForOfStatement S_FOR = Statement::ForStatement S_IF = Statement::IfStatement S_LABELED = Statement::LabeledStatement
        S_RETURN = Statement::ReturnStatement S_SWITCH = Statement::SwitchStatement S_THROW = Statement::ThrowStatement S_TRY = Statement::TryStatement
        S_WHILE = Statement::WhileStatement S_WITH = Statement::WithStatement S_VAR = Statement::VariableDeclaration S_FUNCTION = Statement::FunctionDeclaration
        S_CLASS = Statement::ClassDeclaration
    }
    pub const DECLARATOR: u8 = 200;
    pub const FIELD: u8 = 202;
    pub const ACCESSOR: u8 = 203;
    /// `FormalParameters`, as the value in front of `=>`.
    pub const PARAMS: u8 = 201;
    // The bodies of what a `}` ends where a statement could start; a block is 0.
    pub const B_BLOCK: u8 = 0;
    pub const B_DECL: u8 = 210;
    pub const B_EXPR: u8 = 211;
    pub const B_ARROW: u8 = 212;
    pub const B_CLASS: u8 = 213;
    pub const B_CLAUSE: u8 = 214;
    pub const B_PROGRAM: u8 = 215;
    pub const B_NAMESPACE: u8 = 216;
    pub const B_METHOD: u8 = 217;
    pub const B_MEMBER: u8 = 218;
    pub const B_STATIC: u8 = 219;
}

/// Where a waiting node wants what stands on its right, by its tag.
static RIGHT: [u8; 256] = {
    let mut o = [32; 256];
    macro_rules! m { ($($($n:ident)|+ => $x:expr),+ $(,)?) => { $($(o[t::$n as usize] = $x;)+)+ } }
    m! { UNARY | AWAIT | YIELD | UPDATE | SPREAD | OBJECT_SPREAD => 16, ARROW | DECLARATOR => 40, CONDITIONAL | PRIVATE_IN => 48, FIELD | ACCESSOR => 64 }
    o
};
/// The same for statements that wait for a statement. That of `if` is what stands behind `else`.
static BODY: [u8; 256] = {
    let mut o = [16; 256];
    macro_rules! m { ($($($n:ident)|+ => $x:expr),+ $(,)?) => { $($(o[t::$n as usize] = $x;)+)+ } }
    m! { S_IF | S_FOR_IN | S_FOR_OF | S_LABELED => 48, S_WHILE | S_WITH => 32, S_FOR => 64, S_DO => 16 }
    o
};
/// The tag of a property name by that of the literal, 0 if it cannot be one.
pub(crate) static KEY: [u8; 256] = {
    let mut o = [0; 256];
    o[t::IDENT as usize] = tag!(PropertyKey::StaticIdentifier);
    o[t::STRING as usize] = tag!(PropertyKey::StaticStringLiteral);
    o[t::NUMERIC as usize] = tag!(PropertyKey::StaticNumericLiteral);
    o[t::BIGINT as usize] = tag!(PropertyKey::StaticBigIntLiteral);
    o
};
/// The number of an operator as binary, logical or assigning one, and as a prefix, by its kind.
pub(crate) static OPERATOR: [u8; 256] = {
    let mut o = [0; 256];
    macro_rules! m { ($e:ident; $($k:ident $v:ident),+) => { $(o[$k as usize] = $e::$v as u8;)+ } }
    m! { BinaryOperator; EqEq Equality, BangEq Inequality, EqEqEq StrictEquality, BangEqEq StrictInequality, Lt LessThan, Le LessEqualThan, Gt GreaterThan,
        Ge GreaterEqualThan, Plus Addition, Minus Subtraction, Star Multiplication, Slash Division, Percent Remainder, StarStar Exponential, LShift ShiftLeft,
        RShift ShiftRight, URShift ShiftRightZeroFill, Pipe BitwiseOR, Caret BitwiseXOR, Amp BitwiseAnd, KwIn In, KwInstanceof Instanceof }
    m! { LogicalOperator; PipePipe Or, AmpAmp And, Nullish Coalesce }
    m! { AssignmentOperator; Eq Assign, PlusEq Addition, MinusEq Subtraction, StarEq Multiplication, SlashEq Division, PercentEq Remainder, StarStarEq Exponential,
        LShiftEq ShiftLeft, RShiftEq ShiftRight, URShiftEq ShiftRightZeroFill, PipeEq BitwiseOR, CaretEq BitwiseXOR, AmpEq BitwiseAnd, PipePipeEq LogicalOr,
        AmpAmpEq LogicalAnd, NullishEq LogicalNullish }
    o
};
pub(crate) static PREFIX: [u8; 256] = {
    let mut o = [0; 256];
    macro_rules! m { ($e:ident; $($k:ident $v:ident),+) => { $(o[$k as usize] = $e::$v as u8;)+ } }
    m! { UnaryOperator; Plus UnaryPlus, Minus UnaryNegation, Bang LogicalNot, Tilde BitwiseNot, KwTypeof Typeof, KwVoid Void, KwDelete Delete }
    // `UpdateOperator`
    o[PlusPlus as usize] = oxc_ast::ast::UpdateOperator::Increment as u8;
    o[MinusMinus as usize] = oxc_ast::ast::UpdateOperator::Decrement as u8;
    o[KwVar as usize] = VariableDeclarationKind::Var as u8;
    o[KwLet as usize] = VariableDeclarationKind::Let as u8;
    o[KwConst as usize] = VariableDeclarationKind::Const as u8;
    o
};

// ---------------------------------------------------------------------------------------------- the first pass

/// For the tokens from `from`, a multiple of 32, up to `to` what follows if they start a simple operand: the class of the event behind it, or its own and `SELF`; above that the length of the operand plus
/// one.
#[inline(never)]
unsafe fn lanes<const TS: bool>(k: *const u8, info: *mut u16, from: usize, to: usize) {
    let mut x = classes_at::<TS>(k.add(from));
    let mut i = from;
    while i < to {
        let c0 = x;
        x = classes_at::<TS>(k.add(i + 32));
        let far = _mm256_permute2x128_si256::<0x21>(c0, x);
        let s1 = _mm256_alignr_epi8::<1>(far, c0);
        let s2 = _mm256_alignr_epi8::<2>(far, c0);
        let s3 = _mm256_alignr_epi8::<3>(far, c0);
        let s4 = _mm256_alignr_epi8::<4>(far, c0);
        let s5 = _mm256_alignr_epi8::<5>(far, c0);
        let one = eq(s2, b(c::NAME));
        let two = and(one, eq(s4, b(c::NAME)));
        let after = sel(sel(s1, s3, one), s5, two);
        let y = sub(c0, b(c::TPL));
        // A name behind a dot counts as an operand too: the engine looks behind a dot only if the operand in front was not simple.
        let leaf = eq(min(y, b(c::NAME - c::TPL)), y);
        let hops = _mm256_add_epi8(one, two);
        let act = sel(or(c0, b(SELF)), after, leaf);
        // From the token in front of the operand to the event behind it: 1 without an operand, 2, 4 or 6
        let len = _mm256_add_epi8(and(leaf, sub(b(1), _mm256_add_epi8(hops, hops))), b(1));
        let (lo, hi) = (_mm256_unpacklo_epi8(act, len), _mm256_unpackhi_epi8(act, len));
        _mm256_storeu_si256(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
        _mm256_storeu_si256(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
        i += 32;
    }
}
/// What `info` has for a token with a comment in front of it that says something. So a step that wants to know what comes next has to look closer, or to leave
/// it to the next one.
const MARKED: u16 = (c::MARK | SELF) as u16 | 1 << 8;
/// The same for the end of the program
pub(crate) const END: u16 = (c::EOF | SELF) as u16 | 1 << 8;
/// Between two stretches `val` is so many tokens ahead of `info`, whose entries for them are `MARKED` as well. No step looks further than that.
pub(crate) const NEAR: usize = 64;

/// So many tokens get their leaves and classes at once: all of this and what the engine writes meanwhile fits into the second cache. Programs that are larger
/// than the caches take a tenth less time than if all of it was made in advance.
pub(crate) const AHEAD: usize = if cfg!(feature = "checks") { 128 } else { 2048 };
/// The same where functions read a program and need the steps only here and there.
pub(crate) const AHEAD_HERE: usize = 128;
/// So many tokens fit into the lanes of a long program, see `window.rs`. What is left of this behind the tokens that something asks for is as far as the engine
/// can go back without making leaves again.
pub(crate) const RING: usize = if cfg!(feature = "checks") { 2048 } else { 4096 };
/// The same for the feature `checks`, which looks whether somebody asks for older ones.
pub(crate) const ROOM: usize = if cfg!(feature = "checks") { 320 } else { RING };
/// So many tokens behind the last one that is there may be written as well.
const MORE: usize = 80;
/// The leaf pass can start at the multiples of this.
const STRETCH_START: usize = 64;

#[cfg(feature = "proof")]
unsafe extern "C" {
    fn there_are_no_leaves() -> !;
}
impl<const LEAVES: bool> Core<LEAVES> {
    /// `info` and `val` for token `i`, which it gives back. Behind an error nobody goes on: then this is the place in front of the first token, where there is
    /// the end of the program and a value that can be looked at.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe extern "rust-cold" fn refill(&mut self, i: usize) -> usize {
        if self.err != NO {
            return usize::MAX;
        }
        // A few behind the end are there with the last ones. The one in front of the first token is always there.
        while i >= self.ready && i < self.n + 8 {
            self.prepare(self.ahead);
        }
        i
    }
    /// Makes the leaves of the next `count` tokens, a multiple of 64, and the classes that can be told then.
    #[inline(never)]
    pub(crate) unsafe fn prepare(&mut self, count: usize) {
        #[cfg(feature = "clock")]
        let start = core::arch::x86_64::_rdtsc();
        let (n, from) = (self.n, self.made);
        let to = n.min(from + count);
        let (leaves, input) = (&mut *self.leaves, &*self.input);
        if unlikely(leaves.has_no_block()) {
            // The functions for declarations have done without so far.
            leaves.move_to(input, input.allocator.alloc_layout(Layout::from_size_align_unchecked(most(input), 64)).as_ptr());
        }
        let front = self.base.add(VALUES).cast::<u64>().add(from);
        (*self.turns).push((from, [*front.sub(2), *front.sub(1)], leaves.turn()));
        // Tokens that have had leaves before get others in a place of their own: the first ones may belong to something.
        let (again, bump) = (from < self.far, leaves.bump);
        if unlikely(again) {
            let size = most_of(&input.kinds[from..to]);
            leaves.bump = input.allocator.alloc_layout(Layout::from_size_align_unchecked(size, 64)).as_ptr();
        }
        let mut i = from;
        while i < to {
            leaves.stretch(input, i, to.min(i + STRETCH));
            i += STRETCH;
        }
        if unlikely(again) {
            leaves.bump = bump;
        }
        self.made = to;
        self.far = self.far.max(to);
        self.low = self.low.max((to + MORE).saturating_sub(self.room));
        #[cfg(feature = "clock")]
        let middle = core::arch::x86_64::_rdtsc();
        let (info, val) = (self.base.cast::<u16>(), self.base.add(VALUES).cast::<Val>());
        let old = from.saturating_sub(NEAR);
        let until = if to == n {
            // Behind the last token the engine looks at the values of a few more, which have to be those of no operand.
            for i in n..n + 80 {
                *val.add(i) = *val.sub(1);
            }
            self.ready = NO;
            n + 8
        } else {
            for i in 0..NEAR {
                *info.add(to - NEAR + i) = MARKED;
            }
            self.ready = to - NEAR;
            to - NEAR
        };
        if self.ts { lanes::<true>(self.k, info, old, until) } else { lanes::<false>(self.k, info, old, until) }
        if self.marked {
            self.mark();
        }
        // Only what is read again has any.
        let known = &*self.known;
        let old = old.max(self.low);
        if unlikely(known.last().is_some_and(|&i| i as usize >= old)) {
            for &i in &known[known.partition_point(|&i| (i as usize) < old)..] {
                if (i as usize) < until {
                    self.opens_parameters(i as usize);
                }
            }
        }
        #[cfg(feature = "clock")]
        {
            let end = core::arch::x86_64::_rdtsc();
            crate::CLOCK[3] += middle - start;
            crate::CLOCK[4] += end - middle;
            crate::INSIDE += end - start;
        }
    }
    /// The tokens from `p` on will be read once more, and the value in front of them is `front`. If they are not there any more, they get their leaves again.
    #[inline(always)]
    pub(crate) unsafe fn back_to(&mut self, p: usize, front: u64) {
        if unlikely(p < self.low + 8) && self.low != 0 {
            self.back_far(p, front);
        }
    }
    /// The value that token `i` had before. What is not in the lanes gets its leaf when it comes there again.
    #[inline(always)]
    pub(crate) unsafe fn value_again(&mut self, i: usize, v: u64) {
        if likely(i >= self.low && i < self.made) {
            *self.near(i) = v;
        }
    }
    #[cold]
    #[inline(never)]
    unsafe fn back_far(&mut self, p: usize, front: u64) {
        let turns = &mut *self.turns;
        let at = turns.partition_point(|x| x.0 + 8 <= p).max(1) - 1;
        let (from, before, turn) = turns[at];
        turns.truncate(at);
        (*self.leaves).turn_to(turn);
        (self.made, self.low) = (from, from);
        self.next_mark = (*self.marks).list.partition_point(|m| (m.token as usize) < from.saturating_sub(NEAR));
        let val = self.base.add(VALUES).cast::<u64>();
        (*val.add(from).sub(2), *val.add(from).sub(1)) = (before[0], before[1]);
        while self.made < p + 8 && self.made < self.n {
            self.prepare(self.ahead);
        }
        *val.add(p).sub(1) = front;
    }
    /// The steps start at token `p`, wherever they have been before.
    pub(crate) unsafe fn skip_to(&mut self, p: usize) {
        let from = p.saturating_sub(8) & !(STRETCH_START - 1);
        let nothing = Leaves::nothing();
        if self.far == 0 {
            // They have not been anywhere. If they come back to what lies in between, it is from here on.
            (*self.turns).push((0, [nothing.0; 2], (*self.leaves).turn()));
        }
        if from > self.made {
            (*self.leaves).skip(&*self.input, self.made, from);
            let val = self.base.add(VALUES).cast::<Val>().add(from);
            (*val.sub(1), *val.sub(2)) = (nothing, nothing);
            (self.made, self.low, self.ready) = (from, from, from);
        } else {
            self.back_to(p, nothing.0);
        }
    }
    /// The comments that say something about what follows.
    #[cold]
    #[inline(never)]
    unsafe fn mark(&mut self) {
        let list = &(*self.marks).list;
        while let Some(m) = list.get(self.next_mark)
            && (m.token as usize) < self.ready
        {
            // Behind a dot they say nothing.
            let i = m.token as usize;
            if !matches!(*self.k.add(i).sub(1), Dot | OptionalChain) {
                *self.base.cast::<u16>().add(i) = MARKED;
            }
            self.next_mark += 1;
        }
    }
    /// Whether there is no such comment in front of token `i`, although `info` said so: this is where a stretch has ended. Then the next one is there now.
    #[cold]
    #[inline(never)]
    unsafe fn no_mark(&mut self, i: usize) -> bool {
        let i = self.refill(i);
        *self.base.cast::<u16>().add(i) != MARKED
    }
    /// For the feature `checks`: what is reserved has been enough so far.
    #[cfg(feature = "checks")]
    pub(crate) unsafe fn fits(&self, bump: *const u8, top: *const u64) {
        let (nodes, stack, lost) = self.ends;
        assert!(bump >= nodes, "the nodes of {} tokens take {} bytes too much", self.n, nodes.offset_from(bump));
        assert!(top < stack && self.lost.cast_const() < lost, "the stack is too short for {} tokens", self.n);
    }
    /// For the feature `checks`: nobody looks at what is not there yet.
    #[cfg(feature = "checks")]
    #[track_caller]
    pub(crate) unsafe fn there(&self, i: usize) {
        let ahead = self.ready == NO || i < self.ready + NEAR;
        assert!(ahead && i >= self.low || i > usize::MAX - 8, "token {i} is not there, {} up to {} are", self.low, self.ready);
    }
}
/// Classes of 32 tokens. What stands behind a dot is a name whatever it is elsewhere, behind `?.` it starts a simple operand.
#[inline(always)]
unsafe fn classes_at<const TS: bool>(k: *const u8) -> V {
    let x = ld(k);
    let before = ld(k.sub(1));
    // Identifiers and private names, plain or escaped, and keywords
    let y = and(x, b(!16));
    let name = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), gt(_mm256_setzero_si256(), x));
    let v = if TS { lut::<false>(&CLASS[1], x) } else { lut::<true>(&CLASS[0], x) };
    sel(sel(v, b(c::NAME), and(eq(before, b(Dot)), name)), b(c::ID), and(eq(before, b(OptionalChain)), name))
}

/// A parenthesized expression, a class
pub(crate) const GROUP_SIZE: usize = 32;
pub(crate) const CLASS_SIZE: usize = 144;
const _: () = assert!(size_of::<ParenthesizedExpression>() == GROUP_SIZE && size_of::<Class>() == CLASS_SIZE);
/// So far in front of the last node there is nothing for certain.
pub(crate) const NOWHERE: usize = 256;

/// An address in the stack frame of the caller, or close to it.
#[inline(always)]
pub(crate) fn address() -> usize {
    let here = 0u8;
    std::hint::black_box(&raw const here) as usize
}

impl<const LEAVES: bool> Core<LEAVES> {
    /// The same for functions that also give a value.
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn nothing(&mut self, i: usize) -> (usize, u64) {
        (self.fail(i), entry(self.bump.sub(NOWHERE), 0, 0))
    }
    #[cold]
    #[inline(never)]
    pub(crate) unsafe fn fail(&mut self, i: usize) -> usize {
        if self.err == NO {
            self.err = i.min(self.n);
            if !LEAVES {
                return self.n;
            }
            // Whoever asked may still write into what it takes for a node.
            let nowhere = entry(self.bump.sub(NOWHERE), 0, 0);
            *self.base.add(VALUES).cast::<u64>().sub(1) = nowhere;
            if self.ready == NO {
                self.set(self.n.wrapping_sub(1), nowhere);
            }
        }
        self.n
    }
    /// The value of token `i`, which may be a leaf, is `v` from now on.
    #[inline(always)]
    #[cfg_attr(feature = "checks", track_caller)]
    pub(crate) unsafe fn set(&mut self, i: usize, v: u64) {
        let at = self.val(i);
        *self.lost = i as u64;
        *self.lost.add(1) = *at;
        self.lost = self.lost.add(2);
        *at = v;
    }
    /// Whether functions have called each other so often that the stack of the processor is used up. This refuses the program for good, whatever attempts
    /// there are, but does not end the process. Every circle of functions has to ask in one place.
    #[inline(always)]
    pub(crate) unsafe fn full(&mut self) -> bool {
        address() < self.floor && self.exhaust()
    }
    #[cold]
    #[inline(never)]
    unsafe fn exhaust(&mut self) -> bool {
        self.floor = NO;
        self.fail(self.n);
        true
    }
    #[inline(always)]
    #[cfg_attr(feature = "checks", track_caller)]
    pub(crate) unsafe fn info(&mut self, i: usize) -> u16 {
        #[cfg(feature = "proof")]
        if !LEAVES {
            there_are_no_leaves()
        }
        let i = if unlikely(i >= self.ready) { self.refill(i) } else { i };
        *self.base.cast::<u16>().add(i)
    }
    /// The value of the operand that ends with token `i`.
    #[inline(always)]
    #[cfg_attr(feature = "checks", track_caller)]
    pub(crate) unsafe fn val(&mut self, i: usize) -> *mut u64 {
        #[cfg(feature = "proof")]
        if !LEAVES {
            there_are_no_leaves()
        }
        let i = if unlikely(i >= self.ready) { self.refill(i) } else { i };
        self.near(i)
    }
    /// The same if it is certain that it is there.
    #[inline(always)]
    #[cfg_attr(feature = "checks", track_caller)]
    pub(crate) unsafe fn near(&self, i: usize) -> *mut u64 {
        #[cfg(feature = "checks")]
        {
            assert!(LEAVES, "there are no leaves");
            self.there(i);
        }
        self.base.add(VALUES).cast::<u64>().add(i)
    }
    #[inline(always)]
    pub(crate) unsafe fn kind(&self, i: usize) -> u8 {
        *self.k.add(i)
    }
    /// The class of token `i`, as the first pass sees it.
    pub(crate) unsafe fn class_of(&self, i: usize) -> u8 {
        let k = self.kind(i);
        match *self.k.add(i).sub(1) {
            Dot if IS[k as usize] & DOTTED != 0 => c::NAME,
            OptionalChain if IS[k as usize] & DOTTED != 0 => c::ID,
            _ => CLASS[self.ts as usize][k as usize],
        }
    }
    /// Where the simple operand in front of event `p` starts, which stands directly behind another operand.
    #[cold]
    pub(crate) unsafe fn before(&self, p: usize) -> usize {
        let x = self.class_of(p) as u16;
        for hop in [5, 3, 1] {
            if p < hop {
                continue;
            }
            let i = p - hop;
            let w = *self.base.cast::<u16>().add(i);
            if w == x | (hop as u16 + 1) << 8 || w as u8 == c::MARK | SELF && self.class_of(i).wrapping_sub(c::TPL) <= c::NAME - c::TPL && self.operand_end(i) == p {
                return i;
            }
        }
        p
    }
    /// Line terminator between tokens `i - 1` and `i`.
    #[inline(never)]
    pub(crate) unsafe fn nl(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        let mut a = (*self.spans.add(i - 1) >> 32) as usize;
        let b = *self.spans.add(i) as u32 as usize;
        while a < b {
            let c = *self.src.add(a);
            if c == b'\n' || c == b'\r' {
                return true;
            }
            if c == 0xE2 && *self.src.add(a + 1) == 0x80 && (*self.src.add(a + 2) & 0xFE) == 0xA8 {
                return true;
            }
            a += 1;
        }
        false
    }
    /// The line does not end in front of token `i`. A space or nothing is the usual case.
    #[inline(always)]
    pub(crate) unsafe fn goes_on(&self, i: usize) -> bool {
        let end = (*self.spans.add(i - 1) >> 32) as u32;
        let gap = *self.spans.add(i) as u32 - end;
        likely(gap <= 1 && *self.src.add(end as usize) > b'\r') || !self.nl(i)
    }
    /// The line ends in front of token `i`. Mostly directly in front of it.
    #[inline(always)]
    pub(crate) unsafe fn last_in_line(&self, i: usize) -> bool {
        // No token starts with a line terminator.
        likely(*self.src.add((*self.spans.add(i - 1) >> 32) as usize) == b'\n') || self.nl(i)
    }
    /// Whether token `i` is this name of three letters, written without an escape.
    #[inline(always)]
    pub(crate) unsafe fn is_text(&self, i: usize, t: &[u8; 3]) -> bool {
        let s = *self.spans.add(i);
        let at = self.src.add(s as u32 as usize);
        (s >> 32) as u32 - s as u32 == 3 && *at == t[0] && *at.add(1) == t[1] && *at.add(2) == t[2]
    }
    /// The end of a statement in front of token `i` that has no value: the token behind it, or `NO`.
    #[inline(always)]
    pub(crate) unsafe fn semicolon(&self, i: usize) -> usize {
        let k = self.kind(i);
        if likely(k == Semi) {
            i + 1
        } else if matches!(k, RBrace | Eof) || self.last_in_line(i) {
            i
        } else {
            NO
        }
    }
}

// ---------------------------------------------------------------------------------------------- the registers

/// What the parser is in the middle of, in registers.
#[derive(Clone, Copy)]
struct St {
    /// `info`: for each token what the first pass has found. In front of it lies `Core`, and `val` is `VALUES` bytes further.
    base: *mut u8,
    spans: *const u64,
    /// The event at hand: a token that something is decided about.
    p: usize,
    /// The next one, in front of which there may be a simple operand, and its class (with `SELF` if there is none).
    q: usize,
    c: usize,
    /// The last waiting entry, and the bracket, body or declaration that the elements at hand belong to.
    top: *mut u64,
    fp: *mut u64,
    /// What to do about an event, by its class: the place in the grammar.
    tab: *const F,
    /// The next free address in the arena.
    bump: *mut u8,
}
impl St {
    #[inline(always)]
    fn s(&self) -> *mut Core {
        self.base.wrapping_sub(FRONT).cast()
    }
}
/// One step of the parser. Steps do not return, they jump to the next one.
type Step = unsafe extern "rust-preserve-none" fn(*mut u8, *const u64, usize, usize, usize, *mut u64, *mut u64, *const F, *mut u8) -> usize;
#[derive(Clone, Copy)]
#[repr(transparent)]
pub(crate) struct F(Step);

/// Parts of a table, chosen by the way an event is reached.
/// The class behind a simple operand
const A: usize = 0;
/// A token where an operand should start
const B: usize = 128;
/// Directly behind a closer or another operand that took several steps: a simple operand (the event is behind it), or the event itself
const C: usize = 256;
const D: usize = 384;
/// The class behind a simple operand that starts a statement, or a token that starts one
const S: usize = 512;
const R: usize = 640;
/// The event directly behind an operand that no call, member or `=` can follow
const E: usize = 768;
const SIZE: usize = 896;
type T = [F; SIZE];

/// Levels of waiting entries. 0: a bracket, a body, or a finished element of a list, where everything stops.
/// A statement that ends with the one in it.
const PLAIN: u8 = 1;
/// The same, but an `else` may follow.
const IF_THEN: u8 = 2;
/// `try`, `catch`, `finally` and `do`: more may follow the statement in it.
pub(crate) const PART: u8 = 3;
/// `return` and others that wait for a value which ends with the statement.
const OWN: u8 = 4;
/// Whatever ends where an assignment expression ends, then the infix operators by ascending precedence.
const LOW: u8 = 8;
const NULLISH: u8 = 9;
const INFIX: u8 = 9;
const OROR: u8 = 10;
const ANDAND: u8 = 11;
const BOR: u8 = 12;
const XOR: u8 = 13;
const BAND: u8 = 14;
const EQL: u8 = 15;
const REL: u8 = 16;
pub(crate) const SHIFT: u8 = 17;
pub(crate) const ADD: u8 = 18;
pub(crate) const MUL: u8 = 19;
pub(crate) const POW: u8 = 20;
pub(crate) const UNARY: u8 = 22;

macro_rules! step {
    ($(#[$m:meta])* $name:ident $(<$(const $g:ident: $t:ty),+>)?, $z:ident => $body:block) => {
        $(#[$m])*
        unsafe extern "rust-preserve-none" fn $name $(<$(const $g: $t),+>)? (
            base: *mut u8, spans: *const u64, p: usize, q: usize, c: usize, top: *mut u64, fp: *mut u64, tab: *const F, bump: *mut u8,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { base, spans, p, q, c, top, fp, tab, bump };
            #[cfg(feature = "trace")]
            unsafe {
                eprintln!("{:5} {:24} next {:5} class {:3} entries {:3} in frame", $z.p as isize, stringify!($name), $z.q as isize, $z.c, $z.top.offset_from($z.fp));
            }
            unsafe { $body }
        }
    };
}
macro_rules! go { ($z:ident, $f:expr) => { become $f($z.base, $z.spans, $z.p, $z.q, $z.c, $z.top, $z.fp, $z.tab, $z.bump) }; }
macro_rules! val { ($z:ident, $i:expr) => {{
    let i: usize = $i;
    #[cfg(feature = "checks")]
    (*$z.s()).there(i);
    $z.base.add(VALUES).cast::<u64>().add(i)
}}; }
macro_rules! info { ($z:ident, $i:expr) => {{
    let i: usize = $i;
    #[cfg(feature = "checks")]
    (*$z.s()).there(i);
    *$z.base.cast::<u16>().add(i)
}}; }
macro_rules! kind { ($z:ident, $i:expr) => { *(*$z.s()).k.add($i) }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }
/// Where token `$i` starts and ends in the text.
macro_rules! from { ($z:ident, $i:expr) => { *$z.spans.add($i) as u32 }; }
macro_rules! end { ($z:ident, $i:expr) => { *$z.spans.add($i).cast::<u32>().add(1) }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u8>().add(1) }; }
macro_rules! bad { ($z:ident, $i:expr) => { return (*$z.s()).fail($i) }; }
/// On to the next event: `$part` of the table at hand says what takes care of it. Finds the one behind it.
macro_rules! next { ($z:ident, $part:expr) => { then!($z, *$z.tab.add($z.c + $part)) }; }
/// The same when `$f` is what takes care of it.
macro_rules! then { ($z:ident, $f:expr) => {{
    let f: F = $f;
    #[cfg(feature = "checks")]
    {
        (*$z.s()).there($z.q + 1);
        (*$z.s()).fits($z.bump, $z.top);
    }
    // Two loads, so that the way from one position to the next is a load and an addition
    let w = $z.base.cast::<u16>().add($z.q + 1).cast::<u8>();
    $z.p = $z.q;
    $z.q += *w.add(1) as usize;
    $z.c = *w as usize;
    go!($z, f.0)
}}; }
/// Asks what takes care of the next event before anything else is done, if a step knows the place from the start: so a wrong guess of the processor comes out
/// sooner. `volatile`, or else the compiler reads it where it is needed.
macro_rules! ahead {
    ($z:ident, $part:expr) => { ahead!($z, $part, $z.tab) };
    ($z:ident, $part:expr, $tab:expr) => { $tab.add($z.c + $part).read_volatile() };
}
/// An operand is due behind `p`.
macro_rules! operand { ($z:ident) => { next!($z, A) }; }
/// An operand ended with `p`, its value is `val[p]`.
macro_rules! after { ($z:ident) => { next!($z, C) }; }
/// A statement starts behind `p`.
macro_rules! statement { ($z:ident) => { statement!($z, T_STMT) }; ($z:ident, $tab:expr) => {{
    $z.tab = $tab.as_ptr();
    next!($z, S)
}}; }
/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    let i = $i;
    #[cfg(feature = "checks")]
    (*$z.s()).there(i);
    let w = $z.base.cast::<u16>().add(i).cast::<u8>();
    $z.q = (i + *w.add(1) as usize).wrapping_sub(1);
    $z.c = *w as usize;
}}; }
/// Classes and values up to token `$i`, for steps that go a long way at once.
macro_rules! need { ($z:ident, $i:expr) => {
    if unlikely($i >= (*$z.s()).ready) {
        (*$z.s()).refill($i);
    }
}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    from_token!($z, $z.p + 1);
}}; }
/// There is a comment that says something in front of the event at hand, or a stretch has ended there. Then what follows is looked up once more, for `$part`
/// of the table.
macro_rules! border { ($z:ident, $part:expr) => {
    if likely((*$z.s()).no_mark($z.p)) {
        from_token!($z, $z.p);
        next!($z, $part)
    }
}; }
/// For steps that have to know how long the operand behind `p` is: finds the next event once more if a stretch has ended there.
macro_rules! sure { ($z:ident) => {
    if unlikely($z.c as u8 == c::MARK | SELF) && (*$z.s()).no_mark($z.q) {
        from_token!($z, $z.p + 1);
    }
}; }
/// `p` does not continue the expression.
macro_rules! other { ($z:ident) => { go!($z, (*$z.tab).0) }; }
/// The event at hand once more, for the table that is now the place.
macro_rules! again { ($z:ident) => {{
    let x = *CLASS[(*$z.s()).ts as usize].as_ptr().add(kind!($z, $z.p) as usize) as usize;
    go!($z, (*$z.tab.add(D + x)).0)
}}; }
/// The same behind something that no call, member or `=` can follow.
macro_rules! after_tail { ($z:ident) => {{
    let x = *CLASS[(*$z.s()).ts as usize].as_ptr().add(kind!($z, $z.p) as usize) as usize;
    go!($z, (*$z.tab.add(E + x)).0)
}}; }
/// Room for a node.
macro_rules! new { ($z:ident, $size:expr) => {{
    $z.bump = $z.bump.sub($size);
    ast_common::raw::soon($z.bump.wrapping_sub(ast_common::raw::SOON));
    $z.bump
}}; }
macro_rules! push { ($z:ident, $e:expr) => {{
    let e: u64 = $e;
    $z.top = $z.top.add(1);
    *$z.top = e;
}}; }
/// The entry on top gets what it waits for, `$v`, which ends at `$end`. Then `$v` is that entry.
macro_rules! give { ($z:ident, $v:ident, $end:expr) => {{
    let e = *$z.top;
    let to = node(e);
    put($v, to.add(*RIGHT.as_ptr().add(e as u8 as usize) as usize));
    w32(to, 4, $end);
    $v = $z.top;
    $z.top = $z.top.sub(1);
}}; }
/// Everything that waits for the expression `$v`, whose last token is `$last`, gets it. `$v` is where the value lies.
macro_rules! settle { ($z:ident, $v:ident) => { settle!($z, $v, $z.p - 1) }; ($z:ident, $v:ident, $last:expr) => {
    if lv!($z.top) >= LOW {
        let end = end!($z, $last);
        loop {
            give!($z, $v, end);
            if lv!($z.top) < LOW {
                break;
            }
        }
    }
}; }
/// The value `$v` takes the place of that of token `$i`, which is a leaf.
macro_rules! replace { ($z:ident, $i:expr, $v:expr) => {{
    let (i, v): (usize, u64) = ($i, $v);
    let (s, at) = ($z.s(), val!($z, i));
    let lost = (*s).lost;
    *lost = i as u64;
    *lost.add(1) = *at;
    (*s).lost = lost.add(2);
    *at = v;
}}; }
/// An element of a list is finished.
macro_rules! element { ($z:ident, $v:ident) => { push!($z, *$v & !LEVEL) }; }
/// A bracket. `$e` is its node, `$tab` what can follow in it.
macro_rules! open { ($z:ident, $tab:expr, $e:expr) => {{
    let e: u64 = $e;
    let t = $z.top;
    *t.add(1) = $z.fp as u64;
    *t.add(2) = $z.tab as u64;
    *t.add(3) = e;
    $z.fp = t.add(3);
    $z.top = $z.fp;
    $z.tab = $tab.as_ptr();
}}; }
macro_rules! shut { ($z:ident) => {{
    let t = $z.fp;
    $z.tab = *t.sub(1) as *const F;
    $z.fp = *t.sub(2) as *mut u64;
    $z.top = t.sub(3);
}}; }
/// The elements behind the entry `$t` as a vector at `$to`.
macro_rules! list { ($z:ident, $t:expr, $to:expr) => {{
    let (t, to): (*mut u64, *mut u8) = ($t, $to);
    let n = $z.top.offset_from_unsigned(t);
    spread($z.top, $z.bump, n);
    let items = new!($z, 16 * n);
    w64(to, 0, items as u64);
    w64(to, 8, n as u64 | (n as u64) << 32);
    w64(to, 16, (*$z.s()).arena);
}}; }
/// An empty vector.
macro_rules! nothing { ($z:ident, $to:expr) => {{
    let to: *mut u8 = $to;
    w64(to, 0, 8);
    w64(to, 8, 0);
    w64(to, 16, (*$z.s()).arena);
}}; }
/// Calls something that may allocate. It leaves its value at the token in front of the one it returns.
macro_rules! call { ($z:ident, $($e:tt)+) => {{
    let s = $z.s();
    (*s).bump = $z.bump;
    (*s).top = $z.top;
    let i = (*s).$($e)+;
    if unlikely((*s).err != NO) {
        return 0;
    }
    $z.bump = (*s).bump;
    // Some of them have not looked at more than the kinds of what they have read. The upper bits are flags.
    let to = i & (NAMESPACE - 1);
    if unlikely(to >= (*s).ready) {
        (*s).refill(to);
    }
    i
}}; }
/// The context in the place at hand.
macro_rules! ctx { ($z:ident) => { (*$z.s()).ctx | place($z.tab, $z.fp) }; }
/// The context for a statement at the place at hand; `top` is what it stands on.
macro_rules! statement_ctx { ($z:ident) => { (*$z.s()).ctx | IN | (*$z.s()).stand($z.tab, $z.top, $z.fp) }; }
/// A statement with the value `$v` ended in front of token `$i`, where the next event is looked for.
macro_rules! deliver { ($z:ident, $v:expr, $i:expr) => { deliver!($z, $v, $i, *T_STMT.as_ptr().add($z.c + S)) }; ($z:ident, $v:expr, $i:expr, $f:expr) => {{
    let (v, i): (u64, usize) = ($v, $i);
    if unlikely(lv!($z.top) >= PLAIN) {
        $z.p = i;
        replace!($z, i - 1, v);
        go!($z, unwind)
    }
    push!($z, v);
    $z.tab = T_STMT.as_ptr();
    then!($z, $f)
}}; }
/// An infix operator at `p`; `$v` is where the value on its left lies.
macro_rules! infix_node { ($z:ident, $level:expr, $tag:expr, $v:expr) => {{
    let v: *const u64 = $v;
    let e = new!($z, 48);
    w64(e, 0, start(*v) as u64);
    w64(e, 8, id($z.p, 2) as u64 | (*OPERATOR.as_ptr().add(kind!($z, $z.p) as usize) as u64) << 32);
    put(v, e.add(16));
    push!($z, entry(e, $level, $tag));
}}; }
/// `a =` of a declaration behind `p`.
macro_rules! declarator { ($z:ident) => {{
    let i = $z.p + 1;
    if likely(info!($z, i) == c::EQ as u16 | 2 << 8 && is!(kind!($z, i), FREE)) {
        let d = new!($z, 56);
        w64(d, 0, from!($z, i) as u64);
        w64(d, 8, id(i, 3) as u64);
        put_as(*val!($z, i), d.add(16), t::BIND);
        w64(d, 32, 0);
        push!($z, entry(d, LOW, t::DECLARATOR));
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    go!($z, declarator_rare)
}}; }
/// An object member starts behind `p`.
macro_rules! member { ($z:ident) => {{
    let i = $z.p + 1;
    if likely(info!($z, i) == c::COLON as u16 | 2 << 8 && is!(kind!($z, i), LEAF_KEY)) {
        let v = *val!($z, i);
        let m = new!($z, 48);
        w64(m, 0, from!($z, i) as u64);
        w64(m, 8, id(i + 1, 2) as u64);
        put_as(v, m.add(16), *KEY.as_ptr().add(v as u8 as usize));
        push!($z, entry(m, LOW, t::PROPERTY));
        from_token!($z, $z.p + 3);
        operand!($z)
    }
    next!($z, S)
}}; }
/// Whether a class ends an expression.
macro_rules! ends { ($c:expr) => { ($c as u8 ^ SELF).wrapping_sub(c::COMMA) <= c::CLAUSE - c::COMMA }; }
/// The class of the next event if that is a token that starts no simple operand, whatever comments are in front of it.
macro_rules! class { ($z:ident) => {
    if unlikely($z.c as u8 == c::MARK | SELF) { (*$z.s()).class_of($z.q) | SELF } else { $z.c as u8 }
}; }
/// Behind something that ends in front of token `$i` and that no operator can follow.
macro_rules! whole { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if ends!($z.c) || unlikely($z.c as u8 == c::MARK | SELF) && ends!((*$z.s()).class_of(i) | SELF) {
        after!($z)
    }
    event_at!($z, i);
    other!($z)
}}; }
/// Behind an operand that ends in front of token `$i` and that no call, member or `=` can follow.
macro_rules! tail { ($z:ident, $i:expr) => {{
    let i = $i;
    from_token!($z, i);
    if $z.c as u8 & SELF == 0 {
        event_at!($z, i);
        other!($z)
    }
    next!($z, E - SELF as usize)
}}; }
/// Directly behind an operand that ended with a closer: a template, or something that does not belong here, and starts at the result.
macro_rules! behind { ($z:ident) => {{
    let i = (*$z.s()).before($z.p);
    if matches!(kind!($z, i), TemplateNoSub | TemplateNoSubCooked) {
        event_at!($z, i);
        go!($z, tagged::<false>)
    }
    i
}}; }
/// The target that an expression is, by its tag; everything but names and members gives `$else`.
macro_rules! target_tag { ($v:expr, $else:expr) => {{
    let x = $v as u8;
    if likely(x == t::IDENT) {
        t::TO_IDENT
    } else if likely(x.wrapping_sub(t::COMPUTED) <= t::PRIVATE - t::COMPUTED) {
        x
    } else {
        $else
    }
}}; }
const _: () = assert!(t::COMPUTED + 1 == t::STATIC && t::STATIC + 1 == t::PRIVATE);

/// The bits of the context that follow from a table, or from the one that was the place before the frame at `fp`.
#[inline(never)]
unsafe fn place(tab: *const F, fp: *mut u64) -> u32 {
    let is = |t: &T| tab == t.as_ptr();
    if is(&T_COND) || is(&T_ONE_TERN) {
        IN | TERN | MAYBE
    } else if is(&T_FOR_DECL) || is(&T_FOR_INIT) || is(&T_SEQ_NO_IN) || is(&T_ONE_NO_IN) || is(&T_APART_NO_IN) {
        0
    } else if is(&T_CASE) {
        IN | MAYBE
    } else if is(&T_PURE) || is(&T_APART) || is(&T_SEQ) {
        IN | place(*fp.sub(1) as *const F, *fp.sub(2) as *mut u64) & (TERN | MAYBE)
    } else {
        IN
    }
}

impl<const LEAVES: bool> Core<LEAVES> {
    /// Which statement can stand in a place: the bits of the context that say so.
    unsafe fn stand(&self, tab: *const F, top: *mut u64, fp: *mut u64) -> u32 {
        if tab == T_ALONE.as_ptr() {
            ALONE
        } else if tab == T_ALONE_FN.as_ptr() {
            ALONE | FN_OK
        } else if (lv!(top) == 0 || lv!(top) == PART && matches!(*top as u8, W_HINT | W_DECLARE | W_ONE))
            && (*fp as u8 == t::B_NAMESPACE || *fp as u8 == t::B_PROGRAM && (self.module || self.ts))
        {
            OUTER
        } else {
            0
        }
    }
}

include!("macros.rs");
include!("expressions.rs");
include!("statements.rs");
include!("functions.rs");
include!("typed.rs");
include!("tables.rs");

/// Parses the program from token `first` on. The statements in front of that lie on the stack between `from` and `top`, and all of them between `from` and
/// `Core::end` then.
pub(crate) unsafe fn run(core: *mut Core, first: usize, from: *mut u64, top: *mut u64) {
    let s = core;
    *from = entry(std::ptr::null(), 0, t::B_PROGRAM);
    let w = (*s).info(first);
    let before = first.wrapping_sub(1);
    let t = T_STMT.as_ptr();
    enter_statement((*s).base, (*s).spans, before, before.wrapping_add((w >> 8) as usize), (w & 0xFF) as usize, top, from, t, (*s).bump);
}
step!(enter_statement, z => { next!(z, S) });

/// The places that functions start the engine for.
pub(crate) mod place {
    pub(crate) use super::{T_DECORATOR as DECORATOR, T_ONE as ONE, T_ONE_NO_IN as ONE_NO_IN, T_ONE_TERN as ONE_TERN, T_UNIT as UNIT};
}
pub(crate) type Place = &'static T;

impl<const LEAVES: bool> Core<LEAVES> {
    /// Reads an expression from token `i` on. Its value lies in front of the token that this gives. With the level `UNARY` it is only an operand.
    #[inline(never)]
    pub(crate) unsafe fn run(&mut self, i: usize, tab: Place, ctx: u32, level: u8) -> usize {
        self.enter(enter_operand, i.wrapping_sub(1), tab, ctx, level)
    }
    /// Reads the body of the class whose value lies at its brace, which is token `open`.
    #[inline(never)]
    pub(crate) unsafe fn run_class(&mut self, open: usize, ctx: u32) -> usize {
        self.enter(class_open, open, &T_DONE, ctx, 0)
    }
    /// Reads the arrow function whose `=>` is token `q`, in the middle of a conditional.
    #[inline(never)]
    pub(crate) unsafe fn run_arrow(&mut self, q: usize, ctx: u32) -> usize {
        self.enter(arrow_typed, q, &T_ONE_TERN, ctx, 0)
    }
    /// Reads one statement of the program or of a namespace, from token `p` on: the token behind it, and the statement.
    pub(crate) unsafe fn run_statement(&mut self, p: usize, ctx: u32) -> (usize, u64) {
        let s = (&raw mut *self).cast::<Core>();
        let (top, old) = ((*s).top, (*s).ctx);
        (*s).ctx = ctx & OWN_CTX;
        let fp = top.add(1);
        *fp = entry(std::ptr::null(), 0, t::B_NAMESPACE);
        let t = fp.add(1);
        *t = entry(std::ptr::null(), PART, W_ONE);
        let w = (*s).info(p);
        let before = p.wrapping_sub(1);
        let tab = T_STMT.as_ptr();
        let e = enter_statement((*s).base, (*s).spans, before, before.wrapping_add((w >> 8) as usize), (w & 0xFF) as usize, t, fp, tab, (*s).bump);
        (*s).top = top;
        (*s).ctx = old;
        if (*s).err != NO { ((*s).n, 0) } else { (e, *(*s).val(e - 1) & !LEVEL) }
    }
    /// Takes the first step with token `p` as the event at hand.
    #[inline(always)]
    unsafe fn enter(&mut self, step: Step, p: usize, tab: Place, ctx: u32, level: u8) -> usize {
        if self.err != NO || self.full() {
            return self.n;
        }
        // The steps find all of this through a pointer of their own. It comes from this one, so that the compiler takes nothing in here for unchanged.
        let s = (&raw mut *self).cast::<Core>();
        let (top, old) = ((*s).top, (*s).ctx);
        (*s).ctx = ctx & OWN_CTX;
        let t = top.add(1);
        *t = entry(std::ptr::null(), level, 0);
        let w = (*s).info(p.wrapping_add(1));
        let base = s.cast::<u8>().add(FRONT);
        let e = step(base, (*s).spans, p, p.wrapping_add((w >> 8) as usize), (w & 0xFF) as usize, t, t, tab.as_ptr(), (*s).bump);
        (*s).top = top;
        (*s).ctx = old;
        if unlikely((*s).err != NO) { (*s).n } else { e }
    }
}
