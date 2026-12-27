#!/bin/bash
# check_all.sh <target> [SYSROOT]: builds the crate in many ways and looks at the machine code of the steps. The last builds must fail the check:
# they have the form "jump" without optimisation.
cd "$(dirname "$0")/.." || exit 1
target=$1; export RUSTC_BOOTSTRAP=-1 RUSTFLAGS=${2:+--sysroot=$2}
try() { # <expected exit status of the check> <flags>
  local want=$1; shift
  if ! cargo rustc --release --lib --target "$target" -- "$@" > "${TMPDIR:-/tmp}/check_all.log" 2>&1; then
    echo "NOT BUILT   $*: $(grep -m1 ^error "${TMPDIR:-/tmp}/check_all.log")"; return
  fi
  local out; out=$(python3 -I tools/check_steps.py "target/$target/release/libtail.rlib"); local got=$?
  [ $got = "$want" ] && echo -n "as expected " || echo -n "SURPRISE    "
  echo "$* $(tail -1 <<<"$out" | sed 's/.*rlib://')"
}
for o in 3 2 1 s z; do try 0 -C opt-level=$o; done
try 0 -C opt-level=2 -C codegen-units=256 -C panic=unwind -C debug-assertions -C overflow-checks
try 0 -C opt-level=1 -C codegen-units=256 -C panic=unwind -C debug-assertions -C overflow-checks
try 0 -C force-frame-pointers=yes
try 0 -C debuginfo=2
try 0 -C instrument-coverage
try 0 -C profile-generate="${TMPDIR:-/tmp}/pgo"
case $target in
  x86_64-*linux*) try 0 -C target-cpu=x86-64-v3; try 0 -C target-cpu=x86-64-v4; try 0 -C relocation-model=static;;
  # LLVM 23.1.5 does not hand the target of an `extern "sysv64"` call to the guard: the steps call, and would go astray. `build.rs` knows.
  x86_64-*windows*) try 1 -C control-flow-guard;;
esac
try 1 -C opt-level=0
