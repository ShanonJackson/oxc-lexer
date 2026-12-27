import re
p='src/rm.rs'
s=open(p).read()
def sub(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a[:100])
    s=s.replace(a,b)
# ---- table
sub('''pub struct Rm {
    role: *mut u8,''','''/// What parsing a statement of up to 15 tokens gave: its key (the `act` lane, zero behind the end), roles (zero: keep
/// what the first pass wrote), links relative to its start, and 0xFF for every token that need not be a plain identifier.
/// The last byte of `link` says how the statement ends and what else to check.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Known {
    key: [u8; 16],
    role: [u8; 16],
    link: [u8; 16],
    free: [u8; 16],
}
const LOG_KNOWN: u32 = 12;
/// Tokens a known statement may have.
const LONGEST: usize = 15;
/// It opens a block that belongs to `if` or `while`, or is the head of a function.
const M_IF: u8 = 1;
const M_WHILE: u8 = 2;
const M_FN: u8 = 3;
const M_KIND: u8 = 3;
/// It holds a whole `if`: no `else` may follow.
const M_NO_ELSE: u8 = 4;
/// It starts with `return` or `throw`: no line break may follow that.
const M_RETURN: u8 = 8;
static FIRST: [u8; 32] = {
    let mut t = [0; 32];
    let mut i = 0;
    while i < 16 {
        t[i] = 0xFF;
        i += 1;
    }
    t
};

pub struct Rm {
    /// One bit per token: `;`, `{`, `}`.
    ends: Vec<u32>,
    known: Vec<Known>,
    role: *mut u8,''')
sub('''        Self {
            role: null_mut(),''','''        Self {
            ends: Vec::new(),
            known: vec![Known { key: [0; 16], role: [0; 16], link: [0; 16], free: [0; 16] }; 1 << LOG_KNOWN],
            role: null_mut(),''')
sub('''            self.lanes = vec![0; 2 * (n + 256)];''','''            self.lanes = vec![0; 2 * (n + 256)];
            self.ends = vec![0; n / 32 + 16];''')
sub('''Self::lanes(self.k, self.role, self.lanes.as_mut_ptr(), room, self.n);''','''Self::lanes(self.k, self.role, self.lanes.as_mut_ptr(), room, self.n, self.ends.as_mut_ptr());''')
sub('''unsafe fn lanes(k: *const u8, role: *mut u8, act: *mut u8, room: usize, n: usize) {''','''unsafe fn lanes(k: *const u8, role: *mut u8, act: *mut u8, room: usize, n: usize, ends: *mut u32) {''')
sub('''                sv(role.add(i), x);
                x = Self::classes(k.add(i + 32));''','''                sv(role.add(i), x);
                *ends.add(i / 32) = crate::simd::mask(or(or(eq(x, b(c::SEMI)), eq(x, b(c::LC))), eq(x, b(c::RC))));
                x = Self::classes(k.add(i + 32));''')
# ---- probe
sub('''            let mut lim = (kind >> 16) as u8;

            macro_rules! leave''','''            let mut lim = (kind >> 16) as u8;
            let ends = self.ends.as_ptr().cast::<u8>();
            let known = self.known.as_mut_ptr();
            // The last statement that was not in the table: where it starts and ends, and the stack before it.
            let (mut from, mut till, mut low) = (0, 0, top);

            macro_rules! leave''')
sub('''                                lim = c::OROR;
                                let y = *act.add(p);
                                if y >= SELF {
                                    match y & 0x7F {''','''                                lim = c::OROR;
                                let len = (ends.add(p >> 3).cast::<u64>().read_unaligned() >> (p & 7)).trailing_zeros() as usize;
                                if len.wrapping_sub(2) < LONGEST - 2 && p >= till {
                                    let key = _mm_and_si128(_mm_loadu_si128(act.add(p).cast()), _mm_loadu_si128(FIRST.as_ptr().add(15 - len).cast()));
                                    let slot = known.add(Self::slot(key));
                                    let e = slot.cast::<__m128i>();
                                    let now = _mm_loadu_si128(role.add(p).cast());
                                    let plain = _mm_or_si128(_mm_cmpeq_epi8(now, _mm_set1_epi8(c::ID as i8)), _mm_load_si128(e.add(3)));
                                    if _mm_movemask_epi8(_mm_and_si128(_mm_cmpeq_epi8(key, _mm_load_si128(e)), plain)) == 0xFFFF {
                                        let how = (*slot).link[15];
                                        if likely(how & (M_NO_ELSE | M_RETURN) == 0
                                            || !(how & M_NO_ELSE != 0 && *act.add(p + len + 1) == c::ELSE | SELF || how & M_RETURN != 0 && self.nl(p + 1)))
                                        {
                                            let new = _mm_load_si128(e.add(1));
                                            _mm_storeu_si128(role.add(p).cast(), _mm_blendv_epi8(new, now, _mm_cmpeq_epi8(new, _mm_setzero_si128())));
                                            let start = _mm256_set1_epi32(p as i32);
                                            let l = e.add(2).cast::<u8>();
                                            _mm256_storeu_si256(link.add(p).cast(), _mm256_add_epi32(start, _mm256_cvtepu8_epi32(_mm_loadl_epi64(l.cast()))));
                                            _mm256_storeu_si256(link.add(p + 8).cast(), _mm256_add_epi32(start, _mm256_cvtepu8_epi32(_mm_loadl_epi64(l.add(8).cast()))));
                                            let how = how & M_KIND;
                                            *top.add(1) = (if how == M_IF { IF_THEN } else { PLAIN } as u64) << 32 | p as u64;
                                            *top.add(2) = (p + len) as u64;
                                            top = top.add(2 * (how != 0) as usize);
                                            p += len + 1;
                                            if how == M_FN {
                                                *fs = Frame { fp, kind: 0, ctx: self.ctx };
                                                fs = fs.add(1);
                                                self.ctx = 0;
                                            }
                                            break 'one;
                                        }
                                    } else {
                                        from = p;
                                        till = p + len + 1;
                                        low = top;
                                    }
                                }
                                let y = *act.add(p);
                                if y >= SELF {
                                    match y & 0x7F {''')
