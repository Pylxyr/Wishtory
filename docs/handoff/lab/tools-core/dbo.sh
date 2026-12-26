# usage: dbo.sh lab-number : prints what every second of the upgrade became
cd /d/wishtory-wt/core
cp crates/wishtory-core/src/db/older.rs e2e/out/older.bak
python - <<'PY'
p='crates/wishtory-core/src/db/older.rs'
s=open(p,encoding='utf-8',newline='').read()
a='    let (together, fewest) = with_as_few_as_there_were(&rows, &origins, joined);\n'
assert s.count(a)==1
s=s.replace(a,a+'''    eprintln!("SETTLE {second:?} sure {} fewest {fewest} more {}", together.is_sure, together.more);
    let say = |at: &usize| format!("{} {:?} {}{}", rows[*at].pull.id, origins[*at], rows[*at].pull.name, if rows[*at].is_new() {format!(" new {:?} {:?}", rows[*at].item, rows[*at].spelled)} else {String::new()});
    for pull in &together.pulls { eprintln!("    {}", pull.iter().map(say).collect::<Vec<_>>().join(" = ")); }
    for at in &together.open { eprintln!("    open {}", say(at)); }
''')
a='    let together = ways[1](joined, &[]);\n'
assert s.count(a)==1
s=s.replace(a,'''    eprintln!("TOO MUCH {}", rows.len());
'''+a)
open(p,'w',encoding='utf-8',newline='').write(s)
PY
(cd e2e/out/lab && CARGO_PROFILE_DEV_OPT_LEVEL=2 cargo build --offline -j 4 2>&1 | rg "^error" -A5)
cp e2e/out/older.bak crates/wishtory-core/src/db/older.rs
(cd e2e/out/lab && target/debug/lab.exe wide $1 1 2>&1 | cut -c1-1600 > ../zz.txt)
