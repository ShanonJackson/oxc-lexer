//! Tables of the sixth skeleton parser that are easier to write in Rust than in `mk6.py`.
use crate::gen6::{add, c6, r6};
use crate::kinds as k;
use crate::skel_tables::{cx, op, st};

/// Kind to class, 0 for what is no token of a program: the scan notices it. Kinds of rows the SIMD lookup does not know (escaped names, TypeScript) are
/// rewritten before the scan; row 0 has one number the lexer never delivers for colons that close nothing.
pub const K_COLON: u8 = 11;
pub static KC6: [u8; 256] = {
    use k::*;
    let mut t = [0; 256];
    macro_rules! m { ($($($n:ident)|+ => $c:ident,)+) => { $($(t[$n as usize] = c6::$c;)+)+ } }
    m! {
        Eof => EOF, Ident | KwOf | KwFrom | KwAs | KwEnum => ID, String | Number | BigInt | RegExp | KwNull | KwTrue | KwFalse => SN,
        PrivateIdent => PRIV, TemplateNoSub => TPL, TemplateHead => TH, TemplateMiddle => TM,
        TemplateTail => TT, LBrace => LC, RBrace => RC, LParen => LP, RParen => RP, LBracket => LB,
        RBracket => RB, Dot => DOT, Ellipsis => SPREAD, Semi | Hashbang => SEMI, Comma => COMMA, Colon => COLON, Question => QUES,
        OptionalChain => QDOT, Nullish => NULLISH, Arrow => ARROW, Lt | Le | Gt | Ge | KwInstanceof => REL, KwIn => IN, Eq => EQ,
        EqEq | EqEqEq | BangEq | BangEqEq => EQL, Bang | Tilde | KwTypeof | KwVoid | KwDelete => UNOP, Plus | Minus => SIGN,
        PlusPlus | MinusMinus => PRE, Star => STAR, StarStar => POW, Slash | Percent => MUL, Amp => BAND, AmpAmp => ANDAND,
        Pipe => BOR, PipePipe => OROR, Caret => XOR, LShift | RShift | URShift => SHIFT,
        PlusEq | MinusEq | StarEq | StarStarEq | SlashEq | PercentEq | AmpEq | AmpAmpEq | PipeEq | PipePipeEq | CaretEq | LShiftEq
            | RShiftEq | URShiftEq | NullishEq => ASOP,
        KwBreak => BREAK, KwCase => CASE, KwCatch => CATCH, KwClass => CLASS, KwConst | KwVar | KwLet => VAR, KwContinue => CONTINUE,
        KwDebugger => DEBUGGER, KwDefault => DEFAULT, KwDo => DO, KwElse => ELSE, KwExport => EXPORT, KwExtends => EXTENDS,
        KwFinally => FINALLY, KwFor => FOR, KwFunction => FN, KwIf => IF, KwImport => IMPORT, KwNew => NEW, KwReturn => RETURN,
        KwSuper => SUPER, KwSwitch => SWITCH, KwThis => THIS, KwThrow => THROW, KwTry => TRY, KwWhile => WHILE, KwWith => WITH,
        KwYield => YIELD, KwStatic => STATIC, KwAsync => ASYNC, KwAwait => AWAIT,
    }
    t[K_COLON as usize] = c6::KCOLON;
    t
};
/// Rows of kinds the scan looks up; other rows send the file through `normalize`.
pub static KNOWN: [u8; 16] = [0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 1, 1, 1, 1];

/// Depth change by class, for classes below 16. Openers are above every other class instead.
pub static DELTA6: [u8; 16] = {
    let mut t = [0u8; 16];
    let c = [c6::RP, c6::RB, c6::RC, c6::TT, c6::COLON];
    let mut i = 0;
    while i < 5 {
        t[c[i] as usize] = 0xFF;
        i += 1;
    }
    t[c6::QUES as usize] = 1;
    t
};
/// By the class to the right: a name alone in its property, a name that is the parameter of an arrow function.
pub static NEXT6: [u8; 16] = {
    let mut t = [0u8; 16];
    t[c6::RC as usize] = crate::gen6::set::S;
    t[c6::COMMA as usize] = crate::gen6::set::S;
    t[c6::EQ as usize] = crate::gen6::set::S;
    t[c6::ARROW as usize] = add::ARROW;
    t
};
/// Smallest opener class.
pub const OPEN_MIN: u8 = 121;
const _: () = {
    let c = [c6::LP, c6::LB, c6::LC, c6::TH, c6::CASE];
    let mut i = 0;
    while i < 5 {
        assert!(c[i] >= OPEN_MIN);
        i += 1;
    }
    assert!(c6::DEBUGGER < OPEN_MIN && c6::WHILE < OPEN_MIN);
};

