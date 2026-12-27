"""Adds the experiment with computed jump addresses to ra.rs (variants s and t)."""
import re
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/ra.rs').read()
assert 'SLOTS' not in s
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
s=re.sub(r'\*\$z\.tab\.add\(((?:[^()]|\([^()]*\))*)\)',r'entry!($z, \1)',s)
s=re.sub(r'\*z\.tab\.add\(((?:[^()]|\([^()]*\))*)\)',r'entry!(z, \1)',s)
one('(*$z.tab).0','entry!($z, 0).0')
names=re.findall(r'^static (T_\w+): T =',s,re.M)
s=re.sub(r'\b(T_[A-Z_]+)\.as_ptr\(\)',r'tab!(\1)',s)
s=re.sub(r'&(T_[A-Z_]+)\b',r'tab!(\1)',s)
one('unsafe fn expression(&mut self, p: usize, tab: &\'static T) -> usize','unsafe fn expression(&mut self, p: usize, tab: *const F) -> usize')
one('unsafe fn bracket(&mut self, first: Step, open: usize, tab: &\'static T) -> usize','unsafe fn bracket(&mut self, first: Step, open: usize, tab: *const F) -> usize')
s=s.replace('t.add(3), tab.as_ptr(), tab!(T_DONE)','t.add(3), tab, tab!(T_DONE)')
arms=' '.join(f'({n}) => {{ {i} }};' for i,n in enumerate(names))
lst=', '.join('&'+n for n in names)
new='''/// Variant `s`: a table is code, one `jmp` to the step in every 8 bytes. The address of an entry is then known without a load, but every
/// step begins with one more jump. Variant `t` takes the same way, with the address of the `jmp` from a table.
const SLOTS: bool = VARIANT + b'0' == b's' || VARIANT + b'0' == b't';
const LOADED: bool = VARIANT + b'0' == b't';
const SLOT_BASE: usize = 0x1000_0000 + VARIANT as usize * 0x10_0000;
const SLOT_TABLE: usize = size_of::<T>();
macro_rules! number { %s }
macro_rules! tab { ($t:ident) => {
    if SLOTS { (SLOT_BASE + if LOADED { 32 * SLOT_TABLE } else { 0 } + number!($t) * SLOT_TABLE) as *const F } else { $t.as_ptr() }
}; }
macro_rules! entry { ($z:ident, $i:expr) => {
    if SLOTS && !LOADED { core::mem::transmute::<*const F, F>($z.tab.add($i)) } else { *$z.tab.add($i) }
}; }
fn make_slots() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    unsafe extern "C" {
        fn mmap(at: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> *mut u8;
    }
    if SLOTS {
        ONCE.call_once(|| unsafe {
            // Private, anonymous, not replacing anything; readable, writable, executable
            let at = mmap(SLOT_BASE as *mut u8, 64 * SLOT_TABLE, 7, 0x10_0022, -1, 0);
            assert_eq!(at as usize, SLOT_BASE);
            for (k, t) in [%s].iter().enumerate() {
                for (i, f) in t.iter().enumerate() {
                    let slot = SLOT_BASE + k * SLOT_TABLE + i * 8;
                    let far = (f.0 as usize as i64 - (slot as i64 + 5)) as i32;
                    (slot as *mut u64).write(0xCCCC_CC00_0000_00E9 | (far as u32 as u64) << 8);
                    ((slot + 32 * SLOT_TABLE) as *mut usize).write(slot);
                }
            }
        });
    }
}
''' % (arms, lst)
one('macro_rules! go { ($z:ident, $f:expr)', new+'macro_rules! go { ($z:ident, $f:expr)')
one('        new_salt();\n        self.err = NO;','        new_salt();\n        make_slots();\n        self.err = NO;')
open(R+'src/ra.rs','w').write(s)
t=open(R+'src/lib.rs').read()
p=open(R+'src/parsers.rs').read()
if 'pub mod ras;' not in t:
    b=p.index('pub fn all()')
    new=''; reg=''; hid=''
    for v in ('s','t'):
        t+=f'#[path = "ra.rs"]\npub mod ra{v};\n'
        new+=f'''#[derive(Default)]
pub struct Rap{v}(pub crate::ra{v}::Ra);
impl Parser for Rap{v} {{
    fn name(&self) -> &'static str {{
        "ra{v}"
    }}
    fn reserve(&mut self, n: usize) {{
        self.0.reserve(n);
    }}
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {{
        self.0.parse(t, out).is_ok()
    }}
}}

'''
        reg+=f' Box::<Rap{v}>::default(),'
        hid+=f' | "ra{v}"'
    p=p[:b]+new+p[b:]
    p=p.replace('Box::<Rpl>::default(),','Box::<Rpl>::default(),'+reg,1).replace('| "pl"','| "pl"'+hid,1)
    open(R+'src/lib.rs','w').write(t); open(R+'src/parsers.rs','w').write(p)
