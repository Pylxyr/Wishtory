cd /d/wishtory-wt/core
while tasklist | rg -q lab17; do sleep 5; done
sleep 3
while tasklist | rg -q lab17; do sleep 5; done
python e2e/out/audit.py fd088ed 4779c94 fed3377 6edc1b8 dfd966e 4517ab8 50c56ea 89b2f7d ea5c5e3 65e0053 9579b94 84091ff 34fee7c eb0acb3 d3e01e7 8610c8d b50566a c11f41c a8fcb53 00cadea 56c39ab > e2e/out/audit-all.txt 2>&1
echo "audit done $(date)"
(cd e2e/out/lab; EXE=lab17.exe bash many.sh 244001 6) | cut -c1-300
echo "lab done $(date)"
bash e2e/out/h.sh 88001 2000 > e2e/out/rand-88001.txt 2>&1
rg "histories|: \[|^error" e2e/out/rand-88001.txt | tail -8
echo "random done $(date)"
