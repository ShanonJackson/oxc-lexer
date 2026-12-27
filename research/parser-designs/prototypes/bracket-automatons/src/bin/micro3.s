.globl m3_full_1
.p2align 6
m3_full_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    mov dword ptr [rsi+rbx*4], r8d
    add r8, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_full_2
.p2align 6
m3_full_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+0], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+4], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+8], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+12], ebx
    mov dword ptr [rsi+rbx*4], r10d
    add r8, 4
    add r10, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_full_3
.p2align 6
m3_full_3:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+0], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+64]
    movzx ecx, byte ptr [rdi+r12+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+0], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+4], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+65]
    movzx ecx, byte ptr [rdi+r12+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+4], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+8], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+66]
    movzx ecx, byte ptr [rdi+r12+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+8], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+12], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+67]
    movzx ecx, byte ptr [rdi+r12+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+12], ebx
    mov dword ptr [rsi+rbx*4], r12d
    add r8, 4
    add r10, 4
    add r12, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_full_4
.p2align 6
m3_full_4:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov r14, [rax+48]
    mov r15, [rax+80]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+0], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+64]
    movzx ecx, byte ptr [rdi+r12+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+0], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r14+64]
    movzx ecx, byte ptr [rdi+r14+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+0], ebx
    mov dword ptr [rsi+rbx*4], r14d
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+4], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+65]
    movzx ecx, byte ptr [rdi+r12+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+4], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r14+65]
    movzx ecx, byte ptr [rdi+r14+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+4], ebx
    mov dword ptr [rsi+rbx*4], r14d
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+8], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+66]
    movzx ecx, byte ptr [rdi+r12+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+8], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r14+66]
    movzx ecx, byte ptr [rdi+r14+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+8], ebx
    mov dword ptr [rsi+rbx*4], r14d
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    mov dword ptr [rsi+rbx*4], r8d
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+12], ebx
    mov dword ptr [rsi+rbx*4], r10d
    movzx eax, byte ptr [rdi+r12+67]
    movzx ecx, byte ptr [rdi+r12+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+12], ebx
    mov dword ptr [rsi+rbx*4], r12d
    movzx eax, byte ptr [rdi+r14+67]
    movzx ecx, byte ptr [rdi+r14+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+12], ebx
    mov dword ptr [rsi+rbx*4], r14d
    add r8, 4
    add r10, 4
    add r12, 4
    add r14, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    add rax, r15
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolinko_1
.p2align 6
m3_nolinko_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    add r8, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolinko_2
.p2align 6
m3_nolinko_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+0], ebx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+4], ebx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+8], ebx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+12], ebx
    add r8, 4
    add r10, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolinko_3
.p2align 6
m3_nolinko_3:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+0], ebx
    movzx eax, byte ptr [rdi+r12+64]
    movzx ecx, byte ptr [rdi+r12+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+0], ebx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+4], ebx
    movzx eax, byte ptr [rdi+r12+65]
    movzx ecx, byte ptr [rdi+r12+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+4], ebx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+8], ebx
    movzx eax, byte ptr [rdi+r12+66]
    movzx ecx, byte ptr [rdi+r12+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+8], ebx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+12], ebx
    movzx eax, byte ptr [rdi+r12+67]
    movzx ecx, byte ptr [rdi+r12+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+12], ebx
    add r8, 4
    add r10, 4
    add r12, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolinko_4
