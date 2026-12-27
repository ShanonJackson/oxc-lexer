#!/usr/bin/env -S python3 -I
"""dis.py <binary> <demangled name>...: disassembly of functions."""
import subprocess,sys,re
b=sys.argv[1]
syms=[]
for l in subprocess.run(['nm','-C','-S',b],capture_output=True,text=True).stdout.splitlines():
    m=re.match(r'([0-9a-f]+) ([0-9a-f]+) \w (.*)$',l)
    if m: syms.append((int(m[1],16),int(m[2],16),m[3]))
for n in sys.argv[2:]:
    for a,z,s in syms:
        if s==n:
            d=subprocess.run(['objdump','-d','--no-show-raw-insn','-M','intel',f'--start-address={a}',f'--stop-address={a+z}',b],capture_output=True,text=True).stdout
            ins=[re.sub(r'\s*<_R\S*>','',l.split('\t',1)[1]) for l in d.splitlines() if re.match(r'^ *[0-9a-f]+:\t',l)]
            print(f'=== {n} at {a:x}, {z} bytes, {len(ins)} instructions'); print('\n'.join('   '+i for i in ins)); break
    else: print('no',n)
