import json,re,sys
sys.stdout.reconfigure(encoding='utf-8')
T='C:/Users/Pylxyr/.claude/projects/D--Wishtory/b4b3239b-3c11-4b51-9794-bc449ba7d3cb/subagents/agent-a4d11ab73750f767b.jsonl'
a,b,pat,w=int(sys.argv[1]),int(sys.argv[2]),re.compile(sys.argv[3]),int(sys.argv[4])
seen=set()
for i,l in enumerate(open(T,encoding='utf-8')):
    if not a<=i<=b: continue
    d=json.loads(l); m=d.get('message') or {}; c=m.get('content')
    if not d.get('timestamp'): continue
    if isinstance(c,str): c=[{'type':'text','text':c}]
    for x in c or []:
        t=x.get('text') or json.dumps(x.get('input') or '',ensure_ascii=False)
        if x.get('type')=='tool_result':
            y=x.get('content'); t=y if isinstance(y,str) else ' '.join(z.get('text','') for z in y or [])
        if 'being continued from a previous' in t: continue
        for h in list(pat.finditer(t))[:6]:
            print(i,d['timestamp'][11:16],x.get('type'),'|',t[max(0,h.start()-w//3):h.end()+w].replace('\n',' / '))
