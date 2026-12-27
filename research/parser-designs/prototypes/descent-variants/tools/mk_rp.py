"""Port of ra.rs to rp.rs: role bytes are token kinds, events are coded in pairs. First half: everything but the engine (tools/rp_ops.rs)."""
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/ra.rs').read()
ops=open(R+'tools/rp_ops.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
i=s.index('use crate::kinds::*;')
s='''//! Recursive descent, fourth generation: `ra`, but a jump may decide about two events at once.
//!
//! * One first pass in SIMD says for each token which event follows if it starts a simple operand (`a`, `1`, `this`, `a.b.c`) and how far
//!   that is. Operands are never visited, only the tokens around them, the *events*. Token kinds are used as they come from the lexer.
//! * The code of a frequent event (`{ ( ) ] ; , =`) also says what the next one is, if no more than one token lies between them.
//! * Every place in the grammar has a table: what to do about the next event, by its code. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is. For frequent
//!   pairs the table names a copy of the step that goes on to the second one directly: one decision instead of two.
//! * Every step knows the code and position of the next event when it starts, and what will be done about it if the place stays the same,
//!   so a jump that the processor guessed wrong is found out early.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
'''+s[i:]
s=s.replace('Ra','Rp')
one('use crate::simd::{V, and, eq, ld, likely, lut_kind, min, or, sel, sub, sv, unlikely};','use crate::simd::{V, add, and, andnot, eq, gt, ld, likely, or, sel, sub, sv, unlikely, zero};')
one('''/// Token classes. `NORM` maps a class to the role it stands for. The order serves range checks: everything
/// from `CASE` to `TM` ends an expression, `OROR` to `MUL` are infix operators by ascending precedence, `TPL` to `THIS` are
/// complete operands.
''','''/// Token classes, as the rare functions see them (`get!`). The order serves range checks: everything
/// from `CASE` to `TM` ends an expression, `OROR` to `MUL` are infix operators by ascending precedence, `TPL` to `THIS` are
/// complete operands.
''')
one('''const NO: u32 = u32::MAX;
''','''/// Role bytes: a token keeps its kind unless the parser gave it another meaning; those have numbers that no kind has.
const fn is_kind(b: u8) -> bool {
    b < 90 || (b >= KwBreak && b <= 173) || b == KwUsing
}
/// A name behind `.`, and one behind `?.`, which cannot be assigned to
const DOT_NAME: u8 = 255;
const QDOT_NAME: u8 = 254;
/// The byte for a class or role, and the class or role for a byte.
const CODES: ([u8; 256], [u8; 256]) = {
    let (mut enc, mut old) = ([0u8; 256], RC);
    let mut k = 255;
    while k > 0 {
        k -= 1;
        if is_kind(k) && RC[k as usize] != c::ERR {
            enc[RC[k as usize] as usize] = k;
        }
    }
    enc[c::NAME as usize] = DOT_NAME;
    enc[NAME as usize] = DOT_NAME;
    enc[c::QNAME as usize] = QDOT_NAME;
    old[DOT_NAME as usize] = c::NAME;
    old[QDOT_NAME as usize] = c::QNAME;
    let mut next = 90;
    let mut r = LABEL;
    while r <= CLASS_EXPR {
        if !matches!(r, c::CM | c::COLON | c::LP | c::LB | c::QNAME | c::DEFAULT) {
            while is_kind(next) {
                next += 1;
            }
            enc[r as usize] = next;
            old[next as usize] = r;
            next += 1;
        }
        r += 1;
    }
    assert!(next < QDOT_NAME);
    (enc, old)
};
static ENC: [u8; 256] = CODES.0;
static OLD: [u8; 256] = CODES.1;
/// What a role byte of this parser means.
pub static ROLE: [u8; 256] = {
    let mut t = OLD;
    let mut i = 0;
    while i < 256 {
        t[i] = NORM[OLD[i] as usize];
        i += 1;
    }
    t
};
const fn e(role: u8) -> u8 {
    CODES.0[role as usize]
}

const NO: u32 = u32::MAX;
''')
one('''/// Set in a class of the `act` lane: the token is not a simple operand but this itself.
const SELF: u8 = 0x80;
''','')
one('''    /// For each token the class behind the simple operand that it starts, or its own and `SELF`; and the length of the operand above that.
''','''    /// For each token the code of the event behind the simple operand that it starts, or its own and `SELF`; and the length of the operand
    /// above that.
''')
one('macro_rules! get { ($s:expr, $i:expr) => { *$s.role.add($i) }; }','macro_rules! get { ($s:expr, $i:expr) => { *OLD.as_ptr().add(*$s.role.add($i) as usize) }; }')
one('macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = $r }; }','macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = *ENC.as_ptr().add($r as usize) }; }')
# the first pass
a=s.index('    /// Classes of all tokens, names behind a dot recognised'); z=s.index('    /// Classes again for tokens that are read a second time.')
s=s[:a]+open(R+'tools/rp_scan.rs').read()+s[z:]
one('''                let mut v = RC[k!(self, i) as usize];
''','''                let mut v = k!(self, i);
''')
one('''                    v = if before == Dot { c::NAME } else { c::QNAME };
                }
                set!(self, i, v);
''','''                    v = if before == Dot { DOT_NAME } else { QDOT_NAME };
                }
                *self.role.add(i) = v;
''')
a=s.index("    // ------------------------------------------------------------------------------------------ the engine"); z=s.index("    /// An assignment expression, up to whatever ends it.")
s=s[:a]+ops+'\n'+s[z:]
one('const NAMES: [u8; 16] = [c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA];','const NAMES: [u8; 16] = [Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma, Ident, Comma];')
one('const OUT: [u8; 16] = [BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP];','const B: u8 = e(BIND);\n            const OUT: [u8; 16] = [B, Comma, B, Comma, B, Comma, B, Comma, B, Comma, B, Comma, B, Comma, B, Comma];')
one('_mm_set1_epi8(c::RP as i8)','_mm_set1_epi8(RParen as i8)')
open(R+'src/rp.rs','w').write(s)
t=open(R+'src/lib.rs').read()
if 'pub mod rp;' not in t:
    t+='pub mod rp;\n'+''.join(f'#[path = "rp.rs"]\npub mod rp{i};\n' for i in (2,3,4))
    open(R+'src/lib.rs','w').write(t)
t=open(R+'src/parsers.rs').read()
if 'Rpp' not in t:
    t=t.replace('''    /// Names of the passes, if''','''    /// What the role bytes of this parser mean.
    fn meaning(&self) -> &'static [u8; 256] {
        &crate::roles::NORM
    }
    /// Names of the passes, if''',1)
    b=t.index('pub fn all()')
    new=''
    for ty,mod in (('Rpp','rp'),('Rpp2','rp2'),('Rpp3','rp3'),('Rpp4','rp4')):
        new+=f'''#[derive(Default)]
pub struct {ty}(pub crate::{mod}::Rp);
impl Parser for {ty} {{
    fn name(&self) -> &'static str {{
        "{mod}"
    }}
    fn reserve(&mut self, n: usize) {{
        self.0.reserve(n);
    }}
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {{
        self.0.parse(t, out).is_ok()
    }}
    fn meaning(&self) -> &'static [u8; 256] {{
        &crate::{mod}::ROLE
    }}
}}

'''
    new+='''#[derive(Default)]
pub struct Rpl(crate::rp::Rp);
impl Parser for Rpl {
    fn name(&self) -> &'static str {
        "pl"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.first_pass(t, out);
        true
    }
}

'''
    t=t[:b]+new+t[b:]
    t=t.replace("Box::<Ral>::default(),","Box::<Ral>::default(), Box::<Rpp>::default(), Box::<Rpp2>::default(), Box::<Rpp3>::default(), Box::<Rpp4>::default(), Box::<Rpl>::default(),").replace('"al" | "ra3" | "ra4"','"al" | "ra3" | "ra4" | "rp2" | "rp3" | "rp4" | "pl"')
    open(R+'src/parsers.rs','w').write(t)
t=open(R+'src/bin/cmp.rs').read()
t=t.replace('let r = NORM[b.role[i] as usize];','let r = p.meaning()[b.role[i] as usize];')
open(R+'src/bin/cmp.rs','w').write(t)
