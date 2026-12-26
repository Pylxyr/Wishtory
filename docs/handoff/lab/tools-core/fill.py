import re
A='D:/wishtory-wt/core/e2e/out/'
rows=open(A+'red-table.md',encoding='utf-8').read().split('\n')[2:]
out=[]
for r in rows:
    m=re.match(r'\| (\w+) \| `(\w+)` \| `(.*)` \|$',r)
    if m:
        w=re.sub(r'^(?:whole |servers )?(?=left)','',m[3]).replace('`',"'")
        out.append(f"| {m[1]} | `{m[2]}` | `{w[:110]+('…' if len(w)>110 else '')}` |")
for m in re.finditer(r'RED (\w+) \| ([^\n]*)',open(A+'red/clocks-and-messages.txt',encoding='utf-8').read()):
    w=re.sub(r'assertion `left == right` failed:? ?','',m[2]).replace('`',"'").replace('|','\\|')
    out.append(f"| a8fcb53 | `{m[1]}` | `{w[:110]+('…' if len(w)>110 else '')}` |")
f={}
f['CHECKS']='''Paused by the owner on 26 December, 02:22. Last commit: 56c39ab, tree clean, nothing running, no rule left out of the source.

| Check | Result |
| :--- | :--- |
| `bash e2e/out/all.sh` (formatting, all library tests, Clippy, `git diff --check`), again after everything below | `test result: ok. 499 passed; 0 failed; 3 ignored`, GREEN |
| Lab against the real 0.8.1, 10,000 new numbers (240001 to 250000), finished | **No history lost a pull.** Two findings: 246412 and 246273, see the lab table |
| Random histories 88001 to 90000, new numbers, finished | **7 of 2,000 failed**, on an id and not on a lost pull: see "Open finding" |
| `python e2e/out/without.py`: each of 86 rules taken out | noticed 86, not noticed 0 |

**Open finding, not repaired:** a tool's file that lacks pulls, read a second time, gives one more row the rounded id of its pull (88181, 88540, 88700, 88709, 89167, 89369, 89807). In all seven only that id changes; the number of pulls, their names, times and order stay. I did not compare the marks. A history ends at its first finding, so what these seven would have shown after it is not checked. 88700 and 89167 fail on b50566a too, the other five only since c11f41c (`e2e/out/rand-88-kinds.txt`). The last three commits have no part in it.

**Not run on 56c39ab:** the workspace tests with `src-tauri`, `types:check`, the script tests, `npm run check`, the speed table. **Next step:** the finding above (step 3 of [core-steps.md](../briefs/core-steps.md)), then step 1.'''
f['AUDIT']='''**Not always, and not for every test is there an output.** The table below shows that a test fails on the old code; it does not show that it was run before the new code was written.

- 45 results in the audit are red. Where a test file needs a type that the old code does not have, it cannot run there: 60 tests. For 57 of them there is another red output: a run at the time (`e2e/out/red-flag.txt`, `e2e/out/red/`), or their rule taken out (`without-all.txt`, `red/makeup-parts.txt`).
- **a8fcb53:** the code for the clocks was a minute older than its tests. The other two sentences had their tests first, but not run. All were run on the old code afterwards.
- **No red output exists for:** `the_date_of_an_answer_is_read_and_nothing_else`, `the_last_star_of_a_ten_pull_is_where_the_chances_put_it`, `an_average_player_gets_an_average_luck_whatever_the_history_begins_with`. The pause came before their rules were taken out.
- `a_pull_whose_place_nobody_knows_may_be_there_twice_when_two_names_turn_out_to_be_one` and `two_lists_of_ten_that_contradict_each_other_keep_every_pull` pass on the old code as well: they hold on to something that was right already. The second one fails with its rule taken out.
- **One rule no test notices:** that a hole somewhere behind the last star shortens its part to that star (`analysis/parts.rs`, `end_at_the_last_star`). It decides how much the part counts in the average beside another one. A test with a second part is missing.'''
f['LAB']='**none** | 246412: one pull stood there twice in 0.8.1 and still does, and one more row keeps its mark. 246273: a ten-pull in another order. Both although every file was read again |'
f['RANDOM']='**7 failed**, see "Open finding" above. 87001 to 88000 once more on 56c39ab: none'
f['RED']='''What the audit printed, shortened (whole in `e2e/out/aud/` and `e2e/out/red/`). All of them pass on 56c39ab.

| Commit | Test | On the code before it |
| :--- | :--- | :--- |
'''+'\n'.join(out)
f['LAST']='20,000 made-up histories that were new (230001 to 240000 on c11f41c, 240001 to 250000 on 56c39ab)'
old=dict(l.split('=',1) for l in open(A+'report-fill.txt',encoding='utf-8').read().split('\n@@') if '=' in l)
f['NAMED']=old['NAMED'].strip('\n')
open(A+'report-fill.txt','w',encoding='utf-8',newline='').write('\n@@'.join(f'{k}={v}' for k,v in f.items())+'\n')
print(len(out),'rows')
