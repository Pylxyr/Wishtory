# usage: t.sh filter...
cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
cargo test --locked -p wishtory-core -j 4 --target-dir target/fast --lib -- "$@" 2>&1 | rg -v "Compiling|Finished|Running|^$|has been running"
