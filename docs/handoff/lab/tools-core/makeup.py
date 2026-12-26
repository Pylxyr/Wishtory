"""The tests that no output showed failing: their rule is taken out in a separate copy of 56c39ab (e2e/out/aud/src), one after the other."""
import subprocess,sys,os,re,shutil,tarfile,io
sys.stdout.reconfigure(encoding='utf-8')
S='e2e/out/aud/src'; C=S+'/crates/wishtory-core/src/'
env=dict(os.environ,CARGO_PROFILE_DEV_OPT_LEVEL='1',CARGO_PROFILE_DEV_DEBUG='0')
shutil.rmtree(S,ignore_errors=True); os.makedirs(S)
tar=tarfile.open(fileobj=io.BytesIO(subprocess.run(['git','archive','HEAD'],capture_output=True).stdout))
for m in tar.getmembers():
    if m.isfile():
        p=f'{S}/{m.name}'; os.makedirs(os.path.dirname(p),exist_ok=True); open(p,'wb').write(tar.extractfile(m).read())
# The names stay in the source, so that a warning about something unused does not stop the build.
M=[
('an open part counts as long as it is now','analysis/parts.rs',[('let open = || odds::expected_length(rates, part.pulls);','let open = || odds::expected_length(rates, part.pulls).min(part.pulls);')]),
('every part counts the same','analysis/parts.rs',[('sum += length * part.pulls;\n                pulls += part.pulls;','sum += length;\n                pulls += 1.0;')]),
('a hole behind the last star ends the part here','analysis/parts.rs',[('            pulls: part.to_last,\n','            pulls: part.pulls,\n')]),
('luck is read from a part that a star ended','analysis/parts.rs',[('filter(|part| !part.is_cut)','filter(|part| !part.is_cut || part.pulls >= 0.0)')]),
('a star of a ten was its last pull','analysis/parts.rs',[('part.to_last = before + odds::last_of_ten(stars, run);','part.to_last = before + odds::last_of_ten(stars, run).max(TEN_PULLS);')]),
('an unknown start is a whole ten','analysis/parts.rs',[('pulls: TEN_PULLS - odds::last_of_ten(stars, None),','pulls: TEN_PULLS - 0.0 * odds::last_of_ten(stars, None),')]),
('every place of a ten is as likely','odds.rs',[('    likely.unwrap_or_else(|| {','    likely.filter(|_| false).unwrap_or_else(|| {')]),
('any zone in the date of an answer','clock.rs',[('let [day, month, year, time, "GMT"] = parts[..]','let [day, month, year, time, _] = parts[..]')]),
('luck counts the pulls before the first star','analysis/parts.rs',[('            unknown => *unknown = Some(Part::default()),','            unknown => *unknown = Some(Part { pulls: 30.0, stars: 1, to_last: 30.0, is_cut: false }),')]),
]
if len(sys.argv)>1 and sys.argv[1]=='from': M=M[int(sys.argv[2]):]
elif len(sys.argv)>1:
    ns={}; exec(open(sys.argv[1],encoding='utf-8').read(),ns); M=ns['M']
for name,f,pairs in M:
    s=open(C+f,encoding='utf-8',newline='').read(); t=s
    for a,b in pairs:
        assert t.count(a)==1,(name,t.count(a)); t=t.replace(a,b)
    open(C+f,'w',encoding='utf-8',newline='').write(t)
    out=subprocess.run(['cargo','test','--locked','--offline','-p','wishtory-core','-j','2','--target-dir','../target','--lib','--','--skip','whatever_the_order','--skip','how_long'],cwd=S,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT).stdout.decode('utf-8','replace')
    open(C+f,'w',encoding='utf-8',newline='').write(s)
    print('##',name,'|',*(re.findall(r'^test result[^\n]*?failed|^error[^\n]*',out,re.M)[:2]))
    for m in re.finditer(r"thread '([^']+)' \(\d+\) panicked at ([^\n]*)\n([^\n]*(?:\n +left:[^\n]*\n +right:[^\n]*)?)",out):
        print('   RED',m[1].split('::')[-1],'|',re.sub(r'\s+',' ',m[3])[:140])
    sys.stdout.flush()
