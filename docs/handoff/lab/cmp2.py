# one line per row: made | 0.8.1 | upgraded, for the seconds where the upgrade has fewer of an item than were made
import subprocess,sys,os,re
sys.stdout.reconfigure(encoding='utf-8')
exe=os.environ.get('EXE','lab3.exe')
TR={}
for n in sys.argv[1:]:
    out=subprocess.run([os.path.abspath('target/debug/'+exe),'wide',n,'1'],env={**os.environ,'LAB_SHOW':'1'},capture_output=True).stdout.decode('utf-8')
    head=re.search(r'  history .*?\n((?:    .*\n)*)',out)
    parts={};name=None;order=[]
    for l in out.splitlines():
        if l.startswith('      '): parts[name].setdefault(l[6:25],[]).append(l[26:])
        else:
            name=l
            while name in parts: name+='+'
            parts[name]={}; order.append(name)
    made=parts['made']
    print('=====',n); print(head.group(1).rstrip() if head else '')
    for t,rows in made.items():
        o=parts['0.8.1'].get(t,[]); u=parts['upgraded'].get(t,[])
        if len(u)==len(rows) and [' '.join(r.split()[2:]) for r in u]==[' '.join(r.split()[2:]) for r in rows]: continue
        if len(o)==0 : continue
        print(' ',t,len(rows),len(o),len(u))
        for i in range(max(len(rows),len(o),len(u))):
            g=lambda l:l[i] if i<len(l) else ''
            print('    %-46s|%-46s|%s'%(g(rows)[-46:],g(o)[-46:],g(u)[-46:]))
