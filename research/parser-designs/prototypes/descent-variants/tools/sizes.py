#!/usr/bin/env -S python3 -I
"""sizes.py <binary> <module>: size of every step"""
import subprocess,sys,re
b,mod=sys.argv[1:3]
o=[]
for l in subprocess.run(['nm','-C','-S',b],capture_output=True,text=True).stdout.splitlines():
    m=re.match(r'([0-9a-f]+) ([0-9a-f]+) \w lab::%s::(.*)$'%mod,l)
    if m and not m[3].startswith('Ra::'): o.append((int(m[2],16),m[3]))
o.sort()
print(' '.join(f'{n}:{s}' for s,n in o))
