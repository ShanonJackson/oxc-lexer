.intel_syntax noprefix
.text
.globl apart_2_8
.p2align 6
apart_2_8:
push rbx
xor esi, esi
.p2align 6
2:
movzx edx, byte ptr [rdi + rsi + 42047]
movzx r8d, byte ptr [rdi + rsi + 4160]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 42048]
movzx r8d, byte ptr [rdi + rsi + 4161]
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
movzx edx, byte ptr [rdi + rsi + 45887]
movzx r8d, byte ptr [rdi + rsi + 8000]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 45888]
movzx r8d, byte ptr [rdi + rsi + 8001]
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
movzx edx, byte ptr [rdi + rsi + 49727]
movzx r8d, byte ptr [rdi + rsi + 11840]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 49728]
movzx r8d, byte ptr [rdi + rsi + 11841]
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
movzx edx, byte ptr [rdi + rsi + 53567]
movzx r8d, byte ptr [rdi + rsi + 15680]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 53568]
movzx r8d, byte ptr [rdi + rsi + 15681]
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
movzx edx, byte ptr [rdi + rsi + 57407]
movzx r8d, byte ptr [rdi + rsi + 19520]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 57408]
movzx r8d, byte ptr [rdi + rsi + 19521]
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
movzx edx, byte ptr [rdi + rsi + 61247]
movzx r8d, byte ptr [rdi + rsi + 23360]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 61248]
movzx r8d, byte ptr [rdi + rsi + 23361]
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
movzx edx, byte ptr [rdi + rsi + 65087]
movzx r8d, byte ptr [rdi + rsi + 27200]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 65088]
movzx r8d, byte ptr [rdi + rsi + 27201]
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
movzx edx, byte ptr [rdi + rsi + 68927]
movzx r8d, byte ptr [rdi + rsi + 31040]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 68928]
movzx r8d, byte ptr [rdi + rsi + 31041]
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
movzx edx, byte ptr [rdi + rsi + 42049]
movzx r8d, byte ptr [rdi + rsi + 4162]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 42050]
movzx r8d, byte ptr [rdi + rsi + 4163]
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
movzx edx, byte ptr [rdi + rsi + 45889]
movzx r8d, byte ptr [rdi + rsi + 8002]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 45890]
movzx r8d, byte ptr [rdi + rsi + 8003]
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
mov word ptr [rdi + 2*rsi + 87622], r10w
movzx edx, byte ptr [rdi + rsi + 49729]
movzx r8d, byte ptr [rdi + rsi + 11842]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 49730]
movzx r8d, byte ptr [rdi + rsi + 11843]
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
movzx edx, byte ptr [rdi + rsi + 53569]
movzx r8d, byte ptr [rdi + rsi + 15682]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 53570]
movzx r8d, byte ptr [rdi + rsi + 15683]
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
mov word ptr [rdi + 2*rsi + 102982], r10w
movzx edx, byte ptr [rdi + rsi + 57409]
movzx r8d, byte ptr [rdi + rsi + 19522]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 57410]
movzx r8d, byte ptr [rdi + rsi + 19523]
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
movzx edx, byte ptr [rdi + rsi + 61249]
movzx r8d, byte ptr [rdi + rsi + 23362]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 61250]
movzx r8d, byte ptr [rdi + rsi + 23363]
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
mov word ptr [rdi + 2*rsi + 118342], r10w
movzx edx, byte ptr [rdi + rsi + 65089]
movzx r8d, byte ptr [rdi + rsi + 27202]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 65090]
movzx r8d, byte ptr [rdi + rsi + 27203]
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
movzx edx, byte ptr [rdi + rsi + 68929]
movzx r8d, byte ptr [rdi + rsi + 31042]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 68930]
movzx r8d, byte ptr [rdi + rsi + 31043]
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
mov word ptr [rdi + 2*rsi + 133702], r10w
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl pair_2_8
.p2align 6
pair_2_8:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
mov word ptr [rdi + 2*rsi + 87622], r10w
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
mov word ptr [rdi + 2*rsi + 102982], r10w
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
mov word ptr [rdi + 2*rsi + 118342], r10w
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
mov word ptr [rdi + 2*rsi + 133702], r10w
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl pair_4_8
.p2align 6
pair_4_8:
push rbx
xor esi, esi
.p2align 6
2:
mov rax, qword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov word ptr [rdi + 2*rsi + 79940], r11w
mov word ptr [rdi + 2*rsi + 79942], bx
mov rax, qword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
mov word ptr [rdi + 2*rsi + 87620], r11w
mov word ptr [rdi + 2*rsi + 87622], bx
mov rax, qword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov word ptr [rdi + 2*rsi + 95300], r11w
mov word ptr [rdi + 2*rsi + 95302], bx
mov rax, qword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
mov word ptr [rdi + 2*rsi + 102980], r11w
mov word ptr [rdi + 2*rsi + 102982], bx
mov rax, qword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov word ptr [rdi + 2*rsi + 110660], r11w
mov word ptr [rdi + 2*rsi + 110662], bx
mov rax, qword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
mov word ptr [rdi + 2*rsi + 118340], r11w
mov word ptr [rdi + 2*rsi + 118342], bx
mov rax, qword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov word ptr [rdi + 2*rsi + 126020], r11w
mov word ptr [rdi + 2*rsi + 126022], bx
mov rax, qword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
mov word ptr [rdi + 2*rsi + 133700], r11w
mov word ptr [rdi + 2*rsi + 133702], bx
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl pair_1_8
.p2align 6
pair_1_8:
push rbx
xor esi, esi
.p2align 6
2:
movzx eax, word ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
movzx eax, word ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
movzx eax, word ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
movzx eax, word ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
movzx eax, word ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
movzx eax, word ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
movzx eax, word ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
movzx eax, word ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
movzx eax, word ptr [rdi + 2*rsi + 4162]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79938], r9w
movzx eax, word ptr [rdi + 2*rsi + 11842]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87618], r9w
movzx eax, word ptr [rdi + 2*rsi + 19522]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95298], r9w
movzx eax, word ptr [rdi + 2*rsi + 27202]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102978], r9w
movzx eax, word ptr [rdi + 2*rsi + 34882]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110658], r9w
movzx eax, word ptr [rdi + 2*rsi + 42562]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118338], r9w
movzx eax, word ptr [rdi + 2*rsi + 50242]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126018], r9w
movzx eax, word ptr [rdi + 2*rsi + 57922]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133698], r9w
movzx eax, word ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
movzx eax, word ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
movzx eax, word ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
movzx eax, word ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
movzx eax, word ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
movzx eax, word ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
movzx eax, word ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
movzx eax, word ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
movzx eax, word ptr [rdi + 2*rsi + 4166]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79942], r9w
movzx eax, word ptr [rdi + 2*rsi + 11846]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87622], r9w
movzx eax, word ptr [rdi + 2*rsi + 19526]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95302], r9w
movzx eax, word ptr [rdi + 2*rsi + 27206]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102982], r9w
movzx eax, word ptr [rdi + 2*rsi + 34886]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110662], r9w
movzx eax, word ptr [rdi + 2*rsi + 42566]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118342], r9w
movzx eax, word ptr [rdi + 2*rsi + 50246]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126022], r9w
movzx eax, word ptr [rdi + 2*rsi + 57926]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133702], r9w
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl wide_2_8
.p2align 6
wide_2_8:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov word ptr [rdi + 2*rsi + 87620], r9w
mov word ptr [rdi + 2*rsi + 87622], r10w
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov word ptr [rdi + 2*rsi + 102980], r9w
mov word ptr [rdi + 2*rsi + 102982], r10w
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov word ptr [rdi + 2*rsi + 118340], r9w
mov word ptr [rdi + 2*rsi + 118342], r10w
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov word ptr [rdi + 2*rsi + 133700], r9w
mov word ptr [rdi + 2*rsi + 133702], r10w
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl wide_4_8
.p2align 6
wide_4_8:
push rbx
xor esi, esi
.p2align 6
2:
mov rax, qword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], rbx
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov word ptr [rdi + 2*rsi + 79940], r11w
mov word ptr [rdi + 2*rsi + 79942], bx
mov rax, qword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], rbx
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
mov word ptr [rdi + 2*rsi + 87620], r11w
mov word ptr [rdi + 2*rsi + 87622], bx
mov rax, qword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], rbx
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov word ptr [rdi + 2*rsi + 95300], r11w
mov word ptr [rdi + 2*rsi + 95302], bx
mov rax, qword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], rbx
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
mov word ptr [rdi + 2*rsi + 102980], r11w
mov word ptr [rdi + 2*rsi + 102982], bx
mov rax, qword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], rbx
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov word ptr [rdi + 2*rsi + 110660], r11w
mov word ptr [rdi + 2*rsi + 110662], bx
mov rax, qword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], rbx
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
mov word ptr [rdi + 2*rsi + 118340], r11w
mov word ptr [rdi + 2*rsi + 118342], bx
mov rax, qword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], rbx
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov word ptr [rdi + 2*rsi + 126020], r11w
mov word ptr [rdi + 2*rsi + 126022], bx
mov rax, qword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], rbx
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
mov word ptr [rdi + 2*rsi + 133700], r11w
mov word ptr [rdi + 2*rsi + 133702], bx
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl apart_2_12
.p2align 6
apart_2_12:
push rbx
xor esi, esi
.p2align 6
2:
movzx edx, byte ptr [rdi + rsi + 42047]
movzx r8d, byte ptr [rdi + rsi + 4160]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 42048]
movzx r8d, byte ptr [rdi + rsi + 4161]
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
movzx edx, byte ptr [rdi + rsi + 44607]
movzx r8d, byte ptr [rdi + rsi + 6720]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 44608]
movzx r8d, byte ptr [rdi + rsi + 6721]
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 85056], r9w
mov word ptr [rdi + 2*rsi + 85058], r10w
movzx edx, byte ptr [rdi + rsi + 47167]
movzx r8d, byte ptr [rdi + rsi + 9280]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 47168]
movzx r8d, byte ptr [rdi + rsi + 9281]
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 90176], r9w
mov word ptr [rdi + 2*rsi + 90178], r10w
movzx edx, byte ptr [rdi + rsi + 49727]
movzx r8d, byte ptr [rdi + rsi + 11840]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 49728]
movzx r8d, byte ptr [rdi + rsi + 11841]
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
movzx edx, byte ptr [rdi + rsi + 52287]
movzx r8d, byte ptr [rdi + rsi + 14400]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 52288]
movzx r8d, byte ptr [rdi + rsi + 14401]
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 100416], r9w
mov word ptr [rdi + 2*rsi + 100418], r10w
movzx edx, byte ptr [rdi + rsi + 54847]
movzx r8d, byte ptr [rdi + rsi + 16960]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 54848]
movzx r8d, byte ptr [rdi + rsi + 16961]
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 105536], r9w
mov word ptr [rdi + 2*rsi + 105538], r10w
movzx edx, byte ptr [rdi + rsi + 57407]
movzx r8d, byte ptr [rdi + rsi + 19520]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 57408]
movzx r8d, byte ptr [rdi + rsi + 19521]
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
movzx edx, byte ptr [rdi + rsi + 59967]
movzx r8d, byte ptr [rdi + rsi + 22080]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 59968]
movzx r8d, byte ptr [rdi + rsi + 22081]
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 115776], r9w
mov word ptr [rdi + 2*rsi + 115778], r10w
movzx edx, byte ptr [rdi + rsi + 62527]
movzx r8d, byte ptr [rdi + rsi + 24640]
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 62528]
movzx r8d, byte ptr [rdi + rsi + 24641]
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 120896], r9w
mov word ptr [rdi + 2*rsi + 120898], r10w
movzx edx, byte ptr [rdi + rsi + 65087]
movzx r8d, byte ptr [rdi + rsi + 27200]
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 65088]
movzx r8d, byte ptr [rdi + rsi + 27201]
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
movzx edx, byte ptr [rdi + rsi + 67647]
movzx r8d, byte ptr [rdi + rsi + 29760]
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 67648]
movzx r8d, byte ptr [rdi + rsi + 29761]
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 131136], r9w
mov word ptr [rdi + 2*rsi + 131138], r10w
movzx edx, byte ptr [rdi + rsi + 70207]
movzx r8d, byte ptr [rdi + rsi + 32320]
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 70208]
movzx r8d, byte ptr [rdi + rsi + 32321]
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 136256], r9w
mov word ptr [rdi + 2*rsi + 136258], r10w
movzx edx, byte ptr [rdi + rsi + 42049]
movzx r8d, byte ptr [rdi + rsi + 4162]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 42050]
movzx r8d, byte ptr [rdi + rsi + 4163]
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
movzx edx, byte ptr [rdi + rsi + 44609]
movzx r8d, byte ptr [rdi + rsi + 6722]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 44610]
movzx r8d, byte ptr [rdi + rsi + 6723]
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 85060], r9w
mov word ptr [rdi + 2*rsi + 85062], r10w
movzx edx, byte ptr [rdi + rsi + 47169]
movzx r8d, byte ptr [rdi + rsi + 9282]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 47170]
movzx r8d, byte ptr [rdi + rsi + 9283]
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 90180], r9w
mov word ptr [rdi + 2*rsi + 90182], r10w
movzx edx, byte ptr [rdi + rsi + 49729]
movzx r8d, byte ptr [rdi + rsi + 11842]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 49730]
movzx r8d, byte ptr [rdi + rsi + 11843]
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
movzx edx, byte ptr [rdi + rsi + 52289]
movzx r8d, byte ptr [rdi + rsi + 14402]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 52290]
movzx r8d, byte ptr [rdi + rsi + 14403]
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 100420], r9w
mov word ptr [rdi + 2*rsi + 100422], r10w
movzx edx, byte ptr [rdi + rsi + 54849]
movzx r8d, byte ptr [rdi + rsi + 16962]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 54850]
movzx r8d, byte ptr [rdi + rsi + 16963]
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 105540], r9w
mov word ptr [rdi + 2*rsi + 105542], r10w
movzx edx, byte ptr [rdi + rsi + 57409]
movzx r8d, byte ptr [rdi + rsi + 19522]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 57410]
movzx r8d, byte ptr [rdi + rsi + 19523]
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
movzx edx, byte ptr [rdi + rsi + 59969]
movzx r8d, byte ptr [rdi + rsi + 22082]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 59970]
movzx r8d, byte ptr [rdi + rsi + 22083]
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 115780], r9w
mov word ptr [rdi + 2*rsi + 115782], r10w
movzx edx, byte ptr [rdi + rsi + 62529]
movzx r8d, byte ptr [rdi + rsi + 24642]
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 62530]
movzx r8d, byte ptr [rdi + rsi + 24643]
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 120900], r9w
mov word ptr [rdi + 2*rsi + 120902], r10w
movzx edx, byte ptr [rdi + rsi + 65089]
movzx r8d, byte ptr [rdi + rsi + 27202]
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 65090]
movzx r8d, byte ptr [rdi + rsi + 27203]
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
movzx edx, byte ptr [rdi + rsi + 67649]
movzx r8d, byte ptr [rdi + rsi + 29762]
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 67650]
movzx r8d, byte ptr [rdi + rsi + 29763]
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 131140], r9w
mov word ptr [rdi + 2*rsi + 131142], r10w
movzx edx, byte ptr [rdi + rsi + 70209]
movzx r8d, byte ptr [rdi + rsi + 32322]
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 70210]
movzx r8d, byte ptr [rdi + rsi + 32323]
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 136260], r9w
mov word ptr [rdi + 2*rsi + 136262], r10w
add rsi, 4
cmp rsi, 2560
jne 2b
pop rbx
ret
.globl pair_2_12
.p2align 6
pair_2_12:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov eax, dword ptr [rdi + 2*rsi + 9280]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 85056], r9w
mov word ptr [rdi + 2*rsi + 85058], r10w
mov eax, dword ptr [rdi + 2*rsi + 14400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 90176], r9w
mov word ptr [rdi + 2*rsi + 90178], r10w
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov eax, dword ptr [rdi + 2*rsi + 24640]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 100416], r9w
mov word ptr [rdi + 2*rsi + 100418], r10w
mov eax, dword ptr [rdi + 2*rsi + 29760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 105536], r9w
mov word ptr [rdi + 2*rsi + 105538], r10w
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov eax, dword ptr [rdi + 2*rsi + 40000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 115776], r9w
mov word ptr [rdi + 2*rsi + 115778], r10w
mov eax, dword ptr [rdi + 2*rsi + 45120]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 120896], r9w
mov word ptr [rdi + 2*rsi + 120898], r10w
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov eax, dword ptr [rdi + 2*rsi + 55360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 131136], r9w
mov word ptr [rdi + 2*rsi + 131138], r10w
mov eax, dword ptr [rdi + 2*rsi + 60480]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 136256], r9w
mov word ptr [rdi + 2*rsi + 136258], r10w
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
mov eax, dword ptr [rdi + 2*rsi + 9284]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 85060], r9w
mov word ptr [rdi + 2*rsi + 85062], r10w
mov eax, dword ptr [rdi + 2*rsi + 14404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 90180], r9w
mov word ptr [rdi + 2*rsi + 90182], r10w
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
mov eax, dword ptr [rdi + 2*rsi + 24644]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 100420], r9w
mov word ptr [rdi + 2*rsi + 100422], r10w
mov eax, dword ptr [rdi + 2*rsi + 29764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 105540], r9w
mov word ptr [rdi + 2*rsi + 105542], r10w
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
mov eax, dword ptr [rdi + 2*rsi + 40004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 115780], r9w
mov word ptr [rdi + 2*rsi + 115782], r10w
mov eax, dword ptr [rdi + 2*rsi + 45124]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 120900], r9w
mov word ptr [rdi + 2*rsi + 120902], r10w
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
mov eax, dword ptr [rdi + 2*rsi + 55364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 131140], r9w
mov word ptr [rdi + 2*rsi + 131142], r10w
mov eax, dword ptr [rdi + 2*rsi + 60484]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 136260], r9w
mov word ptr [rdi + 2*rsi + 136262], r10w
add rsi, 4
cmp rsi, 2560
jne 2b
pop rbx
ret
.globl pair_4_12
.p2align 6
pair_4_12:
push rbx
xor esi, esi
.p2align 6
2:
mov rax, qword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov word ptr [rdi + 2*rsi + 79940], r11w
mov word ptr [rdi + 2*rsi + 79942], bx
mov rax, qword ptr [rdi + 2*rsi + 9280]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 85056], r9w
mov word ptr [rdi + 2*rsi + 85058], r10w
mov word ptr [rdi + 2*rsi + 85060], r11w
mov word ptr [rdi + 2*rsi + 85062], bx
mov rax, qword ptr [rdi + 2*rsi + 14400]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 90176], r9w
mov word ptr [rdi + 2*rsi + 90178], r10w
mov word ptr [rdi + 2*rsi + 90180], r11w
mov word ptr [rdi + 2*rsi + 90182], bx
mov rax, qword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov word ptr [rdi + 2*rsi + 95300], r11w
mov word ptr [rdi + 2*rsi + 95302], bx
mov rax, qword ptr [rdi + 2*rsi + 24640]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 100416], r9w
mov word ptr [rdi + 2*rsi + 100418], r10w
mov word ptr [rdi + 2*rsi + 100420], r11w
mov word ptr [rdi + 2*rsi + 100422], bx
mov rax, qword ptr [rdi + 2*rsi + 29760]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 105536], r9w
mov word ptr [rdi + 2*rsi + 105538], r10w
mov word ptr [rdi + 2*rsi + 105540], r11w
mov word ptr [rdi + 2*rsi + 105542], bx
mov rax, qword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov word ptr [rdi + 2*rsi + 110660], r11w
mov word ptr [rdi + 2*rsi + 110662], bx
mov rax, qword ptr [rdi + 2*rsi + 40000]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 115776], r9w
mov word ptr [rdi + 2*rsi + 115778], r10w
mov word ptr [rdi + 2*rsi + 115780], r11w
mov word ptr [rdi + 2*rsi + 115782], bx
mov rax, qword ptr [rdi + 2*rsi + 45120]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 120896], r9w
mov word ptr [rdi + 2*rsi + 120898], r10w
mov word ptr [rdi + 2*rsi + 120900], r11w
mov word ptr [rdi + 2*rsi + 120902], bx
mov rax, qword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov word ptr [rdi + 2*rsi + 126020], r11w
mov word ptr [rdi + 2*rsi + 126022], bx
mov rax, qword ptr [rdi + 2*rsi + 55360]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 131136], r9w
mov word ptr [rdi + 2*rsi + 131138], r10w
mov word ptr [rdi + 2*rsi + 131140], r11w
mov word ptr [rdi + 2*rsi + 131142], bx
mov rax, qword ptr [rdi + 2*rsi + 60480]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r11d
shr r11, 32
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], ebx
shr rbx, 32
mov word ptr [rdi + 2*rsi + 136256], r9w
mov word ptr [rdi + 2*rsi + 136258], r10w
mov word ptr [rdi + 2*rsi + 136260], r11w
mov word ptr [rdi + 2*rsi + 136262], bx
add rsi, 4
cmp rsi, 2560
jne 2b
pop rbx
ret
.globl pair_2_16
.p2align 6
pair_2_16:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov eax, dword ptr [rdi + 2*rsi + 8000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 83776], r9w
mov word ptr [rdi + 2*rsi + 83778], r10w
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
mov eax, dword ptr [rdi + 2*rsi + 15680]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 91456], r9w
mov word ptr [rdi + 2*rsi + 91458], r10w
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov eax, dword ptr [rdi + 2*rsi + 23360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 99136], r9w
mov word ptr [rdi + 2*rsi + 99138], r10w
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
mov eax, dword ptr [rdi + 2*rsi + 31040]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 106816], r9w
mov word ptr [rdi + 2*rsi + 106818], r10w
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov eax, dword ptr [rdi + 2*rsi + 38720]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 114496], r9w
mov word ptr [rdi + 2*rsi + 114498], r10w
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
mov eax, dword ptr [rdi + 2*rsi + 46400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 122176], r9w
mov word ptr [rdi + 2*rsi + 122178], r10w
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov eax, dword ptr [rdi + 2*rsi + 54080]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 129856], r9w
mov word ptr [rdi + 2*rsi + 129858], r10w
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
mov eax, dword ptr [rdi + 2*rsi + 61760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 137536], r9w
mov word ptr [rdi + 2*rsi + 137538], r10w
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
mov eax, dword ptr [rdi + 2*rsi + 8004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 83780], r9w
mov word ptr [rdi + 2*rsi + 83782], r10w
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
mov word ptr [rdi + 2*rsi + 87622], r10w
mov eax, dword ptr [rdi + 2*rsi + 15684]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 91460], r9w
mov word ptr [rdi + 2*rsi + 91462], r10w
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
mov eax, dword ptr [rdi + 2*rsi + 23364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 99140], r9w
mov word ptr [rdi + 2*rsi + 99142], r10w
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
mov word ptr [rdi + 2*rsi + 102982], r10w
mov eax, dword ptr [rdi + 2*rsi + 31044]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 106820], r9w
mov word ptr [rdi + 2*rsi + 106822], r10w
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
mov eax, dword ptr [rdi + 2*rsi + 38724]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 114500], r9w
mov word ptr [rdi + 2*rsi + 114502], r10w
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
mov word ptr [rdi + 2*rsi + 118342], r10w
mov eax, dword ptr [rdi + 2*rsi + 46404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 122180], r9w
mov word ptr [rdi + 2*rsi + 122182], r10w
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
mov eax, dword ptr [rdi + 2*rsi + 54084]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 129860], r9w
mov word ptr [rdi + 2*rsi + 129862], r10w
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
mov word ptr [rdi + 2*rsi + 133702], r10w
mov eax, dword ptr [rdi + 2*rsi + 61764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r10d
shr r10, 32
mov word ptr [rdi + 2*rsi + 137540], r9w
mov word ptr [rdi + 2*rsi + 137542], r10w
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.globl wide_2_12
.p2align 6
wide_2_12:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov eax, dword ptr [rdi + 2*rsi + 9280]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov word ptr [rdi + 2*rsi + 85056], r9w
mov word ptr [rdi + 2*rsi + 85058], r10w
mov eax, dword ptr [rdi + 2*rsi + 14400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov word ptr [rdi + 2*rsi + 90176], r9w
mov word ptr [rdi + 2*rsi + 90178], r10w
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov eax, dword ptr [rdi + 2*rsi + 24640]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov word ptr [rdi + 2*rsi + 100416], r9w
mov word ptr [rdi + 2*rsi + 100418], r10w
mov eax, dword ptr [rdi + 2*rsi + 29760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov word ptr [rdi + 2*rsi + 105536], r9w
mov word ptr [rdi + 2*rsi + 105538], r10w
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov eax, dword ptr [rdi + 2*rsi + 40000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov word ptr [rdi + 2*rsi + 115776], r9w
mov word ptr [rdi + 2*rsi + 115778], r10w
mov eax, dword ptr [rdi + 2*rsi + 45120]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
mov word ptr [rdi + 2*rsi + 120896], r9w
mov word ptr [rdi + 2*rsi + 120898], r10w
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov eax, dword ptr [rdi + 2*rsi + 55360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
mov word ptr [rdi + 2*rsi + 131136], r9w
mov word ptr [rdi + 2*rsi + 131138], r10w
mov eax, dword ptr [rdi + 2*rsi + 60480]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
mov word ptr [rdi + 2*rsi + 136256], r9w
mov word ptr [rdi + 2*rsi + 136258], r10w
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
mov eax, dword ptr [rdi + 2*rsi + 9284]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov word ptr [rdi + 2*rsi + 85060], r9w
mov word ptr [rdi + 2*rsi + 85062], r10w
mov eax, dword ptr [rdi + 2*rsi + 14404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov word ptr [rdi + 2*rsi + 90180], r9w
mov word ptr [rdi + 2*rsi + 90182], r10w
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
mov eax, dword ptr [rdi + 2*rsi + 24644]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov word ptr [rdi + 2*rsi + 100420], r9w
mov word ptr [rdi + 2*rsi + 100422], r10w
mov eax, dword ptr [rdi + 2*rsi + 29764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov word ptr [rdi + 2*rsi + 105540], r9w
mov word ptr [rdi + 2*rsi + 105542], r10w
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
mov eax, dword ptr [rdi + 2*rsi + 40004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov word ptr [rdi + 2*rsi + 115780], r9w
mov word ptr [rdi + 2*rsi + 115782], r10w
mov eax, dword ptr [rdi + 2*rsi + 45124]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
mov word ptr [rdi + 2*rsi + 120900], r9w
mov word ptr [rdi + 2*rsi + 120902], r10w
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
mov eax, dword ptr [rdi + 2*rsi + 55364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
mov word ptr [rdi + 2*rsi + 131140], r9w
mov word ptr [rdi + 2*rsi + 131142], r10w
mov eax, dword ptr [rdi + 2*rsi + 60484]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
mov word ptr [rdi + 2*rsi + 136260], r9w
mov word ptr [rdi + 2*rsi + 136262], r10w
add rsi, 4
cmp rsi, 2560
jne 2b
pop rbx
ret
.globl wide_2_16
.p2align 6
wide_2_16:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov word ptr [rdi + 2*rsi + 79936], r9w
mov word ptr [rdi + 2*rsi + 79938], r10w
mov eax, dword ptr [rdi + 2*rsi + 8000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov word ptr [rdi + 2*rsi + 83776], r9w
mov word ptr [rdi + 2*rsi + 83778], r10w
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov word ptr [rdi + 2*rsi + 87616], r9w
mov word ptr [rdi + 2*rsi + 87618], r10w
mov eax, dword ptr [rdi + 2*rsi + 15680]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov word ptr [rdi + 2*rsi + 91456], r9w
mov word ptr [rdi + 2*rsi + 91458], r10w
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov word ptr [rdi + 2*rsi + 95296], r9w
mov word ptr [rdi + 2*rsi + 95298], r10w
mov eax, dword ptr [rdi + 2*rsi + 23360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov word ptr [rdi + 2*rsi + 99136], r9w
mov word ptr [rdi + 2*rsi + 99138], r10w
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov word ptr [rdi + 2*rsi + 102976], r9w
mov word ptr [rdi + 2*rsi + 102978], r10w
mov eax, dword ptr [rdi + 2*rsi + 31040]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov word ptr [rdi + 2*rsi + 106816], r9w
mov word ptr [rdi + 2*rsi + 106818], r10w
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
mov word ptr [rdi + 2*rsi + 110656], r9w
mov word ptr [rdi + 2*rsi + 110658], r10w
mov eax, dword ptr [rdi + 2*rsi + 38720]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
mov word ptr [rdi + 2*rsi + 114496], r9w
mov word ptr [rdi + 2*rsi + 114498], r10w
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
mov word ptr [rdi + 2*rsi + 118336], r9w
mov word ptr [rdi + 2*rsi + 118338], r10w
mov eax, dword ptr [rdi + 2*rsi + 46400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
mov word ptr [rdi + 2*rsi + 122176], r9w
mov word ptr [rdi + 2*rsi + 122178], r10w
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r10
mov word ptr [rdi + 2*rsi + 126016], r9w
mov word ptr [rdi + 2*rsi + 126018], r10w
mov eax, dword ptr [rdi + 2*rsi + 54080]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r10
mov word ptr [rdi + 2*rsi + 129856], r9w
mov word ptr [rdi + 2*rsi + 129858], r10w
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r10
mov word ptr [rdi + 2*rsi + 133696], r9w
mov word ptr [rdi + 2*rsi + 133698], r10w
mov eax, dword ptr [rdi + 2*rsi + 61760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r10
mov word ptr [rdi + 2*rsi + 137536], r9w
mov word ptr [rdi + 2*rsi + 137538], r10w
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov word ptr [rdi + 2*rsi + 79940], r9w
mov word ptr [rdi + 2*rsi + 79942], r10w
mov eax, dword ptr [rdi + 2*rsi + 8004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov word ptr [rdi + 2*rsi + 83780], r9w
mov word ptr [rdi + 2*rsi + 83782], r10w
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov word ptr [rdi + 2*rsi + 87620], r9w
mov word ptr [rdi + 2*rsi + 87622], r10w
mov eax, dword ptr [rdi + 2*rsi + 15684]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov word ptr [rdi + 2*rsi + 91460], r9w
mov word ptr [rdi + 2*rsi + 91462], r10w
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov word ptr [rdi + 2*rsi + 95300], r9w
mov word ptr [rdi + 2*rsi + 95302], r10w
mov eax, dword ptr [rdi + 2*rsi + 23364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov word ptr [rdi + 2*rsi + 99140], r9w
mov word ptr [rdi + 2*rsi + 99142], r10w
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov word ptr [rdi + 2*rsi + 102980], r9w
mov word ptr [rdi + 2*rsi + 102982], r10w
mov eax, dword ptr [rdi + 2*rsi + 31044]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov word ptr [rdi + 2*rsi + 106820], r9w
mov word ptr [rdi + 2*rsi + 106822], r10w
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
mov word ptr [rdi + 2*rsi + 110660], r9w
mov word ptr [rdi + 2*rsi + 110662], r10w
mov eax, dword ptr [rdi + 2*rsi + 38724]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
mov word ptr [rdi + 2*rsi + 114500], r9w
mov word ptr [rdi + 2*rsi + 114502], r10w
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
mov word ptr [rdi + 2*rsi + 118340], r9w
mov word ptr [rdi + 2*rsi + 118342], r10w
mov eax, dword ptr [rdi + 2*rsi + 46404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
mov word ptr [rdi + 2*rsi + 122180], r9w
mov word ptr [rdi + 2*rsi + 122182], r10w
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r10
mov word ptr [rdi + 2*rsi + 126020], r9w
mov word ptr [rdi + 2*rsi + 126022], r10w
mov eax, dword ptr [rdi + 2*rsi + 54084]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r10
mov word ptr [rdi + 2*rsi + 129860], r9w
mov word ptr [rdi + 2*rsi + 129862], r10w
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r10
mov word ptr [rdi + 2*rsi + 133700], r9w
mov word ptr [rdi + 2*rsi + 133702], r10w
mov eax, dword ptr [rdi + 2*rsi + 61764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r10
mov word ptr [rdi + 2*rsi + 137540], r9w
mov word ptr [rdi + 2*rsi + 137542], r10w
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.globl apart_1_8
.p2align 6
apart_1_8:
push rbx
xor esi, esi
.p2align 6
2:
movzx edx, byte ptr [rdi + rsi + 42047]
movzx r8d, byte ptr [rdi + rsi + 4160]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
movzx edx, byte ptr [rdi + rsi + 45887]
movzx r8d, byte ptr [rdi + rsi + 8000]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
movzx edx, byte ptr [rdi + rsi + 49727]
movzx r8d, byte ptr [rdi + rsi + 11840]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
movzx edx, byte ptr [rdi + rsi + 53567]
movzx r8d, byte ptr [rdi + rsi + 15680]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
movzx edx, byte ptr [rdi + rsi + 57407]
movzx r8d, byte ptr [rdi + rsi + 19520]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
movzx edx, byte ptr [rdi + rsi + 61247]
movzx r8d, byte ptr [rdi + rsi + 23360]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
movzx edx, byte ptr [rdi + rsi + 65087]
movzx r8d, byte ptr [rdi + rsi + 27200]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
movzx edx, byte ptr [rdi + rsi + 68927]
movzx r8d, byte ptr [rdi + rsi + 31040]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
movzx edx, byte ptr [rdi + rsi + 42048]
movzx r8d, byte ptr [rdi + rsi + 4161]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79938], r9w
movzx edx, byte ptr [rdi + rsi + 45888]
movzx r8d, byte ptr [rdi + rsi + 8001]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87618], r9w
movzx edx, byte ptr [rdi + rsi + 49728]
movzx r8d, byte ptr [rdi + rsi + 11841]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95298], r9w
movzx edx, byte ptr [rdi + rsi + 53568]
movzx r8d, byte ptr [rdi + rsi + 15681]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102978], r9w
movzx edx, byte ptr [rdi + rsi + 57408]
movzx r8d, byte ptr [rdi + rsi + 19521]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110658], r9w
movzx edx, byte ptr [rdi + rsi + 61248]
movzx r8d, byte ptr [rdi + rsi + 23361]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118338], r9w
movzx edx, byte ptr [rdi + rsi + 65088]
movzx r8d, byte ptr [rdi + rsi + 27201]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126018], r9w
movzx edx, byte ptr [rdi + rsi + 68928]
movzx r8d, byte ptr [rdi + rsi + 31041]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133698], r9w
movzx edx, byte ptr [rdi + rsi + 42049]
movzx r8d, byte ptr [rdi + rsi + 4162]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
movzx edx, byte ptr [rdi + rsi + 45889]
movzx r8d, byte ptr [rdi + rsi + 8002]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
movzx edx, byte ptr [rdi + rsi + 49729]
movzx r8d, byte ptr [rdi + rsi + 11842]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
movzx edx, byte ptr [rdi + rsi + 53569]
movzx r8d, byte ptr [rdi + rsi + 15682]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
movzx edx, byte ptr [rdi + rsi + 57409]
movzx r8d, byte ptr [rdi + rsi + 19522]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
movzx edx, byte ptr [rdi + rsi + 61249]
movzx r8d, byte ptr [rdi + rsi + 23362]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
movzx edx, byte ptr [rdi + rsi + 65089]
movzx r8d, byte ptr [rdi + rsi + 27202]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
movzx edx, byte ptr [rdi + rsi + 68929]
movzx r8d, byte ptr [rdi + rsi + 31042]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
movzx edx, byte ptr [rdi + rsi + 42050]
movzx r8d, byte ptr [rdi + rsi + 4163]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79942], r9w
movzx edx, byte ptr [rdi + rsi + 45890]
movzx r8d, byte ptr [rdi + rsi + 8003]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87622], r9w
movzx edx, byte ptr [rdi + rsi + 49730]
movzx r8d, byte ptr [rdi + rsi + 11843]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95302], r9w
movzx edx, byte ptr [rdi + rsi + 53570]
movzx r8d, byte ptr [rdi + rsi + 15683]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102982], r9w
movzx edx, byte ptr [rdi + rsi + 57410]
movzx r8d, byte ptr [rdi + rsi + 19523]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110662], r9w
movzx edx, byte ptr [rdi + rsi + 61250]
movzx r8d, byte ptr [rdi + rsi + 23363]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118342], r9w
movzx edx, byte ptr [rdi + rsi + 65090]
movzx r8d, byte ptr [rdi + rsi + 27203]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126022], r9w
movzx edx, byte ptr [rdi + rsi + 68930]
movzx r8d, byte ptr [rdi + rsi + 31043]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133702], r9w
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl apart_1_16
.p2align 6
apart_1_16:
push rbx
xor esi, esi
.p2align 6
2:
movzx edx, byte ptr [rdi + rsi + 42047]
movzx r8d, byte ptr [rdi + rsi + 4160]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
movzx edx, byte ptr [rdi + rsi + 43967]
movzx r8d, byte ptr [rdi + rsi + 6080]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83776], r9w
movzx edx, byte ptr [rdi + rsi + 45887]
movzx r8d, byte ptr [rdi + rsi + 8000]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
movzx edx, byte ptr [rdi + rsi + 47807]
movzx r8d, byte ptr [rdi + rsi + 9920]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91456], r9w
movzx edx, byte ptr [rdi + rsi + 49727]
movzx r8d, byte ptr [rdi + rsi + 11840]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
movzx edx, byte ptr [rdi + rsi + 51647]
movzx r8d, byte ptr [rdi + rsi + 13760]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99136], r9w
movzx edx, byte ptr [rdi + rsi + 53567]
movzx r8d, byte ptr [rdi + rsi + 15680]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
movzx edx, byte ptr [rdi + rsi + 55487]
movzx r8d, byte ptr [rdi + rsi + 17600]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106816], r9w
movzx edx, byte ptr [rdi + rsi + 57407]
movzx r8d, byte ptr [rdi + rsi + 19520]
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
movzx edx, byte ptr [rdi + rsi + 59327]
movzx r8d, byte ptr [rdi + rsi + 21440]
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114496], r9w
movzx edx, byte ptr [rdi + rsi + 61247]
movzx r8d, byte ptr [rdi + rsi + 23360]
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
movzx edx, byte ptr [rdi + rsi + 63167]
movzx r8d, byte ptr [rdi + rsi + 25280]
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122176], r9w
movzx edx, byte ptr [rdi + rsi + 65087]
movzx r8d, byte ptr [rdi + rsi + 27200]
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
movzx edx, byte ptr [rdi + rsi + 67007]
movzx r8d, byte ptr [rdi + rsi + 29120]
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129856], r9w
movzx edx, byte ptr [rdi + rsi + 68927]
movzx r8d, byte ptr [rdi + rsi + 31040]
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
movzx edx, byte ptr [rdi + rsi + 70847]
movzx r8d, byte ptr [rdi + rsi + 32960]
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137536], r9w
movzx edx, byte ptr [rdi + rsi + 42048]
movzx r8d, byte ptr [rdi + rsi + 4161]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79938], r9w
movzx edx, byte ptr [rdi + rsi + 43968]
movzx r8d, byte ptr [rdi + rsi + 6081]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83778], r9w
movzx edx, byte ptr [rdi + rsi + 45888]
movzx r8d, byte ptr [rdi + rsi + 8001]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87618], r9w
movzx edx, byte ptr [rdi + rsi + 47808]
movzx r8d, byte ptr [rdi + rsi + 9921]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91458], r9w
movzx edx, byte ptr [rdi + rsi + 49728]
movzx r8d, byte ptr [rdi + rsi + 11841]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95298], r9w
movzx edx, byte ptr [rdi + rsi + 51648]
movzx r8d, byte ptr [rdi + rsi + 13761]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99138], r9w
movzx edx, byte ptr [rdi + rsi + 53568]
movzx r8d, byte ptr [rdi + rsi + 15681]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102978], r9w
movzx edx, byte ptr [rdi + rsi + 55488]
movzx r8d, byte ptr [rdi + rsi + 17601]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106818], r9w
movzx edx, byte ptr [rdi + rsi + 57408]
movzx r8d, byte ptr [rdi + rsi + 19521]
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110658], r9w
movzx edx, byte ptr [rdi + rsi + 59328]
movzx r8d, byte ptr [rdi + rsi + 21441]
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114498], r9w
movzx edx, byte ptr [rdi + rsi + 61248]
movzx r8d, byte ptr [rdi + rsi + 23361]
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118338], r9w
movzx edx, byte ptr [rdi + rsi + 63168]
movzx r8d, byte ptr [rdi + rsi + 25281]
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122178], r9w
movzx edx, byte ptr [rdi + rsi + 65088]
movzx r8d, byte ptr [rdi + rsi + 27201]
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126018], r9w
movzx edx, byte ptr [rdi + rsi + 67008]
movzx r8d, byte ptr [rdi + rsi + 29121]
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129858], r9w
movzx edx, byte ptr [rdi + rsi + 68928]
movzx r8d, byte ptr [rdi + rsi + 31041]
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133698], r9w
movzx edx, byte ptr [rdi + rsi + 70848]
movzx r8d, byte ptr [rdi + rsi + 32961]
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137538], r9w
movzx edx, byte ptr [rdi + rsi + 42049]
movzx r8d, byte ptr [rdi + rsi + 4162]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
movzx edx, byte ptr [rdi + rsi + 43969]
movzx r8d, byte ptr [rdi + rsi + 6082]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83780], r9w
movzx edx, byte ptr [rdi + rsi + 45889]
movzx r8d, byte ptr [rdi + rsi + 8002]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
movzx edx, byte ptr [rdi + rsi + 47809]
movzx r8d, byte ptr [rdi + rsi + 9922]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91460], r9w
movzx edx, byte ptr [rdi + rsi + 49729]
movzx r8d, byte ptr [rdi + rsi + 11842]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
movzx edx, byte ptr [rdi + rsi + 51649]
movzx r8d, byte ptr [rdi + rsi + 13762]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99140], r9w
movzx edx, byte ptr [rdi + rsi + 53569]
movzx r8d, byte ptr [rdi + rsi + 15682]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
movzx edx, byte ptr [rdi + rsi + 55489]
movzx r8d, byte ptr [rdi + rsi + 17602]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106820], r9w
movzx edx, byte ptr [rdi + rsi + 57409]
movzx r8d, byte ptr [rdi + rsi + 19522]
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
movzx edx, byte ptr [rdi + rsi + 59329]
movzx r8d, byte ptr [rdi + rsi + 21442]
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114500], r9w
movzx edx, byte ptr [rdi + rsi + 61249]
movzx r8d, byte ptr [rdi + rsi + 23362]
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
movzx edx, byte ptr [rdi + rsi + 63169]
movzx r8d, byte ptr [rdi + rsi + 25282]
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122180], r9w
movzx edx, byte ptr [rdi + rsi + 65089]
movzx r8d, byte ptr [rdi + rsi + 27202]
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
movzx edx, byte ptr [rdi + rsi + 67009]
movzx r8d, byte ptr [rdi + rsi + 29122]
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129860], r9w
movzx edx, byte ptr [rdi + rsi + 68929]
movzx r8d, byte ptr [rdi + rsi + 31042]
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
movzx edx, byte ptr [rdi + rsi + 70849]
movzx r8d, byte ptr [rdi + rsi + 32962]
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137540], r9w
movzx edx, byte ptr [rdi + rsi + 42050]
movzx r8d, byte ptr [rdi + rsi + 4163]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79942], r9w
movzx edx, byte ptr [rdi + rsi + 43970]
movzx r8d, byte ptr [rdi + rsi + 6083]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83782], r9w
movzx edx, byte ptr [rdi + rsi + 45890]
movzx r8d, byte ptr [rdi + rsi + 8003]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87622], r9w
movzx edx, byte ptr [rdi + rsi + 47810]
movzx r8d, byte ptr [rdi + rsi + 9923]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91462], r9w
movzx edx, byte ptr [rdi + rsi + 49730]
movzx r8d, byte ptr [rdi + rsi + 11843]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95302], r9w
movzx edx, byte ptr [rdi + rsi + 51650]
movzx r8d, byte ptr [rdi + rsi + 13763]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99142], r9w
movzx edx, byte ptr [rdi + rsi + 53570]
movzx r8d, byte ptr [rdi + rsi + 15683]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102982], r9w
movzx edx, byte ptr [rdi + rsi + 55490]
movzx r8d, byte ptr [rdi + rsi + 17603]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106822], r9w
movzx edx, byte ptr [rdi + rsi + 57410]
movzx r8d, byte ptr [rdi + rsi + 19523]
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110662], r9w
movzx edx, byte ptr [rdi + rsi + 59330]
movzx r8d, byte ptr [rdi + rsi + 21443]
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114502], r9w
movzx edx, byte ptr [rdi + rsi + 61250]
movzx r8d, byte ptr [rdi + rsi + 23363]
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118342], r9w
movzx edx, byte ptr [rdi + rsi + 63170]
movzx r8d, byte ptr [rdi + rsi + 25283]
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122182], r9w
movzx edx, byte ptr [rdi + rsi + 65090]
movzx r8d, byte ptr [rdi + rsi + 27203]
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126022], r9w
movzx edx, byte ptr [rdi + rsi + 67010]
movzx r8d, byte ptr [rdi + rsi + 29123]
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129862], r9w
movzx edx, byte ptr [rdi + rsi + 68930]
movzx r8d, byte ptr [rdi + rsi + 31043]
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133702], r9w
movzx edx, byte ptr [rdi + rsi + 70850]
movzx r8d, byte ptr [rdi + rsi + 32963]
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137542], r9w
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.globl pair_1_16
.p2align 6
pair_1_16:
push rbx
xor esi, esi
.p2align 6
2:
movzx eax, word ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79936], r9w
movzx eax, word ptr [rdi + 2*rsi + 8000]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83776], r9w
movzx eax, word ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87616], r9w
movzx eax, word ptr [rdi + 2*rsi + 15680]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91456], r9w
movzx eax, word ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95296], r9w
movzx eax, word ptr [rdi + 2*rsi + 23360]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99136], r9w
movzx eax, word ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102976], r9w
movzx eax, word ptr [rdi + 2*rsi + 31040]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106816], r9w
movzx eax, word ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110656], r9w
movzx eax, word ptr [rdi + 2*rsi + 38720]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114496], r9w
movzx eax, word ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118336], r9w
movzx eax, word ptr [rdi + 2*rsi + 46400]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122176], r9w
movzx eax, word ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126016], r9w
movzx eax, word ptr [rdi + 2*rsi + 54080]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129856], r9w
movzx eax, word ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133696], r9w
movzx eax, word ptr [rdi + 2*rsi + 61760]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137536], r9w
movzx eax, word ptr [rdi + 2*rsi + 4162]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79938], r9w
movzx eax, word ptr [rdi + 2*rsi + 8002]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83778], r9w
movzx eax, word ptr [rdi + 2*rsi + 11842]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87618], r9w
movzx eax, word ptr [rdi + 2*rsi + 15682]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91458], r9w
movzx eax, word ptr [rdi + 2*rsi + 19522]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95298], r9w
movzx eax, word ptr [rdi + 2*rsi + 23362]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99138], r9w
movzx eax, word ptr [rdi + 2*rsi + 27202]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102978], r9w
movzx eax, word ptr [rdi + 2*rsi + 31042]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106818], r9w
movzx eax, word ptr [rdi + 2*rsi + 34882]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110658], r9w
movzx eax, word ptr [rdi + 2*rsi + 38722]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114498], r9w
movzx eax, word ptr [rdi + 2*rsi + 42562]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118338], r9w
movzx eax, word ptr [rdi + 2*rsi + 46402]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122178], r9w
movzx eax, word ptr [rdi + 2*rsi + 50242]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126018], r9w
movzx eax, word ptr [rdi + 2*rsi + 54082]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129858], r9w
movzx eax, word ptr [rdi + 2*rsi + 57922]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133698], r9w
movzx eax, word ptr [rdi + 2*rsi + 61762]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137538], r9w
movzx eax, word ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79940], r9w
movzx eax, word ptr [rdi + 2*rsi + 8004]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83780], r9w
movzx eax, word ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87620], r9w
movzx eax, word ptr [rdi + 2*rsi + 15684]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91460], r9w
movzx eax, word ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95300], r9w
movzx eax, word ptr [rdi + 2*rsi + 23364]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99140], r9w
movzx eax, word ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102980], r9w
movzx eax, word ptr [rdi + 2*rsi + 31044]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106820], r9w
movzx eax, word ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110660], r9w
movzx eax, word ptr [rdi + 2*rsi + 38724]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114500], r9w
movzx eax, word ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118340], r9w
movzx eax, word ptr [rdi + 2*rsi + 46404]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122180], r9w
movzx eax, word ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126020], r9w
movzx eax, word ptr [rdi + 2*rsi + 54084]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129860], r9w
movzx eax, word ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133700], r9w
movzx eax, word ptr [rdi + 2*rsi + 61764]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137540], r9w
movzx eax, word ptr [rdi + 2*rsi + 4166]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 79942], r9w
movzx eax, word ptr [rdi + 2*rsi + 8006]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 83782], r9w
movzx eax, word ptr [rdi + 2*rsi + 11846]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 87622], r9w
movzx eax, word ptr [rdi + 2*rsi + 15686]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 91462], r9w
movzx eax, word ptr [rdi + 2*rsi + 19526]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 95302], r9w
movzx eax, word ptr [rdi + 2*rsi + 23366]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 99142], r9w
movzx eax, word ptr [rdi + 2*rsi + 27206]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 102982], r9w
movzx eax, word ptr [rdi + 2*rsi + 31046]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 106822], r9w
movzx eax, word ptr [rdi + 2*rsi + 34886]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 110662], r9w
movzx eax, word ptr [rdi + 2*rsi + 38726]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 114502], r9w
movzx eax, word ptr [rdi + 2*rsi + 42566]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 118342], r9w
movzx eax, word ptr [rdi + 2*rsi + 46406]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 122182], r9w
movzx eax, word ptr [rdi + 2*rsi + 50246]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 126022], r9w
movzx eax, word ptr [rdi + 2*rsi + 54086]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 129862], r9w
movzx eax, word ptr [rdi + 2*rsi + 57926]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 133702], r9w
movzx eax, word ptr [rdi + 2*rsi + 61766]
movzx edx, ah
movzx r8d, al
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
mov word ptr [rdi + 2*rsi + 137542], r9w
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.globl apart_2_8j
.p2align 6
apart_2_8j:
push rbx
xor esi, esi
.p2align 6
2:
movzx edx, byte ptr [rdi + rsi + 42047]
movzx r8d, byte ptr [rdi + rsi + 4160]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 42048]
movzx r8d, byte ptr [rdi + rsi + 4161]
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
movzx edx, byte ptr [rdi + rsi + 45887]
movzx r8d, byte ptr [rdi + rsi + 8000]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 45888]
movzx r8d, byte ptr [rdi + rsi + 8001]
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87616], r10d
movzx edx, byte ptr [rdi + rsi + 49727]
movzx r8d, byte ptr [rdi + rsi + 11840]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 49728]
movzx r8d, byte ptr [rdi + rsi + 11841]
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95296], r10d
movzx edx, byte ptr [rdi + rsi + 53567]
movzx r8d, byte ptr [rdi + rsi + 15680]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 53568]
movzx r8d, byte ptr [rdi + rsi + 15681]
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102976], r10d
movzx edx, byte ptr [rdi + rsi + 57407]
movzx r8d, byte ptr [rdi + rsi + 19520]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 57408]
movzx r8d, byte ptr [rdi + rsi + 19521]
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
movzx edx, byte ptr [rdi + rsi + 61247]
movzx r8d, byte ptr [rdi + rsi + 23360]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 61248]
movzx r8d, byte ptr [rdi + rsi + 23361]
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118336], r10d
movzx edx, byte ptr [rdi + rsi + 65087]
movzx r8d, byte ptr [rdi + rsi + 27200]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 65088]
movzx r8d, byte ptr [rdi + rsi + 27201]
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126016], r10d
movzx edx, byte ptr [rdi + rsi + 68927]
movzx r8d, byte ptr [rdi + rsi + 31040]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 68928]
movzx r8d, byte ptr [rdi + rsi + 31041]
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133696], r10d
movzx edx, byte ptr [rdi + rsi + 42049]
movzx r8d, byte ptr [rdi + rsi + 4162]
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 42050]
movzx r8d, byte ptr [rdi + rsi + 4163]
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79940], r10d
movzx edx, byte ptr [rdi + rsi + 45889]
movzx r8d, byte ptr [rdi + rsi + 8002]
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 45890]
movzx r8d, byte ptr [rdi + rsi + 8003]
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87620], r10d
movzx edx, byte ptr [rdi + rsi + 49729]
movzx r8d, byte ptr [rdi + rsi + 11842]
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 49730]
movzx r8d, byte ptr [rdi + rsi + 11843]
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95300], r10d
movzx edx, byte ptr [rdi + rsi + 53569]
movzx r8d, byte ptr [rdi + rsi + 15682]
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 53570]
movzx r8d, byte ptr [rdi + rsi + 15683]
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102980], r10d
movzx edx, byte ptr [rdi + rsi + 57409]
movzx r8d, byte ptr [rdi + rsi + 19522]
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 57410]
movzx r8d, byte ptr [rdi + rsi + 19523]
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110660], r10d
movzx edx, byte ptr [rdi + rsi + 61249]
movzx r8d, byte ptr [rdi + rsi + 23362]
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 61250]
movzx r8d, byte ptr [rdi + rsi + 23363]
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118340], r10d
movzx edx, byte ptr [rdi + rsi + 65089]
movzx r8d, byte ptr [rdi + rsi + 27202]
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 65090]
movzx r8d, byte ptr [rdi + rsi + 27203]
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126020], r10d
movzx edx, byte ptr [rdi + rsi + 68929]
movzx r8d, byte ptr [rdi + rsi + 31042]
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, byte ptr [rdi + rsi + 68930]
movzx r8d, byte ptr [rdi + rsi + 31043]
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133700], r10d
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl pair_2_8j
.p2align 6
pair_2_8j:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87616], r10d
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95296], r10d
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102976], r10d
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118336], r10d
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126016], r10d
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133696], r10d
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79940], r10d
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87620], r10d
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95300], r10d
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102980], r10d
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110660], r10d
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118340], r10d
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126020], r10d
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133700], r10d
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl pair_2_16j
.p2align 6
pair_2_16j:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
mov eax, dword ptr [rdi + 2*rsi + 8000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 83776], r10d
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87616], r10d
mov eax, dword ptr [rdi + 2*rsi + 15680]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 91456], r10d
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95296], r10d
mov eax, dword ptr [rdi + 2*rsi + 23360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 99136], r10d
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102976], r10d
mov eax, dword ptr [rdi + 2*rsi + 31040]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 106816], r10d
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
mov eax, dword ptr [rdi + 2*rsi + 38720]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 114496], r10d
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118336], r10d
mov eax, dword ptr [rdi + 2*rsi + 46400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 122176], r10d
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126016], r10d
mov eax, dword ptr [rdi + 2*rsi + 54080]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 129856], r10d
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133696], r10d
mov eax, dword ptr [rdi + 2*rsi + 61760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 137536], r10d
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 0], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79940], r10d
mov eax, dword ptr [rdi + 2*rsi + 8004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 256], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 83780], r10d
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 512], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87620], r10d
mov eax, dword ptr [rdi + 2*rsi + 15684]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 768], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 91460], r10d
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1024], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95300], r10d
mov eax, dword ptr [rdi + 2*rsi + 23364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1280], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 99140], r10d
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1536], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102980], r10d
mov eax, dword ptr [rdi + 2*rsi + 31044]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 1792], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 106820], r10d
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2048], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110660], r10d
mov eax, dword ptr [rdi + 2*rsi + 38724]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2304], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 114500], r10d
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2560], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118340], r10d
mov eax, dword ptr [rdi + 2*rsi + 46404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 2816], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 122180], r10d
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3072], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126020], r10d
mov eax, dword ptr [rdi + 2*rsi + 54084]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3328], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 129860], r10d
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3584], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133700], r10d
mov eax, dword ptr [rdi + 2*rsi + 61764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r9d
shr r9, 32
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 2*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov dword ptr [rdi + 2*rdx + 3840], r10d
shr r10, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 137540], r10d
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.globl wide_2_8j
.p2align 6
wide_2_8j:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87616], r10d
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95296], r10d
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102976], r10d
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118336], r10d
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126016], r10d
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133696], r10d
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79940], r10d
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87620], r10d
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95300], r10d
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102980], r10d
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110660], r10d
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118340], r10d
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126020], r10d
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133700], r10d
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl wide_2_10j
.p2align 6
wide_2_10j:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
mov eax, dword ptr [rdi + 2*rsi + 10304]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 86080], r10d
mov eax, dword ptr [rdi + 2*rsi + 16448]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 92224], r10d
mov eax, dword ptr [rdi + 2*rsi + 22592]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 98368], r10d
mov eax, dword ptr [rdi + 2*rsi + 28736]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 104512], r10d
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
mov eax, dword ptr [rdi + 2*rsi + 41024]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 116800], r10d
mov eax, dword ptr [rdi + 2*rsi + 47168]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 122944], r10d
mov eax, dword ptr [rdi + 2*rsi + 53312]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 129088], r10d
mov eax, dword ptr [rdi + 2*rsi + 59456]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 135232], r10d
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79940], r10d
mov eax, dword ptr [rdi + 2*rsi + 10308]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 86084], r10d
mov eax, dword ptr [rdi + 2*rsi + 16452]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 92228], r10d
mov eax, dword ptr [rdi + 2*rsi + 22596]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 98372], r10d
mov eax, dword ptr [rdi + 2*rsi + 28740]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 104516], r10d
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110660], r10d
mov eax, dword ptr [rdi + 2*rsi + 41028]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 116804], r10d
mov eax, dword ptr [rdi + 2*rsi + 47172]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 122948], r10d
mov eax, dword ptr [rdi + 2*rsi + 53316]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 129092], r10d
mov eax, dword ptr [rdi + 2*rsi + 59460]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 135236], r10d
add rsi, 4
cmp rsi, 3072
jne 2b
pop rbx
ret
.globl wide_2_16j
.p2align 6
wide_2_16j:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
mov eax, dword ptr [rdi + 2*rsi + 8000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 83776], r10d
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87616], r10d
mov eax, dword ptr [rdi + 2*rsi + 15680]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 91456], r10d
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95296], r10d
mov eax, dword ptr [rdi + 2*rsi + 23360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 99136], r10d
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102976], r10d
mov eax, dword ptr [rdi + 2*rsi + 31040]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 106816], r10d
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
mov eax, dword ptr [rdi + 2*rsi + 38720]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 114496], r10d
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118336], r10d
mov eax, dword ptr [rdi + 2*rsi + 46400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 122176], r10d
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126016], r10d
mov eax, dword ptr [rdi + 2*rsi + 54080]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 129856], r10d
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133696], r10d
mov eax, dword ptr [rdi + 2*rsi + 61760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 137536], r10d
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79940], r10d
mov eax, dword ptr [rdi + 2*rsi + 8004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 83780], r10d
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87620], r10d
mov eax, dword ptr [rdi + 2*rsi + 15684]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 91460], r10d
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95300], r10d
mov eax, dword ptr [rdi + 2*rsi + 23364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 99140], r10d
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102980], r10d
mov eax, dword ptr [rdi + 2*rsi + 31044]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 106820], r10d
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110660], r10d
mov eax, dword ptr [rdi + 2*rsi + 38724]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 114500], r10d
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118340], r10d
mov eax, dword ptr [rdi + 2*rsi + 46404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 122180], r10d
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126020], r10d
mov eax, dword ptr [rdi + 2*rsi + 54084]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 129860], r10d
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133700], r10d
mov eax, dword ptr [rdi + 2*rsi + 61764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r10
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 137540], r10d
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.globl wide_4_8j
.p2align 6
wide_4_8j:
push rbx
xor esi, esi
.p2align 6
2:
mov rax, qword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 79936], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 79940], ebx
mov rax, qword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 87616], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 87620], ebx
mov rax, qword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 95296], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 95300], ebx
mov rax, qword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 102976], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 102980], ebx
mov rax, qword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 110656], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 110660], ebx
mov rax, qword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 118336], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 118340], ebx
mov rax, qword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 126016], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 126020], ebx
mov rax, qword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
movzx edx, ah
movzx r8d, al
shr rax, 16
movzx r11d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r11]
mov r11, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r11
movzx edx, ah
movzx r8d, al
movzx ebx, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*rbx]
mov rbx, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], rbx
shl r10d, 16
mov r10w, r9w
mov dword ptr [rdi + 2*rsi + 133696], r10d
shl ebx, 16
mov bx, r11w
mov dword ptr [rdi + 2*rsi + 133700], ebx
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl bare_2_8
.p2align 6
bare_2_8:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
add rsi, 4
cmp rsi, 3840
jne 2b
pop rbx
ret
.globl bare_2_16
.p2align 6
bare_2_16:
push rbx
xor esi, esi
.p2align 6
2:
mov eax, dword ptr [rdi + 2*rsi + 4160]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov eax, dword ptr [rdi + 2*rsi + 8000]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov eax, dword ptr [rdi + 2*rsi + 11840]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov eax, dword ptr [rdi + 2*rsi + 15680]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov eax, dword ptr [rdi + 2*rsi + 19520]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov eax, dword ptr [rdi + 2*rsi + 23360]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov eax, dword ptr [rdi + 2*rsi + 27200]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov eax, dword ptr [rdi + 2*rsi + 31040]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov eax, dword ptr [rdi + 2*rsi + 34880]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
mov eax, dword ptr [rdi + 2*rsi + 38720]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
mov eax, dword ptr [rdi + 2*rsi + 42560]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
mov eax, dword ptr [rdi + 2*rsi + 46400]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
mov eax, dword ptr [rdi + 2*rsi + 50240]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r10
mov eax, dword ptr [rdi + 2*rsi + 54080]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r10
mov eax, dword ptr [rdi + 2*rsi + 57920]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r10
mov eax, dword ptr [rdi + 2*rsi + 61760]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r10
mov eax, dword ptr [rdi + 2*rsi + 4164]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 0]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + -2], r10
mov eax, dword ptr [rdi + 2*rsi + 8004]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 256]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 254], r10
mov eax, dword ptr [rdi + 2*rsi + 11844]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 512]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 510], r10
mov eax, dword ptr [rdi + 2*rsi + 15684]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 768]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 766], r10
mov eax, dword ptr [rdi + 2*rsi + 19524]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1024]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1022], r10
mov eax, dword ptr [rdi + 2*rsi + 23364]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1280]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1278], r10
mov eax, dword ptr [rdi + 2*rsi + 27204]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1536]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1534], r10
mov eax, dword ptr [rdi + 2*rsi + 31044]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 1792]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 1790], r10
mov eax, dword ptr [rdi + 2*rsi + 34884]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2048]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2046], r10
mov eax, dword ptr [rdi + 2*rsi + 38724]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2304]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2302], r10
mov eax, dword ptr [rdi + 2*rsi + 42564]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2560]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2558], r10
mov eax, dword ptr [rdi + 2*rsi + 46404]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 2816]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 2814], r10
mov eax, dword ptr [rdi + 2*rsi + 50244]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3072]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3070], r10
mov eax, dword ptr [rdi + 2*rsi + 54084]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3328]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3326], r10
mov eax, dword ptr [rdi + 2*rsi + 57924]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3584]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3582], r10
mov eax, dword ptr [rdi + 2*rsi + 61764]
movzx edx, ah
movzx r8d, al
shr eax, 16
movzx r9d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r9]
mov r9, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r9
movzx edx, ah
movzx r8d, al
movzx r10d, word ptr [rdi + 4*rdx + 3840]
lea r8d, [r8 + 8*r10]
mov r10, qword ptr [rdi + 8*r8 + 270336]
mov qword ptr [rdi + 4*rdx + 3838], r10
add rsi, 4
cmp rsi, 1920
jne 2b
pop rbx
ret
.att_syntax prefix
