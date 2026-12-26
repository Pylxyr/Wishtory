"""Turns the audit of the commits into the two tables of the report."""
import re,subprocess,sys
sys.stdout.reconfigure(encoding='utf-8')
run=lambda *a: subprocess.run(a,capture_output=True,cwd='D:/wishtory-wt/core').stdout.decode('utf-8','replace')
A='D:/wishtory-wt/core/e2e/out/'
text=open(A+'audit-all.txt',encoding='utf-8').read()
rules=open(A+'without-all.txt',encoding='utf-8').read() if len(sys.argv)>1 else ''
noticed=set(re.findall(r'[a-z_0-9]{12,}',' '.join(re.findall(r'noticed by ([^\n]*)',rules))))
table=[];red=[]
for part in text.split('=== ')[1:]:
    head,body=part.split('\n',1); c,title=head.split(' ',1)
    diff=run('git','show',c,'--format=','--unified=0','--','crates')
    new=set(re.findall(r'^\+\s*#\[(?:tokio::)?test[^\n]*\]\n(?:\+[^\n]*\n)*?\+\s*(?:async )?fn (\w+)',diff,re.M))
    reds={}
    for m in re.finditer(r'  RED (\S+) \| ([^\n]*)',body): reds.setdefault(m[1],m[2])
    files=sorted(set(re.findall(r'needs new code: (\S+)',body)))
    ran='test result' in body
    rest=sorted(new-set(reds))
    table.append((c,title,len(new),reds,files,ran,rest,[t for t in rest if t not in noticed]))
    for t,why in reds.items():
        why=re.sub(r'^assertion `left == right` failed:? ?','',why).replace('|','\\|')
        red.append(f'| {c} | `{t}` | `{why[:170]}` |')
for c,title,n,reds,files,ran,rest,un in table:
    print(c,title[:60],'| new',n,'| red',len(reds),'| files',files,'| ran',ran); 
    for t in rest: print('     not red:',t,'' if t in noticed else '  <- and no rule notices it')
open(A+'red-table.md','w',encoding='utf-8').write('| Commit | Test | On the code before it |\n| :--- | :--- | :--- |\n'+'\n'.join(red)+'\n')
print(len(red),'red')
