R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/ra.rs').read()
a=s.index("    // ------------------------------------------------------------------------------------------ the engine"); z=s.index("    // ------------------------------------------------------------------------------------------ expressions, the rest")
o=s[a:z].replace('Ra','Rp')
def one(a,b,n=1):
    global o
    assert o.count(a)==n,(o.count(a),a)
    o=o.replace(a,b)
one('''/// Parts of a table, chosen by the way an event is reached.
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
type T = [F; 768];
''','''/// Parts of a table, chosen by the way an event is reached: an operand is due (`A`), directly behind a closer or another operand that took
/// several steps (`C`), at the start of a statement (`S`).
const A: usize = 0;
const C: usize = 512;
const S: usize = 1024;
/// Added to the code of an event: there is no simple operand in front of it.
const SELF: usize = 256;
type T = [F; 1536];

/// Codes. Most events have their kind; the frequent ones have sixteen codes that tell what comes next: another event right behind it
/// (`..._`), or one operand of one token and then the event (`X_...`), or something else (0).
const X_COMMA: u8 = 1;
const X_RPAREN: u8 = 2;
const X_SEMI: u8 = 3;
const X_EQ: u8 = 4;
const X_LPAREN: u8 = 5;
const X_LBRACKET: u8 = 6;
/// `a ]`, or `var` or `const`
const X_RBRACKET: u8 = 7;
const VAR_: u8 = 7;
/// `a :`, or `if`
const X_COLON: u8 = 8;
const IF_: u8 = 8;
const RBRACE_: u8 = 9;
/// Also `=`
const RETURN_: u8 = 10;
const LBRACE_: u8 = 11;
const SEMI_: u8 = 12;
const LPAREN_: u8 = 13;
const RPAREN_: u8 = 14;
const LBRACKET_: u8 = 15;
/// The first of the sixteen codes of a kind, or 0. No kind that is an event has a number like these codes.
const fn base(kind: u8) -> usize {
    match kind {
        LBrace => 0x60,
        LParen => 0x70,
        RParen => 0xB0,
        RBracket => 0xC0,
        Semi => 0xD0,
        Comma => 0xE0,
        Eq => 0xF0,
        _ => 0,
    }
}
/// The same for the first pass, by `kind - 32`.
const fn by_kind(list: &[(u8, u8)]) -> [u8; 16] {
    let mut t = [0; 16];
    let mut i = 0;
    while i < list.len() {
        t[(list[i].0 - LBrace) as usize] = list[i].1;
        i += 1;
    }
    t
}
static ROWS: [u8; 16] = by_kind(&[(LBrace, 0x6F), (LParen, 0x7F), (RParen, 0xBF), (RBracket, 0xCF), (Semi, 0xDF), (Comma, 0xEF)]);
static BEHIND: [u8; 16] = by_kind(&[
    (Comma, X_COMMA), (RParen, X_RPAREN), (Semi, X_SEMI), (LParen, X_LPAREN), (LBracket, X_LBRACKET), (RBracket, X_RBRACKET), (Colon, X_COLON),
]);
static HERE: [u8; 16] = by_kind(&[
    (RBrace, RBRACE_), (LBrace, LBRACE_), (Semi, SEMI_), (LParen, LPAREN_), (RParen, RPAREN_), (LBracket, LBRACKET_),
]);
/// By the low half of the kind; the low halves are all different.
static KEYWORDS: [u8; 16] = [KwVar, 0, KwIf, 0, KwConst, 0, 0, 0, KwReturn, 0, 0, 0, 0, 0, 0, 0];
static KEYWORD_CODES: [u8; 16] = [VAR_, 0, IF_, 0, VAR_, 0, 0, 0, RETURN_, 0, 0, 0, 0, 0, 0, 0];
const _: () = assert!(KwVar & 15 == 0 && KwIf & 15 == 2 && KwConst & 15 == 4 && KwReturn & 15 == 8);

/// Simple operands and names (of members), as sets of kinds: `SETS_LO[kind & 15] & SETS_HI[kind >> 4]` has a bit of one of these.
const IS_LEAF: u8 = 0x1F;
const IS_NAME: u8 = 0x60;
const fn is_leaf(k: u8) -> bool {
    is_kind(k) && matches!(RC[k as usize], c::TPL..=c::THIS)
}
const fn is_name(k: u8) -> bool {
    is_kind(k) && (k >= KwBreak || matches!(k, Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped))
}
static SETS_HI: [u8; 16] = [0x21, 0x22, 0, 0, 0, 0, 0, 0, 0x44, 0x48, 0x50, 0, 0x44, 0, 0, 0];
static SETS_LO: [u8; 16] = {
    let mut t = [0x40; 16];
    let mut k = 0;
    while k < 255 {
        if is_leaf(k) {
            t[(k & 15) as usize] |= SETS_HI[(k >> 4) as usize] & IS_LEAF;
        }
        if is_name(k) {
            t[(k & 15) as usize] |= SETS_HI[(k >> 4) as usize] & IS_NAME;
        }
        k += 1;
    }
    // Nothing else may look like one
    let mut k = 0;
    while k < 255 {
        let x = t[(k & 15) as usize] & SETS_HI[(k >> 4) as usize];
        assert!(!is_kind(k) || (x & IS_LEAF != 0) == is_leaf(k) && (x & IS_NAME != 0) == is_name(k));
        k += 1;
    }
    t
};
/// What the first pass knows about a block of tokens by their kinds.
#[derive(Clone, Copy)]
struct Raw {
    role: V,
    /// Mask of simple operands
    leaf: V,
    /// `base | 15` for the frequent events
    row: V,
    /// Code of an event with an operand in front, and without one
    behind: V,
    here: V,
}
''')
one('''    let w = *$z.info.add($z.q + 1) as usize;
    $z.p = $z.q;
    $z.q = $z.q + 1 + (w >> 8);
    $z.c = w & 0xFF;
    $z.h = *$z.tab.add($z.c);
''','''    let w = *$z.info.add($z.q + 1) as usize;
    $z.p = $z.q;
    $z.q = $z.q + 1 + (w >> 9);
    $z.c = w & 0x1FF;
    $z.h = *$z.tab.add($z.c);
''')
one('''    $z.q = i + (w >> 8);
    $z.c = w & 0xFF;
''','''    $z.q = i + (w >> 9);
    $z.c = w & 0x1FF;
''')
one('''/// An operand is due behind `p`, and the place is still the same.
macro_rules! same { ($z:ident) => { next!($z, $z.h) }; }
''','''/// On to the next event; `$then` tells what to do about it if that is known, `$f` if not.
macro_rules! then { ($z:ident, $then:expr, $f:expr) => {{
    if $then != 0 {
        next!($z, const { THEN[$then] })
    }
    next!($z, $f)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same {
    ($z:ident) => { next!($z, $z.h) };
    ($z:ident, $then:expr) => { then!($z, $then, $z.h) };
}
''')
one('''macro_rules! operand { ($z:ident) => { next!($z, *$z.tab.add($z.c)) }; }
''','''macro_rules! operand {
    ($z:ident) => { next!($z, *$z.tab.add($z.c)) };
    ($z:ident, $then:expr) => { then!($z, $then, *$z.tab.add($z.c)) };
}
''')
one('''macro_rules! after { ($z:ident) => { next!($z, *$z.tab.add($z.c + C)) }; }
''','''macro_rules! after {
    ($z:ident) => { next!($z, *$z.tab.add($z.c + C)) };
    ($z:ident, $then:expr) => { then!($z, $then, *$z.tab.add($z.c + C)) };
}
''')
one('''macro_rules! statement { ($z:ident) => {{
    $z.tab = T_STMT.as_ptr();
    next!($z, *$z.tab.add($z.c + S))
}}; }
''','''macro_rules! statement {
    ($z:ident) => { statement!($z, 0) };
    ($z:ident, $then:expr) => {{
        $z.tab = T_STMT.as_ptr();
        then!($z, $then, *$z.tab.add($z.c + S))
    }};
}
''')
one('''macro_rules! class_at { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
''','''/// The role byte of a token, and what it means for the rare steps.
macro_rules! byte { ($z:ident, $i:expr) => { *$z.role.add($i) }; }
macro_rules! class_at { ($z:ident, $i:expr) => { *OLD.as_ptr().add(*$z.role.add($i) as usize) }; }
macro_rules! role { ($z:ident, $i:expr, $r:expr) => { *$z.role.add($i) = const { e($r) } }; }
''')
one('''macro_rules! next_statement { ($z:ident, $i:expr) => {{
    $z.fp = $z.top;
    if unlikely(lv!($z.top) >= PLAIN) {
        $z.p = $i;
        go!($z, unwind)
    }
    statement!($z)
}}; }
''','''macro_rules! next_statement {
    ($z:ident, $i:expr) => { next_statement!($z, $i, 0) };
    ($z:ident, $i:expr, $then:expr) => {{
        $z.fp = $z.top;
        if unlikely(lv!($z.top) >= PLAIN) {
            $z.p = $i;
            go!($z, unwind)
        }
        statement!($z, $then)
    }};
}
''')
one('''    if likely(to.read_unaligned() == c::ID as u16 | (c::EQ as u16) << 8) {
        to.write_unaligned(BIND as u16 | (INIT as u16) << 8);
''','''    if likely(to.read_unaligned() == const { u16::from_le_bytes([Ident, Eq]) }) {
        to.write_unaligned(const { u16::from_le_bytes([e(BIND), e(INIT)]) });
''')
one('''    if likely($z.c == c::COLON as usize && $z.q == $z.p + 2 && (*to).wrapping_sub(c::ID) <= c::NUM - c::ID) {
        *to = KEY;
''','''    if likely(*to.add(1) == Colon && is!(*to, KEYISH)) {
        *to = const { e(KEY) };
''')
one('''    if matches!($z.c as u8 ^ SELF, c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
''','''    if matches!(class_at!($z, i), c::CM | c::CASE | c::EOF | c::RP | c::RB | c::RC | c::TT | c::COLON | c::SEMI | c::TM) {
''')
one('''    *z.role.add(z.p) = COND_C;''','''    role!(z, z.p, COND_C);''')
one('''step!(assign, z => {
    if unlikely(class_at!(z, z.p - 1) | (c::ID ^ c::NAME) != c::NAME || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z)
});''','''step!(assign<const THEN_: usize>, z => {
    // The byte in front is `Ident` or `DOT_NAME`
    if unlikely(byte!(z, z.p - 1).wrapping_add(1) & !2 != 0 || lv!(z.top) >= INFIX) {
        go!(z, assign_rare)
    }
    wait!(z, LOW, z.p);
    same!(z, THEN_)
});''')
one('''        call!(z, target_of(z.p, *z.role.add(z.p)));
''','''        call!(z, target_of(z.p, class_at!(z, z.p)));
''')
one('''step!(call_open, z => {
    if z.c & 0x7F == c::RP as usize {
        // `f()`, `f(a)`, `f(a.b)`
        put!(z, z.p, z.q);
        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
        after!(z)
    }
    open!(z, T_ARGS.as_ptr(), z.p);
    operand!(z)
});
step!(index_open, z => {
    if likely(z.c == c::RB as usize) {''','''step!(call_open<const THEN_: usize>, z => {
    open!(z, T_ARGS.as_ptr(), z.p);
    operand!(z, THEN_)
});
/// `f()`, `f(a)`
step!(call_flat, z => {
    put!(z, z.p, z.q);
    put!(z, z.q, z.p);
    from_token!(z, z.q + 1);
    after!(z)
});
/// Either of the two.
step!(call_any, z => {
    if byte!(z, z.q) == RParen {
        go!(z, call_flat)
    }
    go!(z, call_open::<0>)
});
step!(index_open, z => {
    if likely(byte!(z, z.q) == RBracket && z.c < SELF) {''')
