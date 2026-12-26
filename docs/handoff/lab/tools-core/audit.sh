# usage: audit.sh commit... : the tests of each commit against the code before it. Says which fail, and how.
cd /d/wishtory-wt/core
export CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0
A=e2e/out/aud; mkdir -p $A
for c in "$@"; do
  rm -rf $A/src; mkdir -p $A/src
  git archive $c^ | tar -x -m -C $A/src
  tests=$(git diff --name-only $c^ $c -- crates | rg "tests(\.rs|/)")
  if [ -n "$tests" ]; then git archive $c $tests | tar -x -m -C $A/src; fi
  echo "=== $(git log -1 --format='%h %s' $c)"
  (cd $A/src && cargo test --locked --offline -p wishtory-core -j 4 --target-dir ../target --lib -- --skip whatever_the_order 2>&1) > $A/$c.txt
  rg "^test result|^error" $A/$c.txt | sort | uniq -c | cut -c1-200
  python - $A/$c.txt <<'PY'
import re,sys
sys.stdout.reconfigure(encoding='utf-8')
t=open(sys.argv[1],encoding='utf-8',errors='replace').read()
for m in re.finditer(r"thread '([^']+)' \(\d+\) panicked at ([^\n]*)\n([^\n]*(?:\n +left:[^\n]*\n +right:[^\n]*)?)",t):
    print('  RED',m[1].split('::')[-1],'|',re.sub(r'\s+',' ',m[3])[:260])
PY
done
