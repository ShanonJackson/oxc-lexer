#!/bin/bash
# dis.sh <binary> <demangled name>: disassembly of one function
a=$(nm -C "$1" | grep -F " $2" | grep -E " $(printf '%s' "$2" | sed 's/[][<>:{}()*.]/\\&/g')$" | head -1 | cut -d' ' -f1)
z=$(nm -n "$1" | awk -v a="$a" '$1>a && ($2=="t"||$2=="T") {print $1; exit}')
objdump -d --no-show-raw-insn -M intel --start-address=0x$a --stop-address=0x$z "$1" | sed -n '8,$p' | sed 's/ *<_R[^>]*>//'
