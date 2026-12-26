# every test and Clippy; the last line says GREEN or RED
cd /d/wishtory-wt/core
cargo fmt --all
bash e2e/out/t.sh "" 2>&1 | cut -c1-1500 > e2e/out/test.txt
bash e2e/out/clip.sh > e2e/out/clip.txt 2>&1
rg "^test result|^error|panicked|^  left|^ right|^assertion|^ *-->" -A9 e2e/out/test.txt | head -${1:-60}
rg "^error|^warning|^Diff" -A12 e2e/out/clip.txt | cut -c1-160 | head -60
if rg -q "^test result: ok" e2e/out/test.txt && ! rg -q "^test result: FAILED|^error" e2e/out/test.txt && rg -q "Finished" e2e/out/clip.txt && ! rg -q "^error|^warning" e2e/out/clip.txt && git diff --check; then echo GREEN; else echo RED; exit 1; fi
