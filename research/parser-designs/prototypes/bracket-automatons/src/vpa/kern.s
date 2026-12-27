.globl vpa_1_1
.p2align 6
vpa_1_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    add r8, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_2_1
.p2align 6
vpa_2_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    add r8, 1
    add r9, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_3_1
.p2align 6
vpa_3_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    mov byte ptr [rsi+r10+0], dl
    add r8, 1
    add r9, 1
    add r10, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_4_1
.p2align 6
vpa_4_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    mov byte ptr [rsi+r10+0], dl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    mov byte ptr [rsi+r11+0], dl
    add r8, 1
    add r9, 1
    add r10, 1
    add r11, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_5_1
.p2align 6
vpa_5_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    mov byte ptr [rsi+r10+0], dl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    mov byte ptr [rsi+r11+0], dl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    mov byte ptr [rsi+r12+0], dl
    add r8, 1
    add r9, 1
    add r10, 1
    add r11, 1
    add r12, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_6_1
.p2align 6
vpa_6_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov r13, [rax+64]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    mov byte ptr [rsi+r10+0], dl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    mov byte ptr [rsi+r11+0], dl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    mov byte ptr [rsi+r12+0], dl
    movzx ecx, byte ptr [rdi+r13+64]
    movzx eax, byte ptr [rdi+r13+8391039]
    movzx edx, word ptr [rdi+rax*4+25703682]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rdx
    mov byte ptr [rsi+r13+0], dl
    add r8, 1
    add r9, 1
    add r10, 1
    add r11, 1
    add r12, 1
    add r13, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_7_1
.p2align 6
vpa_7_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov r13, [rax+64]
    mov r14, [rax+72]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    mov byte ptr [rsi+r10+0], dl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    mov byte ptr [rsi+r11+0], dl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    mov byte ptr [rsi+r12+0], dl
    movzx ecx, byte ptr [rdi+r13+64]
    movzx eax, byte ptr [rdi+r13+8391039]
    movzx edx, word ptr [rdi+rax*4+25703682]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rdx
    mov byte ptr [rsi+r13+0], dl
    movzx ecx, byte ptr [rdi+r14+64]
    movzx eax, byte ptr [rdi+r14+8391039]
    movzx edx, word ptr [rdi+rax*4+25704770]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25704768], rdx
    mov byte ptr [rsi+r14+0], dl
    add r8, 1
    add r9, 1
    add r10, 1
    add r11, 1
    add r12, 1
    add r13, 1
    add r14, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_8_1
.p2align 6
vpa_8_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov r13, [rax+64]
    mov r14, [rax+72]
    mov r15, [rax+80]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    mov byte ptr [rsi+r8+0], dl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    mov byte ptr [rsi+r9+0], dl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    mov byte ptr [rsi+r10+0], dl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    mov byte ptr [rsi+r11+0], dl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    mov byte ptr [rsi+r12+0], dl
    movzx ecx, byte ptr [rdi+r13+64]
    movzx eax, byte ptr [rdi+r13+8391039]
    movzx edx, word ptr [rdi+rax*4+25703682]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rdx
    mov byte ptr [rsi+r13+0], dl
    movzx ecx, byte ptr [rdi+r14+64]
    movzx eax, byte ptr [rdi+r14+8391039]
    movzx edx, word ptr [rdi+rax*4+25704770]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25704768], rdx
    mov byte ptr [rsi+r14+0], dl
    movzx ecx, byte ptr [rdi+r15+64]
    movzx eax, byte ptr [rdi+r15+8391039]
    movzx edx, word ptr [rdi+rax*4+25705858]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25705856], rdx
    mov byte ptr [rsi+r15+0], dl
    add r8, 1
    add r9, 1
    add r10, 1
    add r11, 1
    add r12, 1
    add r13, 1
    add r14, 1
    add r15, 1
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_1_2
.p2align 6
vpa_1_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    add r8, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_2_2
.p2align 6
vpa_2_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    add r8, 2
    add r9, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_3_2
.p2align 6
vpa_3_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    movzx ecx, byte ptr [rdi+r10+65]
    movzx eax, byte ptr [rdi+r10+8391040]
    movzx ebx, word ptr [rdi+rax*4+25700418]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rbx
    mov byte ptr [rsi+r10+0], dl
    mov byte ptr [rsi+r10+1], bl
    add r8, 2
    add r9, 2
    add r10, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_4_2
.p2align 6
vpa_4_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    movzx ecx, byte ptr [rdi+r10+65]
    movzx eax, byte ptr [rdi+r10+8391040]
    movzx ebx, word ptr [rdi+rax*4+25700418]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rbx
    mov byte ptr [rsi+r10+0], dl
    mov byte ptr [rsi+r10+1], bl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    movzx ecx, byte ptr [rdi+r11+65]
    movzx eax, byte ptr [rdi+r11+8391040]
    movzx ebx, word ptr [rdi+rax*4+25701506]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rbx
    mov byte ptr [rsi+r11+0], dl
    mov byte ptr [rsi+r11+1], bl
    add r8, 2
    add r9, 2
    add r10, 2
    add r11, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_5_2
