#!/usr/bin/env -S python3 -I
"""check_steps.py <binary, object file or rlib> [regex of step names]: do the steps of `tail.rs` jump to each other, or do they call?

Reads the machine code (x86-64 or aarch64) of every function whose name matches (default: the plain functions of a module `tail`), and complains about
 * a step that calls a step, by name or through a pointer whose origin is not a symbol, or that calls a piece of code that LLVM has cut out
   ("outlined") and that goes on to a step,
 * an engine without any step that ends in an indirect jump or a return (then the names are wrong).
Whatever else a step calls returns to it, and then the step takes its frame off the stack before it jumps. So if no step calls a step, the
stack does not grow from event to event. Needs symbols, so check a build with `strip = false`. Exit status 0: all is well."""
import re, shutil, subprocess, sys

file = sys.argv[1]
name = re.compile(sys.argv[2] if len(sys.argv) > 2 else r'(^|::)tail::[a-z_]+$')
# Plain functions of the module that are no steps
other = re.compile(r'::(run|first_pass|plain_first_pass|class_of|put|level|position|likely|unlikely|is|pack|unpack|main)$')
tool = next(t for t in ('llvm-objdump', 'llvm-objdump-18', 'objdump') if shutil.which(t))
text = subprocess.run([tool, '-d', '-r', '--no-show-raw-insn', file], capture_output=True, text=True).stdout

# In an object file a relocation behind the instruction names the target, in a linked one the disassembler does. ELF, COFF, Mach-O
RELOCATION = re.compile(r'^(?:R_|IMAGE_REL_|X86_64_RELOC_|ARM64_RELOC_)[A-Za-z0-9_]+\s+(\S+)')
functions, current = {}, None  # name -> [[instruction, symbol or None]]
for line in text.split('\n'):
    m = re.match(r'^[0-9a-f]+ <(.*)>:$', line)
    if m:
        current = functions.setdefault(m[1], [])
    elif current is not None and re.match(r'^\s*[0-9a-f]+:', line):
        code = re.sub(r'^\s*[0-9a-f]+:\s*', '', line).strip()
        r = RELOCATION.match(code)
        if r and current:
            current[-1][1] = re.sub(r'^\.text(\.unlikely|\.hot)?\.|[-+]0x[0-9a-f]+$', '', r[1])
        else:
            m = re.search(r'<([^>+]*)(\+0x[0-9a-f]+)?>', code)
            current.append([code, m[1] if m else None])
symbols = list(functions)
# On Apple's systems every symbol has one more underscore in front.
mangled = '\n'.join(re.sub(r'^_(_R|_ZN)', r'\1', s) for s in symbols)
plain = subprocess.run(['c++filt'], input=mangled, capture_output=True, text=True).stdout.split('\n')
plain = {s: re.sub(r'::h[0-9a-f]{16}$|\[[0-9a-f]{1,16}\]', '', p) for s, p in zip(symbols, plain)}
steps = {s for s in symbols if name.search(plain[s]) and not other.search(plain[s])}
if not steps:
    sys.exit(f'{file}: no steps found')


def origin(lines, i, register):
    """The symbol whose address register `register` has at instruction `i`, if one of the few instructions before put it there."""
    for code, symbol in reversed(lines[max(0, i - 8):i]):
        # The target is the last operand in AT&T syntax, the first one on aarch64.
        if re.match(r'(mov|lea)\S*\s.*, %' + register + r'(\s|$)', code) or re.match(r'(ldr|adrp|add)\s+' + register + r',', code):
            return symbol
    return None


def goes_on(symbol, seen=()):
    """Whether an outlined piece ends in a jump to a step instead of a return."""
    if not re.match(r'_?OUTLINED_FUNCTION', symbol) or symbol in seen:
        return False
    for code, target in functions.get(symbol, []):
        if re.match(r'(br\s+x|jmpq?\s+\*)', code):
            return True
        if re.match(r'(b|jmpq?)\s', code) and target and (target in steps or goes_on(target, (*seen, symbol))):
            return True
    return False


bad, jumps, leaving, frames = [], 0, set(), set()
for f in sorted(steps, key=plain.get):
    lines = functions[f]
    for i, (code, symbol) in enumerate(lines):
        jumps += bool(re.match(r'jmpq?\s+\*|br\s+x', code))
        if re.match(r'retq?\b', code):
            leaving.add(f)
        if re.match(r'pushq?\s|subq?\s+\$0x[0-9a-f]+, %rsp|(stp?|sub)\s.*\bsp\b', code):
            frames.add(f)
        if not re.match(r'(callq?|blr?)\s', code):
            continue
        register = re.match(r'(?:callq?\s+\*%|blr\s+)(\w+)', code)
        if register:
            symbol = origin(lines, i, register[1])
        # `*0x1234(%rip)` is an entry of the table with the addresses of functions elsewhere (GOT), which the relocation names in an object file.
        # Control-flow guard on Windows calls everything through such an entry, too.
        elif '*' in code and ('(%rip)' not in code or (symbol or '').startswith('__guard_')):
            symbol = None
        if symbol is None:
            bad.append(f'{plain[f]} calls through a pointer: {code}')
        elif symbol in steps:
            bad.append(f'{plain[f]} calls {plain[symbol]}')
        elif goes_on(symbol):
            bad.append(f'{plain[f]} calls {symbol}, which goes on to a step')
if not jumps and not leaving:
    bad.append('no step ends in an indirect jump or a return')
for b in bad[:20]:
    print(b)
print(f'{file}: {len(steps)} steps, {jumps} indirect jumps, {len(leaving)} steps can leave the engine, {len(frames)} have a stack frame, '
      f'{len(bad)} complaints')
sys.exit(bool(bad))