.p2align 6
m3_nolinko_4:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov r14, [rax+48]
    mov r15, [rax+80]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+0], ebx
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+0], ebx
    movzx eax, byte ptr [rdi+r12+64]
    movzx ecx, byte ptr [rdi+r12+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+0], ebx
    movzx eax, byte ptr [rdi+r14+64]
    movzx ecx, byte ptr [rdi+r14+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+0], ebx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+4], ebx
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+4], ebx
    movzx eax, byte ptr [rdi+r12+65]
    movzx ecx, byte ptr [rdi+r12+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+4], ebx
    movzx eax, byte ptr [rdi+r14+65]
    movzx ecx, byte ptr [rdi+r14+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+4], ebx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+8], ebx
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+8], ebx
    movzx eax, byte ptr [rdi+r12+66]
    movzx ecx, byte ptr [rdi+r12+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+8], ebx
    movzx eax, byte ptr [rdi+r14+66]
    movzx ecx, byte ptr [rdi+r14+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+8], ebx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov ebx, dword ptr [rdi+rcx*8+6331780]
    mov dword ptr [rdi+rcx*8+6331784], edx
    mov dword ptr [rdi+rcx*8+6331788], r8d
    mov dword ptr [rsi+r8*4+12], ebx
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov ebx, dword ptr [rdi+rcx*8+6334340]
    mov dword ptr [rdi+rcx*8+6334344], edx
    mov dword ptr [rdi+rcx*8+6334348], r10d
    mov dword ptr [rsi+r10*4+12], ebx
    movzx eax, byte ptr [rdi+r12+67]
    movzx ecx, byte ptr [rdi+r12+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov ebx, dword ptr [rdi+rcx*8+6336964]
    mov dword ptr [rdi+rcx*8+6336968], edx
    mov dword ptr [rdi+rcx*8+6336972], r12d
    mov dword ptr [rsi+r12*4+12], ebx
    movzx eax, byte ptr [rdi+r14+67]
    movzx ecx, byte ptr [rdi+r14+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov ebx, dword ptr [rdi+rcx*8+6339524]
    mov dword ptr [rdi+rcx*8+6339528], edx
    mov dword ptr [rdi+rcx*8+6339532], r14d
    mov dword ptr [rsi+r14*4+12], ebx
    add r8, 4
    add r10, 4
    add r12, 4
    add r14, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    add rax, r15
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolink_1
.p2align 6
m3_nolink_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    add r8, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolink_2
.p2align 6
m3_nolink_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    add r8, 4
    add r10, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolink_3
.p2align 6
m3_nolink_3:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+64]
    movzx ecx, byte ptr [rdi+r12+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+65]
    movzx ecx, byte ptr [rdi+r12+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+66]
    movzx ecx, byte ptr [rdi+r12+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+67]
    movzx ecx, byte ptr [rdi+r12+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    add r8, 4
    add r10, 4
    add r12, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_nolink_4
.p2align 6
m3_nolink_4:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov r14, [rax+48]
    mov r15, [rax+80]
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov rbp, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    movzx ecx, byte ptr [rdi+r8+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+64]
    movzx ecx, byte ptr [rdi+r10+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+64]
    movzx ecx, byte ptr [rdi+r12+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r14+64]
    movzx ecx, byte ptr [rdi+r14+2099583]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199104], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov dword ptr [rdi+rcx*8+6339528], edx
    movzx eax, byte ptr [rdi+r8+65]
    movzx ecx, byte ptr [rdi+r8+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+65]
    movzx ecx, byte ptr [rdi+r10+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+65]
    movzx ecx, byte ptr [rdi+r12+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r14+65]
    movzx ecx, byte ptr [rdi+r14+2099584]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199105], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov dword ptr [rdi+rcx*8+6339528], edx
    movzx eax, byte ptr [rdi+r8+66]
    movzx ecx, byte ptr [rdi+r8+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+66]
    movzx ecx, byte ptr [rdi+r10+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+66]
    movzx ecx, byte ptr [rdi+r12+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r14+66]
    movzx ecx, byte ptr [rdi+r14+2099585]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199106], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov dword ptr [rdi+rcx*8+6339528], edx
    movzx eax, byte ptr [rdi+r8+67]
    movzx ecx, byte ptr [rdi+r8+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r9*8]
    movzx r9d, word ptr [rax+r9*8+4]
    mov byte ptr [rdi+r8+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6331778]
    cmovb r9d, eax
    mov dword ptr [rdi+rcx*8+6331784], edx
    movzx eax, byte ptr [rdi+r10+67]
    movzx ecx, byte ptr [rdi+r10+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r11*8]
    movzx r11d, word ptr [rax+r11*8+4]
    mov byte ptr [rdi+r10+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6334338]
    cmovb r11d, eax
    mov dword ptr [rdi+rcx*8+6334344], edx
    movzx eax, byte ptr [rdi+r12+67]
    movzx ecx, byte ptr [rdi+r12+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r13*8]
    movzx r13d, word ptr [rax+r13*8+4]
    mov byte ptr [rdi+r12+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6336962]
    cmovb r13d, eax
    mov dword ptr [rdi+rcx*8+6336968], edx
    movzx eax, byte ptr [rdi+r14+67]
    movzx ecx, byte ptr [rdi+r14+2099586]
    cmp eax, 8
    lea rax, [rdi+rax*8+6298688]
    mov edx, dword ptr [rax+r15*8]
    movzx r15d, word ptr [rax+r15*8+4]
    mov byte ptr [rdi+r14+4199107], dl
    movzx eax, word ptr [rdi+rcx*8+6339522]
    cmovb r15d, eax
    mov dword ptr [rdi+rcx*8+6339528], edx
    add r8, 4
    add r10, 4
    add r12, 4
    add r14, 4
    dec rbp
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    add rax, r15
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_thread_1
.p2align 6
m3_thread_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov rbx, r8
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov r15, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+0], ecx
    mov dword ptr [rsi+r8*8+4], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+0]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r8+65]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+8], ecx
    mov dword ptr [rsi+r8*8+12], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+1]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r8+66]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+16], ecx
    mov dword ptr [rsi+r8*8+20], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+2]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r8+67]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+24], ecx
    mov dword ptr [rsi+r8*8+28], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+3]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    add r8, 4
    dec r15
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_thread_2
.p2align 6
m3_thread_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov rbx, r8
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov rbp, r10
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov r15, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+0], ecx
    mov dword ptr [rsi+r8*8+4], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+0]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+64]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+0], ecx
    mov dword ptr [rsi+r10*8+4], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+0]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r8+65]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+8], ecx
    mov dword ptr [rsi+r8*8+12], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+1]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+65]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+8], ecx
    mov dword ptr [rsi+r10*8+12], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+1]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r8+66]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+16], ecx
    mov dword ptr [rsi+r8*8+20], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+2]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+66]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+16], ecx
    mov dword ptr [rsi+r10*8+20], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+2]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r8+67]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+24], ecx
    mov dword ptr [rsi+r8*8+28], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+3]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+67]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+24], ecx
    mov dword ptr [rsi+r10*8+28], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+3]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    add r8, 4
    add r10, 4
    dec r15
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl m3_thread_3
.p2align 6
m3_thread_3:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    push rdi
    mov r8, [rax+24]
    mov r9, [rax+56]
    mov rbx, r8
    mov r10, [rax+32]
    mov r11, [rax+64]
    mov rbp, r10
    mov r12, [rax+40]
    mov r13, [rax+72]
    mov r14, r12
    mov rsi, [rax+8]
    mov rdi, [rax]
    mov r15, [rax+16]
