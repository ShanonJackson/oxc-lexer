#!/bin/bash
# dispatch_all.sh <files>: `dispatch` on each, to be run by perf as one command
for f in "$@"; do echo "== $f"; ${RDMAX:?the folder of this crate}/target/release/dispatch $f; done