one('''step!(close, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    after!(z)
});
step!(comma_list, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z)
});''','''step!(close<const THEN_: usize>, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    after!(z, THEN_)
});
/// `) ;` or `] ;`, usually the end of a statement.
step!(close_semicolon, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    let place = (z.tab as usize).wrapping_sub(T_STMT.as_ptr() as usize);
    if unlikely(place >= size_of::<[T; 3]>()) {
        after!(z)
    }
    // As in `semicolon`
    let own = (place != 0) as usize;
    z.p = z.q;
    settle_all!(z, z.p);
    let i = z.p + 1;
    // Without an entry of its own the statement stands on one whose link is written again when that ends.
    put!(z, pos!(z.fp), i);
    z.top = z.fp.sub(own);
    from_token!(z, i);
    next_statement!(z, i)
});
/// `) =` or `] =`; the code may also stand for `] return`.
step!(close_assign, z => {
    settle!(z);
    let open = pos!(z.fp);
    put!(z, open, z.p);
    put!(z, z.p, open);
    shut!(z);
    if unlikely(byte!(z, z.q) != Eq) {
        after!(z)
    }
    after!(z, ASSIGN_)
});
step!(comma_list<const THEN_: usize>, z => {
    settle!(z);
    z.top = z.fp.add(1);
    at!(z.top, LOW, z.p);
    same!(z, THEN_)
});''')
one('''    if unlikely(z.p - 1 != pos!(z.fp) && class_at!(z, z.p - 1) != SEP) {''','''    if unlikely(z.p - 1 != pos!(z.fp) && byte!(z, z.p - 1) != Comma) {''',3)
one('''    go!(z, close)
''','''    go!(z, close::<0>)
''')
one('''    go!(z, comma_list)
''','''    go!(z, comma_list::<0>)
''')
one('''    *z.role.add(z.p) = SEQ;''','''    role!(z, z.p, SEQ);''',2)
one('''    if unlikely(matches!(z.c as u8 ^ SELF, c::RP | c::SPREAD)) {''','''    if unlikely(matches!(byte!(z, z.p + 1), RParen | Ellipsis)) {''')
a=o.index('step!(group, z => {'); b=o.index('step!(array, z => {')
o=o[:a]+'''/// `(` where an operand is due, of an arrow function perhaps.
step!(group_any, z => {
    if matches!(byte!(z, z.q), RParen | Comma | Ellipsis) {
        // `() =>`, `(...a) =>`, `(a, b) =>`
        let mut i = z.p + 1;
        while z.role.add(i).cast::<u16>().read_unaligned() == const { u16::from_le_bytes([Ident, Comma]) } {
            i += 2;
        }
        if (byte!(z, i) == Ident && byte!(z, i + 1) == RParen && byte!(z, i + 2) == Arrow)
            || (i == z.p + 1 && matches!(byte!(z, i), RParen | Ellipsis))
        {
            if lv!(z.top) >= INFIX {
                bad!(z, z.p)
            }
            let i = call!(z, arrow_head(z.p));
            event_at!(z, i);
            go!(z, arrow)
        }
    }
    go!(z, group::<0>)
});
step!(group<const THEN_: usize>, z => {
    role!(z, z.p, GROUP);
    open!(z, T_GROUP.as_ptr(), z.p);
    operand!(z, THEN_)
});
'''+o[b:]
one('''    *z.role.add(z.p) = ARRAY;''','''    role!(z, z.p, ARRAY);''')
one('''step!(object, z => {
    *z.role.add(z.p) = OBJECT;''','''/// `{}`
step!(object_empty, z => {
    role!(z, z.p, OBJECT);
    put!(z, z.p, z.q);
    put!(z, z.q, z.p);
    from_token!(z, z.q + 1);
    after!(z)
});
step!(object, z => {
    role!(z, z.p, OBJECT);''')
