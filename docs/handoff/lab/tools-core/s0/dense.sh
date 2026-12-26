# usage: dense.sh first count : lists of three seconds at most, read twice each, by kind of failure (left-out/any_files.rs).
# Works on a copy of the source, because the check is still red for kinds that are only listed.
cd /d/wishtory-wt/core
D=e2e/out/s0/dense
rm -rf $D; mkdir -p $D
git archive HEAD | tar -x -m -C $D
rm -r $D/crates/wishtory-core/src; cp -r crates/wishtory-core/src $D/crates/wishtory-core/src
python - <<'PY'
b='D:/wishtory-wt/core/e2e/out/s0/dense/crates/wishtory-core/src/db/tests'
def edit(p,pairs):
    s=open(p,encoding='utf-8',newline='').read()
    for a,c in pairs:
        assert s.count(a)==1,(p,s.count(a),a)
        s=s.replace(a,c)
    open(p,'w',encoding='utf-8',newline='').write(s)
s=open(b+'.rs',encoding='utf-8',newline='').read()
i=s.index('/// Everything that is saved of an account: also the marks'); j=s.index('#[test]\nfn nicknames_are_checked')
s=s[:i]+'''fn saved_of(db: &Db, game: Game, uid: &str) -> Result<String, AppError> {
    what_is_saved(&db.conn().transaction()?, game, uid)
}
fn what_is_saved(tx: &rusqlite::Transaction<'_>, game: Game, uid: &str) -> Result<String, AppError> {
    let Some((account, zone)) = stored::account_of(tx, game, uid)? else {
        return Ok(String::new());
    };
    let written = "SELECT revision FROM accounts WHERE id = ?1";
    let written: i64 = tx.query_row(written, [account], |row| row.get(0))?;
    let stretches = coverage::load(tx, account)?;
    let mut text = format!("written {written} times, UTC{zone:+}, complete: {stretches:?}\\n");
    for row in stored::since(tx, account, "")? {
        writeln!(text, "{row:?}").unwrap();
    }
    Ok(text)
}

'''+s[j:]
open(b+'.rs','w',encoding='utf-8',newline='').write(s)
edit(b+'/random.rs',[('use world::{Counter, DAY, LEARNED, Made, Random, TODAY, WORLDS, World, bundled};','pub(super) use world::Random;\nuse world::{Counter, DAY, LEARNED, Made, TODAY, WORLDS, World, bundled};')])
edit(b+'/read_again.rs',[('use super::*;\n','mod any_files;\n\nuse super::*;\n'),('/// As a spreadsheet does, which only knows 15 digits.','''fn all_digits(end: i64) -> String {
    (real(end) as f64 as i64).to_string()
}

/// As a spreadsheet does, which only knows 15 digits.''')])
PY
mkdir -p $D/crates/wishtory-core/src/db/tests/read_again
cp e2e/out/s0/left-out/any_files.rs $D/crates/wishtory-core/src/db/tests/read_again/
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
F=D:/wishtory-wt/core/e2e/out/s0/all-now.txt; echo > $F
(cd $D && WISHTORY_LISTS_TO=$F WISHTORY_FIRST_LIST=$1 WISHTORY_LISTS=$2 cargo test --locked --offline -p wishtory-core -j 4 --target-dir ../old-target --lib -- any_files) > e2e/out/s0/any.txt 2>&1
rg "failed\.|times, \[|^error\[|^error:|^test result" e2e/out/s0/any.txt | cut -c1-170
python e2e/out/s0/sort.py $F
