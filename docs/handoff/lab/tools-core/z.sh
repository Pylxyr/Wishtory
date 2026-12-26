# usage: z.sh seed "rule"; plays one history with the debug test, which is only there meanwhile
cd /d/wishtory-wt/core
R=crates/wishtory-core/src/db/tests/random.rs
cp $R e2e/out/random.bak
(echo; cat e2e/out/zz_debug.rs) >> $R
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
ZZ=$1 ZZRULE=$2 cargo test --locked -p wishtory-core -j 4 --target-dir target/fast --lib -- zz_debug --nocapture 2>&1 | rg -v "Compiling|Finished|Running|^$|has been running" | cut -c1-6000
cp e2e/out/random.bak $R
