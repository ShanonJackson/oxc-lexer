#!/usr/bin/env -S python3 -I
"""make_rst.py: writes src/rst.rs, conventional recursive descent on SIMD classes for all languages: src/rdt.rs, whose functions for expressions
are replaced by the loops in rst_loops.rs. Everything else (statements, classes, types, JSX, patterns, modules) stays word for word.
To be run after every change of src/rdt.rs or rst_loops.rs."""
import os
import re
HERE = os.path.dirname(os.path.abspath(__file__))
IN, OWN, OUT = HERE + '/../src/rdt.rs', HERE + '/rst_loops.rs', HERE + '/../src/rst.rs'
s=open(IN).read()
own=open(OWN).read()

def cut_fn(s, name, free=False):
    """Removes the function with its doc comment and attributes."""
    ind='' if free else '    '
    m=re.search(r'\n(?:%s(?:///|//|#\[).*\n)*%s(?:pub )?(?:unsafe )?fn %s\b' % (ind,ind,name), s)
    assert m, name
    e=s.index('\n%s}\n' % ind, m.end())+len('\n%s}\n' % ind)
    return s[:m.start()+1]+s[e:]
for n in ('parse','parse_marking','patch'):
    s=cut_fn(s,n,True)
for n in ('expr','coalesce','is_logical','after_assign','paren','args','array','object','template'):
    s=cut_fn(s,n)
s=s.replace("""pub struct Rd<'a> {
    k: *const u8,
""","""pub struct Rd<'a> {
    k: *const u8,
    /// Classes of the tokens, see `mod c`.
    c: *const u8,
    /// The last operator that waits outside of the function at hand, and the level its expressions start at.
    top: *mut u64,
    base: u64,
""")
assert 'top: *mut u64' in s
s=s.replace('include!("rdt_types.rs");\n','')
s=s.rstrip()+'\n\n'+own.rstrip()+'\n}\ninclude!("rdt_types.rs");\n'
s=s.replace('//! `rd` with TypeScript and JSX: made from rd.rs by scripts/mk_rdt.py, types and JSX in rdt_types.rs.','//! Written by tools/make_rst.py, not to be changed by hand: `rdt` with loops instead of functions that call each other for expressions.')
s,n=re.subn(r'\n(?:/// .*\n)+const STACK: usize = [^\n]*\n','\n',s); assert n==1
open(OUT, 'w').write(s)
print(len(s.split('\n')) - 1, 'lines')
