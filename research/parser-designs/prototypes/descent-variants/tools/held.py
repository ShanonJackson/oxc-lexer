#!/usr/bin/env -S python3 -I
"""held.py <parsers> <parts> <show>: my parsers against rd on the held-out corpus, one `heavy` job after another."""
import os,re,subprocess,sys
S=__import__('os').environ['S'] + ''
only,n,show=sys.argv[1],int(sys.argv[2]),sys.argv[3]
root=S+'/heldout/x'
def size(d): return sum(os.path.getsize(os.path.join(p,f)) for p,_,fs in os.walk(d) for f in fs if f.endswith(('.js','.mjs','.cjs')))
dirs=sorted(((size(f'{root}/{d}'),f'{root}/{d}') for d in os.listdir(root)),reverse=True)
parts=[[0,[]] for _ in range(n)]
for z,d in dirs:
    p=min(parts); p[0]+=z; p[1].append(d)
total={}; files=tokens=ref=0
for p in parts:
    r=subprocess.run([S+'/tools/heavy',S+'/swarm/rdmax/target/release/cmp',*p[1]],capture_output=True,text=True,errors='replace',env=dict(os.environ,SHOW=show,ONLY=only,HEAVY_MAX='100'))
    if r.returncode: print('FAILED',r.returncode,r.stderr[-300:],p[1])
    for l in r.stdout.splitlines():
        m=re.match(r'(\d+) files, (\d+) tokens, rd refuses (\d+)',l)
        if m: files+=int(m[1]); tokens+=int(m[2]); ref+=int(m[3]); continue
        m=re.match(r'(\w+)\s+same (\d+) differ (\d+) refused (\d+) accepts more (\d+)',l)
        if m:
            t=total.setdefault(m[1],[0]*4)
            for i in range(4): t[i]+=int(m[i+2])
            continue
        print(l.replace(root+'/','')[:260])
print(f'{files} files, {tokens} tokens, rd refuses {ref}')
for k,t in total.items(): print(f'{k:6} same {t[0]} differ {t[1]} refused {t[2]} accepts more {t[3]}')
