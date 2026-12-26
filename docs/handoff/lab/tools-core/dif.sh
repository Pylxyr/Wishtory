# usage: dif.sh seed : for "the same file once more" what changed
cd /d/wishtory-wt/core
bash e2e/out/z.sh $1 "the same file once more changes nothing" > e2e/out/zz.txt; rg -v "^Pull" e2e/out/zz.txt | head -${2:-40} | cut -c1-250
python - <<'PY'
import re,difflib,sys; sys.stdout.reconfigure(encoding="utf-8")
t=open('D:/wishtory-wt/core/e2e/out/zz.txt',encoding='utf-8').read()
i=t.rindex('the same file once more changes nothing')
rows=[re.sub(r'Pull \{ id: "(\d+)".*?gacha_type: "(\d+)".*?name: "([^"]*)".*?time: "([^"]*)".*',r'\4 \1 \2 \3',l) for l in t[i:].splitlines() if l.startswith('Pull')]
h=len(rows)//2
print('\n'.join(difflib.unified_diff(rows[:h],rows[h:],lineterm='',n=12)))
PY