one('''    if !matches!(class_at!(z, i), c::CM | c::RC) {''','''    if !matches!(byte!(z, i), Comma | RBrace) {''')
one('''    *z.role.add(z.p) = UNARY;''','''    role!(z, z.p, UNARY);''')
one('''    let i = call!(z, primary(z.p, *z.info.add(z.p) as u8 & 0x7F, free));''','''    let x = RC[k!((*z.s()), z.p) as usize];
    let i = call!(z, primary(z.p, x, free));''')
one('''    if unlikely(class_at!(z, z.p + 1) != c::NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)''','''    if unlikely(byte!(z, z.p + 1) != DOT_NAME) {
        bad!(z, z.p + 1)
    }
    same!(z)''')
one('''    if unlikely(!matches!(class_at!(z, z.p + 1), c::QNAME | c::LP | c::LB)) {''','''    if unlikely(!matches!(byte!(z, z.p + 1), QDOT_NAME | LParen | LBracket)) {''')
one('''    next!(z, *z.tab.add(D + (z.c & 0x7F)))''','''    next!(z, *z.tab.add(C + (z.c | SELF)))''')
one('''    *z.role.add(z.p) = TAGGED;''','''    role!(z, z.p, TAGGED);''')
one('''    *z.role.add(z.p - 1) = BIND;''','''    role!(z, z.p - 1, BIND);''')
one('''    *$z.role.add(open) = FNBODY;''','''    role!($z, open, FNBODY);''')
one('''    if z.c as u8 == c::LC | SELF {''','''    if byte!(z, z.p + 1) == LBrace {''')
one('''    if unlikely(class_at!(z, i) != c::LC) {
        bad!(z, i)
    }
    body!''','''    if unlikely(byte!(z, i) != LBrace) {
        bad!(z, i)
    }
    body!''')
