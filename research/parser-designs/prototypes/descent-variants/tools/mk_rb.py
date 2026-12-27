"""rb.rs from rp.rs: every step knows two events ahead."""
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/rp.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
s=s.replace('Rp','Rb')
one('''//! * Every step knows the code and position of the next event when it starts, and what will be done about it if the place stays the same,
//!   so a jump that the processor guessed wrong is found out early.
''','''//! * Every step knows the positions of the next two events when it starts, and what will be done about them if the place stays the same, so
//!   a jump that the processor guessed wrong is found out early.
''')
one('self.lanes = vec![0; n + 260];','self.lanes = vec![0; n + 270];')
one('self.info = self.lanes[4..].as_ptr();','self.info = self.lanes[12..].as_ptr();')
s=s.replace('self.lanes.as_mut_ptr().add(4)','self.lanes.as_mut_ptr().add(12)')
# state
a=s.index('    tab: *const E,\n    up: *const E,\n}\nimpl St {')
one('''    tab: *const E,
    up: *const E,
}
impl St {''','''    tab: *const E,
    up: *const E,
    /// The event behind `q`, and what to do about it in this place
    q2: usize,
    h2: F,
}
impl St {''')
one('''    /// Everything else, for the rare steps: the pointer lies in front of `info`. The ABI has twelve registers for arguments, and the jump
    /// needs one of them.
''','''    /// Everything else, for the rare steps: the pointer lies in front of `info`, together with `role` and `link`. The ABI has twelve
    /// registers for arguments, and the jump needs one of them.
''')
one('type Step = unsafe extern "rust-preserve-none" fn(*mut u8, *mut u32, *const u16, usize, usize, usize, F, *mut u64, *mut u64, *const E, *const E) -> usize;',
 'type Step = unsafe extern "rust-preserve-none" fn(*const u16, usize, usize, usize, F, usize, F, *mut u64, *mut u64, *const E, *const E) -> usize;')
one('''            role: *mut u8, link: *mut u32, info: *const u16, p: usize, q: usize, c: usize, h: F, top: *mut u64, fp: *mut u64,
            tab: *const E, up: *const E,
        ) -> usize {
            #[allow(unused_mut)]
            let mut $z = St { role, link, info, p, q, c, h, top, fp, tab, up };
''','''            info: *const u16, p: usize, q: usize, c: usize, h: F, q2: usize, h2: F, top: *mut u64, fp: *mut u64,
            tab: *const E, up: *const E,
        ) -> usize {
            let (role, link) = unsafe { (*info.cast::<*mut u8>().sub(2), *info.cast::<*mut u32>().sub(3)) };
            #[allow(unused_mut)]
            let mut $z = St { role, link, info, p, q, c, h, top, fp, tab, up, q2, h2 };
''')
one('become $f($z.role, $z.link, $z.info, $z.p, $z.q, $z.c, $z.h, $z.top, $z.fp, $z.tab, $z.up)','become $f($z.info, $z.p, $z.q, $z.c, $z.h, $z.q2, $z.h2, $z.top, $z.fp, $z.tab, $z.up)')
a=s.index('/// On to the next event, which `$f` takes care of.'); b=s.index('/// `p` does not continue the expression.')
s=s[:a]+'''/// What the first pass wrote for a token that an operand is due at: the code of the event behind that, and how far it is from the token before.
macro_rules! code { ($z:ident, $i:expr) => { chain!(*$z.info.add($i) as usize & 0x1FF, 5) }; }
macro_rules! len { ($z:ident, $i:expr) => { chain!(chain!(*$z.info.add($i).cast::<u8>().add(1) as usize, 5), 6) }; }
/// On to the next event, which `$f` takes care of. Finds the third one from here and prepares what will probably be done about it.
/// `$h`: what will be done about the second one.
macro_rules! next { ($z:ident, $f:expr, $h:expr) => {{
    let f = $f;
    let (q, q2) = ($z.q, $z.q2);
    $z.p = q;
    $z.q = q2;
    $z.c = code!($z, q + 1);
    $z.h = $h;
    $z.q2 = q2 + len!($z, q2 + 1);
    $z.h2 = entry!($z.tab.add(code!($z, q2 + 1)));
    let f = hold_back!(f);
    go!($z, f.0)
}}; }
/// On to the next event; `$then` tells what to do about it if that is known, `$f` if not.
macro_rules! then { ($z:ident, $then:expr, $f:expr, $h:expr) => {{
    if $then != 0 {
        next!($z, const { THEN[$then] }, $h)
    }
    next!($z, $f, $h)
}}; }
/// An operand is due behind `p`, and the place is still the same.
macro_rules! same {
    ($z:ident) => { next!($z, $z.h, $z.h2) };
    ($z:ident, $then:expr) => { then!($z, $then, $z.h, $z.h2) };
}
/// An operand is due behind `p`; the place is new.
macro_rules! operand {
    ($z:ident) => { next!($z, entry!($z.tab.add($z.c)), entry!($z.tab.add($z.c))) };
    ($z:ident, $then:expr) => { then!($z, $then, entry!($z.tab.add($z.c)), entry!($z.tab.add($z.c))) };
}
/// An operand ended with `p`.
macro_rules! after {
    ($z:ident) => { next!($z, entry!($z.tab.add($z.c + C)), entry!($z.tab.add($z.c))) };
    ($z:ident, $then:expr) => { then!($z, $then, entry!($z.tab.add($z.c + C)), entry!($z.tab.add($z.c))) };
}
/// A statement starts behind `p`; `fp` is `top`.
macro_rules! statement {
    ($z:ident) => { statement!($z, 0) };
    ($z:ident, $then:expr) => {{
        $z.tab = T_STMT.as_ptr();
        then!($z, $then, entry!($z.tab.add($z.c + S)), entry!($z.tab.add($z.c)))
    }};
}
/// The next event is not the one behind `p` but at or behind token `$i`.
macro_rules! from_token { ($z:ident, $i:expr) => {{
    let i = $i;
    $z.q = i - 1 + len!($z, i);
    $z.c = code!($z, i);
    $z.q2 = $z.q + len!($z, $z.q + 1);
}}; }
/// The next event is dealt with already.
macro_rules! pass { ($z:ident) => {{
    let (q, q2) = ($z.q, $z.q2);
    $z.q = q2;
    $z.c = code!($z, q + 1);
    $z.q2 = q2 + len!($z, q2 + 1);
}}; }
/// Token `$i` is the event at hand.
macro_rules! event_at { ($z:ident, $i:expr) => {{
    $z.p = $i;
    from_token!($z, $z.p + 1);
    $z.h = entry!($z.tab.add($z.c));
    $z.h2 = entry!($z.tab.add(code!($z, $z.q + 1)));
}}; }
'''+s[b:]
# flat brackets, `a =`, `a :`
one('''    put!(z, z.q, z.p);
    from_token!(z, z.q + 1);
''','''    put!(z, z.q, z.p);
    pass!(z);
''',2)
one('''        put!(z, z.q, z.p);
        from_token!(z, z.q + 1);
''','''        put!(z, z.q, z.p);
        pass!(z);
''')
one('''        wait!($z, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
''','''        wait!($z, LOW, $z.p + 2);
        pass!($z);
''')
one('''    if likely(*to.add(1) == Colon && is!(*to, KEYISH)) {''','''    if likely(*to.add(1) == Colon && $z.q == $z.p + 2 && is!(*to, KEYISH)) {''')
one('''        at!($z.top, LOW, $z.p + 2);
        from_token!($z, $z.p + 3);
''','''        at!($z.top, LOW, $z.p + 2);
        pass!($z);
''')
one('''    let i = z.p + 1;
    // Without an entry of its own the statement stands on one whose link is written again when that ends.
    put!(z, pos!(z.fp), i);
    z.top = z.fp.sub(own);
    from_token!(z, i);
''','''    let i = z.p + 1;
    // Without an entry of its own the statement stands on one whose link is written again when that ends.
    put!(z, pos!(z.fp), i);
    z.top = z.fp.sub(own);
    pass!(z);
''')
one('''    next!(z, entry!(z.tab.add(C + (z.c | SELF))))''','''    next!(z, entry!(z.tab.add(C + (z.c | SELF))), z.h2)''')
one('''            wait!(z, PLAIN, z.p);
            from_token!(z, z.p + 1);
            break;''','''            wait!(z, PLAIN, z.p);
            pass!(z);
            break;''')
