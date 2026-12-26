import sqlite3,sys
sys.stdout.reconfigure(encoding='utf-8')
c=sqlite3.connect('show.db')
for r in c.execute("select p.id,p.source,p.wish_type,i.* from pulls p join items i on i.id=p.item where p.time like ? order by p.time,p.seq",(sys.argv[1]+'%',)): print(r)
