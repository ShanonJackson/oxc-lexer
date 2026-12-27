"""One-time port of rh.rs to ri.rs; ri.rs is edited by hand afterwards."""
import re
R=__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/'
s=open(R+'src/rh.rs').read()
def sub(old,new,count=1):
    global s
    assert s.count(old)>=1, old
    s=s.replace(old,new) if count==0 else s.replace(old,new,count)
sub("""        LP = 0, LB = 1, LC = 2, TH = 3, CASE = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, COLON = 10, SEMI = 11, TM = 12,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, CM = 18, OROR = 19,""","""        LP = 0, LB = 1, LC = 2, TH = 3, COLON = 4, EOF = 5, RP = 6, RB = 7, RC = 8, TT = 9, CM = 10, SEMI = 11, TM = 12, UNOP = 13,
        EQ = 14, ASOP = 15, ARROW = 16, QUES = 17, OROR = 19,""")
sub("SHIFT = 26, ADD = 27, MUL = 28, IN = 29, POW = 31, UNOP = 32, AWAIT = 33, STATIC = 34, TPL = 35, ID = 36, STR = 37, NUM = 38,","SHIFT = 26, ADD = 27, MUL = 28, IN = 29, POW = 31, TPL = 35, ID = 36, STR = 37, NUM = 38, NAME = 39,")
sub("CLASS = 43, FN = 44, ASYNC = 46,","CLASS = 43, FN = 44, CASE = 45, ASYNC = 46,")
sub("LET = 62, WITH = 63, TRY = 64, CATCH = 67,","LET = 62, WITH = 63, TRY = 64, AWAIT = 65, STATIC = 66, CATCH = 67,")
sub("        DOT = 76, QDOT = 77, ERR = 79, NAME = 80,\n","        DOT = 76, QDOT = 77, ERR = 79,\n")
sub("THIS | SUPER | ASYNC | IMPORT | QDOT) {","THIS | SUPER | ASYNC | IMPORT) {")
a=s.index("/// How far the pass looks for the end of an operator."); z=s.index("/// Classes with the bit `E`.")
s=s[:a]+open(R+'tools/ri_tables.rs').read()+s[z:]
sub("matches!(x, c::LP | c::LB | c::ADD | c::TPL | c::TH | c::INCDEC | c::OROR..=c::POW | c::DOT","matches!(x, c::LP | c::LB | c::TPL | c::TH | c::INCDEC | c::OROR..=c::POW | c::DOT")
sub("t[i] = !matches!(i as u8, c::OROR..=c::AWAIT | c::NEW","t[i] = !matches!(i as u8, c::OROR..=c::POW | c::UNOP | c::AWAIT | c::NEW")
sub("const LOW: u32 = c::CM as u32;","const LOW: u32 = 18;")
s=s.replace("kind(c::RP, LIST, c::CM)","kind(c::RP, LIST, 18)").replace("kind(c::RB, LIST, c::CM)","kind(c::RB, LIST, 18)")
a=s.index("#[inline(always)]\nunsafe fn shl4"); z=s.index("impl Rh {\n    pub fn reserve")
s=s[:a]+s[z:]
a=s.index("    /// Classes, near ends, flat brackets, events."); z=s.index("    /// The roles `scan` gave, again")
s=s[:a]+open(R+'tools/ri_scan.rs').read()+s[z:]
sub("""                let r = if x <= c::TH { x + OPENS[(x | (v >> 5 & 4)) as usize] } else if x == c::CM { SEP } else { x };
""","""                let r = if x <= c::TH { v } else { x };
""")
s=s.replace("x == c::CM || x.wrapping_sub(c::CASE) <= c::TM - c::CASE","x.wrapping_sub(c::COLON) <= c::TM - c::COLON || x == c::CASE")
sub("if x < c::AWAIT && x != c::TH ||","if x < c::TPL && x != c::TH ||")
sub("                if x < c::OROR {\n                    break;","                if x < c::OROR && x != c::UNOP {\n                    break;")
sub("if x <= c::UNOP && x >= level &&","if (x <= c::POW && x >= level || x == c::UNOP) &&")
sub("((c::CASE..=c::POW).contains(&z) || y >= e::UNOP && y <= e::EXTENDS && y != e::TPL)","((c::COLON..=c::POW).contains(&z) && y != c::UNOP || y >= e::ID && y <= e::EXTENDS)")
s=s.replace("Rh","Ri").replace("`rh`","`ri`")
sub("""                c::LP => {
                    set!(self, c, GROUP);
                    let e = self.seq(c + 1);
                    self.close(c, e, c::RP)
                }""","""                c::LP => {
                    set!(self, c, GROUP);
                    self.group(c)
                }""")
