"""usage: audit.py commit|now... : the tests of each commit (or of the working tree) against the code before it.
A test file that needs something the old code does not have is left as it was, and that is said."""
import subprocess, sys, os, re, shutil, tarfile, io
sys.stdout.reconfigure(encoding='utf-8')
A='e2e/out/aud'; S=A+'/src'
env=dict(os.environ,CARGO_PROFILE_DEV_OPT_LEVEL='1',CARGO_PROFILE_DEV_DEBUG='0')
run=lambda *a,**k: subprocess.run(a,capture_output=True,**k).stdout
def put(rev,path):
    data=open(path,'rb').read() if rev=='now' else run('git','show',f'{rev}:{path}')
    os.makedirs(os.path.dirname(f'{S}/{path}'),exist_ok=True)
    open(f'{S}/{path}','wb').write(data)
for c in sys.argv[1:]:
    base='HEAD' if c=='now' else c+'^'
    shutil.rmtree(S,ignore_errors=True); os.makedirs(S)
    tar=tarfile.open(fileobj=io.BytesIO(run('git','archive',base)))
    for m in tar.getmembers():
        if m.isfile():
            p=f'{S}/{m.name}'; os.makedirs(os.path.dirname(p),exist_ok=True); open(p,'wb').write(tar.extractfile(m).read())
    names=run('git','diff','--name-only',base,*([] if c=='now' else [c]),'--','crates').decode().split()
    tests=[n for n in names if re.search(r'/tests(\.rs|/)',n)]
    for t in tests: put(c,t)
    print('===',run('git','log','-1','--format=%h %s',c).decode().strip() if c!='now' else 'the working tree')
    # OLD_IMPORT: before the list of banners was given to an import
    if c=='now' and 'banners: &BannerSet, text' not in open(S+'/crates/wishtory-core/src/uigf/import.rs',encoding='utf-8').read():
        p=S+'/crates/wishtory-core/src/uigf/tests.rs'; t=open(p,encoding='utf-8').read()
        t=t.replace('super::import(db, &BANNERS, text)','let _ = &*BANNERS; super::import(db, text)'); open(p,'w',encoding='utf-8').write(t)
        p=S+'/crates/wishtory-core/src/uigf/mod.rs'; t=open(p,encoding='utf-8').read()
        t=t.replace('\nmod tests;','\npub(crate) mod tests;'); open(p,'w',encoding='utf-8').write(t)
    old=[]
    for _ in range(6):
        out=subprocess.run(['cargo','test','--locked','--offline','-p','wishtory-core','-j','4','--target-dir','../target','--lib','--','--skip','whatever_the_order'],cwd=S,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT).stdout.decode('utf-8','replace')
        open(f'{A}/{c}.txt','w',encoding='utf-8').write(out)
        errors=re.findall(r'^error(\[E\d+\]: [^\n]*)\n +--> ([^\n:]+)',out,re.M)
        if 'test result' in out or not errors: break
        bad={f.replace('\\','/') for _,f in errors}
        for e,f in errors[:4]: print('  needs new code:',f.replace('\\','/').split('/src/')[-1],e[:120])
        again=[b for b in bad if b in tests and b not in old]
        if not again: break
        for b in again:
            old.append(b)
            if run('git','ls-tree',base,b): put(base,b)
            else: open(f'{S}/{b}','w').write('')
    print('  ',*re.findall(r'^test result[^\n]*',out,re.M)[:1])
    for m in re.finditer(r"thread '([^']+)' \(\d+\) panicked at ([^\n]*)\n([^\n]*(?:\n +left:[^\n]*\n +right:[^\n]*)?)",out):
        print('  RED',m[1].split('::')[-1],'|',re.sub(r'\s+',' ',m[3])[:300])
