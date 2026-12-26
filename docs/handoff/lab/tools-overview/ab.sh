# ab.sh <will|plain> : puts that build in the place that is served
rm -rf e2e/out/dist/* && cp -r e2e/out/dist-$1/* e2e/out/dist/ && curl -s http://127.0.0.1:1483/$(cd e2e/out/dist && ls assets/Look-*.css) | rg -c "will-change:opacity" || echo "no will-change served"
