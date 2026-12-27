import re
rx=open('src/rx.rs').read()
ry=open('src/ry.rs').read()
run=open('tools/ry_run.rs').read()
def fn(name, src=rx):
    """text of one method with its doc comment and attributes"""
    m=re.search(r'(?:^    (?:///[^\n]*|#\[[^\n]*\])\n)*^    (?:pub )?(?:unsafe )?fn '+name+r'[(<].*?^    }\n', src, re.S|re.M)
    assert m, name
    return m.group(0)
out=[]
def add(s): out.append(s)
add('''    // ------------------------------------------------------------------------------------------ expressions, the rest

    /// An assignment expression, up to whatever ends it.
    #[inline(always)]
    unsafe fn one(&mut self, p: usize) -> usize {
        unsafe { self.run::<false>(p, K_ONE) }
    }
    #[inline(always)]
    unsafe fn seq(&mut self, p: usize) -> usize {
        unsafe { self.run::<false>(p, K_SEQ) }
    }
    unsafe fn args(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_ARGS) }
    }
    unsafe fn array(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_ARRAY) }
    }
    unsafe fn index(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_INDEX) }
    }
    unsafe fn object(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_OBJ) }
    }
    /// `(a)` where no arrow function can be.
    unsafe fn group(&mut self, open: usize) -> usize {
        unsafe { self.run::<false>(open, K_PAREN) }
    }

    /// Whether the operand that starts at `i` stands alone: `new a => b` has a longer one.
    unsafe fn alone(&self, i: usize) -> bool {
        unsafe { i == 0 || !matches!(get!(self, i - 1), NEW | PREFIX | AWAIT) }
    }

    /// The group from `open` to `end` turned out to be parameters.
    #[inline(never)]
    unsafe fn regroup(&mut self, open: usize, end: usize) {
        unsafe {
            self.again(open + 1, end);
            if self.cover != NO && self.cover as usize > open {
                self.cover = NO;
            }
        }
    }

    /// Parameters of an arrow function; returns the position of `=>`.
    #[inline(never)]
    unsafe fn arrow_head(&mut self, open: usize) -> usize {
        unsafe {
            set!(self, open, ARROW_PARAMS);
            self.params(open)
        }
    }

    /// Every operand that is not a single token or a bracket. `free` tells that no operator is waiting for it.
''')
s=fn('primary_rare').replace('fn primary_rare','fn primary').replace(' | self.no_postfix(q)','')
s=s.replace("                c::NEW => self.new_expr(p),","                c::NEW => self.new_expr(p),\n                c::TH => self.template(p, TPL_HEAD),")
s=s.replace("if free && k!(self, p + 1) == Arrow {","if free && k!(self, p + 1) == Arrow {")
add(s+'\n')
add(fn('arrow_params')+'\n'); add(fn('arrow_body')+'\n')
add('''    /// The braces of an arrow function.
    #[inline(never)]
    unsafe fn body(&mut self, open: usize, inner: u32) -> usize {
        unsafe {
            let old = self.ctx;
            self.ctx = inner;
            let q = self.block(open, FNBODY);
            self.ctx = old;
            q
        }
    }
''')
s=fn('property').replace('    unsafe fn property','    #[inline(never)]\n    unsafe fn property').replace("            let next = k!(self, p + 1);\n","            let next = k!(self, p + 1);\n            if x == c::RC {\n                return p;\n            }\n")
add(s+'\n')
for n in ['computed_key','close','yield_expr']: add(fn(n)+'\n')
add(fn('async_expr').replace('self.args(p + 1, self.top, self.base)','self.args(p + 1)')+'\n')
add('''    #[inline(never)]
    unsafe fn template(&mut self, head: usize, role: u8) -> usize {
        unsafe {
            set!(self, head, role);
            let mut part = head;
            let mut p = head;
            loop {
                p = self.seq(p + 1);
                if part != head {
                    link!(self, part, p);
                }
                match get!(self, p) {
                    c::TM => part = p,
                    c::TT => {
                        link!(self, p, head);
                        link!(self, head, p);
                        return p + 1;
                    }
                    _ => return self.fail(p),
                }
            }
        }
    }

''')
def plain(s): return s.replace(', self.top, self.base)',')')
add(plain(fn('new_expr'))+'\n')
s=fn('operand')
a=s.index('                c::INCDEC | c::PRIV'); b=s.index('            };\n            self.postfix(q)')
s=s[:a]+'''                c::INCDEC | c::PRIV => return self.primary(p, x, false),
                c::AWAIT if self.ctx & AWAIT_CTX != 0 => return self.primary(p, x, false),
                c::LP => {
                    set!(self, p, GROUP);
                    self.group(p)
                }
                c::LB => {
                    set!(self, p, ARRAY);
                    self.array(p)
                }
                c::LC => {
                    set!(self, p, OBJECT);
                    self.object(p)
                }
                c::FN => self.function(p, p, FN_EXPR, 0),
                _ => {
                    let q = self.primary(p, x, false);
                    if q & WHOLE != 0 {
                        return self.fail(p);
                    }
                    q
                }
'''+s[b:]
add(s+'\n')
add(plain(fn('postfix'))+'\n')
s=fn('target_of').replace('x: u8, top: *mut u64, base: u64)','x: u8)').replace('self.within(top, base, |s| s.target_pattern(open))','self.target_pattern(open)')
add(s+'\n')
for n in ['check_simple_target','target','target_pattern','default_value']: add(fn(n)+'\n')
add('    // ------------------------------------------------------------------------------------------ bindings\n\n')
for n in ['binding','binding_rare','params','binding_list','object_binding']: add(fn(n)+'\n')
add('    // ------------------------------------------------------------------------------------------ statements, the rest\n\n')
add(fn('semicolon')+'\n')
add('''    #[inline(always)]
    unsafe fn block(&mut self, open: usize, role: u8) -> usize {
        unsafe {
            set!(self, open, role);
            self.run::<true>(open, BLOCK_BODY)
        }
    }
    #[inline(always)]
    unsafe fn stmt(&mut self, p: usize) -> usize {
        unsafe { self.run::<true>(p, SINGLE) }
    }

''')
add(fn('labeled')+'\n')
s=fn('stmt_rare')
a=s.index('                c::LET => {'); b=s.index('                c::DO => {')
s=s[:a]+'''                c::LET => {
                    set!(self, p, c::ID);
                    self.ident_stmt(p)
                }
'''+s[b:]
s=s.replace('return self.expr_stmt(p);','return EXPRESSION;').replace('_ => self.expr_stmt(p),','_ => EXPRESSION,')
add(s+'\n')
add('''    /// A keyword used as a name starts a statement.
    unsafe fn ident_stmt(&mut self, p: usize) -> usize {
        unsafe {
            if k!(self, p + 1) == Colon {
                return self.labeled(p);
            }
            EXPRESSION
        }
    }

    /// `( expression )`, returns the position after `)`.
    unsafe fn head(&mut self, p: usize) -> usize {
        unsafe {
            if unlikely(get!(self, p) != c::LP) {
                return self.fail(p);
            }
            set!(self, p, HEAD);
            self.group(p)
        }
    }

''')
add(fn('var_decl').replace('self.noin_at(q + 1, true, self.top, self.base)','self.run::<false>(q + 1, K_ONE_NOIN)')+'\n')
s=fn('for_stmt').replace('fn for_stmt','fn for_head').replace('self.noin_at(q, false, self.top, self.base)','self.run::<false>(q, K_SEQ_NOIN)')
a=s.index('            let q = self.close(open, q, c::RP);')
s=s[:a]+'''            self.close(open, q, c::RP)
        }
    }
'''
s='    /// `for ( ... )`; returns the position after `)`.\n'+s
add(s+'\n')
add(fn('for_target')+'\n'); add(fn('try_stmt')+'\n')
s=fn('switch_stmt')
a=s.index('                loop {\n                    let x = get!(self, q);'); b=s.index('                link!(self, clause, q);')
s=s[:a]+'''                q = self.run::<true>(q, CLAUSE);
'''+s[b:]
add(s+'\n')
for n in ['function','params_and_body','class','ends_name','member']: add(fn(n)+'\n')
add('    // ------------------------------------------------------------------------------------------ modules\n\n')
for n in ['specifiers','source','import','export']: add(fn(n)+'\n')
ry=ry[:ry.index('\n//RUN//')]
ry=ry.replace('const K_COND: u32','const K_PAREN: u32 = kind(c::RP, 0, c::OROR);\nconst K_COND: u32')
ry=ry.replace('''#[derive(Clone, Copy)]
struct Frame''','''/// What `run::<true>` reads: a block from its brace, the statements of a `case`, the file, one statement.
const BLOCK_BODY: u32 = 0;
const CLAUSE: u32 = 1;
const PROGRAM: u32 = 2;
const SINGLE: u32 = 3;
/// Answer of `stmt_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Frame''')
run=run.replace('''                                if self.nl(p) {
                                    return self.fail(p);
                                }
                                if *act.add(p + 1) != c::LC | SELF {''','''                                if *act.add(p) != c::ARROW | SELF || self.nl(p) {
                                    return self.fail(p);
                                }
                                if *act.add(p + 1) != c::LC | SELF {''')
ry=ry+run+'\n'+''.join(out).rstrip()+'\n}\n'
open('src/ry.rs','w').write(ry)
