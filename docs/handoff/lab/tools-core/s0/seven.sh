# usage: seven.sh numbers... ; plays each alone with the test binary built once
cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=2 CARGO_PROFILE_DEV_DEBUG=0
cargo test --locked -p wishtory-core -j 4 --target-dir target/fast --lib --no-run 2>&1 | rg "^error|^warning" -A9
T=$(ls -t target/fast/debug/build/wishtory-core/*/out/wishtory_core-*.exe | head -1)
cp $T e2e/out/exe/seven.exe
cd crates/wishtory-core
for n in "$@"; do
  echo "## $n"
  WISHTORY_FIRST_HISTORY=$n WISHTORY_HISTORIES=1 timeout 300 ../../e2e/out/exe/seven.exe whatever_the_order --nocapture 2>&1 | rg "^[a-z].*: \[|^test result|^was|^is |^    \"|^\]|panicked" | sed -E 's/, (time|wish_type|gacha_id|item_row)[^,]*//g' | cut -c1-330
done
rm -f ../../e2e/out/exe/seven.exe