/// The class the lexer's kind had, for a class or state.
pub const fn base(c: u8) -> u8 {
    match c {
        c6::ID_A | c6::ID_B | c6::ID_D | c6::ID_DE => c6::ID,
        c6::SN_A | c6::SN_B => c6::SN,
        c6::PRIV_A | c6::PRIV_B => c6::PRIV,
        c6::KCOLON | c6::DCOLON => c6::COLON,
        c6::ADD => c6::SIGN,
        c6::POST => c6::PRE,
        c6::FND => c6::FN,
        c6::MSTAR => c6::STAR,
        c => c,
    }
}

/// The abstract state behind a stored one.
pub const fn canon6(p: u8) -> u8 {
    use c6::*;
    match p {
        LP | LB | LC | TH | EOF => st::OPEN,
        COMMA => st::COMMA,
        SEMI | ELSE | DO | TRY | FINALLY => st::STMT,
        EQ | ASOP | QUES | CASE | RETURN | THROW | TM => st::EXPR,
        KCOLON | DCOLON | COLON => st::COLON,
        ARROW => st::ARROW,
        ID | SN | PRIV | THIS | SUPER | TPL | VALUE | POST => st::VALUE,
        ID_A | SN_A | PRIV_A => st::N1,
        ID_B | SN_B | PRIV_B => st::NSTAR,
        ID_DE | FND => st::FND,
        ID_D | FN => st::FNE,
        OROR | NULLISH | ANDAND | BOR | XOR | BAND | EQL | REL | IN | SHIFT | ADD | STAR | MUL | POW | SIGN | UNOP | AWAIT => st::BIN,
        MSTAR => st::MSTAR,
        SPREAD => st::SPREAD,
        YIELD => st::YIELD,
        ASYNC => st::ASYNC,
        STATIC => st::STATIC,
        IMPORT => st::IMPORT,
        EXPORT => st::EXPORT,
        DOT | QDOT => st::DOT,
        PRE => st::INCDEC,
        VAR => st::VAR,
        IF | WHILE | WITH => st::HEADKW,
        FOR => st::FORKW,
        BREAK | CONTINUE | DEBUGGER => st::BRK,
        CATCH => st::CATCH,
        SWITCH => st::SWKW,
        DEFAULT => st::EXPDEF,
        NEW => st::NEW,
        CLASS => st::CLASSKW,
        EXTENDS => st::EXTENDS,
        BODYD => st::BODYD,
        BODYE => st::BODYE,
        BODYM => st::BODYM,
        SWBODY => st::SWBODY,
        ARROWEND => st::ARROWEND,
        BINDEND => st::BINDEND,
        KEYEND => st::KEYEND,
        TGTHEAD => st::TGTHEAD,
        _ => st::ERR,
    }
}

const fn raw(s: u8) -> u8 {
    match s {
        st::VALUE => c6::VALUE,
        st::STMT | st::MEMBER | st::DWEND => c6::SEMI,
        st::EXPR => c6::EQ,
        st::BODYD => c6::BODYD,
        st::BODYE => c6::BODYE,
        st::BODYM => c6::BODYM,
        st::SWBODY => c6::SWBODY,
        st::ARROWEND => c6::ARROWEND,
        st::BINDEND => c6::BINDEND,
        st::KEYEND => c6::KEYEND,
        _ => c6::ERR,
    }
}

/// Whether a class can be a keyword, which in front of a parenthesis may be a method name.
const fn may_be_word(c: u8) -> bool {
    use c6::*;
    !matches!(
        c,
        OROR | NULLISH | ANDAND | BOR | XOR | BAND | EQL | SHIFT | ADD | STAR | MUL | POW | SIGN | EQ | ASOP | QUES | TM | COMMA | SEMI | COLON | KCOLON | ARROW
    )
}

/// Opener groups and lookahead, shifted into place for the opener table.
pub static KI6: [u16; 128] = {
    let mut t = [7 << 13; 128];
    t[c6::LP as usize] = 0;
    t[c6::LB as usize] = 1 << 13;
    t[c6::LC as usize] = 2 << 13;
    t[c6::TH as usize] = 3 << 13;
    t[c6::QUES as usize] = 4 << 13;
    t[c6::CASE as usize] = 5 << 13;
    t
};
pub static LA6: [u16; 256] = {
    let mut t = [0; 256];
    t[c6::ARROW as usize] = 1 << 11;
    t[c6::EQ as usize] = 2 << 11;
    t[c6::IN as usize] = 3 << 11;
    t
};
/// Where a class may close an opener class (bit = class of the closer).
pub static CLOSES6: [u64; 128] = {
    let mut t = [!0u64; 128];
    t[c6::LP as usize] = 1 << c6::RP;
    t[c6::LB as usize] = 1 << c6::RB;
    t[c6::LC as usize] = 1 << c6::RC;
    t[c6::TH as usize] = 1 << c6::TT;
    t[c6::CASE as usize] = 1 << c6::COLON;
    t[c6::QUES as usize] = 1 << c6::COLON;
    t
};
pub mod op6 {
    pub const R_CASE: u8 = 58;
    /// `*(` and `*name(`: a generator, a method or an operand of `yield *`.
    pub const R_GEN: u8 = 59;
    /// A function expression whose frame is a switch body: `case 1: function f() {}` declares.
    pub const R_SWFN: u8 = 60;
    /// A bracket behind something that can neither be called nor indexed: `a++ (`, `=> {} [`. It starts a statement,
    /// or `++` is a prefix.
    pub const R_APART: u8 = 61;
}
pub const CASE_FRAME: u8 = 14;
pub const T_LEN: usize = 1 << 16;

