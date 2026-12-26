import sys
sys.stdout.reconfigure(encoding='utf-8')
P='D:/Wishtory/docs/handoff/reports/core.md'; B='D:/wishtory-wt/core/e2e/out/core.before.md'
s=open(B,encoding='utf-8',newline='').read()
fill=dict(l.split('=',1) for l in open('D:/wishtory-wt/core/e2e/out/report-fill.txt',encoding='utf-8').read().split('\n@@') if '=' in l)
def one(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a[:90]); s=s.replace(a,b)
def part(a,b,new):
    "from the line a up to the line b"
    global s
    i=s.index(a); j=s.index(b,i+1); s=s[:i]+new+s[j:]
one('Branch `wt/core`, up to a207243. Nothing was pushed. This page says what holds now.','Branch `wt/core`, up to 56c39ab. Nothing was pushed. This page says what holds now.')
one('What is below this section still describes a207243 until the round is finished; point 1 of the next section no longer holds.',
'''The round stopped at 56c39ab, as the director asked. What is left is cut into steps in [core-steps.md](../briefs/core-steps.md). Of the sections below this one, "The findings of the two reviews", "The random histories" and "Speed" still describe a207243.

**Risk of losing pulls:** none is known. The lab lost no pull in @LAST@, at the upgrade or in a file of 0.8.1. Every history that had lost one before comes out whole on 56c39ab. One finding of the random histories is open; it changes the id of one row, and up to that point no pull was lost (see below).''')
one('''
### Output of steps 2c to 2f
''','''| 3a. The plan and "up to when": M4, M5 | dfd966e | done, 448 tests |
| 3b. The average and the record: M9, M2, M3 | 4517ab8 | done, 458 tests |
| 4a. Files of several tools in one order before the upgrade compares them (lab 151096 lost a pull) | 50c56ea | done, 459 tests |
| 4b. What the upgrade does where two ways to read the rows disagree (lab 170421 and 171745 lost a pull) | 89b2f7d, ea5c5e3, f5c212a, 65e0053 | done, 464 tests. f5c212a was the checkpoint at the usage limit, with two tests failing; 65e0053 closed them without touching them |
| 4c. A pull that 0.8.1 left out because its id was taken comes back (lab 180033); of two equal rows no file can have had both of, one is marked | 9579b94, 84091ff | done, 467 tests |
| 4d. N17, N18, N19 | 34fee7c | done, 471 tests |
| 4e. A row that came last proves nothing (lab 202756 lost a pull); a row like its neighbour is marked (lab 210308, 219951 lost one) | eb0acb3, d3e01e7 | done, 475 tests |
| 4f. A11 | 8610c8d | done, 482 tests |
| 4g. What one list has proved is saved with the pulls (random 82315, 82569, 83252, 83899, then 84027, 85786, 86329, 86634); the doubles of lab 176587, 176663, 177023, 226619 | b50566a, c11f41c | done, 488 tests |
| 4h. The three sentences at the import; a banner as a witness for the clock, also at the upgrade (lab 161310) | a8fcb53, 00cadea, 56c39ab | done, 499 tests |

### The checks on 56c39ab

@CHECKS@

### Was there a failing test first?

The director asked for this after the skill files had been read again. I ran the tests of every commit since 15:43 against the code before it (`e2e/out/audit.py`; the output of each is in `e2e/out/aud/`).

@AUDIT@

### The lab and the random histories of this round

Always numbers that nobody had played before. "Lost" means a pull that 0.8.1 had and the upgrade, or its file on a new PC, did not.

| Lab numbers | On | Lost a pull | Else |
| :--- | :--- | :--- | :--- |
| 140001 to 150000 | before 4779c94 | 16 | |
| 150001 to 160000 | 6edc1b8 | 151096 | clock 153175 |
| 160001 to 161500 | 50c56ea | none | clock 161310 (right since 56c39ab) |
| 170001 to 180000 | 50c56ea | 170421, 171745 | doubles 176587, 176663, 177023; clock 175136 |
| 180001 to 185000 | 65e0053 | 180033 | clock 182586 (right since 56c39ab) |
| 185001 to 186000, 190001 to 192000 | 9579b94 | none | none |
| 200001 to 210000 | 84091ff | 202756 | marks 203079, 207588, 209074; clock 203474 |
| 210001 to 220000 | eb0acb3 | 210308, 219951 | 210946: false alarm of the lab |
| 220001 to 230000 | d3e01e7 | none | clock 220954; mark 226619 |
| 230001 to 240000 | c11f41c | **none** | none |
| 240001 to 250000 | 56c39ab | @LAB@

@NAMED@ **153175, 175136, 203474 and 220954 have pulls 13 hours off.** In each a tool says "UTC+8" about an account in America and writes the times of the server. Its ids are numbers of its own, no pull is in common with the saved ones, and no limited 5★ came near the edge of its banner. Another tool that really writes UTC+8 makes the same file, byte for byte, so nothing in it can decide. The import reads it as it says, tells the person how many hours it may be off, and can be undone. The test: `what_nothing_shows_about_a_clock_is_said`.

| Random numbers | Result |
| :--- | :--- |
| 77001 to 82000 | 11 failed while the steps were built: 77070, 77228, 77375, 77572, 77995, 79369, 79765 (**lost a pull**), 79873, 80212, 80683, 80731. Each thousand was played again after the fix: none failed |
| 82001 to 84000 | 4 failed: 82315, 82569, 83252, 83899, fixed in b50566a |
| 84001 to 87000 | 4 failed: 84027, 85786, 86329, 86634, fixed in c11f41c |
| 87001 to 88000 | none |
| 88001 to 90000, on 56c39ab | @RANDOM@ |

### Output of steps 3a to 4h

@RED@

The simulation for M9 (players by the published chances, whose history begins anywhere): 50 pulls 62.9 (shown to 1,382 of 2,000), 100 pulls 62.2, 200 pulls 62.6, 400 pulls 62.6, 1,000 pulls 62.5; published 62.5. The record: 50.0% of 17,462 tosses at 200 pulls, 50.5% of 40,078 at 1,000; published 50%.

### Output of steps 2c to 2f
''')
part('**Open now:**','## For the owner:','''**Open now:** ten steps in [core-steps.md](../briefs/core-steps.md): M11, M13, M15 to M17, M19, the end of Star Rail banners in America, Light Cone losses before 4.7, everything of "Raised to the best version", the additions to the random histories, the proofs for the older fixes with each rule taken out, `contract.md`. Of the brief are done: N1 to N22 (N9 has no test of its own yet, step 3), the changed tests, A11, the three sentences, M1 to M10, M12, M14, M18.

**One decision was wrong when I looked:** M11 takes Noelle among the first ten saved pulls for a proof of the first day. The official text says that the first ten always hold her, but not that the second ten cannot. Whoever has only pulls 6 to 20 saved can have her among them. So only all 20 count, and step 4 asks the person.

**New for the interface so far** (every change of `types.gen.ts` since a207243):

| Where | What |
| :--- | :--- |
| Commands | `get_last_import`, `undo_import(id)`; type `LastImport` |
| `ImportSummary`, `FetchSummary` | `safety_copy_id`, null when nothing saved was changed |
| `SafetyCopy.reason` | also `import`, `refresh`, `catalog` |
| `UpgradeNotice` | `pulls_maybe_twice`, `pulls_brought_back`, `pulls_without_rarity` |
| `HistoryTable` | `maybe_twice`: positions of rows that may be another pull once more. Show the mark; they are in no number |
| `HistoryItem` | `rank_is_known`; `rank` is 3 until then |
| `PoolPity` | `complete_to` (server time, or null), `avg_five_runs`; `avg_five_pity` is an outlook when `avg_five_runs` is 0 |
| `PoolInsight` | `avg_five_runs` |
| `FeaturedRecord` | `left_out`: lost ones of which nobody knows whether they were owed |
| `PullPlan` | starts from the proven counter also after a hole, no longer from 0; the chances are then the least there are |
| `ExportSummary.left_out` | counts rows that may be there twice as well |

A sentence for players about the average: "How many pulls a 5★ takes you on average; as long as you have no whole run, what your open run will take by the published chances."

**New texts among the warnings of an import:** the clock of the file does not fit the server and nothing shows which is right (with "undo this import"); so many pulls in a row without a 5★ or 4★, so some are missing; pulls that may be of the Rescreening or Reverberation channel; items without a readable rarity; pulls from a day that has not come; rows that may be saved twice.

**Where I weighed two ways:**

| Question | Taken, and why |
| :--- | :--- |
| Rows that may be copies | Kept, marked and in no number. Joining them could lose a pull, counting them gives wrong counters |
| The average | The mean of whole runs, and the outlook while there is none: exactly without bias (62.5 for every length). Kaplan and Meier's way is 2 to 3 pulls too high (65.8 at 100 pulls), the plain mean too low (48.9 at 100) |
| A short page of the server | One more request. Trusting it loses pulls for good |
| What a list has proved about a second | Saved with the pull (`is_proven`). Working it out again from the rows gave another answer after the next file |
| Clocks | Ids of the game first, then pulls that are saved already, then banners: the first that differs decides. Adding them up would let many weak signs beat an id |
| A pull of unknown rarity | Saved, and the counters begin again behind it. Another row of the item can lend its rarity |
| Pulls from the future | Everything that has certainly come counts (the newest saved pull, the date of the file), not only the clock of the PC |

**Existing tests changed in this round, and why:** where a test expected a row to go that nothing proves to be a copy, or a number that nothing proves. In `db/tests/upgrade.rs`, `db/tests.rs` and `uigf/tests/`: the eight of the brief have their second row in another language now. `a_plan_promises_nothing_when_pulls_are_missing` became `a_plan_starts_from_what_is_proven_when_pulls_are_missing` (M5). `insights_add_up` and `a_record_is_measured_against_the_odds_of_its_own_time` leave out tosses with an unknown state (M9). `a_run_no_guarantee_allows_starts_again_where_it_became_impossible` says 9 for 7 and `of_a_second_with_more_rows_than_pulls_ten_count` 2 for 1 (M2, M3: nearer to the hole). `two_of_one_weapon_under_one_rounded_id_are_two_pulls` is `…_both_stay` (N3). `v4_import_fills_name_kind_and_rank_from_the_item_id` and `zenless_ranks_are_moved_to_the_scale_of_the_other_games` save a rarity nobody can read as unknown (A11). `a_silence_longer_than_pulls_are_kept_ends_what_a_source_shows` counts 4 for 6. Request counts in `fetch/tests.rs` rose by the one that asks again after a short page (M6). None was loosened to make a wrong answer pass.

''')
part('1. **The upgrade drops second copies of pulls.**','2. **A first featured','''1. **The upgrade gives up a row only when something proves that it is a copy.** The design said it never deletes pulls. Versions up to 0.8.1 compared translated names, so a Paimon.moe file plus a game in another language saved every pull twice. What proves a copy: the two rows differ in what the old version compared (time, wish, rarity, name), so two sources had them, and the ten-pull has no room for both.
   - What may be a copy but is not proven to be one stays, with a mark in the history and in no number. A refresh or a file with the whole ten-pull settles it.
   - A pull that 0.8.1 had left out because its id was taken comes back when another row still says what it was.
   - The person is told once how many of each (`get_upgrade_notice`), in the same step.
   - The copy made before an upgrade is never pushed out by newer ones. **Restoring it gives nothing different**, because it is upgraded again, so the notice must not offer "undo". It is every row in the old format, which 0.8.1 can open.
''')
part('3. **The average is empty**','4. **Star Rail',"3. **The average is an outlook** as long as no run is saved from start to end: what the open run will take by the published chances. The interface has to say so (`avg_five_runs` is 0).\n")
one('**What nothing can tell** (accepted, each is rare):','**What nothing can tell:**')
one('- A file, and a history from an older version, is taken to have everything between its oldest and its newest pull.\n','- A file, and a history from an older version, is taken to have everything between its oldest and its newest pull, except where 180 days pass in silence or more pulls came without a star than the games allow. Then the import says that some are missing.\n')
one('- A file with a wrong time zone, no ids of the game, and nothing in common with the saved pulls is saved with the times it states.\n','- A file with a wrong time zone, no ids of the game, nothing in common with the saved pulls and no limited 5★ near the edge of its banner is saved with the times it states. The import says so and can be undone.\n')
one('- Zenless rerun channels are not in the files of other tools; the pulls then count for the ordinary channel.\n','- Zenless rerun channels are not in the files of other tools; the pulls then count for the ordinary channel, and the import says how many may be concerned.\n')
part('- Of the copies made before a restore, only the newest','## State','''- Five pulls that are left of a ten-pull and stand twice in a file with one or two seconds look like a whole ten-pull. They count until a list or a file with ids comes.
- One pull that is left of ten looks like a single one. An unfinished list of the game that ends inside a ten-pull lacks its beginning.
- Two whole lists of one ten-pull that contradict each other keep all rows, marked.
- Numbers of a tool that 0.8.1 saved do not prove the order inside a ten-pull. It stays open until the file is read again or a refresh has it.
- In Genshin two rounded forms of one single pull cannot be told from two real ids.
- Files of versions before 0.0.4 keep doubles under one name.

''')
part('| Check, on a207243, Windows 11 | Result |','| Random histories 1 to 14000','''| Check, on a207243, Windows 11 (56c39ab: see "The checks on 56c39ab") | Result |
| :--- | :--- |
| `cargo fmt --all --check` | pass |
| `CARGO_BUILD_WARNINGS=deny cargo clippy --locked --workspace --all-targets --all-features` | pass |
| `cargo test --locked --workspace` | 358 passed, 0 failed, 3 ignored, 42 s |
''')
one('**`src/lib/backend/types.gen.ts` did not change** in this round. `contract.md` still describes it.','**`src/lib/backend/types.gen.ts` changed** in the second round: see "New for the interface so far". `contract.md` does not have it yet (step 10).')
part('## Skills used','## For the merge of','''## Skills

Opened as files, whole, and again after every summary of the conversation. The other ten of the list are for TypeScript, screens and motion, which this task does not have.

| Skill | Opened last | What it changed in the work |
| :--- | :--- | :--- |
| `tdd` | 25 December, 23:59 (before: 23:34, 22:49, 15:43) | The audit above, because the skill asks for the evidence and not only the outcome. The last two commits kept its order: test, red, code. **a8fcb53 did not:** the code for the clocks was a minute older than its tests, and those for the two other sentences were written first but not run. I ran all of them on the old code afterwards; eight failed for the right reason, one had to be shown with its rule taken out. "Do not weaken existing assertions" kept the two tests of the checkpoint as they were |
| `principle-prove-it-works` | 25 December, 23:59 (before: 23:34, 22:49, 15:43) | "Script the check": `all.sh` stands before every commit since A11 was first committed with a failing test (put right in the same commit, 8610c8d); `without.py` takes each rule out; `audit.py` runs new tests on old code. "Suspect the observation method first" found that `without.py` had counted a test that failed anyway, and that 210946 was a fault of the lab |
| `principle-foundational-thinking` | 25 December, 23:59 (before: 23:34, 22:49, 15:43) | The shape first: `Agreement` is an ordered type, so that no sign can be added to another; `is_proven` is a column and no guess made anew; the banners are passed to the import and not kept as state in `Db`, which several readers share |

''')
one('- The export returns `ExportSummary { pulls, left_out }`.\n','''- The export returns `ExportSummary { pulls, left_out }`.
- `ops::import_file` takes the banner store as well (`ops/files.rs`); `app/mod.rs` 503 in `wt/io` calls it without. `ops::import_text` kept its signature for `cloud`.
- New commands in `src-tauri`: `get_last_import`, `undo_import`.
- The end of the app writes the log of the database back (N17). `main.rs` here ends with `.build(context)` and `.run(|app, event| if matches!(event, tauri::RunEvent::Exit) { app.state::<commands::Shell>().close(); })`. In `wt/io` it is `.run(context)`, with a `Shell` that opens the app later: the same hook has to go there, or `wishtory.db` alone can be empty.
- Redirects are not followed by the client that has the key: the test for it is in `wt/io` (`net/mod.rs`) and has to stay.
''')
i=s.index('## Checkpoint, 25 December 2026 (usage limit)'); s=s[:i].rstrip()+'\n'
for k,v in fill.items(): v=v.strip('\n'); one('@'+k+'@',v)
assert '@' not in ''.join(l for l in s.split('\n') if l.startswith('@'))
open('D:/wishtory-wt/core/e2e/out/core.new.md' if len(sys.argv)<2 else P,'w',encoding='utf-8',newline='').write(s)
print(len(s.split('\n')))
