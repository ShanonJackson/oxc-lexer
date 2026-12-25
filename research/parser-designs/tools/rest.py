# rest.py: what the generator found and what is not known yet
import re,sys
S='/tmp/claude-0/s/869047970030/scratchpad/'
for f in ['ts,tsx','dts,jsm','js,jsx']:
    t=open(S+f't/bugs7/gram.{f}.txt',errors='replace').read()
    print('=====',f, t.split('\n')[0])
    kind=None
    for l in t.split('\n'):
        m=re.match(r'\s*(\d+) (.*)$',l)
        if m and not l.startswith('         '):
            kind=l.strip()
            if 'oxc' not in kind: print('!!',kind)
            continue
        known=['KwExport','TOP / TOP','lexer refuses','REF / AWAIT','comma operator','Adjacent','RegExp','Slash','bare case']
        if l.startswith('         "') and kind and 'export' not in l and not any(k in kind for k in known) and not re.search(r'class\s*(\{|<)|<<|>>',l) and not ('oxc refuses' in kind and 'v5 accepts' not in kind):
            print(kind); print('   ',l.strip()[:330])
