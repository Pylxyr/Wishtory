# helper: from sub import sub
def sub(p, pairs):
    s=open(p,encoding='utf-8',newline='').read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:120])
        s=s.replace(a,b)
    open(p,'w',encoding='utf-8',newline='').write(s)
