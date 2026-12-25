// calib <core> <milliseconds>: how fast the machine is right now, for somebody who needs a whole core.
// Prints the mean time of a fixed piece of throughput-bound work in picoseconds per iteration. A busy
// hyperthread sibling or a lower clock, both invisible from inside a virtual machine, make it longer.
#define _GNU_SOURCE
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }
static uint64_t buf[4096]; // 32 KB
int main(int argc, char **argv) {
    cpu_set_t s; CPU_ZERO(&s); CPU_SET(atoi(argv[1]), &s); sched_setaffinity(0, sizeof s, &s);
    double end = now() + atof(argv[2]) * 1e6, sum = 0, best = 1e9; int n = 0;
    uint64_t a = 1, b = 2, c = 3, d = 4, e = 5, f = 6;
    while (now() < end) {
        double t = now();
        for (int i = 0; i < 20000; i++) {
            uint64_t *p = &buf[(i * 8) & 4088];
            __asm__ volatile(
                "add (%6), %0\n add 8(%6), %1\n lea 1(%2,%3), %2\n xor %4, %3\n add $3, %4\n rol $5, %5\n"
                "add 16(%6), %0\n add 24(%6), %1\n lea 1(%2,%3), %2\n xor %4, %3\n add $3, %4\n rol $5, %5\n"
                : "+r"(a), "+r"(b), "+r"(c), "+r"(d), "+r"(e), "+r"(f) : "r"(p) : "cc");
        }
        t = (now() - t) / 20000 * 1000;
        sum += t; n++;
        if (t < best) best = t;
    }
    printf("%.1f %.1f %d\n", sum / n, best, n);
    return (int)((a ^ b ^ c ^ d ^ e ^ f) & 0);
}