.p2align 6
2:
    movzx eax, byte ptr [rdi+r8+64]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+0], ecx
    mov dword ptr [rsi+r8*8+4], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+0]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+64]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+0], ecx
    mov dword ptr [rsi+r10*8+4], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+0]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r12+64]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r13*8]
    movzx r13d, word ptr [rdx+r13*8+4]
    mov dword ptr [rsi+r12*8+0], ecx
    mov dword ptr [rsi+r12*8+4], r14d
    movzx ecx, word ptr [rsi+r14*8+2]
    mov edx, dword ptr [rsi+r14*8+4]
    cmp eax, 8
    cmovb r13d, ecx
    cmovb r14d, edx
    lea edx, [r12+0]
    sub eax, 8
    cmp eax, 8
    cmovb r14d, edx
    movzx eax, byte ptr [rdi+r8+65]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+8], ecx
    mov dword ptr [rsi+r8*8+12], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+1]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+65]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+8], ecx
    mov dword ptr [rsi+r10*8+12], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+1]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r12+65]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r13*8]
    movzx r13d, word ptr [rdx+r13*8+4]
    mov dword ptr [rsi+r12*8+8], ecx
    mov dword ptr [rsi+r12*8+12], r14d
    movzx ecx, word ptr [rsi+r14*8+2]
    mov edx, dword ptr [rsi+r14*8+4]
    cmp eax, 8
    cmovb r13d, ecx
    cmovb r14d, edx
    lea edx, [r12+1]
    sub eax, 8
    cmp eax, 8
    cmovb r14d, edx
    movzx eax, byte ptr [rdi+r8+66]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+16], ecx
    mov dword ptr [rsi+r8*8+20], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+2]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+66]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+16], ecx
    mov dword ptr [rsi+r10*8+20], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+2]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r12+66]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r13*8]
    movzx r13d, word ptr [rdx+r13*8+4]
    mov dword ptr [rsi+r12*8+16], ecx
    mov dword ptr [rsi+r12*8+20], r14d
    movzx ecx, word ptr [rsi+r14*8+2]
    mov edx, dword ptr [rsi+r14*8+4]
    cmp eax, 8
    cmovb r13d, ecx
    cmovb r14d, edx
    lea edx, [r12+2]
    sub eax, 8
    cmp eax, 8
    cmovb r14d, edx
    movzx eax, byte ptr [rdi+r8+67]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r9*8]
    movzx r9d, word ptr [rdx+r9*8+4]
    mov dword ptr [rsi+r8*8+24], ecx
    mov dword ptr [rsi+r8*8+28], ebx
    movzx ecx, word ptr [rsi+rbx*8+2]
    mov edx, dword ptr [rsi+rbx*8+4]
    cmp eax, 8
    cmovb r9d, ecx
    cmovb ebx, edx
    lea edx, [r8+3]
    sub eax, 8
    cmp eax, 8
    cmovb ebx, edx
    movzx eax, byte ptr [rdi+r10+67]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r11*8]
    movzx r11d, word ptr [rdx+r11*8+4]
    mov dword ptr [rsi+r10*8+24], ecx
    mov dword ptr [rsi+r10*8+28], ebp
    movzx ecx, word ptr [rsi+rbp*8+2]
    mov edx, dword ptr [rsi+rbp*8+4]
    cmp eax, 8
    cmovb r11d, ecx
    cmovb ebp, edx
    lea edx, [r10+3]
    sub eax, 8
    cmp eax, 8
    cmovb ebp, edx
    movzx eax, byte ptr [rdi+r12+67]
    lea rdx, [rdi+rax*8+6298688]
    mov ecx, dword ptr [rdx+r13*8]
    movzx r13d, word ptr [rdx+r13*8+4]
    mov dword ptr [rsi+r12*8+24], ecx
    mov dword ptr [rsi+r12*8+28], r14d
    movzx ecx, word ptr [rsi+r14*8+2]
    mov edx, dword ptr [rsi+r14*8+4]
    cmp eax, 8
    cmovb r13d, ecx
    cmovb r14d, edx
    lea edx, [r12+3]
    sub eax, 8
    cmp eax, 8
    cmovb r14d, edx
    add r8, 4
    add r10, 4
    add r12, 4
    dec r15
    jnz 2b
    pop rax
    xor eax, eax
    add rax, r9
    add rax, r11
    add rax, r13
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
