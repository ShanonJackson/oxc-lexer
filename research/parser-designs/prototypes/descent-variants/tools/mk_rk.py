"""One-time port of rz.rs to rk.rs: the engine of tools/rk_ops.rs walks a list of events instead of all tokens."""
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/rz.rs').read()
ops=open(R+'tools/rk_ops.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
i=s.index('use crate::kinds::*;')
s='''//! Recursive descent, third generation with a condensed list of tokens: `rz`, but the first pass drops the tokens that nothing is
//! decided about. A simple operand (`a`, `1`, `this`, `a.b.c`) becomes a bit in the class of the token behind it, "an operand ends in front of me".
//! What is left are the *events*, about one for two tokens: their classes and positions lie next to each other, so the parser no longer has to
//! know the length of an operand before it can look at what follows.
//!
//! * Every place in the grammar has a table: what to do about the next event, by its class. The table of the current place is the
//!   "return address": a step ends with a jump through it (`become`, a guaranteed tail call), so no step asks where it is.
//! * All state lives in registers; whatever is rare is in a function of its own and costs the frequent steps nothing.
//! * Blocks and functions are entries on the explicit stack. Only rare constructs still call each other.
//!
//! Needs the unstable features `explicit_tail_calls` and `rust_preserve_none_cc`.
'''+s[i:]
s=s.replace('Rz','Rk')
one('macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }\n','macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }\n'+'''/// Whether a token of this class is an operand of its own.
macro_rules! leaf { ($x:expr) => { ($x & 0x7F).wrapping_sub(c::TPL) <= c::THIS - c::TPL }; }
''')
one('''/// Set in a class of the `act` lane: the token is not a simple operand but this itself.
const SELF: u8 = 0x80;''','''/// Set in the class of an event: a simple operand, or the name behind a dot, is directly in front of it.
const E: u8 = 0x80;''')
one('''    act: *const u8,
    skip: *const u8,
    k: *const u8,''','''    cls: *mut u8,
    pos: *const u32,
    /// By 32 tokens: a bit for each one that is an event, and the number of events before them.
    rank: *const u64,
    k: *const u8,''')
one('''            act: null(),
            skip: null(),
''','''            cls: null_mut(),
            pos: null(),
            rank: null(),
''')
one('''    lanes: Vec<u8>,
}''','''    classes: Vec<u8>,
    positions: Vec<u32>,
    ranks: Vec<u64>,
}''')
one('''            lanes: Vec::new(),
''','''            classes: Vec::new(),
            positions: Vec::new(),
            ranks: Vec::new(),
''')
one('''            self.lanes = vec![0; 2 * (n + 256)];
''','''            self.classes = vec![0; n + 128];
            self.positions = vec![0; n + 128];
            self.ranks = vec![0; n / 32 + 8];
''')
one('''        let room = self.lanes.len() / 2;
        self.role = out.role.as_mut_ptr();''','''        self.role = out.role.as_mut_ptr();''')
one('''        self.act = self.lanes.as_ptr();
        self.skip = self.lanes[room..].as_ptr();
''','''        self.cls = self.classes.as_mut_ptr();
        self.pos = self.positions.as_ptr();
        self.rank = self.ranks.as_ptr();
''')
one('''            Self::lanes(self.k, self.role, self.lanes.as_mut_ptr(), room, self.n);
''','''            if !Self::scan(self.k, self.role, self.cls, self.positions.as_mut_ptr(), self.ranks.as_mut_ptr(), self.n) {
                return Err(self.dot());
            }
''')
a=s.index("    /// The first pass alone, for measuring."); z=s.index("    /// Classes again for tokens that are read a second time.")
s=s[:a]+'''    /// The first pass alone, for measuring.
    pub fn first_pass(&mut self, t: &Tape, out: &mut Out) {
        self.reserve(t.n);
        unsafe { Self::scan(t.padded_kinds(), out.role.as_mut_ptr(), self.classes.as_mut_ptr(), self.positions.as_mut_ptr(), self.ranks.as_mut_ptr(), t.n) };
    }

    /// Classes of all tokens, names behind a dot recognised, and the list of events. False if something else than a name follows a dot.
    #[inline(never)]
    unsafe fn scan(k: *const u8, role: *mut u8, cls: *mut u8, pos: *mut u32, rank: *mut u64, n: usize) -> bool {
        unsafe {
            use crate::simd::b;
            let mut before = _mm256_setzero_si256();
            let mut bad = _mm256_setzero_si256();
            let mut count = 0;
            let mut i = 0;
            while i < n + 8 {
                let x = ld(k.add(i));
                let last = ld(k.add(i).sub(1));
                // Identifiers and private names, plain or escaped, and keywords
                let y = and(x, b(!16));
                let word = or(or(eq(y, b(Ident)), eq(y, b(PrivateIdent))), _mm256_cmpgt_epi8(_mm256_setzero_si256(), x));
                let dot = eq(last, b(Dot));
                bad = or(bad, _mm256_andnot_si256(word, dot));
                let name = and(dot, word);
                let other_name = and(eq(last, b(OptionalChain)), word);
                let c = sel(sel(lut_kind(&RC, x), b(c::NAME), name), b(c::QNAME), other_name);
                sv(role.add(i), c);
                let y = sub(c, b(c::TPL));
                let leaf = eq(min(y, b(c::THIS - c::TPL)), y);
                let names = or(name, other_name);
                let ends = or(leaf, names);
                // An operand or name is directly in front.
                let e = _mm256_alignr_epi8::<15>(ends, _mm256_permute2x128_si256::<0x21>(before, ends));
                before = ends;
                // Nothing is decided about names, operands that do not follow another one, and the dots in between.
                let quiet = or(or(names, _mm256_andnot_si256(e, leaf)), and(e, eq(c, b(c::DOT))));
                let mut classes = [0u64; 4];
                let mut events = [0u64; 4];
                sv(classes.as_mut_ptr().cast(), or(c, and(e, b(E))));
                let event = eq(quiet, _mm256_setzero_si256());
                sv(events.as_mut_ptr().cast(), event);
                *rank.add(i / 32) = count as u64 | (_mm256_movemask_epi8(event) as u32 as u64) << 32;
                let base = _mm256_set1_epi32(i as i32);
                for g in 0..4 {
                    let m = events[g];
                    cls.add(count).cast::<u64>().write_unaligned(_pext_u64(classes[g], m));
                    let at = _pext_u64(0x0706_0504_0302_0100 + 0x0808_0808_0808_0808 * g as u64, m);
                    _mm256_storeu_si256(pos.add(count).cast(), _mm256_add_epi32(base, _mm256_cvtepu8_epi32(_mm_cvtsi64_si128(at as i64))));
                    count += m.count_ones() as usize / 8;
                }
                i += 32;
            }
            for j in 0..32 {
                *role.add(n + j) = c::EOF;
            }
            _mm256_testz_si256(bad, bad) != 0
        }
    }
    /// Where a dot has no name behind it.
    #[cold]
    unsafe fn dot(&self) -> usize {
        unsafe { (1..self.n).find(|&i| get!(self, i) != c::NAME && k!(self, i - 1) == Dot).unwrap_or(self.n) }
    }
'''+s[z:]
one('''                set!(self, i, v);
            }
        }
    }''','''                set!(self, i, v);
            }
            // The mark at the first token of a statement may be gone.
            for ev in self.seek(from.max(1))..self.seek(to) {
                let i = *self.pos.add(ev) as usize;
                let before = get!(self, i - 1);
                *self.cls.add(ev) = get!(self, i) | if leaf!(before) || matches!(before, c::NAME | c::QNAME) { E } else { 0 };
            }
        }
    }''')
a=s.index("    // ------------------------------------------------------------------------------------------ the engine"); z=s.index("    /// An assignment expression, up to whatever ends it.")
s=s[:a]+ops+'\n'+s[z:]
open(R+'src/rk.rs','w').write(s)
t=open(R+'src/lib.rs').read()
if 'pub mod rk;' not in t:
    t+='pub mod rk;\n#[path = "rk.rs"]\npub mod rk2;\n'
    open(R+'src/lib.rs','w').write(t)
t=open(R+'src/parsers.rs').read()
if 'Rkp' not in t:
    b=t.index('pub fn all()')
    new=''
    for ty,mod in (('Rkp','rk'),('Rkp2','rk2')):
        new+=f'''#[derive(Default)]
pub struct {ty}(pub crate::{mod}::Rk);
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
    # the first passes alone
    for ty,mod,name in (('Rzl','rz','zl'),('Rkl','rk','kl')):
        st='Rz' if mod=='rz' else 'Rk'
        new+=f'''#[derive(Default)]
pub struct {ty}(crate::{mod}::{st});
impl Parser for {ty} {{
    fn name(&self) -> &'static str {{
        "{name}"
    }}
    fn reserve(&mut self, n: usize) {{
        self.0.reserve(n);
    }}
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {{
        self.0.first_pass(t, out);
        true
    }}
}}

'''
    t=t[:b]+new+t[b:]
    t=t.replace("Box::<Rzp2>::default(),","Box::<Rzp2>::default(), Box::<Rkp>::default(), Box::<Rkp2>::default(), Box::<Rzl>::default(), Box::<Rkl>::default(),").replace('"rj2" | "rz2"','"rj2" | "rz2" | "rk2" | "zl" | "kl"')
    open(R+'src/parsers.rs','w').write(t)
