# usage: meetp.sh filter : a test with every meeting printed, into zz.txt
cd /d/wishtory-wt/core
cp crates/wishtory-core/src/db/meet.rs e2e/out/meet.keep
python - <<'PY'
p='crates/wishtory-core/src/db/meet.rs'
s=open(p,encoding='utf-8',newline='').read()
a='        let mut rows = Vec::with_capacity(order.len());\n'
assert s.count(a)==1
s=s.replace(a,'''        eprintln!("MEET {second:?} saved sure {saved_is_sure} new sure {} saved_of {saved_of:?} open {open:?} result sure {is_sure}", new.is_sure);
        eprintln!("   saved {:?}", saved.iter().map(|r| format!("{} {:?} {}", &r.row.id[13..], r.origin, r.row.item.name)).collect::<Vec<_>>());
        eprintln!("   new {:?}", new.list.iter().map(|r| format!("{} {:?} {}", r.row.id.get(13..).unwrap_or(""), r.origin, r.row.item.name)).collect::<Vec<_>>());
        eprintln!("   order {order:?} certain {:?}", (0..new.list.len()).map(&has_its_id).collect::<Vec<_>>());
'''+a)
open(p,'w',encoding='utf-8',newline='').write(s)
PY
bash e2e/out/t.sh $1 --nocapture > e2e/out/zz.txt 2>&1
cp e2e/out/meet.keep crates/wishtory-core/src/db/meet.rs
