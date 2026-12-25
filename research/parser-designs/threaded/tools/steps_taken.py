#!/usr/bin/env -S python3 -I
"""steps_taken.py: which steps of `tail.rs` does tests/small_stack.rs never take? Builds the test, runs it under valgrind (half a minute) and compares
the functions that ran with those in the binary. `wrong` is for illegal programs only."""
import os, re, subprocess, tempfile

crate = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
build = subprocess.run(['cargo', 'test', '--release', '--test', 'small_stack', '--no-run'], cwd=crate, capture_output=True, text=True, check=True)
binary = os.path.join(crate, re.search(r'Executable .*\((.*)\)', build.stderr)[1])


def step(name):
    """The name of the step, if it is one."""
    name = re.sub(r"\[[0-9a-f]+\]|::h[0-9a-f]{16}|'\d+$", '', name)
    m = re.fullmatch(r'threaded::tail::([a-z_]+)', name)
    return m and m[1] not in ('run', 'first_pass', 'plain_first_pass', 'level', 'position', 'put', 'is') and m[1]


symbols = subprocess.run(['nm', '-C', binary], capture_output=True, text=True, check=True).stdout
steps = {s for line in symbols.split('\n') if (m := re.match(r'[0-9a-f]+ [tT] (.*)', line)) and (s := step(m[1]))}
with tempfile.NamedTemporaryFile() as out:
    subprocess.run(['valgrind', '--tool=callgrind', f'--callgrind-out-file={out.name}', binary], check=True, capture_output=True)
    taken = {s for line in open(out.name) if (m := re.match(r'c?fn=\(\d+\) (.*)', line)) and (s := step(m[1]))}
print(f'{len(steps)} steps, {len(steps & taken)} taken; not taken:', *sorted(steps - taken))
