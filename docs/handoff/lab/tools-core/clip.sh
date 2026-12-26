cd /d/wishtory-wt/core
cargo fmt --all --check && CARGO_BUILD_WARNINGS=deny cargo clippy --locked --workspace --all-targets --all-features --target-dir target/clippy -j 4 2>&1 | tail -${1:-400}
