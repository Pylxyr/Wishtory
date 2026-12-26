cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
cargo test --locked -p wishtory-core -j 4 --target-dir target/fast --lib contract::typescript::write_the_contract -- --exact --ignored 2>&1 | tail -3