one('''    z.tab = T_HEAD.as_ptr();
    from_token!(z, i + 1);
''','''    z.tab = T_HEAD.as_ptr();
    pass!(z);
''')
one('''    let i = z.p + 2;
    put!(z, z.p, i);
    from_token!(z, i);
''','''    let i = z.p + 2;
    put!(z, z.p, i);
    pass!(z);
''')
a=s.index('            // The first four elements hold a pointer to this parser.'); b=s.index('            self.top = outer;\n            q\n')
s=s[:a]+'''            // The first twelve elements hold `link`, `role` and a pointer to this parser. Every start of the engine writes its own: the
            // compiler may otherwise assume that the steps leave alone what `&mut self` refers to.
            let me: *mut Rb = self;
            let front = (*me).lanes.as_mut_ptr().cast::<usize>();
            front.write_unaligned(self.link as usize);
            front.add(1).write_unaligned(self.role as usize);
            front.add(2).write_unaligned(me as usize);
            let len = |i: usize| *self.info.add(i) as usize >> 8;
            let p = i.wrapping_sub(1);
            let q = p.wrapping_add(len(i));
            let q = first(self.info, p, q, *self.info.add(i) as usize & 0x1FF, F(wrong), q + len(q + 1), F(wrong), top, fp, tab, up);
'''+s[b:]
open(R+'src/rb.rs','w').write(s)
t=open(R+'src/lib.rs').read()
p=open(R+'src/parsers.rs').read()
if 'pub mod rb;' not in t:
    b=p.index('pub fn all()')
    new=''; reg=''; hid=''
    for v in ('','2','3','4'):
        t+=('' if v=='' else '#[path = "rb.rs"]\n')+f'pub mod rb{v};\n'
        new+=f'''#[derive(Default)]
pub struct Rbp{v}(pub crate::rb{v}::Rb);
impl Parser for Rbp{v} {{
    fn name(&self) -> &'static str {{
        "rb{v}"
    }}
    fn reserve(&mut self, n: usize) {{
        self.0.reserve(n);
    }}
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {{
        self.0.parse(t, out).is_ok()
    }}
    fn meaning(&self) -> &'static [u8; 256] {{
        &crate::rb{v}::ROLE
    }}
}}

'''
        reg+=f' Box::<Rbp{v}>::default(),'
        if v: hid+=f' | "rb{v}"'
    p=p[:b]+new+p[b:]
    p=p.replace('Box::<Rpl>::default(),','Box::<Rpl>::default(),'+reg,1).replace('| "pl"','| "pl"'+hid,1)
    open(R+'src/lib.rs','w').write(t); open(R+'src/parsers.rs','w').write(p)
