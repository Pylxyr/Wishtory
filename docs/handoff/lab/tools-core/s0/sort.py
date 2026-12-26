import re,collections,sys
t=open(sys.argv[1],encoding='utf-8').read().replace('\\"','"')
kinds=collections.Counter(); ex=collections.defaultdict(list)
for part in t.split('## ')[1:]:
    seed=part.split()[0]
    if 'once more changes' not in part: continue
    was,_,now=part.partition(']\nis [')
    f=lambda x:re.findall(r'Stored \{ id: "(\d+)".*?seq: (\d+).*?maybe_twice: (\w+), is_proven: (\w+).*?name: "([^"]*)"',x)
    a,b=f(was),f(now)
    g=lambda r:sorted(x[0] for x in r if x[0].startswith('17043948'))
    items=lambda r:sorted((x[4],x[2]) for x in r)
    k=[]
    if len(a)!=len(b): k.append('rows')
    elif items(a)!=items(b): k.append('items/marks')
    if g(a)!=g(b): k.append('more ids' if len(g(b))>len(g(a)) else 'fewer ids' if len(g(b))<len(g(a)) else 'other ids')
    if [x[4] for x in a]!=[x[4] for x in b]: k.append('order')
    if not k: k=['only own ids/revision']
    kinds[' + '.join(k)]+=1; ex[' + '.join(k)].append(int(seed))
for k,n in kinds.most_common(): print(n,k,sorted(ex[k])[:10])
