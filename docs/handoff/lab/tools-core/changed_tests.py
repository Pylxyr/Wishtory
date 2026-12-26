import subprocess,re,sys
sys.stdout.reconfigure(encoding='utf-8')
g=lambda *a: subprocess.run(['git',*a],capture_output=True).stdout.decode('utf-8','replace')
def tests(rev):
    out={}
    for f in g('ls-tree','-r','--name-only',rev,'--','crates').split():
        if not f.endswith('.rs'): continue
        s=g('show',f'{rev}:{f}')
        for m in re.finditer(r'^( *)#\[(?:tokio::)?test[^\n]*\]\n(?:\1#\[[^\n]*\n)*\1(?:async )?fn (\w+)\([^\n]*\{\n(.*?)^\1\}',s,re.M|re.S):
            out[m[2]]=(f.split('/src/')[-1],re.sub(r'\s+','',m[3]),m[3])
    return out
a,b=tests('a207243'),tests('56c39ab')
print(len(a),'tests before,',len(b),'now;',len(set(b)-set(a)),'new names')
gone=sorted(set(a)-set(b)); print('GONE OR RENAMED:',*[f'{a[n][0]}::{n}' for n in gone],sep='\n  ')
norm=lambda s:s
ch={}
for n in sorted(set(a)&set(b)):
    if a[n][1]!=b[n][1]: ch.setdefault(b[n][0],[]).append(n)
print('CHANGED:',sum(map(len,ch.values())))
import difflib
for f,l in sorted(ch.items()):
    print(f)
    for n in l:
        d=[x for x in difflib.unified_diff(a[n][2].split('\n'),b[n][2].split('\n'),lineterm='',n=0) if x[:1] in '+-' and x[:3] not in('+++','---')]
        asserts=[x.strip() for x in d if 'assert' in x or re.search(r'^[+-]\s*[\[(]?[\w(,\s"\[]*\d',x)]
        print('   ',n,'| lines',len(d),'|',' ;; '.join(re.sub(r'\s+',' ',x) for x in d[:4])[:230])
if len(sys.argv)>1:
    for n in sys.argv[1:]:
        d=[x for x in difflib.unified_diff(a[n][2].split('\n'),b[n][2].split('\n'),lineterm='',n=0) if x[:1] in '+-' and x[:3] not in('+++','---')]
        print('#####',n); print('\n'.join(x[:170] for x in d))
