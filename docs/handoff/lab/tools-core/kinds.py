"""Plays random histories in the separate copy of a commit and says what the second reading of the same file changed."""
import subprocess,sys,os,re,shutil,tarfile,io
sys.stdout.reconfigure(encoding='utf-8')
rev,nums=sys.argv[1],sys.argv[2:]
S='e2e/out/aud/src'
env=dict(os.environ,CARGO_PROFILE_DEV_OPT_LEVEL='2',CARGO_PROFILE_DEV_DEBUG='0')
shutil.rmtree(S,ignore_errors=True); os.makedirs(S)
tar=tarfile.open(fileobj=io.BytesIO(subprocess.run(['git','archive',rev],capture_output=True).stdout))
for m in tar.getmembers():
    if m.isfile():
        p=f'{S}/{m.name}'; os.makedirs(os.path.dirname(p),exist_ok=True); open(p,'wb').write(tar.extractfile(m).read())
h=open('e2e/out/h.sh',encoding='utf-8').read(); names=re.findall(r'(\w+)=\$[12]\b',h)
for n in nums:
    e=dict(env,**dict(zip(names,[n,'1'])))
    out=subprocess.run(['cargo','test','--locked','--offline','-p','wishtory-core','-j','4','--target-dir','../target2','--lib','--','whatever_the_order','--nocapture'],cwd=S,env=e,stdout=subprocess.PIPE,stderr=subprocess.STDOUT).stdout.decode('utf-8','replace')
    rule=re.findall(r'^([^\n]*: \[\d+\])',out,re.M)
    pulls=re.findall(r'^Pull \{ id: "([^"]*)".*? name: "([^"]*)".*?time: "([^"]*)"',out,re.M)
    half=len(pulls)//2; a,b=pulls[:half],pulls[half:]
    diff=[(x,y) for x,y in zip(a,b) if x!=y]
    kind='passes' if not rule else 'only ids' if all(x[1:]==y[1:] for x,y in diff) and diff else 'MORE THAN IDS'
    print(rev,n,rule[:1],kind,[(x[0],y[0],x[1]) if x[1:]==y[1:] else (x,y) for x,y in diff][:4],re.findall(r'^error[^\n]*',out,re.M)[:1],re.findall(r'^\d+ histories',out,re.M))
    sys.stdout.flush()
