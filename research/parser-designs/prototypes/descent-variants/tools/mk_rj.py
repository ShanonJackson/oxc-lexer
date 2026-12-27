"""One-time port of ri.rs to rj.rs: the loop of `run` becomes `step`, one event at a time, and the short ways of tools/rj_run.rs go in front."""
import re
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/ri.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
s=s.replace('Ri','Rj').replace('`ri`','`rj`').replace('`ri2`','`rj2`')
a=s.index("    /// With `STMTS`: statements, as `mode` says."); z=s.index("            macro_rules! leave { ($q:expr) => {{",a)
s=s[:a]+'''    /// Handles one event completely. The state comes and goes in `st`; `MORE` means go on, else the caller returns the answer.
    #[cold]
    #[inline(never)]
    unsafe fn step<const STMTS: bool>(&mut self, st: &mut State) -> usize {
        unsafe {
            let role = self.role;
            let link = self.link;
            let code = self.code;
            let State { mut ev, mut top, mut fp, mut fs, outer, outer_fs, mut first, mut kind, mode, mut w } = *st;
            let base = outer.add(1);

'''+s[z:]
a=s.index("            if !STMTS && kind == K_OBJ {\n                w = (at << 8)"); z=s.index("            'next: loop {",a)
s=s[:a]+s[z:]
one('''                    w = ahead;
                    ev = ev.add(1);
                    continue 'next;''','''                    w = ahead;
                    ev = ev.add(1);
                    break 'next;''')
one('''                    w = *ev;
                    ev = ev.add(1);
                    continue 'next;''','''                    w = *ev;
                    ev = ev.add(1);
                    break 'next;''')
one("            'next: loop {","            'next: {")
one('''                #[cfg(feature = "trace")]
                self.trace.push((ev.offset_from(self.events.as_ptr()) as u32 - 1, w));
''','')
a=s.index("    /// Operators that wait on the stack end at settled ones between")
b=s.rindex("            }\n        }\n    }\n",0,a)
s=s[:b]+'''            }
            *st = State { ev, top, fp, fs, outer, outer_fs, first, kind, mode, w };
            MORE
        }
    }

'''+s[a:]
s=s.replace("if ALT && likely(top != base)","if likely(top != base)")
one('''                    if ALT {
                        *role.add(q) = BLOCK;
                        wait!(0, q);
                        fp = top;
                        kind = K_STMT;
                        first = q + 1;
                        ev = ev.add(1);
                        next_at!()
                    }
                    end_block!(call!(block(q, BLOCK)))''','''                    *role.add(q) = BLOCK;
                    wait!(0, q);
                    fp = top;
                    kind = K_STMT;
                    first = q + 1;
                    ev = ev.add(1);
                    next_at!()''')
run=open(R+'tools/rj_run.rs').read()
# the values no arm names
m=re.search(r'mod c \{(.*?)\n\}',s,re.S); c={n:int(v) for n,v in re.findall(r'(\w+) = (\d+)',m.group(1))}
body=run[run.index('                    match w as u8 {'):run.index('                        // Listed, so that')]
used=set()
for arm in re.findall(r'^                        ((?:(?:c|e)::\w+(?: \| )?)+)(?: if STMTS)? =>',body,re.M):
    for q,n in re.findall(r'(c|e)::(\w+)',arm): used.add(c[n]|(128 if q=='e' else 0))
guard=[x for arm in re.findall(r'^                        ((?:(?:c|e)::\w+(?: \| )?)+) if STMTS =>',body,re.M) for x in [c[n]|(128 if q=='e' else 0) for q,n in re.findall(r'(c|e)::(\w+)',arm)]]
rest=sorted([x for x in range(256) if x not in used]+guard)
lines,cur=[],''
for x in rest:
    t=f'{x} | '
    if len(cur)+len(t)>110: lines.append(cur.rstrip()); cur=''
    cur+=t
lines.append(cur.rstrip(' |'))
run=run.replace('                        REST\n','                        '+'\n                        '.join(lines)+' => {}\n')
a=s.index("    /// Handles one event completely.")
s=s[:a]+run+s[a:]
one('''#[derive(Clone, Copy)]
struct Frame {''','''/// Where the loop stands: next event, stacks, start of the statement, kind of frame, and the event in hand.
#[derive(Clone, Copy)]
struct State {
    ev: *mut u32,
    top: *mut u64,
    fp: *mut u64,
    fs: *mut Frame,
    outer: *mut u64,
    outer_fs: *mut Frame,
    first: usize,
    kind: u32,
    mode: u32,
    w: u32,
}
/// Answer of `step`: go on.
const MORE: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Frame {''')
one('''/// What may stand in front of an operand that is assigned to''','''/// What to do where a statement starts behind a bracket or keyword: 0 nothing; 1 skip the event, a plain operand; 2 see `starts`.
static STARTS: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = if GOES_ON[i] { 2 } else { (i >= e::ID as usize && i <= e::THIS as usize) as u8 };
        i += 1;
    }
    t
};

/// What may stand in front of an operand that is assigned to''')
open(R+'src/rj.rs','w').write(s)
for f,a,b in (('src/lib.rs','pub mod ri2;\n','pub mod ri2;\npub mod rj;\n#[path = "rj.rs"]\npub mod rj2;\n'),):
    t=open(R+f).read()
    if 'pub mod rj;' not in t: open(R+f,'w').write(t.replace(a,b))
t=open(R+'src/parsers.rs').read()
if 'Rjp' not in t:
    b=t.index('pub fn all()')
    new=''
    for ty,mod,name in (('Rjp','rj','rj'),('Rjp2','rj2','rj2')):
        new+=f'''#[derive(Default)]
pub struct {ty}(pub crate::{mod}::Rj);
impl Parser for {ty} {{
    fn name(&self) -> &'static str {{
        "{name}"
    }}
    fn reserve(&mut self, n: usize) {{
        self.0.reserve(n);
    }}
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {{
        self.0.parse(t, out).is_ok()
    }}
}}

'''
    t=t[:b]+new+t[b:]
    t=t.replace("Box::<Rip2>::default(),","Box::<Rip2>::default(), Box::<Rjp>::default(), Box::<Rjp2>::default(),").replace('"rt" | "ri2"','"rt" | "ri2" | "rj2"')
    open(R+'src/parsers.rs','w').write(t)
