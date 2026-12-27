import re
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
ry=open(R+'src/ry.rs').read()
head=open(R+'tools/rh_head.rs').read()
scan=open(R+'tools/rh_scan.rs').read()
run=open(R+'tools/rh_run.rs').read()
# ---- consts with the bit
head=head.replace('''/// In a class: an operand may end with this token.''','''/// Not a class: an object member starts behind the token.
const MEMBER: u8 = 0x7E;

/// In a class: an operand may end with this token.''')
names=['LP','LB','LC','TH','CASE','EOF','RP','RB','RC','TT','COLON','SEMI','TM','EQ','ASOP','ARROW','QUES','CM','OROR','MUL','IN','POW','UNOP','TPL','ID','STR','NUM','LIT','THIS',
 'FN','VAR','RETURN','IF','FOR','WHILE','WITH','EXTENDS','INCDEC','DOT','QDOT']
head+='''
/// Classes with the bit `E`.
mod e {
    use super::{E, c};
    macro_rules! consts { ($($n:ident)+) => { $(pub const $n: u8 = c::$n | E;)+ } }
    consts!(%s);
}

/// What cannot start a statement although `scan` may have taken it for the next piece of the one before: by class with `E`.
static GOES_ON: [bool; 256] = {
    let mut t = [false; 256];
    let mut i = 0;
    while i < 128 {
        let x = i as u8;
        t[i | E as usize] = matches!(x, c::LP | c::LB | c::ADD | c::TPL | c::TH | c::INCDEC | c::OROR..=c::POW | c::DOT | c::QDOT | c::EQ | c::ASOP | c::ARROW | c::QUES | c::CM);
        i += 1;
    }
    t
};
/// What may stand in front of an operand that is assigned to or becomes a parameter.
static FRONT: [bool; 128] = {
    let mut t = [true; 128];
    let mut i = 0;
    while i < 128 {
        t[i] = !matches!(i as u8, c::OROR..=c::AWAIT | c::NEW | c::INCDEC | c::DOT | c::QDOT | c::EXTENDS);
        i += 1;
    }
    t
};
''' % ' '.join(names)
# ---- frames and levels of ry
a=ry.index('const NO: u32 = u32::MAX;'); z=ry.index('pub struct Ry {')
frames=ry[a:z]
frames=re.sub(r'/// Set in a class of the `act` lane.*?\nconst SELF: u8 = 0x80;\n','',frames,flags=re.S)
struct='''
pub struct Rh {
    role: *mut u8,
    link: *mut u32,
    /// Class of each token, with `E` where an operand ends in front of it.
    code: *mut u8,
    k: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    err: u32,
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    ctx: u32,
    /// The stacks as they are outside of the function being called.
    top: *mut u64,
    fs: *mut Frame,
    pending: Vec<u64>,
    frames: Vec<Frame>,
    lanes: Vec<u8>,
    /// Tokens the descent has to look at: `position << 8 | class`.
    events: Vec<u32>,
    /// Which tokens are events, 64 to a word, and the number of events before the word.
    masks: Vec<u64>,
    ranks: Vec<u32>,
    /// Events `run` jumped on, for experiments: position in the list and the event.
    #[cfg(feature = "trace")]
    pub trace: Vec<(u32, u32)>,
}
impl Default for Rh {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
            code: null_mut(),
            k: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NO,
            cover: NO,
            ctx: 0,
            top: null_mut(),
            fs: null_mut(),
            pending: Vec::new(),
            frames: Vec::new(),
            lanes: Vec::new(),
            events: Vec::new(),
            masks: Vec::new(),
            ranks: Vec::new(),
            #[cfg(feature = "trace")]
            trace: Vec::new(),
        }
    }
}

macro_rules! k { ($s:expr, $i:expr) => { *$s.k.add($i) }; }
/// Class of a token.
macro_rules! cls { ($s:expr, $i:expr) => { *$s.code.add($i) & !E }; }
macro_rules! get { ($s:expr, $i:expr) => { *$s.role.add($i) }; }
macro_rules! set { ($s:expr, $i:expr, $r:expr) => { *$s.role.add($i) = $r }; }
macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; }
macro_rules! is { ($k:expr, $w:expr) => { *IS.as_ptr().add($k as usize) & $w != 0 }; }
/// Position and level of a waiting entry.
macro_rules! pos { ($t:expr) => { *($t).cast::<u32>() as usize }; }
macro_rules! lv { ($t:expr) => { *($t).cast::<u32>().add(1) }; }

/// Events keep positions in 24 bits.
const MOST: usize = 1 << 24;

impl Rh {
    pub fn reserve(&mut self, n: usize) {
        if self.pending.len() < n + 64 {
            self.pending = vec![0; n + 64];
            self.frames = vec![Frame { fp: std::ptr::null_mut(), kind: 0 }; n + 16];
            self.lanes = vec![c::SEMI; n + 320];
            self.events = vec![0; n + 256];
            self.masks = vec![0; n / 64 + 4];
            self.ranks = vec![0; n / 64 + 4];
        }
    }

    fn set_up(&mut self, t: &Tape, out: &mut Out) {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64 && t.n < MOST - 64);
        self.reserve(t.n);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        self.code = self.lanes[64..].as_mut_ptr();
        self.k = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
    }

    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        self.set_up(t, out);
        self.err = NO;
        self.cover = NO;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        self.fs = self.frames.as_mut_ptr();
        // Links written for nobody go to a slot behind the last token.
        self.pending[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes were checked to be long enough; the lanes end in `EOF`, which every loop stops at.
        unsafe {
            self.top = self.pending.as_mut_ptr().add(7);
            self.scan();
            self.run::<true>(0, PROGRAM);
            if self.cover != NO {
                let c = self.cover as usize;
                self.fail(c);
            }
        }
        if self.err != NO { Err(self.err as usize) } else { Ok(()) }
    }

    /// The first pass alone, for measuring.
    pub fn first_pass(&mut self, t: &Tape, out: &mut Out) {
        self.set_up(t, out);
        unsafe { self.scan() }
    }
    pub fn code_at(&self, i: usize) -> u8 {
        self.lanes[64 + i]
    }
    pub fn is_event(&self, i: usize) -> bool {
        self.masks[i / 64] >> (i % 64) & 1 != 0
    }

'''
a=ry.index('    #[cold]\n    #[inline(never)]\n    fn fail('); z=ry.index('    // ------------------------------------------------------------------------------------------ the loop')
common=ry[a:z]
a=ry.index('    // ------------------------------------------------------------------------------------------ expressions, the rest')
rest=ry[a:]
rest=rest.replace('c::COMMA','c::CM')
rest=re.sub(r'get!\((self, [^()]*?)\) (==|!=) c::',r'cls!(\1) \2 c::',rest)
rest=re.sub(r'match get!\((self, [^()]*?)\) \{',r'match cls!(\1) {',rest)
rest=re.sub(r'let x = get!\((self, [^()]*?)\);',r'let x = cls!(\1);',rest)
rest=re.sub(r'!matches!\(get!\(self, p \+ 1\), c::DOT',r'!matches!(cls!(self, p + 1), c::DOT',rest)
# the names of a parameter list are matched against roles
i=rest.index('const NAMES: [u8; 16]'); j=rest.index(';',rest.index('= [',i))
rest=rest[:i]+rest[i:j].replace('c::CM','SEP')+rest[j:]
rest=rest.replace('''                    c::DEFAULT => q += 1,
''','''                    c::DEFAULT => {
                        set!(self, q, DEFAULT_CASE);
                        q += 1;
                    }
''')
a=rest.index('    /// Whether the operand that starts at `i` stands alone'); z=rest.index('    /// The group from `open` to `end` turned out')
rest=rest[:a]+rest[z:]
def cut_out(text, old, new='', count=1):
    assert text.count(old) >= 1, old
    return text.replace(old, new, count)
