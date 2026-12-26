# usage: dbl.sh lab-number [time] : prints every meeting in a history of the lab
cd /d/wishtory-wt/core
cp crates/wishtory-core/src/db/meet.rs e2e/out/meet.bak
python - <<'PY'
p='crates/wishtory-core/src/db/meet.rs'
s=open(p,encoding='utf-8',newline='').read()
a='        let mut rows = Vec::with_capacity(order.len());\n'
assert s.count(a)==1
s=s.replace(a,'''        eprintln!("MEET {second:?} saved sure {saved_is_sure} new sure {} saved_of {saved_of:?} open {open:?} copies {copies:?} again {again:?} stays {stays:?} result sure {is_sure}", new.is_sure);
        eprintln!("   saved {:?}", saved.iter().map(|r| format!("{} {:?} {}", r.row.id, r.origin, r.row.item.name)).collect::<Vec<_>>());
        eprintln!("   new {:?}", new.list.iter().map(|r| format!("{} {:?} {}", r.row.id, r.origin, r.row.item.name)).collect::<Vec<_>>());
        eprintln!("   order {order:?}");
'''+a)
open(p,'w',encoding='utf-8',newline='').write(s)
PY
(cd e2e/out/lab && CARGO_PROFILE_DEV_OPT_LEVEL=2 cargo build --offline -j 4 2>&1 | rg "^error" -A5)
cp e2e/out/meet.bak crates/wishtory-core/src/db/meet.rs
(cd e2e/out/lab && target/debug/lab.exe wide $1 1 2>&1 | cut -c1-1600 > ../zz.txt)
