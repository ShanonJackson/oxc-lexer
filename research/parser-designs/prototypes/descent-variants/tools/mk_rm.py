"""Derives src/rm.rs from src/ry.rs: blocks and function bodies on the explicit stack, and a table of statements."""
import re
s = open('src/ry.rs').read()
def sub(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a[:120])
    s = s.replace(a, b)
s = s.replace('pub struct Ry', 'pub struct Rm').replace('impl Default for Ry', 'impl Default for Rm').replace('impl Ry {', 'impl Rm {')
# ---- the class tables are shared
a = s.index('/// Token classes. `NORM`'); b = s.index('const fn is_ident_kind')
s = s[:a] + 'use crate::ry::{RC, c};\n' + s[b:]
a = s.index('//! Recursive descent, second'); b = s.index('use crate::kinds::*;')
s = s[:a] + '''//! Recursive descent, third generation: `ry` plus
//!
//! * blocks and the bodies of `function` live on the explicit stack too, so nesting costs no call;
//! * a table of statements. Before a statement of up to 16 tokens is parsed, its token classes are looked up; if the same
//!   sequence was parsed before, roles and links are copied. The descent itself fills the table: it stays the only authority.
''' + s[b:]
# ---- explicit blocks
sub('''struct Frame {
    fp: *mut u64,
    kind: u32,
}''', '''struct Frame {
    fp: *mut u64,
    kind: u32,
    ctx: u32,
}''')
s = s.replace('Frame { fp, kind: K_DONE }', 'Frame { fp, kind: K_DONE, ctx: 0 }').replace('*fs = Frame { fp, kind };', '*fs = Frame { fp, kind, ctx: 0 };').replace('kind: 0 };', 'kind: 0, ctx: 0 };')
sub('''                                        c::RC => {
                                            if lv!(top) != 0 || mode > CLAUSE {
                                                leave!(self.fail(p));
                                            }
                                            if mode == BLOCK_BODY {
                                                let open = pos!(top);
                                                put!(open, p);
                                                put!(p, open);
                                                p += 1;
                                            }
                                            leave!(p);
                                        }''', '''                                        c::RC => {
                                            if lv!(top) != 0 {
                                                leave!(self.fail(p));
                                            }
                                            let open = pos!(top);
                                            if unlikely(top == base) {
                                                if mode == BLOCK_BODY {
                                                    put!(open, p);
                                                    put!(p, open);
                                                    leave!(p + 1);
                                                }
                                                leave!(if mode == CLAUSE { p } else { self.fail(p) });
                                            }
                                            put!(open, p);
                                            put!(p, open);
                                            top = top.sub(1);
                                            p += 1;
                                            if *role.add(open) != BLOCK {
                                                // A function: its context ends, an expression goes on
                                                fs = fs.sub(1);
                                                self.ctx = (*fs).ctx;
                                                if (*fs).kind != 0 {
                                                    put!(pos!(top), p);
                                                    top = top.sub(1);
                                                    fp = (*fs).fp;
                                                    kind = (*fs).kind;
                                                    lim = (kind >> 16) as u8;
                                                    x = *act.add(p) ^ SELF;
                                                    break 'load;
                                                }
                                            }
                                            break 'one;
                                        }''')
sub('''            let mut fp = top;
            let mut kind = mode;''', '''            let base = top;
            let mut fp = top;
            let mut kind = mode;''')
sub('''            'stmts: loop {
''', '''            'stmts: loop {
            // `{` at `$i` starts a block of statements.
            macro_rules! block { ($i:expr) => {{
                *role.add($i) = BLOCK;
                top = top.add(1);
                *top = $i as u64;
                p = $i + 1;
                continue 'stmts;
            }}; }
            // `function` at `p`; goes on with the statements of the body.
            macro_rules! function { ($role:expr, $level:expr, $kind:expr) => {{
                let old = self.ctx;
                let q = call!(function_head(p, $role));
                wait!($level, p);
                *fs = Frame { fp, kind: $kind, ctx: old };
                fs = fs.add(1);
                top = top.add(1);
                *top = q as u64;
                p = q + 1;
                continue 'stmts;
            }}; }
''')
sub('''                                        c::LC => {
                                            p = call!(block(p, BLOCK));
                                            break 'one;
                                        }
                                        c::FN => {
                                            p = call!(function(p, p, FN_DECL, 0));
                                            break 'one;
                                        }''', '''                                        c::LC => block!(p),
                                        c::FN => function!(FN_DECL, PLAIN, 0),''')
sub('''                                            if *act.add(p) == c::LC | SELF {
                                                p = call!(block(p, BLOCK));
                                                break 'one;
                                            }
                                            continue 'stmts;''', '''                                            if *act.add(p) == c::LC | SELF {
                                                block!(p)
                                            }
                                            continue 'stmts;''')
sub('''                                        if *act.add(p) == c::LC | SELF {
                                            p = call!(block(p, BLOCK));
                                            break 'one;
                                        }
                                        continue 'stmts;''', '''                                        if *act.add(p) == c::LC | SELF {
                                            block!(p)
                                        }
                                        continue 'stmts;''')
sub('''                                if y == c::FN {
                                    p = call!(function(p, p, FN_EXPR, 0));''', '''                                if y == c::FN {
                                    if STMTS {
                                        function!(FN_EXPR, LOW, kind)
                                    }
                                    p = call!(function(p, p, FN_EXPR, 0));''')
sub('''leave!(if mode == PROGRAM && lv!(top) == 0 { p } else { self.fail(p) });''', '''leave!(if mode == PROGRAM && top == base { p } else { self.fail(p) });''')
sub('''leave!(if mode == CLAUSE && lv!(top) == 0 { p } else { self.fail(p) });''', '''leave!(if mode == CLAUSE && top == base { p } else { self.fail(p) });''')
a = s.index('    #[inline(always)]\n    unsafe fn params_and_body')
s = s[:a] + '''    /// A plain function up to its body; returns the position of the brace. The context is that of the body then.
    #[inline(never)]
    unsafe fn function_head(&mut self, p: usize, role: u8) -> usize {
        unsafe {
            set!(self, p, role);
            let mut q = p + 1;
            self.ctx = 0;
            if k!(self, q) == Star {
                set!(self, q, FN_STAR);
                self.ctx = YIELD_CTX;
                q += 1;
            }
            if is!(k!(self, q), IDENTISH) {
                set!(self, q, BIND);
                q += 1;
            }
            if unlikely(get!(self, q) != c::LP) {
                return self.fail(q);
            }
            set!(self, q, PARAMS);
            let q = self.params(q);
            if unlikely(get!(self, q) != c::LC) {
                return self.fail(q);
            }
            set!(self, q, FNBODY);
            q
        }
    }

''' + s[a:]
open('src/rm.rs', 'w').write(s)
for path, a, b in [('src/lib.rs', 'pub mod ry;\n', 'pub mod ry;\npub mod rm;\n')]:
    t = open(path).read()
    if 'pub mod rm;' not in t: open(path, 'w').write(t.replace(a, b))
t = open('src/parsers.rs').read()
if 'crate::rm' not in t:
    a = t.index('#[derive(Default)]\npub struct Ry'); b = t.index('pub fn all()')
    t = t[:b] + t[a:b].replace('Ry', 'Rm').replace('ry', 'rm') + t[b:]
    t = t.replace('Box::<Ry>::default()];', 'Box::<Ry>::default(), Box::<Rm>::default()];')
    open('src/parsers.rs', 'w').write(t)
