"""rc.rs from ra.rs: the frequent steps exist once per place in the grammar."""
import re
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/ra.rs').read().replace('Ra','Rc')
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a)
    s=s.replace(a,b)
hot=['infix','infix_after','question','assign','call_open','index_open','close','close_empty','comma_list','spread','hole','group','array','object','unary','primary','dot','semicolon']
for h in hot:
    n=len(re.findall(r'step!\(%s(<[^>]*>)?, z =>'%h,s)); assert n==1,(h,n)
    s=re.sub(r'step!\(%s<([^>]*)>, z =>'%h,r'step!(%s<\1, const P: u8>, z =>'%h,s)
    s=re.sub(r'step!\(%s, z =>'%h,r'step!(%s<const P: u8>, z =>'%h,s)
one('go!(z, infix_after::<LEVEL>)','go!(z, infix_after::<LEVEL, P>)')
one('go!(z, infix::<{ c::REL as u32 }>)','go!(z, infix::<{ c::REL as u32 }, { share(AT_OTHER) }>)')
one('go!(z, close)','go!(z, close::<P>)')
one('go!(z, comma_list)','go!(z, comma_list::<P>)')
a=s.index('/// What all places in an expression have in common;'); b=s.index('impl Rc {\n    /// Where the simple operand in front')
t=s[a:b]
t=t.replace('const fn expression(other: F','const fn expression<const P: u8>(other: F').replace('const fn statements<const OWN: bool>(comma: F)','const fn statements<const OWN: bool, const P: u8>(comma: F)')
t=t.replace('expression(F(new_line','expression::<P>(F(new_line').replace('F(semicolon::<OWN>)','F(semicolon::<OWN, P>)')
t=re.sub(r'infix::<\{ (c::\w+ as u32) \}>',r'infix::<{ \1 }, P>',t)
for h in ('question','call_open','index_open','dot','primary','group','array','object','unary'):
    t=re.sub(r'=> %s,'%h,'=> %s::<P>,'%h,t); 
    c=t.index('/// The same with an entry')
    t=t[:c].replace('F(%s)'%h,'F(%s::<P>)'%h)+t[c:]
t=t.replace('F(assign)','F(assign::<P>)')
c=t.index('static T_STMT'); 
u=t[c:]
u=u.replace('statements::<false>(','statements::<false, { share(AT_STMT) }>(').replace('static T_DECL: T = statements::<true>(','static T_DECL: T = statements::<true, { share(AT_DECL) }>(').replace('static T_RETURN: T = statements::<true>(','static T_RETURN: T = statements::<true, { share(AT_RETURN) }>(')
u=u.replace('F(primary)','F(primary::<{ share(AT_STMT) }>)')
u=u.replace('const WRONG: T = expression(F(wrong), F(wrong_or_tagged));','const fn wrong_in<const P: u8>() -> T {\n    expression::<P>(F(wrong), F(wrong_or_tagged))\n}')
for name,place in (('T_ARGS','ARGS'),('T_ARRAY','ARRAY'),('T_INDEX','INDEX'),('T_GROUP','GROUP'),('T_PAREN','GROUP'),('T_HEAD','HEAD'),('T_OBJ','OBJ'),('T_COND','COND')):
    i=u.index(f'static {name}: T ='); j=u.index(';\n',i)
    p=f'{{ share(AT_{place}) }}'
    x=u[i:j].replace('WRONG',f'wrong_in::<{p}>()')
    for h in ('close','close_empty','comma_list','spread','hole'):
        x=x.replace(f'F({h})',f'F({h}::<{p}>)')
    u=u[:i]+x+u[j:]
u=u.replace('const LEAVE: T = expression(','const LEAVE: T = expression::<{ share(AT_OTHER) }>(')
t=t[:c]+'''/// Places, as far as the steps know them.
const AT_STMT: u8 = 0;
const AT_DECL: u8 = 1;
const AT_RETURN: u8 = 2;
const AT_ARGS: u8 = 3;
const AT_ARRAY: u8 = 4;
const AT_INDEX: u8 = 5;
const AT_GROUP: u8 = 6;
const AT_HEAD: u8 = 7;
const AT_OBJ: u8 = 8;
const AT_COND: u8 = 9;
const AT_OTHER: u8 = 10;
/// For experiments: in variant 2 all places have the same steps.
const fn share(place: u8) -> u8 {
    if VARIANT == 2 { 0 } else { place }
}
'''+u
s=s[:a]+t+s[b:]
one('//! Needs the unstable features','''//! * Frequent steps exist once for each place in the grammar, though they do the same: the processor predicts a jump from where it is, and
//!   what comes next depends on the place.
//!
//! Needs the unstable features''')
open(R+'src/rc.rs','w').write(s)
t=open(R+'src/lib.rs').read()
p=open(R+'src/parsers.rs').read()
if 'pub mod rc;' not in t:
    b=p.index('pub fn all()')
    new=''; reg=''; hid=''
    for v in ('','2','3','4'):
        t+=('' if v=='' else '#[path = "rc.rs"]\n')+f'pub mod rc{v};\n'
        new+=f'''#[derive(Default)]
pub struct Rcp{v}(pub crate::rc{v}::Rc);
impl Parser for Rcp{v} {{
    fn name(&self) -> &'static str {{
        "rc{v}"
    }}
    fn reserve(&mut self, n: usize) {{
        self.0.reserve(n);
    }}
    fn parse(&mut self, t: &Tape, out: &mut Out) -> bool {{
        self.0.parse(t, out).is_ok()
    }}
}}

'''
        reg+=f' Box::<Rcp{v}>::default(),'
        if v: hid+=f' | "rc{v}"'
    p=p[:b]+new+p[b:]
    p=p.replace('Box::<Rpl>::default(),','Box::<Rpl>::default(),'+reg,1).replace('| "pl"','| "pl"'+hid,1)
    open(R+'src/lib.rs','w').write(t); open(R+'src/parsers.rs','w').write(p)