one('''        *$z.role.add(i) = TAGGED;''','''        role!($z, i, TAGGED);''')
one('''step!(semicolon<const OWN: bool>, z => {
    settle_all!(z, z.p);
    let i = z.p + 1;
    if OWN {
        put!(z, pos!(z.fp), i);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, i)
});''','''step!(semicolon<const OWN: bool, const THEN_: usize>, z => {
    settle_all!(z, z.p);
    let i = z.p + 1;
    if OWN {
        put!(z, pos!(z.fp), i);
    }
    z.top = z.fp.sub(OWN as usize);
    next_statement!(z, i, THEN_)
});''')
one('''        if level == IF_THEN && z.c as u8 == c::ELSE | SELF {''','''        if level == IF_THEN && z.c == KwElse as usize | SELF {''')
one('''step!(block_open, z => {
    wait!(z, OPEN, z.p);
    z.fp = z.top;
    statement!(z)
});''','''step!(block_open<const THEN_: usize>, z => {
    wait!(z, OPEN, z.p);
    z.fp = z.top;
    statement!(z, THEN_)
});''')
one('''    if unlikely(class_at!(z, i) != c::LP) {
        bad!(z, i)
    }
    *z.role.add(i) = HEAD;''','''    if unlikely(byte!(z, i) != LParen) {
        bad!(z, i)
    }
    role!(z, i, HEAD);''')
