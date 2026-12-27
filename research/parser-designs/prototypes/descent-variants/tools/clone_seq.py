"""clone_seq.py <in.u16> <order> <how many> <out.u16>: every step gets a copy for each of the most frequent (order - 1) steps before it."""
import sys,collections,array
a=array.array('H'); a.frombytes(open(sys.argv[1],'rb').read())
order=int(sys.argv[2]); many=int(sys.argv[3])
n=len(a); base=max(a)+1
keys=[0]*n
c=collections.Counter()
if order==2:
    keys=[a[i-1]<<16|a[i] if i else a[i] for i in range(n)]
else:
    keys=[a[i-2]<<32|a[i-1]<<16|a[i] if i>1 else a[i] for i in range(n)]
c.update(keys)
top=[k for k,_ in c.most_common(many)]
ids={k:base+i for i,k in enumerate(top) if base+i<2048}
cov=sum(c[k] for k in ids)/n
out=array.array('H',[ids.get(k,a[i]) for i,k in enumerate(keys)])
open(sys.argv[4],'wb').write(out.tobytes())
print(sys.argv[4],'base ids',base,'clones',len(ids),'cover %.3f'%cov)
