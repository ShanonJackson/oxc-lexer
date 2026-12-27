#!/usr/bin/env -S python3 -I
"""mk_reloc.py <binary> <module>...: writes <binary>.slots, what is needed to copy the steps of these modules to another address:
one line per function: address, size, then for every reference to something outside of it `offset of the field:end of the instruction:target`."""
import subprocess,sys,re
b=sys.argv[1]; mods=sys.argv[2:]
fs=[]
for l in subprocess.run(['nm','-C','-S',b],capture_output=True,text=True).stdout.splitlines():
    m=re.match(r'([0-9a-f]+) ([0-9a-f]+) [tT] lab::(\w+)::(.*)$',l)
    if m and m[3] in mods and 'Ra::' not in m[4]: fs.append((int(m[1],16),int(m[2],16),m[3]+'::'+m[4]))
fs.sort()
out=[]
# One objdump for the whole range, then split by address
spans=[]
for a,z,n in fs:
    if spans and a-spans[-1][1]<65536: spans[-1][1]=max(spans[-1][1],a+z)
    else: spans.append([a,a+z])
ins=[]
for lo,hi in spans:
    d=subprocess.run(['objdump','-d','-M','intel','--insn-width=16',f'--start-address={lo}',f'--stop-address={hi}',b],capture_output=True,text=True).stdout
    for l in d.splitlines():
        m=re.match(r'^ *([0-9a-f]+):\t((?:[0-9a-f]{2} )+) *\t?(.*)$',l)
        if m: ins.append((int(m[1],16),bytes.fromhex(m[2].replace(' ','')),m[3]))
import bisect
at=[i[0] for i in ins]
for a,z,n in fs:
    refs=[]
    i=bisect.bisect_left(at,a)
    while i<len(ins) and ins[i][0]<a+z:
        x,code,text=ins[i]; i+=1
        end=x+len(code)
        m=re.match(r'^(?:bnd )?(j\w+|call)\s+([0-9a-f]+)\b',text)
        t=None
        if m: t=int(m[2],16)
        elif '[rip' in text:
            m=re.search(r'# ([0-9a-f]+)',text); t=int(m[1],16)
        if t is None or a<=t<a+z: continue
        d=((t-end)&0xFFFFFFFF).to_bytes(4,'little')
        k=[j for j in range(1,len(code)-3) if code[j:j+4]==d]
        assert len(k)==1,(n,hex(x),text,code.hex())
        refs.append(f'{x-a+k[0]:x}:{end-a:x}:{t:x}')
    out.append(f'{a:x} {z:x} '+' '.join(refs))
open(b+'.slots','w').write('\n'.join(out)+'\n')
print(len(fs),'steps')
