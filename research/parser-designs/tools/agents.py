#!/usr/bin/env python3
"""agents.py [n] [chars]: the last n messages each agent of the workflow wrote (its own words, not tool output)."""
import glob, json, os, sys
d = '/root/.claude/projects/-home-user-oxc-lexer/ed479d20-8ceb-570e-aca3-44675e1c36f0/subagents/workflows'
run = os.environ.get('RUN') or max(glob.glob(d + '/*'), key=os.path.getmtime)
if '/' not in run: run = d + '/' + run
n = int(sys.argv[1]) if len(sys.argv) > 1 else 2
c = int(sys.argv[2]) if len(sys.argv) > 2 else 700
only = sys.argv[3] if len(sys.argv) > 3 else ''
labels = {}
for line in open(run + '/journal.jsonl'):
    try: e = json.loads(line)
    except ValueError: continue
    if e.get('agentId') and (e.get('label') or e.get('key')): labels[e['agentId']] = e.get('label') or labels.get(e['agentId'], '')
for f in sorted(glob.glob(run + '/agent-*.jsonl')):
    aid = os.path.basename(f)[6:-6]
    texts, name = [], labels.get(aid, '')
    for line in open(f):
        try: e = json.loads(line)
        except ValueError: continue
        m = e.get('message') or {}
        if not name and m.get('role') == 'user':
            s = json.dumps(m.get('content'))
            i = s.find('swarm/')
            while i >= 0 and s[i+6:i+11] == 'BRIEF': i = s.find('swarm/', i + 6)
            name = s[i+6:i+20].split('/')[0].split('`')[0] if i >= 0 else '?'
        if m.get('role') == 'assistant':
            for b in m.get('content') or []:
                if isinstance(b, dict) and b.get('type') == 'text' and b['text'].strip():
                    texts.append((e.get('timestamp', '')[11:19], b['text'].strip()))
    if only and only not in name: continue
    print(f'=== {name or aid}: {len(texts)} messages')
    for t, x in texts[-n:]: print(f'  [{t}] {x[:c]}')
