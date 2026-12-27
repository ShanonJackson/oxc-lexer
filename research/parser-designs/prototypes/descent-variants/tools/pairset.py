"""Which (event, next event) pairs a pair code should know: realisable pairs by mass, and how many single classes they use."""
import sys, collections
sys.argv=[sys.argv[0],__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/bp/ksteps.txt',__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/target-trace/release/ksteps']
exec(open(__import__('os').path.dirname(__import__('os').path.dirname(__import__('os').path.abspath(__file__))) + '/tools/kpairs.py').read().replace("if __name__ == '__main__':","if False:"))
inner=('unwind','body_end','enter','leave','done','other','declarator_rare','member_rare','assign_rare')
closer=('close','body_end')
def isin(s,l): return any(s.startswith(x) for x in l)
C=collections.Counter(); P=collections.Counter()
for s,pl,a,b,d,n in rows:
    if isin(s,inner) or d!=1: continue
    if isin(s,closer): pl='*'
    C[(ev(a),ev(b))]+=n; P[(s,pl,ev(a),ev(b))]+=n
print('steps',tot,'step pairs',len(P),'event pairs',len(C))
acc=0
for i,((a,b),n) in enumerate(C.most_common(140)):
    acc+=n
    pls=[(p[0][:14],p[1],round(100*m/tot,2)) for p,m in P.items() if p[2]==a and p[3]==b and m>tot*0.0004]
    print(f'{i:4} {100*n/tot:6.2f} {100*acc/tot:6.1f}  {a:7} {b:7}', sorted(pls,key=lambda x:-x[2])[:5])
