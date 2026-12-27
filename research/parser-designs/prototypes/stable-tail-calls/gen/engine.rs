
// ------------------------------------------------------------------------------------------------------------------------- the parser

const YIELD_CTX: u32 = 2;
const AWAIT_CTX: u32 = 4;
/// No position.
const NONE_AT: u32 = u32::MAX;
/// Set in a position: a complete assignment expression ends there, no operator can follow.
const WHOLE: usize = 1 << 63;
/// Answer of `statement_rare`: it is an expression.
const EXPRESSION: usize = usize::MAX;

/// Everything about one parse that the steps do not carry with them.
pub struct Tail {
    role: *mut u8,
    link: *mut u32,
    info: *const Info,
    kind: *const u8,
    spans: *const Span,
    src: *const u8,
    n: usize,
    /// The first error.
    err: u32,
    /// Position of a `{ a = 1 }` that is only legal if a pattern claims it.
    cover: u32,
    /// Whether `yield` and `await` are operators here.
    ctx: u32,
    /// The last waiting entry, for functions that start the engine again.
    top: *mut u64,
    waiting: Vec<u64>,
}
impl Default for Tail {
    fn default() -> Self {
        use std::ptr::{null, null_mut};
        Self {
            role: null_mut(),
            link: null_mut(),
            info: null(),
            kind: null(),
            spans: null(),
            src: null(),
            n: 0,
            err: NONE_AT,
            cover: NONE_AT,
            ctx: 0,
            top: null_mut(),
            waiting: Vec::new(),
        }
    }
}

impl Tail {
    /// Makes room for files of `n` tokens.
    pub fn reserve(&mut self, n: usize) {
        // At most four entries per token: a bracket.
        if self.waiting.len() < 4 * n + 64 {
            self.waiting = vec![0; 4 * n + 64];
        }
    }

