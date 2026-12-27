"""One-time port of ry.rs to rz.rs: the loop `run` is replaced by the engine in tools/rz_ops.rs, classes are renumbered."""
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/ry.rs').read()
ops=open(R+'tools/rz_ops.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
def cut(a,z,new=''):
    global s
    i=s.index(a); j=s.index(z,i)
    s=s[:i]+new+s[j:]
i=s.index('use crate::kinds::*;')
s='''//! Recursive descent, third generation: `ry` as steps that jump to each other.
//!
//! * Every place in the grammar has a table: what to do about the next token, by its class. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
'''+s[i:]
s=s.replace('Ry','Rz')
one('''        LP = 0, LB = 1, LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, COLON = 10, SEMI = 11, TM = 12,''',
    '''        LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, SEMI = 11, TM = 12,''')
one("LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, FN = 44, ASYNC","LIT = 40, THIS = 41, SUPER = 42, CLASS = 43, ASYNC")
one('''        DOT = 76, QDOT = 77, ERR = 79, NAME = 80, COMMA = 88, DEFAULT = 122,
        // The comma in the `act` lane: right below the infix operators.
        CM = 18,
''','''        DOT = 76, QDOT = 77, FN = 78, ERR = 79, CM = 88, COMMA = 88, COLON = 93, LP = 101, LB = 102, DEFAULT = 122,
        // A name behind `.` differs from a plain one in a single bit; a name behind `?.` cannot be assigned to.
        NAME = 44, QNAME = 103,
''')
cut('''/// Levels of waiting entries: `level''','''/// Answer of `stmt_rare`''')
cut('''#[derive(Clone, Copy)]
struct Frame {''','''pub struct Rz''')
one('''    top: *mut u64,
    fs: *mut Frame,
    pending: Vec<u64>,
    frames: Vec<Frame>,
''','''    top: *mut u64,
    pending: Vec<u64>,
''')
one('''            top: null_mut(),
            fs: null_mut(),
            pending: Vec::new(),
            frames: Vec::new(),
''','''            top: null_mut(),
            pending: Vec::new(),
''')
one("    /// The stacks as they are outside of the function being called.\n","    /// The last waiting entry, for functions that start the engine again.\n")
one('''            self.pending = vec![0; n + 64];
            self.frames = vec![Frame { fp: std::ptr::null_mut(), kind: 0 }; n + 16];
''','''            // At most four entries per token
            self.pending = vec![0; 4 * n + 64];
''')
one("if self.pending.len() < n + 64 {","if self.pending.len() < 4 * n + 64 {")
one("        self.fs = self.frames.as_mut_ptr();\n","")
one("self.run::<true>(0, PROGRAM);","self.statements(0, L_PROGRAM, self.n + 60);")
# lanes
one("            let mut c0 = sel(x, b(c::CM), eq(x, b(c::COMMA)));\n","")
one('''                let c1 = sel(x, b(c::CM), eq(x, b(c::COMMA)));
                let far = _mm256_permute2x128_si256::<0x21>(c0, c1);''','''                let far = _mm256_permute2x128_si256::<0x21>(c0, x);''')
one('''                sv(role.add(i), x);
                x = Self::classes''','''                sv(role.add(i), x);
                let c0 = x;
                x = Self::classes''')
one("                c0 = c1;\n","")
one('''            let dot = or(eq(before, crate::simd::b(Dot)), eq(before, crate::simd::b(OptionalChain)));
''','')
one('''            sel(lut_kind(&RC, x), crate::simd::b(c::NAME), and(dot, name))''','''            let y = sel(lut_kind(&RC, x), crate::simd::b(c::NAME), and(eq(before, crate::simd::b(Dot)), name));
            sel(y, crate::simd::b(c::QNAME), and(eq(before, crate::simd::b(OptionalChain)), name))''')
one('''                    v = c::NAME;
                }
                set!(self, i, v);''','''                    v = if before == Dot { c::NAME } else { c::QNAME };
                }
                set!(self, i, v);''')
# the loop
a=s.index("    // ------------------------------------------------------------------------------------------ the loop"); z=s.index("    /// Whether the operand that starts at `i` stands alone")
s=s[:a]+ops+s[z:]
# the rest
one('''                    let e = self.seq(c + 1);
                    self.close(c, e, c::RP)''','''                    self.group(c)''')
one('''                    c::LB => {
                        set!(self, q, INDEX);
                        q = self.index(q);
                    }''','''                    c::LB => q = self.index(q),''')
one('''                    c::LB => {
                        set!(self, p, INDEX);
                        p = self.index(p);
                    }''','''                    c::LB => p = self.index(p),''')
one('''                    c::QDOT => match get!(self, p + 1) {
                        c::NAME => p += 2,''','''                    c::QDOT => match get!(self, p + 1) {
                        c::QNAME => p += 2,''')
one('''                // `a?.b += 1`, `new.target += 1`
                if p >= 2 && get!(self, p - 2) == QDOT || p >= 3 && get!(self, p - 3) == META {
                    self.fail(p);
                }
                return;''','''                return;''')
one("                if what == INDEX {","                if what == c::LB {")
one("                if get!(self, open) == INDEX {","                if get!(self, open) == c::LB {")
one('''            if last == NAME {
                if get!(self, end - 2) == QDOT || get!(self, start) == META && end == start + 3 {
                    self.fail(start);
                }
                return;
            }''','''            if last == c::NAME {
                return;
            }''')
one("            if last == NAME || (last == c::ID && end == start + 1) {","            if last == c::NAME || (last == c::ID && end == start + 1) {")
one("self.run::<true>(open, BLOCK_BODY)","self.statements(open + 1, L_BLOCK, open)")
one("unsafe { self.run::<true>(p, SINGLE) }","unsafe { self.statements(p, STOP, self.n + 60) }")
one("if noin { self.run::<false>(q + 1, K_ONE_NOIN) } else { self.one(q + 1) }","self.expression(q + 1, if noin { &T_ONE_NO_IN } else { &T_ONE })")
one("self.run::<false>(q, K_SEQ_NOIN)","self.expression(q, &T_SEQ_NO_IN)")
one("self.run::<true>(q, CLAUSE)","self.statements(q, L_CLAUSE, self.n + 60)")
assert 'run::<' not in s
open(R+'src/rz.rs','w').write(s)
t=open(R+'src/lib.rs').read()
if 'pub mod rz;' not in t:
    t=t.replace('#![allow(unused_unsafe)]\n','#![allow(unused_unsafe, incomplete_features)]\n// For `rz` only; build with RUSTC_BOOTSTRAP=1.\n#![feature(explicit_tail_calls, rust_preserve_none_cc)]\n')
    t+='pub mod rz;\n'
    open(R+'src/lib.rs','w').write(t)
t=open(R+'src/roles.rs').read()
if 'classes of rz.rs' not in t:
    t=t.replace('''    t[66] = STATIC;
''','''    t[66] = STATIC;
    // classes of rz.rs
    t[2] = BLOCK;
    t[44] = NAME;
    t[101] = CALL;
    t[102] = INDEX;
    t[103] = NAME;
''')
    open(R+'src/roles.rs','w').write(t)
t=open(R+'src/parsers.rs').read()
if 'Rzp' not in t:
    b=t.index('pub fn all()')
    t=t[:b]+'''#[derive(Default)]
pub struct Rzp(pub crate::rz::Rz);
impl Parser for Rzp {
    fn name(&self) -> &'static str {
        "rz"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

'''+t[b:]
    t=t.replace("Box::<Rjp>::default(),","Box::<Rjp>::default(), Box::<Rzp>::default(),")
    open(R+'src/parsers.rs','w').write(t)