# `scan` has written the links of the commas already, and those behind the list too.
rest=cut_out(rest,"""                let step = _mm256_add_epi32(_mm256_set1_epi32(at as i32 + 2), _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7));
                _mm256_storeu_si256(self.link.add(at).cast(), step);
                _mm256_storeu_si256(self.link.add(at + 8).cast(), _mm256_add_epi32(step, _mm256_set1_epi32(8)));
""")
rest=cut_out(rest,"""            set!(self, p, COMPUTED);
""","""            set!(self, p, COMPUTED);
            if *self.masks.as_ptr().add(p / 64) >> (p % 64) & 1 == 0 {
                // Behind an operand for `scan`, and settled
                return *self.link.add(p) as usize + 1;
            }
""")
again='''    /// The roles `scan` gave, again, for tokens that are read a second time.
    #[inline(never)]
    unsafe fn again(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                let v = *self.code.add(i);
                let x = v & !E;
                let r = if x <= c::TH { x + OPENS[(x | (v >> 5 & 4)) as usize] } else if x == c::CM { SEP } else { x };
                set!(self, i, r);
            }
        }
    }

'''
s=head
s=s.replace('use core::arch::x86_64::*;\nuse oxc_span::Span;','use core::arch::x86_64::*;\nuse oxc_span::Span;')
s+='\n'+frames+struct+scan.replace('let code = self.lanes.as_mut_ptr();','let code = self.code;')+'\n'+again+common+run+'\n'+rest
s=s.replace("impl Rh {\n    pub fn reserve","#[inline(always)]\nunsafe fn shl4(v: V) -> V {\n    unsafe { and(_mm256_slli_epi16::<4>(v), b(0xF0)) }\n}\n\nimpl Rh {\n    pub fn reserve",1)
open(R+'src/rh.rs','w').write(s)
p=open(R+'src/parsers.rs').read()
if 'struct Rhp' not in p:
    b=p.index('pub fn all()')
    p=p[:b]+'''#[derive(Default)]
pub struct Rhp(pub crate::rh::Rh);
impl Parser for Rhp {
    fn name(&self) -> &'static str {
        "rh"
    }
    fn reserve(&mut self, n: usize) {
        self.0.reserve(n);
    }
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {
        self.0.parse(t, out).is_ok()
    }
}

'''+p[b:]
    p=p.replace("Box::<Rs>::default()];","Box::<Rs>::default(), Box::<Rhp>::default()];")
    open(R+'src/parsers.rs','w').write(p)