.p2align 6
vpa_5_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    movzx ecx, byte ptr [rdi+r10+65]
    movzx eax, byte ptr [rdi+r10+8391040]
    movzx ebx, word ptr [rdi+rax*4+25700418]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rbx
    mov byte ptr [rsi+r10+0], dl
    mov byte ptr [rsi+r10+1], bl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    movzx ecx, byte ptr [rdi+r11+65]
    movzx eax, byte ptr [rdi+r11+8391040]
    movzx ebx, word ptr [rdi+rax*4+25701506]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rbx
    mov byte ptr [rsi+r11+0], dl
    mov byte ptr [rsi+r11+1], bl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    movzx ecx, byte ptr [rdi+r12+65]
    movzx eax, byte ptr [rdi+r12+8391040]
    movzx ebx, word ptr [rdi+rax*4+25702594]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rbx
    mov byte ptr [rsi+r12+0], dl
    mov byte ptr [rsi+r12+1], bl
    add r8, 2
    add r9, 2
    add r10, 2
    add r11, 2
    add r12, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_6_2
.p2align 6
vpa_6_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov r13, [rax+64]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    movzx ecx, byte ptr [rdi+r10+65]
    movzx eax, byte ptr [rdi+r10+8391040]
    movzx ebx, word ptr [rdi+rax*4+25700418]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rbx
    mov byte ptr [rsi+r10+0], dl
    mov byte ptr [rsi+r10+1], bl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    movzx ecx, byte ptr [rdi+r11+65]
    movzx eax, byte ptr [rdi+r11+8391040]
    movzx ebx, word ptr [rdi+rax*4+25701506]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rbx
    mov byte ptr [rsi+r11+0], dl
    mov byte ptr [rsi+r11+1], bl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    movzx ecx, byte ptr [rdi+r12+65]
    movzx eax, byte ptr [rdi+r12+8391040]
    movzx ebx, word ptr [rdi+rax*4+25702594]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rbx
    mov byte ptr [rsi+r12+0], dl
    mov byte ptr [rsi+r12+1], bl
    movzx ecx, byte ptr [rdi+r13+64]
    movzx eax, byte ptr [rdi+r13+8391039]
    movzx edx, word ptr [rdi+rax*4+25703682]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rdx
    movzx ecx, byte ptr [rdi+r13+65]
    movzx eax, byte ptr [rdi+r13+8391040]
    movzx ebx, word ptr [rdi+rax*4+25703682]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rbx
    mov byte ptr [rsi+r13+0], dl
    mov byte ptr [rsi+r13+1], bl
    add r8, 2
    add r9, 2
    add r10, 2
    add r11, 2
    add r12, 2
    add r13, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_7_2
.p2align 6
vpa_7_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov r13, [rax+64]
    mov r14, [rax+72]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    movzx ecx, byte ptr [rdi+r10+65]
    movzx eax, byte ptr [rdi+r10+8391040]
    movzx ebx, word ptr [rdi+rax*4+25700418]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rbx
    mov byte ptr [rsi+r10+0], dl
    mov byte ptr [rsi+r10+1], bl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    movzx ecx, byte ptr [rdi+r11+65]
    movzx eax, byte ptr [rdi+r11+8391040]
    movzx ebx, word ptr [rdi+rax*4+25701506]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rbx
    mov byte ptr [rsi+r11+0], dl
    mov byte ptr [rsi+r11+1], bl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    movzx ecx, byte ptr [rdi+r12+65]
    movzx eax, byte ptr [rdi+r12+8391040]
    movzx ebx, word ptr [rdi+rax*4+25702594]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rbx
    mov byte ptr [rsi+r12+0], dl
    mov byte ptr [rsi+r12+1], bl
    movzx ecx, byte ptr [rdi+r13+64]
    movzx eax, byte ptr [rdi+r13+8391039]
    movzx edx, word ptr [rdi+rax*4+25703682]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rdx
    movzx ecx, byte ptr [rdi+r13+65]
    movzx eax, byte ptr [rdi+r13+8391040]
    movzx ebx, word ptr [rdi+rax*4+25703682]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rbx
    mov byte ptr [rsi+r13+0], dl
    mov byte ptr [rsi+r13+1], bl
    movzx ecx, byte ptr [rdi+r14+64]
    movzx eax, byte ptr [rdi+r14+8391039]
    movzx edx, word ptr [rdi+rax*4+25704770]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25704768], rdx
    movzx ecx, byte ptr [rdi+r14+65]
    movzx eax, byte ptr [rdi+r14+8391040]
    movzx ebx, word ptr [rdi+rax*4+25704770]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25704768], rbx
    mov byte ptr [rsi+r14+0], dl
    mov byte ptr [rsi+r14+1], bl
    add r8, 2
    add r9, 2
    add r10, 2
    add r11, 2
    add r12, 2
    add r13, 2
    add r14, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl vpa_8_2
