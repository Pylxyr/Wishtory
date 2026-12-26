cd /d/wishtory-wt/core
date; git log --oneline -1
echo "== the seven"; bash e2e/out/s0/seven.sh 88181 88540 88700 88709 89167 89369 89807 | cut -c1-200
echo "== the named numbers"; bash e2e/out/s0/seven.sh 60765 62424 64612 77070 77228 77375 77572 77995 79369 79765 79873 80212 80683 80731 82315 82569 83252 83899 84027 85786 86329 86634 | cut -c1-200
date
