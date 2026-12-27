#!/bin/bash
# Builds the Valgrind tool `bpsim` into ./lib, which then serves as VALGRIND_LIB.
set -e
cd "$(dirname "$0")"
L=/usr/lib/x86_64-linux-gnu/valgrind
mkdir -p lib
for f in /usr/libexec/valgrind/*; do ln -sf "$f" lib/; done
gcc -c -m64 -O2 -g -std=gnu99 -fno-stack-protector -fno-strict-aliasing -fno-builtin -fomit-frame-pointer -fno-pic -fno-pie -mno-avx -Wall \
  -DVGA_amd64=1 -DVGO_linux=1 -DVGP_amd64_linux=1 -DVGPV_amd64_linux_vanilla=1 -I/usr/include/valgrind bp_main.c -o bp_main.o
gcc -static -nodefaultlibs -nostartfiles -u _start -m64 -no-pie -Wl,--build-id=none -Wl,-Ttext-segment=0x58000000 -o lib/bpsim-amd64-linux \
  bp_main.o $L/libcoregrind-amd64-linux.a $L/libvex-amd64-linux.a -lgcc $L/libgcc-sup-amd64-linux.a
ls -la lib/bpsim-amd64-linux