.p2align 6
vpa_8_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r8, [rax+24]
    mov r9, [rax+32]
    mov r10, [rax+40]
    mov r11, [rax+48]
    mov r12, [rax+56]
    mov r13, [rax+64]
    mov r14, [rax+72]
    mov r15, [rax+80]
    mov rsi, [rax+8]
    mov rbp, [rax+16]
    mov rdi, [rax]
.p2align 6
2:
    movzx ecx, byte ptr [rdi+r8+64]
    movzx eax, byte ptr [rdi+r8+8391039]
    movzx edx, word ptr [rdi+rax*4+25698242]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rdx
    movzx ecx, byte ptr [rdi+r8+65]
    movzx eax, byte ptr [rdi+r8+8391040]
    movzx ebx, word ptr [rdi+rax*4+25698242]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25698240], rbx
    mov byte ptr [rsi+r8+0], dl
    mov byte ptr [rsi+r8+1], bl
    movzx ecx, byte ptr [rdi+r9+64]
    movzx eax, byte ptr [rdi+r9+8391039]
    movzx edx, word ptr [rdi+rax*4+25699330]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rdx
    movzx ecx, byte ptr [rdi+r9+65]
    movzx eax, byte ptr [rdi+r9+8391040]
    movzx ebx, word ptr [rdi+rax*4+25699330]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25699328], rbx
    mov byte ptr [rsi+r9+0], dl
    mov byte ptr [rsi+r9+1], bl
    movzx ecx, byte ptr [rdi+r10+64]
    movzx eax, byte ptr [rdi+r10+8391039]
    movzx edx, word ptr [rdi+rax*4+25700418]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rdx
    movzx ecx, byte ptr [rdi+r10+65]
    movzx eax, byte ptr [rdi+r10+8391040]
    movzx ebx, word ptr [rdi+rax*4+25700418]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25700416], rbx
    mov byte ptr [rsi+r10+0], dl
    mov byte ptr [rsi+r10+1], bl
    movzx ecx, byte ptr [rdi+r11+64]
    movzx eax, byte ptr [rdi+r11+8391039]
    movzx edx, word ptr [rdi+rax*4+25701506]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rdx
    movzx ecx, byte ptr [rdi+r11+65]
    movzx eax, byte ptr [rdi+r11+8391040]
    movzx ebx, word ptr [rdi+rax*4+25701506]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25701504], rbx
    mov byte ptr [rsi+r11+0], dl
    mov byte ptr [rsi+r11+1], bl
    movzx ecx, byte ptr [rdi+r12+64]
    movzx eax, byte ptr [rdi+r12+8391039]
    movzx edx, word ptr [rdi+rax*4+25702594]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rdx
    movzx ecx, byte ptr [rdi+r12+65]
    movzx eax, byte ptr [rdi+r12+8391040]
    movzx ebx, word ptr [rdi+rax*4+25702594]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25702592], rbx
    mov byte ptr [rsi+r12+0], dl
    mov byte ptr [rsi+r12+1], bl
    movzx ecx, byte ptr [rdi+r13+64]
    movzx eax, byte ptr [rdi+r13+8391039]
    movzx edx, word ptr [rdi+rax*4+25703682]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rdx
    movzx ecx, byte ptr [rdi+r13+65]
    movzx eax, byte ptr [rdi+r13+8391040]
    movzx ebx, word ptr [rdi+rax*4+25703682]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25703680], rbx
    mov byte ptr [rsi+r13+0], dl
    mov byte ptr [rsi+r13+1], bl
    movzx ecx, byte ptr [rdi+r14+64]
    movzx eax, byte ptr [rdi+r14+8391039]
    movzx edx, word ptr [rdi+rax*4+25704770]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25704768], rdx
    movzx ecx, byte ptr [rdi+r14+65]
    movzx eax, byte ptr [rdi+r14+8391040]
    movzx ebx, word ptr [rdi+rax*4+25704770]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25704768], rbx
    mov byte ptr [rsi+r14+0], dl
    mov byte ptr [rsi+r14+1], bl
    movzx ecx, byte ptr [rdi+r15+64]
    movzx eax, byte ptr [rdi+r15+8391039]
    movzx edx, word ptr [rdi+rax*4+25705858]
    add ecx, edx
    mov rdx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25705856], rdx
    movzx ecx, byte ptr [rdi+r15+65]
    movzx eax, byte ptr [rdi+r15+8391040]
    movzx ebx, word ptr [rdi+rax*4+25705858]
    add ecx, ebx
    mov rbx, qword ptr [rdi+rcx*8+25173632]
    mov qword ptr [rdi+rax*4+25705856], rbx
    mov byte ptr [rsi+r15+0], dl
    mov byte ptr [rsi+r15+1], bl
    add r8, 2
    add r9, 2
    add r10, 2
    add r11, 2
    add r12, 2
    add r13, 2
    add r14, 2
    add r15, 2
    dec rbp
    jnz 2b
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
