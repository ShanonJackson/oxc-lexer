// memcal <core>: how slow memory is right now. ns per step of a pointer chase through 32 MB, and ns per 64 bytes read in a row from 64 MB.
// Neighbours on the same host slow both down, which no counter inside of a virtual machine shows.
#define _GNU_SOURCE
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec; }
int main(int c, char **v) {
    cpu_set_t s; CPU_ZERO(&s); CPU_SET(c > 1 ? atoi(v[1]) : 3, &s); sched_setaffinity(0, sizeof s, &s);
    size_t lines = (32u << 20) / 64, words = (64u << 20) / 8;
    uint64_t *p = mmap(0, words * 8, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_POPULATE, -1, 0);
    // One cycle through all lines (Sattolo).
    uint32_t *at = malloc(lines * 4); uint64_t x = 88172645463325252ull;
    for (size_t i = 0; i < lines; i++) at[i] = i;
    for (size_t i = lines - 1; i > 0; i--) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; size_t j = x % i; uint32_t t = at[i]; at[i] = at[j]; at[j] = t; }
    for (size_t i = 0; i < lines; i++) p[i * 8] = at[i];
    double chase = 1e9, stream = 1e9; uint64_t q = 0, sum = 0;
    for (int r = 0; r < 5; r++) {
        double t = now();
        for (int i = 0; i < 100000; i++) q = p[q * 8];
        double d = (now() - t) / 100000; if (d < chase) chase = d;
        t = now();
        for (size_t i = 0; i < words; i += 8) sum += p[i];
        d = (now() - t) / (words / 8); if (d < stream) stream = d;
    }
    printf("%.2f %.3f\n", chase, stream);
    volatile uint64_t sink = q + sum; (void)sink;
    return 0;
}