/// `[group][lookahead][context][state]`
pub static T6: std::sync::LazyLock<Box<[u8; T_LEN]>> = std::sync::LazyLock::new(|| {
    let mut t = Box::new([0u8; T_LEN]);
    for (i, e) in t.iter_mut().enumerate() {
        let (ki, la, ctx, c) = ((i >> 13) as u8, (i >> 11 & 3) as u8, (i >> 7 & 15) as u8, (i & 127) as u8);
        let p = canon6(c);
        let o = crate::skel_tables::open_role(ki, la, ctx, p);
        let members = ctx == cx::OBJECT || ctx == cx::CLASS;
        *e = match ki {
            0 if matches!(p, st::MSTAR | st::NSTAR) => op6::R_GEN,
            0 if p == st::FNE && ctx == cx::SWITCH => op6::R_SWFN,
            // `{ function() {} }`, `{ this() {} }`: methods of that name
            0 if matches!(c, c6::FND | c6::THIS | c6::SUPER) && members => op::R_KWNAME,
            0 | 1 | 3 if matches!(c, c6::POST | c6::ARROWEND) => op6::R_APART,
            2 if c == c6::ARROWEND => op6::R_APART,
            // `import "a" with {`
            2 if c == c6::WITH => op::ATTRS,
            0 if o == op::R_KWNAME && !may_be_word(c) => crate::skel_tables::open_role(ki, la, cx::LIST, p),
            1 if p == st::MSTAR && members => op::R_STAR,
            5 if !matches!(p, st::OPEN | st::STMT) => op6::R_CASE,
            _ => o,
        };
    }
    t
});

/// Additive role code of a frame.
pub const fn frame(ctx: u8) -> u8 {
    match ctx {
        cx::CLASS => add::CLS,
        cx::OBJECT | cx::OBJTGT => add::OBJ,
        cx::OBJBIND => add::OBJB,
        cx::LIST | cx::ARRTGT | cx::SPECS => add::LIST,
        cx::PARAMS => add::PAR,
        cx::COND => add::COND,
        CASE_FRAME => add::CASE,
        _ => add::F0,
    }
}
/// The stored code of a canonical role an opener gets.
pub static R_OPEN: [u8; 256] = {
    use crate::roles as r;
    let mut t = [r6::ERROR; 256];
    macro_rules! m { ($($n:ident)+) => { $(t[r::$n as usize] = r6::$n;)+ } }
    m!(CALL INDEX GROUP ARRAY OBJECT ARRAY_BIND OBJECT_BIND ARRAY_TGT OBJECT_TGT TPL_HEAD TAG_HEAD COMPUTED PARAMS ARROW_PARAMS HEAD FOR_HEAD
       CATCH_HEAD BLOCK FNBODY CLASS_BODY SWITCH_BODY STATIC_BLOCK IMPORT_SPECS EXPORT_SPECS ATTRS COND_Q CASE);
    t
};
/// `role | state behind the closer << 8 | context of the new frame << 23 | its additive code << 32`
pub static OPEN6: [u64; 256] = {
    use crate::skel_tables::OPEN as OLD;
    let mut t = [r6::ERROR as u64 | (c6::ERR as u64) << 8 | (cx::GROUP as u64) << 23; 256];
    let mut i = 0;
    while i < 64 {
        let ctx = if i == op::CASE as usize { CASE_FRAME } else { OLD[i][1] };
        // What follows the braces of an import or export neither calls nor indexes them.
        let module = i == op::ISPECS as usize || i == op::ESPECS as usize || i == op::ATTRS as usize;
        let state = if module { c6::ARROWEND } else { raw(OLD[i][2]) };
        t[i] = R_OPEN[OLD[i][0] as usize] as u64 | (state as u64) << 8 | (ctx as u64) << 23 | (frame(ctx) as u64) << 32;
        i += 1;
    }
    t
};
