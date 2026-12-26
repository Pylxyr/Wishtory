# usage: dbg.sh seed "rule" : prints every meeting of the last played steps
cd /d/wishtory-wt/core
cp crates/wishtory-core/src/db/meet.rs e2e/out/meet.bak
python - <<'PY'
p='crates/wishtory-core/src/db/meet.rs'
s=open(p,encoding='utf-8',newline='').read()
a='        let mut rows = Vec::with_capacity(order.len());\n'
assert s.count(a)==1
s=s.replace(a,'''        eprintln!("MEET {second:?} saved sure {saved_is_sure} new sure {} saved_of {saved_of:?} open {open:?} result sure {is_sure}", new.is_sure);
        eprintln!("   saved {:?}", saved.iter().map(|r| format!("{} {:?} {}", r.row.id, r.origin, r.row.item.name)).collect::<Vec<_>>());
        eprintln!("   new {:?}", new.list.iter().map(|r| format!("{} {:?} {}", r.row.id, r.origin, r.row.item.name)).collect::<Vec<_>>());
        eprintln!("   order {order:?}");
'''+a)
open(p,'w',encoding='utf-8',newline='').write(s)
PY
bash e2e/out/z.sh "$1" "$2" > e2e/out/zz.txt
cp e2e/out/meet.bak crates/wishtory-core/src/db/meet.rs
