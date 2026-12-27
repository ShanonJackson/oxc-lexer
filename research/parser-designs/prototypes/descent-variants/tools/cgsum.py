"""cgsum.py <cachegrind out> <module> <tokens>: misses per 1000 tokens in the functions of one parser."""
import sys,collections
f,mod,tok=sys.argv[1],sys.argv[2],int(sys.argv[3])
fn=None; t=collections.defaultdict(lambda:[0]*9)
for l in open(f):
    if l.startswith('fn='): fn=l[3:].strip()
    elif l[0].isdigit() and fn:
        v=[int(x) for x in l.split()[1:]]
        a=t[fn]
        for i,x in enumerate(v): a[i]+=x
tot=[0]*9
rows=[]
for k,v in t.items():
    if '::'+mod+'::' in k or k.startswith(mod+'::') or '<'+mod+'::' in k:
        rows.append((k,v)); tot=[a+b for a,b in zip(tot,v)]
print(mod,'per 1000 tokens: instr %.0f  I1 miss %.2f (L2 miss %.2f)  loads %.0f D1 miss %.2f (L2 miss %.2f)  stores %.0f D1 miss %.2f (L2 miss %.2f)'%tuple(x*1000/tok for x in tot))
key=int(sys.argv[4]) if len(sys.argv)>4 else 4
for k,v in sorted(rows,key=lambda r:-r[1][key])[:int(sys.argv[5]) if len(sys.argv)>5 else 0]:
    print('   %-50s'%k[:50],' '.join('%8.2f'%(x*1000/tok) for x in v))
