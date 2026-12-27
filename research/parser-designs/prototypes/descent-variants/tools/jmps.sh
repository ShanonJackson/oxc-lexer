#!/bin/bash
cd ${RDMAX:?the folder of this crate}
for j in 0 1 2; do echo "JMP=$j"; JMP=$j FULL=1 ROUNDS=3 ./target/release/dispatch16 "$@"; done
