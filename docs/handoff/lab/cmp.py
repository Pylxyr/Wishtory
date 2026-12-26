# shows, for the seconds whose order is wrong, what was made, what 0.8.1 had, and what is there in the end
import subprocess,sys,os,re
sys.stdout.reconfigure(encoding='utf-8')
for n in sys.argv[1:]:
    out=subprocess.run([os.path.abspath('target/debug/lab3.exe'),'wide',n,'1'],env={**os.environ,'LAB_SHOW':'1'},capture_output=True).stdout.decode('utf-8')
    head=re.search(r'  history .*?\n((?:    .*\n)*)',out)
    parts={}
    name=None
    order=[]
    for l in out.splitlines():
        if l.startswith('      '):
            t=l[6:25]; parts[name].setdefault((t,),[]).append(l[26:])
        else:
            name=l; 
            if name not in parts: parts[name]={}; order.append(name)
            else: name=name+'+'; parts[name]={}; order.append(name)
    made=parts['made']; end=[p for p in order if parts[p]][-1]
    print('=====',n); print(head.group(1) if head else '')
    en=lambda r:' '.join(r.split()[2:])
    for t,rows in made.items():
        e=parts[end].get(t,[])
        if [en(r) for r in rows]!=[en(r) for r in e]:
            print(t[0]); 
            for key in ['made','0.8.1','upgraded',end]:
                print('  ',key)
                for r in parts[key].get(t,[]): print('      ',r)
