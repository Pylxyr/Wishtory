"""Takes one rule out after the other and shows that its tests notice. usage: without.py [prefix...]"""
import subprocess, sys, os, re, importlib.util
sys.stdout.reconfigure(encoding="utf-8")
SRC='crates/wishtory-core/src/'
spec=importlib.util.spec_from_file_location('rules','e2e/out/rules.py'); m=importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
want=sys.argv[1:]
bad=0
green={}
def is_green(tests):
    key=tuple(tests)
    if key not in green:
        out=subprocess.run(['bash','e2e/out/t.sh',*tests],capture_output=True).stdout.decode('utf-8','replace')
        green[key]='test result: ok' in out
        if not green[key]: print('NOT GREEN WITH EVERY RULE:',*tests)
    return green[key]
for name,file,pairs,tests in m.M:
    if want and not any(name.startswith(w) for w in want): continue
    path=SRC+file
    whole=open(path,encoding='utf-8',newline='').read(); s=whole
    ok=True
    for a,b in pairs:
        if s.count(a)!=1: print(f'{name}: rule not found ({s.count(a)}): {a[:70]!r}'); ok=False; break
        s=s.replace(a,b)
    if not ok or not is_green(tests): bad+=1; continue
    try:
        open(path,'w',encoding='utf-8',newline='').write(s)
        out=subprocess.run(['bash','e2e/out/t.sh',*tests],capture_output=True).stdout.decode('utf-8','replace')
    finally:
        open(path,'w',encoding='utf-8',newline='').write(whole)
    failed=re.findall(r'^test (\S+) \.\.\. FAILED',out,re.M)
    why=re.search(r'panicked at [^\n]*\n([^\n]*(?:\n +left:[^\n]*\n +right:[^\n]*)?)',out)
    if not failed:
        bad+=1
        print(f'{name}: NOT NOTICED', '\n'.join(re.findall(r'^error.*(?:\n.*){0,6}|^test result.*',out,re.M))[:600])
    else:
        print(f'{name}: noticed by', ', '.join(f.split('::')[-1] for f in failed)); print('    ',re.sub(r'\s+',' ',why.group(1))[:230] if why else '')
print('not noticed or not run:',bad)
