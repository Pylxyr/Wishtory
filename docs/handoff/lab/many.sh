# usage: many.sh <first> <thousands> : a thousand histories after the other, so a stop loses only the last
cd /d/wishtory-wt/core/e2e/out/lab
out=run-$1.txt; : > $out
for ((i=0;i<$2;i++)); do target/debug/${EXE:-lab.exe} wide $(($1+i*1000)) 1000 | rg "^#|histories from" | cut -c1-400 >> $out; done
rm -f show.db*
cat $out