# ---- fill
sub('''                *top = $i as u64;
                p = $i + 1;
                continue 'stmts;''','''                *top = $i as u64;
                p = $i + 1;
                if p == till && top == low.add(2) && pos!(low.add(1)) == from {
                    self.learn(from, till, if *act.add(from) == c::IF | SELF { M_IF } else { M_WHILE });
                }
                continue 'stmts;''')
sub('''                *top = q as u64;
                p = q + 1;
                continue 'stmts;''','''                *top = q as u64;
                p = q + 1;
                if p == till && top == low.add(2) && pos!(low.add(1)) == from && old == 0 {
                    self.learn(from, till, M_FN);
                }
                continue 'stmts;''')
i=s.index("                put!(pos!(top), p);\n                top = top.sub((lv!(top) == PLAIN) as usize);")
j=s.index("    // ------------------------------------------------------------------------------------------ expressions, the rest")
tail=s[i:j]
tail=tail.replace('''                        put!(pos!(top), p);
                        top = top.sub(1);
                    }
                }
''','''                        put!(pos!(top), p);
                        top = top.sub(1);
                    }
                }
                if STMTS && p == till && top == low {
                    self.learn(from, till, 0);
                }
''')
s=s[:i]+tail+s[j:]
# a line break ended a statement: what was read depends on more than the classes
s=s.replace('''                                if self.nl(p) {
                                    break 'one;
                                }''','''                                if self.nl(p) {
                                    till = 0;
                                    break 'one;
                                }''')
s=s.replace('''                                    if self.nl(p) {
                                        break 'one;
                                    }''','''                                    if self.nl(p) {
                                        till = 0;
                                        break 'one;
                                    }''')
sub('''                                            if matches!(y ^ SELF, c::SEMI | c::RC | c::EOF) || self.nl(p + 1) {
''','''                                            if matches!(y ^ SELF, c::SEMI | c::RC | c::EOF) || self.nl(p + 1) {
                                                till = 0;
''')
sub('''    #[cold]
    #[inline(never)]
    fn fail(''','''    #[inline(always)]
    unsafe fn slot(key: __m128i) -> usize {
        unsafe {
            let h = _mm_crc32_u64(_mm_cvtsi128_si64(key) as u64, _mm_extract_epi64::<1>(key) as u64) as u32;
            (h >> (32 - LOG_KNOWN)) as usize
        }
    }
    /// Remembers the statement `from..till`, which was parsed just now, unless its meaning depends on more than the classes.
    #[inline(never)]
    unsafe fn learn(&mut self, from: usize, till: usize, how: u8) {
        unsafe {
            let len = till - from;
            debug_assert!(len <= LONGEST);
            if self.err != NO || self.cover != NO {
                return;
            }
            let mut e = Known { key: [0; 16], role: [0; 16], link: [0; 16], free: [0xFF; 16] };
            let mut meta = how;
            for i in 0..len {
                let x = *self.act.add(from + i);
                e.key[i] = x;
                let r = get!(self, from + i);
                let class = RC[k!(self, from + i) as usize];
                match class {
                    c::AWAIT | c::YIELD | c::ASYNC | c::LET | c::STATIC | c::IMPORT | c::EXPORT | c::CLASS | c::INCDEC | c::ERR | c::CASE | c::DEFAULT
                    | c::FOR | c::BREAK | c::CONTINUE | c::DO | c::ELSE | c::TRY | c::SWITCH | c::NEW | c::TM | c::TT | c::TH => return,
                    c::IF if how == 0 => meta |= M_NO_ELSE,
                    c::RETURN | c::THROW if r != c::NAME => {
                        if i != 0 {
                            return;
                        }
                        meta |= M_RETURN;
                    }
                    _ => {}
                }
                if r == LABEL || r == LABEL_COLON {
                    return;
                }
                if !matches!(r, c::TPL..=c::THIS) {
                    e.role[i] = r;
                }
                if class == c::ID && r != c::NAME && (r != c::ID || matches!(get!(self, from + i + 1), c::EQ | c::ASOP | INIT | ARROW)) {
                    e.free[i] = 0;
                }
                if HAS_LINK[NORM[r as usize] as usize] && !(how != 0 && (i == 0 || i == len - 1)) {
                    let l = (link!(self, from + i) as usize).wrapping_sub(from);
                    if l > LONGEST {
                        return;
                    }
                    e.link[i] = l as u8;
                }
            }
            e.link[15] = meta;
            let key = _mm_loadu_si128(e.key.as_ptr().cast());
            *self.known.as_mut_ptr().add(Self::slot(key)) = e;
        }
    }

    #[cold]
    #[inline(never)]
    fn fail(''')
s=s.replace('macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; }','macro_rules! link { ($s:expr, $i:expr, $e:expr) => { *$s.link.add($i) = $e as u32 }; ($s:expr, $i:expr) => { *$s.link.add($i) }; }')
open(p,'w').write(s)
