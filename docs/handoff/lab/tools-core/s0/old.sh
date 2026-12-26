# usage: old.sh commit filter... : the tests of now against the core of that commit
cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
c=$1; shift
D=e2e/out/s0/old-$c
rm -rf $D; mkdir -p $D
git archive $c | tar -x -m -C $D
rm -rf $D/crates/wishtory-core/src/db/tests $D/crates/wishtory-core/src/db/tests.rs
cp -r crates/wishtory-core/src/db/tests crates/wishtory-core/src/db/tests.rs $D/crates/wishtory-core/src/db/
cd $D && cargo test --locked --offline -p wishtory-core -j 4 --target-dir ../old-target --lib -- "$@" 2>&1 | rg -v "Compiling|Finished|Running|^$|has been running"
