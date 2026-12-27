.globl k_m_1_1
.p2align 6
k_m_1_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    add rsi, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_2_1
.p2align 6
k_m_2_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    add rsi, 4
    add rdi, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_3_1
.p2align 6
k_m_3_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_4_1
.p2align 6
k_m_4_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_5_1
.p2align 6
k_m_5_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_6_1
.p2align 6
k_m_6_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
    mov r10, [rax+80]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    add r10, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_8_1
.p2align 6
k_m_8_1:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
    mov r10, [rax+80]
    mov r11, [rax+88]
    mov r12, [rax+96]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r11*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r11+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r12*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r12+0], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r11*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r11+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r12*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r12+1], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r11*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r11+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r12*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r12+2], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rsi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rdi+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+rbp+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r8+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r9+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r10*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r10+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r11*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r11+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r12*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov [r14+r12+3], dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    add r10, 4
    add r11, 4
    add r12, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_4_2
.p2align 6
k_m_4_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov word ptr [r14+rsi+0], bx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov word ptr [r14+rdi+0], bx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov word ptr [r14+rbp+0], bx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov word ptr [r14+r8+0], bx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov word ptr [r14+rsi+2], bx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov word ptr [r14+rdi+2], bx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov word ptr [r14+rbp+2], bx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov word ptr [r14+r8+2], bx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_4_4
.p2align 6
k_m_4_4:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov dword ptr [r14+rsi+0], ebx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov dword ptr [r14+rdi+0], ebx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov dword ptr [r14+rbp+0], ebx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov dword ptr [r14+r8+0], ebx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_6_2
.p2align 6
k_m_6_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
    mov r10, [rax+80]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov word ptr [r14+rsi+0], bx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov word ptr [r14+rdi+0], bx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov word ptr [r14+rbp+0], bx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov word ptr [r14+r8+0], bx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    mov word ptr [r14+r9+0], bx
    movzx eax, word ptr [r13+r10*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    mov word ptr [r14+r10+0], bx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov word ptr [r14+rsi+2], bx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov word ptr [r14+rdi+2], bx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov word ptr [r14+rbp+2], bx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov word ptr [r14+r8+2], bx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    mov word ptr [r14+r9+2], bx
    movzx eax, word ptr [r13+r10*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    mov word ptr [r14+r10+2], bx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    add r10, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_6_4
.p2align 6
k_m_6_4:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
    mov r10, [rax+80]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov dword ptr [r14+rsi+0], ebx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov dword ptr [r14+rdi+0], ebx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov dword ptr [r14+rbp+0], ebx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov dword ptr [r14+r8+0], ebx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    mov dword ptr [r14+r9+0], ebx
    movzx eax, word ptr [r13+r10*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    mov dword ptr [r14+r10+0], ebx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    add r10, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_8_2
.p2align 6
k_m_8_2:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
    mov r10, [rax+80]
    mov r11, [rax+88]
    mov r12, [rax+96]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov word ptr [r14+rsi+0], bx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov word ptr [r14+rdi+0], bx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov word ptr [r14+rbp+0], bx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov word ptr [r14+r8+0], bx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    mov word ptr [r14+r9+0], bx
    movzx eax, word ptr [r13+r10*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    mov word ptr [r14+r10+0], bx
    movzx eax, word ptr [r13+r11*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r11*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    mov word ptr [r14+r11+0], bx
    movzx eax, word ptr [r13+r12*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+r12*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    mov word ptr [r14+r12+0], bx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov word ptr [r14+rsi+2], bx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov word ptr [r14+rdi+2], bx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov word ptr [r14+rbp+2], bx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov word ptr [r14+r8+2], bx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    mov word ptr [r14+r9+2], bx
    movzx eax, word ptr [r13+r10*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    mov word ptr [r14+r10+2], bx
    movzx eax, word ptr [r13+r11*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r11*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    mov word ptr [r14+r11+2], bx
    movzx eax, word ptr [r13+r12*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+r12*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    mov word ptr [r14+r12+2], bx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    add r10, 4
    add r11, 4
    add r12, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
.globl k_m_8_4
.p2align 6
k_m_8_4:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rax, rdi
    mov r13, [rax]
    mov r14, [rax+8]
    mov r15, [rax+16]
    mov rcx, [rax+24]
    mov rdx, [rax+32]
    mov rbx, rsp
    mov rsp, rdx
    mov [rsp+8192], rcx
    mov [rsp+8200], rbx
    mov rsi, [rax+40]
    mov rdi, [rax+48]
    mov rbp, [rax+56]
    mov r8, [rax+64]
    mov r9, [rax+72]
    mov r10, [rax+80]
    mov r11, [rax+88]
    mov r12, [rax+96]
.p2align 6
2:
    movzx eax, word ptr [r13+rsi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    movzx eax, word ptr [r13+rsi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+0]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+0], edx
    mov dword ptr [r14+rsi+0], ebx
    movzx eax, word ptr [r13+rdi*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    movzx eax, word ptr [r13+rdi*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+1024]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+1024], edx
    mov dword ptr [r14+rdi+0], ebx
    movzx eax, word ptr [r13+rbp*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    movzx eax, word ptr [r13+rbp*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+2048]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+2048], edx
    mov dword ptr [r14+rbp+0], ebx
    movzx eax, word ptr [r13+r8*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    movzx eax, word ptr [r13+r8*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+3072]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+3072], edx
    mov dword ptr [r14+r8+0], ebx
    movzx eax, word ptr [r13+r9*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    movzx eax, word ptr [r13+r9*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+4096]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+4096], edx
    mov dword ptr [r14+r9+0], ebx
    movzx eax, word ptr [r13+r10*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    movzx eax, word ptr [r13+r10*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+5120]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+5120], edx
    mov dword ptr [r14+r10+0], ebx
    movzx eax, word ptr [r13+r11*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r11*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r11*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    movzx eax, word ptr [r13+r11*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+6144]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+6144], edx
    mov dword ptr [r14+r11+0], ebx
    movzx eax, word ptr [r13+r12*2+0]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    movzx ebx, dl
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+r12*2+2]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 65280
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+r12*2+4]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 16711680
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    movzx eax, word ptr [r13+r12*2+6]
    movzx ecx, ah
    movzx eax, al
    movzx edx, word ptr [rsp+rax+7168]
    add ecx, edx
    mov rdx, [r15+rcx*8]
    mov ecx, edx
    and ecx, 4278190080
    or ebx, ecx
    shr rdx, 32
    mov dword ptr [rsp+rax+7168], edx
    mov dword ptr [r14+r12+0], ebx
    add rsi, 4
    add rdi, 4
    add rbp, 4
    add r8, 4
    add r9, 4
    add r10, 4
    add r11, 4
    add r12, 4
    dec qword ptr [rsp+8192]
    jnz 2b
    mov rsp, [rsp+8200]
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