one('''step!(head_end, z => {''','''step!(head_end<const THEN_: usize>, z => {''')
one('''    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z)
});
step!(var, z => {''','''    z.top = z.fp.sub(1);
    z.fp = z.top;
    statement!(z, THEN_)
});
step!(var, z => {''')
one('''        *z.role.add(z.p) = VAR;''','''        role!(z, z.p, VAR);''')
one('''    *z.role.add(z.p) = DSEP;''','''    role!(z, z.p, DSEP);''')
one('''        *z.role.add(i) = BIND;''','''        role!(z, i, BIND);''')
one('''        *z.role.add(i) = INIT;''','''        role!(z, i, INIT);''')
one('''    if unlikely(matches!(z.c as u8 ^ SELF, c::SEMI | c::RC | c::EOF) || (*z.s()).new_line_behind(z.p)) {''','''    if unlikely(matches!(byte!(z, z.p + 1), Semi | RBrace | Eof) || (*z.s()).new_line_behind(z.p)) {''')
one('''    if unlikely(z.c as u8 != c::SEMI | SELF) {
        go!(z, statement_rare)''','''    if unlikely(byte!(z, z.p + 1) != Semi) {
        go!(z, statement_rare)''')
one('''    *z.role.add(z.p - 1) = LABEL;
    *z.role.add(z.p) = LABEL_COLON;''','''    role!(z, z.p - 1, LABEL);
    role!(z, z.p, LABEL_COLON);''')
