import os; here = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/'
import re
g = here + 'gen/'
head, engine, steps, rare = (open(g + n).read() for n in ('head.rs', 'engine.rs', 'steps.rs', 'rare.raw.rs'))
# One function for the class of a token, for the plain pass and for tokens that are read again
head = head.replace('''            let (kind, before) = (*k.add(i), *k.add(i).sub(1));
            *role.add(i) = match before {
                Dot if names_a_property(kind) => c::NAME,
                OptionalChain if names_a_property(kind) => c::QNAME,
                _ => CLASS[kind as usize],
            };
''', '''            *role.add(i) = class_of(*k.add(i), *k.add(i).sub(1));
''')
head = head.replace('''#[inline(always)]
fn names_a_property(kind: u8) -> bool {
    is(kind, NAMEISH) || matches!(kind, PrivateIdent | PrivateIdentEscaped)
}
''', '''/// The class of a token by its kind and that of the token in front of it.
#[inline(always)]
fn class_of(kind: u8, before: u8) -> u8 {
    // Kinds from 128 on are keywords
    let name = matches!(kind, Ident | IdentEscaped | PrivateIdent | PrivateIdentEscaped) || kind >= 128;
    match before {
        Dot if name => c::NAME,
        OptionalChain if name => c::QNAME,
        _ => CLASS[kind as usize],
    }
}
''')
engine = engine.replace('''    role: *mut u8,
    link: *mut u32,
    info: *const Info,
    kind: *const u8,
''', '''    roles: *mut u8,
    links: *mut u32,
    info: *const Info,
    kinds: *const u8,
''').replace('''            role: null_mut(),
            link: null_mut(),
            info: null(),
            kind: null(),
''', '''            roles: null_mut(),
            links: null_mut(),
            info: null(),
            kinds: null(),
''').replace('self.role = ', 'self.roles = ').replace('self.link = ', 'self.links = ').replace('self.kind = ', 'self.kinds = ')
engine = engine.replace('first_pass(self.kind, self.role, info, self.n)', 'first_pass(self.kinds, self.roles, info, self.n)')
rare = rare.replace('impl Tail {\n', '''
// ------------------------------------------------------------------------------------------------------------------------- everything that is rare

impl Tail {
    /// Class of token `i`, or its role once that is decided.
    #[inline(always)]
    unsafe fn at(&self, i: usize) -> u8 {
        unsafe { *self.roles.add(i) }
    }
    #[inline(always)]
    unsafe fn set(&mut self, i: usize, role: u8) {
        unsafe { *self.roles.add(i) = role }
    }
    #[inline(always)]
    unsafe fn link(&mut self, i: usize, to: usize) {
        unsafe { *self.links.add(i) = to as u32 }
    }
    /// Links both brackets to each other.
    #[inline(always)]
    unsafe fn pair(&mut self, open: usize, close: usize) {
        unsafe {
            self.link(open, close);
            self.link(close, open);
        }
    }
    /// The kind that the lexer gave token `i`.
    #[inline(always)]
    unsafe fn kind(&self, i: usize) -> u8 {
        unsafe { *self.kinds.add(i) }
    }

''', 1)
open(here + 'src/tail.rs', 'w').write(head + engine + steps + rare)
