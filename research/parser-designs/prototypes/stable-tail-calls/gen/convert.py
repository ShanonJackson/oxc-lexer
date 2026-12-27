import os; here = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/'
"""Makes the last part of the final file from common.rs: macros become methods, names become plainer."""
import re
s = open(here + 'src/st/common.rs').read()
start = s.index("    /// Classes again for tokens that are read a second time.")
s = "impl Tail {\n" + s[start:]

def args_of(s, i):
    """`i` is behind an opening parenthesis: the arguments and the position behind the closing one."""
    depth, at, out = 0, i, []
    j = i
    while True:
        ch = s[j]
        if ch in '([{':
            depth += 1
        elif ch in ')]}':
            if depth == 0:
                out.append(s[at:j].strip())
                return out, j + 1
            depth -= 1
        elif ch == ',' and depth == 0:
            out.append(s[at:j].strip())
            at = j + 1
        j += 1

def convert(s):
    names = {'get!(': 'at', 'set!(': 'set', 'link!(': 'link', 'k!(': 'kind', 'is!(': 'is'}
    out, i = [], 0
    pat = re.compile(r'(?<![A-Za-z0-9_])(get|set|link|k|is)!\(')
    while True:
        m = pat.search(s, i)
        if not m:
            out.append(s[i:])
            break
        out.append(s[i:m.start()])
        a, i = args_of(s, m.end())
        a = [convert(x) for x in a]
        f = names[m.group(0)]
        if f == 'is':
            out.append(f"is({', '.join(a)})")
        else:
            assert a[0] == 'self', a
            out.append(f"self.{f}({', '.join(a[1:])})")
    return ''.join(out)

s = convert(s)
s = s.replace('nl(', 'new_line(').replace('stmt_rare', 'statement_rare').replace('NO ', 'NONE_AT ').replace('== NO)', '== NONE_AT)')
s = re.sub(r'\bNO\b', 'NONE_AT', s)
s = s.replace('RC[self.kind', 'CLASS[self.kind')
s = s.replace('self.link.add', 'self.links.add').replace('self.k.add', 'self.kinds.add')
a = s.index("    /// `( a, b )` of a function: almost always plain names.")
b = s.index("    /// Elements of an array pattern or a parameter list, holes allowed in the former.")
s = s[:a] + '''    /// `( a, b )` of a function; returns the position behind it. Almost always up to four plain names, which are read at once.
    #[inline(always)]
    unsafe fn params(&mut self, open: usize) -> usize {
        unsafe {
            // Eight tokens as bytes, the first one lowest
            const NAMES: u64 = u64::from_le_bytes([c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA, c::ID, c::COMMA]);
            const ROLES: u64 = u64::from_le_bytes([BIND, SEP, BIND, SEP, BIND, SEP, BIND, SEP]);
            let first = open + 1;
            let to = self.roles.add(first).cast::<u64>();
            let x = u64::from_le(to.read_unaligned());
            // How many tokens fit `a, b, c, ...`; a closer behind a name or behind nothing ends the list
            let differ = x ^ NAMES;
            let bits = differ.trailing_zeros() & !7;
            let len = bits as usize / 8;
            if likely(differ != 0 && (x >> bits) as u8 == c::RP && (len == 0 || len % 2 == 1)) {
                let inside = (1 << bits) - 1;
                to.write_unaligned((x ^ (NAMES ^ ROLES) & inside).to_le());
                // A comma links to the next one. What is written behind the list is written again later.
                for i in first..first + 8 {
                    self.link(i, i + 2);
                }
                let close = first + len;
                self.pair(open, close);
                return close + 1;
            }
            self.binding_list(open, c::RP)
        }
    }

''' + s[b:]
a = s.index("            for i in from..to {")
b = s.index("    #[cold]", a)
s = s[:a] + '''            for i in from..to {
                self.set(i, class_of(self.kind(i), *self.kinds.add(i).sub(1)));
            }
        }
    }

''' + s[b:]
s = s.replace('''            self.link(open, p);
            self.link(p, open);
''', '''            self.pair(open, p);
''')

open(here + 'gen/rare.raw.rs', 'w').write(s)