one('''    let x = *z.info.add(z.p) as u8 & 0x7F;
    let i = call!(z, stmt_rare(z.p, x));
    if i == EXPRESSION {
        go!(z, T_STMT[B + x as usize].0)
    }''','''    let x = RC[k!((*z.s()), z.p) as usize];
    let i = call!(z, stmt_rare(z.p, x));
    if i == EXPRESSION {
        // As where an operand is due
        go!(z, T_STMT[*z.info.add(z.p) as usize & 0x1FF].0)
    }''')
one('''step!(enter_operand, z => { operand!(z) });''','''/// Second events whose codes have two meanings.
step!(var_known, z => {
    if unlikely(!matches!(byte!(z, z.p), KwVar | KwConst)) {
        bad!(z, z.p)
    }
    go!(z, var)
});
step!(return_known, z => {
    if unlikely(byte!(z, z.p) != KwReturn) {
        bad!(z, z.p)
    }
    go!(z, return_)
});
step!(if_or_label, z => {
    if unlikely(byte!(z, z.p) != KwIf) {
        go!(z, label)
    }
    go!(z, head::<IF_THEN>)
});
step!(close_bracket_known, z => {
    if unlikely(byte!(z, z.p) != RBracket) {
        bad!(z, z.p)
    }
    go!(z, close::<0>)
});
/// What a step may go on to without asking.
const COMMA_: usize = 1;
const CLOSE_: usize = 2;
const END_: usize = 3;
const BLOCK_: usize = 4;
const VAR__: usize = 5;
const BLOCK_END_: usize = 6;
const CALL_: usize = 7;
const IF__: usize = 8;
const OBJECT_: usize = 9;
const LET_BE_: usize = 10;
const RETURN__: usize = 11;
const INDEX_: usize = 12;
const ARRAY_: usize = 13;
const GROUP_: usize = 14;
const ASSIGN_: usize = 15;
const CLOSE_BRACKET_: usize = 16;
const THEN: [F; 17] = [
    F(wrong), F(comma_list::<0>), F(close::<0>), F(semicolon::<false, 0>), F(block_open::<0>), F(var_known), F(block_end), F(call_any),
    F(if_or_label), F(object), F(assign::<0>), F(return_known), F(index_open), F(array), F(group_any), F(assign_rare), F(close_bracket_known),
];
step!(enter_operand, z => { operand!(z) });''')
a=o.index('/// What all places in an expression have in common;'); b=o.index('impl Rp {\n    /// Where the simple operand in front')
o=o[:a]+open(R+'tools/rp_tables.rs').read()+o[b:]
one('''                if p >= hop && *self.info.add(p - hop) == get!(self, p) as u16 | (hop as u16) << 8 {''','''                if p >= hop && *self.info.add(p - hop) as usize >> 8 == hop << 1 {''')
one('''first(self.role, self.link, self.info, i.wrapping_sub(1), i + (w >> 8), w & 0xFF, F(wrong), top, fp, tab, up)''','''first(self.role, self.link, self.info, i.wrapping_sub(1), i + (w >> 9), w & 0x1FF, F(wrong), top, fp, tab, up)''')
open(R+'tools/rp_ops.rs','w').write(o)