    /// Writes the tree to `out`. Fails with the token at which the program stops being legal.
    pub fn parse(&mut self, t: &Tape, out: &mut Out) -> Result<(), usize> {
        assert!(out.role.len() >= t.n + 64 && out.link.len() >= t.n + 64);
        self.reserve(t.n);
        self.role = out.role.as_mut_ptr();
        self.link = out.link.as_mut_ptr();
        // SAFETY: `Out` has a lane of at least two bytes per token there for the parser's own use.
        let info = unsafe { out.base.add(INFO_AT) }.cast::<Info>();
        self.info = info;
        self.kind = t.padded_kinds();
        self.spans = t.spans.as_ptr();
        self.src = t.src.as_ptr();
        self.n = t.n;
        self.err = NONE_AT;
        self.cover = NONE_AT;
        self.ctx = if t.module { AWAIT_CTX } else { 0 };
        // Several steps write the links of three entries without asking whether that many wait. These are for nobody.
        self.waiting[..8].fill(t.n as u64 + 60);
        // SAFETY: all lanes are long enough, as checked, and end in `Eof`, at which every loop stops.
        unsafe {
            self.top = self.waiting.as_mut_ptr().add(7);
            first_pass(self.kind, self.role, info, self.n);
            self.statements(0, L_PROGRAM, self.n + 60);
        }
        if self.cover != NONE_AT {
            self.fail(self.cover as usize);
        }
        if self.err != NONE_AT { Err(self.err as usize) } else { Ok(()) }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- waiting entries

// An entry is `level << 32 | position`. A bracket takes four: the entry that its surroundings stand on, their table, and twice the bracket itself,
// so that behind `fp` there is always an entry whose link may be written.

/// Levels up to here belong to entries that hold statements or an expression.
const OPEN: u32 = 0;
/// Bodies of function declarations, function expressions and arrow functions
const L_DECL: u32 = 1;
const L_EXPR: u32 = 2;
const L_ARROW: u32 = 3;
/// A block, a `case` and a program that were read on their own: the engine stops at their end.
const L_BLOCK: u32 = 4;
const L_CLAUSE: u32 = 5;
const L_PROGRAM: u32 = 6;
/// What ends with the statement in it: `else`, a loop, a label, `return`. An `if` may have an `else`.
const PLAIN: u32 = 8;
const IF_THEN: u32 = 9;
/// A single statement that was read on its own.
const STOP: u32 = 10;
/// What ends where an assignment expression ends: `=`, `=>`, `,`, `...`
const LOW: u32 = 18;
/// Infix operators wait with their class as the level, prefix operators with this.
const INFIX: u32 = c::OROR as u32;
const PREFIXED: u32 = 33;

#[inline(always)]
unsafe fn level(entry: *const u64) -> u32 {
    unsafe { *entry.cast::<u32>().add(1) }
}
#[inline(always)]
unsafe fn position(entry: *const u64) -> usize {
    unsafe { *entry.cast::<u32>() as usize }
}
#[inline(always)]
unsafe fn put(entry: *mut u64, level: u32, position: usize) {
    unsafe {
        entry.cast::<u32>().write(position as u32);
        entry.cast::<u32>().add(1).write(level);
    }
}

// ------------------------------------------------------------------------------------------------------------------------- what steps carry

/// The state between two steps.
struct State {
    /// The lane of the first pass. The other lanes lie at constant distances from it, and the pointer to the parser is in front of it, so this one
    /// register reaches everything.
    info: *const Info,
    /// The event at hand.
    p: usize,
    /// The next one, and its class (with `ITSELF` if there is no operand in front of it). Always what `info` says about token `p + 1`.
    q: usize,
    c: usize,
    /// The step for the next event, if an operand is due in front of it and the place stays the same. Looked up first thing in every step.
    h: F,
    /// The last waiting entry, and the one that the current bracket or statement stands on.
    top: *mut u64,
    fp: *mut u64,
    /// The table of the current place.
    table: *const F,
}
impl State {
    #[inline(always)]
    fn roles(&self) -> *mut u8 {
        self.info.cast_mut().cast::<u8>().wrapping_add(ROLE_AT - INFO_AT)
    }
    /// Class of token `i`, or its role once that is decided.
    #[inline(always)]
    unsafe fn at(&self, i: usize) -> u8 {
        unsafe { *self.roles().add(i) }
    }
    #[inline(always)]
    unsafe fn set(&self, i: usize, role: u8) {
        unsafe { *self.roles().add(i) = role }
    }
    #[inline(always)]
    fn links(&self) -> *mut u32 {
        self.info.cast_mut().cast::<u8>().wrapping_add(LINK_AT - INFO_AT).cast()
    }
    #[inline(always)]
    unsafe fn link(&self, i: usize, to: usize) {
        unsafe { *self.links().add(i) = to as u32 }
    }
    /// Links both brackets to each other.
    #[inline(always)]
    unsafe fn pair(&self, open: usize, close: usize) {
        unsafe {
            self.link(open, close);
            self.link(close, open);
        }
    }
    /// Everything else about this parse.
    #[inline(always)]
    unsafe fn cx(&self) -> *mut Tail {
        unsafe { *self.info.cast::<u8>().sub(8).cast::<*mut Tail>() }
    }
    /// The parser, for a function that may start the engine again: that needs to know which entries are taken.
    #[inline(always)]
    unsafe fn call(&self) -> *mut Tail {
        unsafe {
            let cx = self.cx();
            (*cx).top = self.top;
            cx
        }
    }

    /// The next event is the one at or behind token `i`.
    #[inline(always)]
    unsafe fn look(&mut self, i: usize) {
        unsafe {
            let info = self.info.add(i).cast::<u8>();
            self.q = i.wrapping_sub(1).wrapping_add(*info.add(1) as usize);
            self.c = *info as usize;
        }
    }
    /// Token `i` is the event at hand.
    #[inline(always)]
    unsafe fn go_to(&mut self, i: usize) {
        unsafe {
            self.p = i;
            self.look(i.wrapping_add(1));
        }
    }

    #[inline(always)]
    unsafe fn wait(&mut self, level: u32, i: usize) {
        unsafe {
            self.top = self.top.add(1);
            put(self.top, level, i);
        }
    }
    /// Operators that hold at least as tightly as `least` end at `p`.
    #[inline(always)]
    unsafe fn pop(&mut self, least: u32) {
        unsafe {
            while level(self.top) >= least {
                self.link(position(self.top), self.p);
                self.top = self.top.sub(1);
            }
        }
    }
    /// A bracket or `?` at `i` opens a place with this table.
    #[inline(always)]
    unsafe fn open(&mut self, table: &'static Table, i: usize) {
        unsafe {
            let t = self.top;
            *t.add(1) = self.fp as u64;
            *t.add(2) = self.table as u64;
            *t.add(3) = i as u64;
            *t.add(4) = i as u64;
            self.fp = t.add(3);
            self.top = t.add(4);
            self.table = table.as_ptr();
        }
    }
    /// Back to the place around the bracket.
    #[inline(always)]
    unsafe fn shut(&mut self) {
        unsafe {
            let t = self.fp;
            self.top = t.sub(3);
            self.table = *t.sub(1) as *const F;
            self.fp = *t.sub(2) as *mut u64;
        }
    }
    /// The first two entries in this bracket end at `p`; if there is one, it is written twice. See `settle!`.
    #[inline(always)]
    unsafe fn settle_two(&self) {
        unsafe {
            self.link(position(self.fp.add(1)), self.p);
            self.link(position(self.top), self.p);
        }
    }
    /// Everything that waits in this statement ends in front of token `i`. Usually that is up to three entries, and further down there are
    /// always some whose link may be written.
    #[inline(always)]
    unsafe fn settle_statement(&self, i: usize) {
        unsafe {
            self.link(position(self.top), i);
            self.link(position(self.top.sub(1)), i);
            self.link(position(self.top.sub(2)), i);
            let mut t = self.top.sub(3);
            while unlikely(t > self.fp) {
                self.link(position(t), i);
                t = t.sub(1);
            }
        }
    }
    /// The braces of a function open at `open`. `held` is the token whose link is the end of the function along with that of `fun`.
    #[inline(always)]
    unsafe fn open_body(&mut self, level: u32, fun: usize, held: usize, open: usize, ctx: u32) {
        unsafe {
            let t = self.top;
            self.set(open, FNBODY);
            *t.add(1) = self.fp as u64;
            *t.add(2) = self.table as u64;
            put(t.add(3), ctx, held);
            put(t.add(4), OPEN, fun);
            put(t.add(5), level, open);
            self.top = t.add(5);
            self.fp = self.top;
            self.look(open + 1);
        }
    }

    /// Whether the line certainly does not end between tokens `i` and `i + 1`: they touch, or there is one space.
    #[inline(always)]
    unsafe fn same_line(&self, i: usize) -> bool {
        unsafe {
            let cx = self.cx();
            let end = (*(*cx).spans.add(i)).end;
            let gap = (*(*cx).spans.add(i + 1)).start - end;
            gap == 0 || gap == 1 && *(*cx).src.add(end as usize) > b'\r'
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------------- what a step is

/// A step. Tables hold these.
#[derive(Clone, Copy)]
#[repr(transparent)]
struct F(Step);

/// Entries of a table are in three parts of 256: what to do about the next event if an operand is due, directly behind something that ended with a
/// closer, and at the start of a statement. The class of the event picks from a part, and with `ITSELF` it picks from its second half.
const DUE: usize = 0;
const CLOSED: usize = 256;
const START: usize = 512;
type Table = [F; 512];

/// Functions that end with the call of the next one.
#[cfg(steps = "jump")]
mod form {
    use super::*;
    /// Six integers fit into registers on x86-64, so `fp`, which few jumps wait for, goes into a vector register.
    #[cfg(target_arch = "x86_64")]
    pub type Fp = f64;
    #[cfg(target_arch = "x86_64")]
    pub type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, usize, *mut u64, *const F, Fp) -> usize;
    #[cfg(target_arch = "x86_64")]
    macro_rules! step_fn { ($($t:tt)*) => { step_as_jump! { "sysv64" $($t)* } }; }

    #[cfg(not(target_arch = "x86_64"))]
    pub type Fp = *mut u64;
    #[cfg(not(target_arch = "x86_64"))]
    pub type Step = unsafe extern "C" fn(*const Info, usize, usize, usize, *mut u64, *const F, Fp) -> usize;
    #[cfg(not(target_arch = "x86_64"))]
    macro_rules! step_fn { ($($t:tt)*) => { step_as_jump! { "C" $($t)* } }; }

    #[inline(always)]
    pub fn pack(fp: *mut u64) -> Fp {
        #[cfg(target_arch = "x86_64")]
        return f64::from_bits(fp as u64);
        #[cfg(not(target_arch = "x86_64"))]
        fp
    }
    #[inline(always)]
    pub fn unpack(fp: Fp) -> *mut u64 {
        #[cfg(target_arch = "x86_64")]
        return fp.to_bits() as *mut u64;
        #[cfg(not(target_arch = "x86_64"))]
        fp
    }

    macro_rules! step_as_jump { ($abi:literal $name:ident, $z:ident, { $($before:tt)* }, $body:block) => {
        unsafe extern $abi fn $name(info: *const Info, p: usize, q: usize, c: usize, top: *mut u64, table: *const F, fp: form::Fp) -> usize {
            $($before)*
            unsafe {
                #[allow(unused_mut)]
                let mut $z = State { info, p, q, c, h: *table.add(c), top, table, fp: form::unpack(fp) };
                $body
            }
        }
    }; }
    /// On to step `f`. Nothing may come after this call, not even a conversion of its result.
    macro_rules! go { ($z:ident, $f:expr) => {
        return ($f.0)($z.info, $z.p, $z.q, $z.c, $z.top, $z.table, form::pack($z.fp))
    }; }
    /// Out of the engine, which stopped at token `i`.
    macro_rules! leave { ($z:ident, $i:expr) => { return $i }; }
    pub(super) use {go, leave, step_as_jump, step_fn};

    /// Runs the engine from step `f` on; returns where it stopped.
    pub unsafe fn run(z: State, f: F) -> usize {
        unsafe { (f.0)(z.info, z.p, z.q, z.c, z.top, z.table, pack(z.fp)) }
    }
}

/// Functions that never return and end with a jump instruction.
#[cfg(steps = "asm")]
mod form {
    use super::*;
    use std::arch::asm;
    pub type Step = unsafe extern "sysv64" fn(*const Info, usize, usize, usize, *mut u64, *const F, f64) -> !;

    macro_rules! step_fn { ($name:ident, $z:ident, { $($before:tt)* }, $body:block) => {
        unsafe extern "sysv64" fn $name(info: *const Info, p: usize, q: usize, c: usize, top: *mut u64, table: *const F, fp: f64) -> ! {
            $($before)*
            unsafe {
                #[allow(unused_mut)]
                let mut $z = State { info, p, q, c, h: *table.add(c), top, table, fp: fp.to_bits() as *mut u64 };
                $body
            }
        }
    }; }
    /// On to step `f`, as if `run` had just called it: the arguments are where a called function finds them, and the stack pointer is where
    /// `run` left it, whatever this step has put on the stack. None of it is needed any more, and nothing in it has a destructor.
    macro_rules! go { ($z:ident, $f:expr) => {
        std::arch::asm!(
            "mov rsp, [rdi - 16]",
            "jmp {next}",
            next = in(reg) $f.0,
            in("rdi") $z.info, in("rsi") $z.p, in("rdx") $z.q, in("rcx") $z.c, in("r8") $z.top, in("r9") $z.table,
            in("xmm0") f64::from_bits($z.fp as u64),
            options(noreturn, nostack)
        )
    }; }
    /// Back to `run`, whose return address is where the stack pointer was when the first step started.
    macro_rules! leave { ($z:ident, $i:expr) => {{
        let i: usize = $i;
        std::arch::asm!("mov rsp, [rdi - 16]", "ret", in("rdi") $z.info, in("rax") i, options(noreturn, nostack))
    }}; }
    pub(super) use {go, leave, step_fn};

    /// Runs the engine from step `f` on; returns where it stopped. The engine may be running already, further out: its stack pointer is put
    /// back afterwards.
    pub unsafe fn run(z: State, f: F) -> usize {
        unsafe {
            let rsp = z.info.cast::<u8>().sub(16).cast::<u64>().cast_mut();
            let outer = *rsp;
            let end;
            asm!(
                // Steps never return, so they do not put back the registers that a function has to. These two cannot be named below.
                "push rbx",
                "push rbp",
                // Where the stack pointer will be when the first step starts
                "lea rax, [rsp - 8]",
                "mov [rdi - 16], rax",
                "call r10",
                "pop rbp",
                "pop rbx",
                in("r10") f.0,
                in("rdi") z.info, in("rsi") z.p, in("rdx") z.q, in("rcx") z.c, in("r8") z.top, in("r9") z.table,
                in("xmm0") f64::from_bits(z.fp as u64),
                lateout("rax") end,
                out("r12") _, out("r13") _, out("r14") _, out("r15") _,
                clobber_abi("sysv64"),
            );
            *rsp = outer;
            end
        }
    }
}

/// Functions that a loop calls and that return the next one.
#[cfg(not(any(steps = "jump", steps = "asm")))]
mod form {
    use super::*;
    pub type Step = unsafe fn(&mut State) -> Option<F>;

    macro_rules! step_fn { ($name:ident, $z:ident, { $($before:tt)* }, $body:block) => {
        unsafe fn $name($z: &mut State) -> Option<F> {
            $($before)*
            unsafe {
                $z.h = *$z.table.add($z.c);
                $body
            }
        }
    }; }
    /// On to step `f`.
    macro_rules! go { ($z:ident, $f:expr) => { return Some($f) }; }
    /// Out of the engine, which stopped at token `i`.
    macro_rules! leave { ($z:ident, $i:expr) => {{
        $z.p = $i;
        return None
    }}; }
    pub(super) use {go, leave, step_fn};

    /// Runs the engine from step `f` on; returns where it stopped.
    pub unsafe fn run(mut z: State, f: F) -> usize {
        let mut next = Some(f);
        while let Some(f) = next {
            next = unsafe { (f.0)(&mut z) };
        }
        z.p
    }
}
use form::*;

/// Steps: `name => { what it does }`. Every way through a step ends in `go!`, `leave!`, or one of the macros below, which end in these.
macro_rules! steps { ($z:ident; $($name:ident => $body:block)+) => {
    #[allow(non_upper_case_globals)]
    impl F {
        $( const $name: F = F($name); )+
    }
    $( step_fn! { $name, $z, {}, $body } )+
}; }
/// Steps that differ in a constant only.
macro_rules! family { ($z:ident; $by:ident: $t:ty [$($name:ident = $v:expr),+ $(,)?] => $body:block) => {
    #[allow(non_upper_case_globals)]
    impl F {
        $( const $name: F = F($name); )+
    }
    $( step_fn! { $name, $z, { const $by: $t = $v; }, $body } )+
}; }
