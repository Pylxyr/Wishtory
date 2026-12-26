# usage: h.sh first count
cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
cargo test --locked -p wishtory-core -j 4 --target-dir target/fast --lib --no-run 2>&1 | rg -v "Compiling|Finished|Executable" | cut -c1-300
T=$(ls -t target/fast/debug/build/wishtory-core/*/out/wishtory_core-*.exe | head -1)
mkdir -p e2e/out/exe; cp $T e2e/out/exe/h$1.exe
cd crates/wishtory-core
WISHTORY_FIRST_HISTORY=$1 WISHTORY_HISTORIES=$2 timeout 3000 ../../e2e/out/exe/h$1.exe whatever_the_order --nocapture 2>&1 | cut -c1-700
rm -f ../../e2e/out/exe/h$1.exe
