# usage: one-old.sh commit numbers... : single histories on the core of that commit, with the tests of now
cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
c=$1; shift
D=e2e/out/s0/old-$c
rm -rf $D; mkdir -p $D
git archive $c | tar -x -m -C $D
rm -rf $D/crates/wishtory-core/src/db/tests $D/crates/wishtory-core/src/db/tests.rs
cp -r crates/wishtory-core/src/db/tests crates/wishtory-core/src/db/tests.rs $D/crates/wishtory-core/src/db/
cd $D
for n in "$@"; do
  echo "## $c $n"
  WISHTORY_FIRST_HISTORY=$n WISHTORY_HISTORIES=1 cargo test --locked --offline -p wishtory-core -j 4 --target-dir ../old-target --lib -- whatever_the_order --nocapture 2>&1 | rg "^[a-z].*: \[[0-9]|^test result|^error\[" | cut -c1-200
done
