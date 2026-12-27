"""One-time port of rz.rs to ra.rs: the engine of tools/ra_ops.rs knows the next event before it is done with the one at hand."""
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/rz.rs').read()
ops=open(R+'tools/ra_ops.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
i=s.index('use crate::kinds::*;')
s='''//! Recursive descent, third generation, looking ahead: `rz`, but every step knows the class and position of the next event when it starts,
//! and what will be done about it if the place in the grammar stays the same. The event list does not depend on decisions, so all this is
//! computed while the step in front of it runs, and a jump that the processor guessed wrong is found out up to ten cycles earlier.
//!
//! * One first pass in SIMD classifies the tokens and says for each of them which class follows if it starts a simple operand (`a`, `1`,
//!   `this`, `a.b.c`) and how far that is. Operands are never visited, only the tokens around them.
//! * Every place in the grammar has a table: what to do about the next event, by its class. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
'''+s[i:]
s=s.replace('Rz','Ra')
one('''    act: *const u8,
    skip: *const u8,
    k: *const u8,''','''    /// For each token the class behind the simple operand that it starts, or its own and `SELF`; and the length of the operand above that.
    info: *const u16,
    k: *const u8,''')
one('''            act: null(),
            skip: null(),
''','''            info: null(),
''')
one('''    lanes: Vec<u8>,
''','''    lanes: Vec<u16>,
''')
one('self.lanes = vec![0; 2 * (n + 256)];','self.lanes = vec![0; n + 260];')
one('''        let room = self.lanes.len() / 2;
        self.role = out.role.as_mut_ptr();''','''        self.role = out.role.as_mut_ptr();''')
one('''        self.act = self.lanes.as_ptr();
        self.skip = self.lanes[room..].as_ptr();
''','''        // SAFETY: the first four elements hold a pointer to this parser.
        unsafe {
            self.lanes.as_mut_ptr().cast::<*mut Ra>().write_unaligned(self);
            self.info = self.lanes.as_ptr().add(4);
        }
''')
one('Self::lanes(self.k, self.role, self.lanes.as_mut_ptr(), room, self.n);','Self::lanes(self.k, self.role, self.lanes.as_mut_ptr().add(4), self.n);')
one('''        let room = self.lanes.len() / 2;
        unsafe { Self::lanes(t.padded_kinds(), out.role.as_mut_ptr(), self.lanes.as_mut_ptr(), room, t.n) };''','''        unsafe { Self::lanes(t.padded_kinds(), out.role.as_mut_ptr(), self.lanes.as_mut_ptr().add(4), t.n) };''')
one('unsafe fn lanes(k: *const u8, role: *mut u8, act: *mut u8, room: usize, n: usize) {','unsafe fn lanes(k: *const u8, role: *mut u8, info: *mut u16, n: usize) {')
one('''            let mut x = Self::classes(k);
            let mut i = 0;''','''            let (mut x, mut names) = Self::classes(k);
            let mut i = 0;''')
one('''                let c0 = x;
                x = Self::classes(k.add(i + 32));
''','''                let (c0, name) = (x, names);
                (x, names) = Self::classes(k.add(i + 32));
''')
one('''                let leaf = eq(min(y, b(6)), y);
                let hops = _mm256_add_epi8(one, two);
                sv(act.add(i), sel(or(c0, b(SELF)), after, leaf));
                sv(act.add(room + i), and(leaf, sub(b(1), _mm256_add_epi8(hops, hops))));
''','''                // A name behind a dot counts as an operand too: the engine looks behind a dot only if the operand in front was not simple.
                let leaf = or(eq(min(y, b(6)), y), name);
                let hops = _mm256_add_epi8(one, two);
                let act = sel(or(c0, b(SELF)), after, leaf);
                let skip = and(leaf, sub(b(1), _mm256_add_epi8(hops, hops)));
                let (lo, hi) = (_mm256_unpacklo_epi8(act, skip), _mm256_unpackhi_epi8(act, skip));
                sv(info.add(i).cast(), _mm256_permute2x128_si256::<0x20>(lo, hi));
                sv(info.add(i + 16).cast(), _mm256_permute2x128_si256::<0x31>(lo, hi));
''')
one('unsafe fn classes(k: *const u8) -> V {','unsafe fn classes(k: *const u8) -> (V, V) {')
one('''            let y = sel(lut_kind(&RC, x), crate::simd::b(c::NAME), and(eq(before, crate::simd::b(Dot)), name));
            sel(y, crate::simd::b(c::QNAME), and(eq(before, crate::simd::b(OptionalChain)), name))
''','''            let (a, b) = (and(eq(before, crate::simd::b(Dot)), name), and(eq(before, crate::simd::b(OptionalChain)), name));
            (sel(sel(lut_kind(&RC, x), crate::simd::b(c::NAME), a), crate::simd::b(c::QNAME), b), or(a, b))
''')
a=s.index("    // ------------------------------------------------------------------------------------------ the engine"); z=s.index("    /// An assignment expression, up to whatever ends it.")
s=s[:a]+ops+'\n'+s[z:]
open(R+'src/ra.rs','w').write(s)
t=open(R+'src/lib.rs').read()
if 'pub mod ra;' not in t:
    t+='pub mod ra;\n#[path = "ra.rs"]\npub mod ra3;\n#[path = "ra.rs"]\npub mod ra4;\n'
    open(R+'src/lib.rs','w').write(t)
t=open(R+'src/parsers.rs').read()
if 'Rap' not in t:
    b=t.index('pub fn all()')
    new=''
    for ty,mod in (('Rap','ra'),('Rap3','ra3'),('Rap4','ra4')):
        new+=f'''#[derive(Default)]
pub struct {ty}(pub crate::{mod}::Ra);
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
}}

'''
    new+='''#[derive(Default)]
pub struct Ral(crate::ra::Ra);
impl Parser for Ral {
    fn name(&self) -> &'static str {
        "al"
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
    t=t.replace("Box::<Rkp2>::default(),","Box::<Rkp2>::default(), Box::<Rap>::default(), Box::<Rap3>::default(), Box::<Rap4>::default(), Box::<Ral>::default(),").replace('"zl" | "kl"','"zl" | "kl" | "al" | "ra3" | "ra4"')
    open(R+'src/parsers.rs','w').write(t)