sub("""                // Behind an operand for `scan`, and settled
                return *self.link.add(p) as usize + 1;""","""                let q = *self.link.add(p) as usize;
                for i in p + 1..q {
                    if cls!(self, i) == c::CM {
                        return self.fail(i);
                    }
                }
                return q + 1;""")
sub("""                        *role.add(p + 1) = HEAD;
                        open!(K_HEAD, p + 1);
                        ev = ev.add(1);
                        next!()""","""                        *role.add(p + 1) = HEAD;
                        if (*ev >> 8) as usize == p + 1 {
                            open!(K_HEAD, p + 1);
                            ev = ev.add(1);
                            next!()
                        }
                        // Settled up to the closer
                        let q = *link.add(p + 1) as usize + 1;
                        if *code.add(q) & !E == c::LC {
                            end_block!(call!(block(q, BLOCK)))
                        }
                        start!(q)""")
sub("""                        if p != first {
                            ev = ev.sub(1);
                            other!(p)
                        }
                        if *link.add(p) as usize == p {
                            wait!(UNARY_LV, p);""","""                        if p != first {
                            self.cut(p);
                            ev = ev.sub(1);
                            other!(p)
                        }
                        if *link.add(p) as usize == p {
                            wait!(UNARY_LV, p);""")
sub("""                        if !matches!(*code.add(p + 1) & !E, c::NAME | c::LP | c::LB) {
                            leave!(self.fail(p + 1));
                        }
                        settle!(p + 1);
                        next!()""","""                        let x = *code.add(p + 1);
                        if x <= c::LB {
                            // `scan` took it for a group or an array
                            self.applied(p + 1);
                        } else if x != c::NAME {
                            leave!(self.fail(p + 1));
                        }
                        settle!(p + 1);
                        next!()""")
sub("""                            if (*ev >> 8) as usize == q {
                                if y <= c::LB {
                                    *role.add(q) = if y == c::LP { CALL } else { INDEX };
                                }
                                w = *ev | E as u32;""","""                            if y <= c::LB {
                                self.applied(q);
                                done!(q)
                            }
                            if (*ev >> 8) as usize == q {
                                w = *ev | E as u32;""")
sub("""                    set!(self, q, if x == c::LP { GROUP } else { ARRAY });
                    if !own && x == c::LP && *self.link.add(q) as usize == q + 1 && cls!(self, q + 2) != c::ARROW {
                        return false;
                    }""","""                    set!(self, q, if x == c::LP { GROUP } else { ARRAY });
                    if !own && x == c::LP {
                        let to = *self.link.add(q) as usize;
                        if to == q + 1 && cls!(self, q + 2) != c::ARROW {
                            return false;
                        }
                        self.sequence(q, to);
                    }""")
sub("""    /// Token `q` starts a statement although""","""    /// `scan` took the bracket at `q` for a group or an array, but an operand ends in front of it.
    #[cold]
    #[inline(never)]
    unsafe fn applied(&mut self, q: usize) {
        unsafe {
            let x = *self.code.add(q);
            *self.code.add(q) = x | E;
            set!(self, q, x | E);
            let ev = self.seek(q);
            if (*ev >> 8) as usize == q {
                *ev |= E as u32;
            } else if x == c::LB {
                self.sequence(q, *self.link.add(q) as usize);
            }
        }
    }
    /// The commas between two brackets that `scan` settled are operators.
    #[cold]
    #[inline(never)]
    unsafe fn sequence(&mut self, from: usize, to: usize) {
        unsafe {
            for i in from..to {
                if cls!(self, i) == c::CM {
                    set!(self, i, SEQ);
                }
            }
        }
    }

    /// Token `q` starts a statement although""")
# raw roles
sub("const NO: u32 = u32::MAX;","""/// Roles as they stand in the lane; `NORM` folds them.
const GROUP: u8 = c::LP;
const ARRAY: u8 = c::LB;
const SEP: u8 = c::CM;
const UNARY: u8 = c::UNOP;
const AWAIT: u8 = c::AWAIT;
const NAME: u8 = c::NAME;

const NO: u32 = u32::MAX;""")
open(R+'src/ri.rs','w').write(s)
