// trace <hex offset of a function in the binary> <calls to skip> <max steps> <out file> <command...>
// Single-steps every call of the function (after the skipped ones) and writes the executed instruction
// offsets as u32. Address randomisation is off, so offsets are relative to the load address.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <unistd.h>
#include <sys/personality.h>
#include <sys/ptrace.h>
#include <sys/user.h>
#include <sys/wait.h>
#include <signal.h>
int main(int argc, char **argv) {
    if (argc < 6) return 2;
    uint64_t off = strtoull(argv[1], 0, 16);
    long skip = atol(argv[2]), max = atol(argv[3]);
    FILE *out = fopen(argv[4], "wb");
    pid_t p = fork();
    if (!p) {
        personality(ADDR_NO_RANDOMIZE);
        ptrace(PTRACE_TRACEME, 0, 0, 0);
        execv(argv[5], argv + 5);
        _exit(127);
    }
    int st;
    waitpid(p, &st, 0);
    // load address of the first mapping
    char path[64], line[512];
    snprintf(path, sizeof path, "/proc/%d/maps", p);
    FILE *m = fopen(path, "r");
    uint64_t base = 0;
    if (fgets(line, sizeof line, m)) base = strtoull(line, 0, 16);
    fclose(m);
    uint64_t bp = base + off;
    long word = ptrace(PTRACE_PEEKTEXT, p, bp, 0);
    long trap = (word & ~0xFFL) | 0xCC;
    ptrace(PTRACE_POKETEXT, p, bp, trap);
    ptrace(PTRACE_CONT, p, 0, 0);
    long steps = 0, calls = 0;
    struct user_regs_struct r;
    while (steps < max) {
        waitpid(p, &st, 0);
        if (WIFEXITED(st) || WIFSIGNALED(st)) break;
        if (WSTOPSIG(st) != SIGTRAP) { ptrace(PTRACE_CONT, p, 0, WSTOPSIG(st)); continue; }
        ptrace(PTRACE_GETREGS, p, 0, &r);
        if (r.rip != bp + 1) { ptrace(PTRACE_CONT, p, 0, 0); continue; }
        r.rip = bp;
        ptrace(PTRACE_SETREGS, p, 0, &r);
        ptrace(PTRACE_POKETEXT, p, bp, word);
        uint64_t sp = r.rsp;
        int record = calls++ >= skip;
        // Step until the function has returned to its caller.
        while (steps < max) {
            if (record) {
                uint32_t o = (uint32_t)(r.rip - base);
                fwrite(&o, 4, 1, out);
                steps++;
            }
            ptrace(PTRACE_SINGLESTEP, p, 0, 0);
            waitpid(p, &st, 0);
            if (WIFEXITED(st)) goto end;
            ptrace(PTRACE_GETREGS, p, 0, &r);
            if (r.rsp > sp) break;
        }
        if (record) { uint32_t o = 0xFFFFFFFFu; fwrite(&o, 4, 1, out); }
        ptrace(PTRACE_POKETEXT, p, bp, trap);
        ptrace(PTRACE_CONT, p, 0, 0);
    }
end:
    fclose(out);
    kill(p, SIGKILL);
    fprintf(stderr, "%ld steps, %ld calls\n", steps, calls);
    return 0;
}
