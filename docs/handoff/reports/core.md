# Data core: report

Branch `wt/core`, up to 56c39ab. Nothing was pushed. This page says what holds now.

## Step 0: the same file read twice

26 December, `4c77414` to `6bfc633` on `wt/core`, not pushed. It closes the "Open finding" below.

**Risk of losing pulls: one case is known and open, 5473** (made-up lists, see "Left on the list"). In a ten-pull with a hero nobody knows yet, saved under two names, one pull with its own whole id is gone. 56c39ab does the same. It is 1 of 8,000 lists made to provoke this; none of the 4,000 random and 2,024 lab histories lost a pull (three random ones stop at another finding, see the list). Repairing it changes how ids that contradict each other are paired (`compare` in `second.rs`), and needs the whole closing run again.

**Why the second reading knew more.** Two causes, and both answers of the brief apply:

- 88181, 88540, 88709, 89369, 89807: the first reading held an id back because another pull had it, though that pull gave it up for a better one in the same reading. The first reading can give it. The same happened between two seconds of one file.
- 88700, 89167: a list that lacks pulls has one of several equal ones. The first reading said "not certain which", the second one, with the order now unsure, said "certain". The second one must not.

**The change.** I could have patched the one check, or made taking ids a rule of its own. I did the second, because the patch does not reach across seconds: each row of a file *offers* its id, a pull takes a better one between its neighbours' ids that no other pull has, what it gives up is free, and this goes on over the whole file until nothing changes (`Met::take_ids`, `meet.rs`).

**Found on the way, all older than this step, each with a test that was red first:**

- A file with made-up ids that look like the game's doubled every pull it shared with the saved ones when read again (4 became 8).
- A file was refused as a whole (`UNIQUE constraint failed`) when two doubtful rows had one rounded id. 112 of the 8,000 made-up lists.
- Lost pulls: a file where every item happens to be there twice in three seconds lost half of them, whole ids or not; a second name of a new item cost ids or a pull in a ten-pull (two tests).

**Output.** Before, 88181: `the same file once more changes nothing: [88181] was [... "4951484655560227001", seq: 1 ...] is [... "1761994800000160000", seq: 1 ...]`; the other six alike. The check now compares marks, source, place and stretches too, and none of these differed. After:

| Closing run on 6bfc633, once | Result |
| :--- | :--- |
| The seven, and the 22 numbers named in this report | 29 of 29 to their end |
| `all.sh` | `508 passed; 0 failed; 3 ignored`, GREEN |
| Random 88001 to 90000 | `1 passed; 0 failed`, none of 2,000 (before: 7) |
| Random 90001 to 92000, new | **3 of 2,000 failed**, on 56c39ab too |
| Lab, 24 named and 250001 to 252000, new | no finding |

**Left on the list, not repaired:**

| Number | Kind |
| :--- | :--- |
| 90153 | **Pulls counted twice**: a Paimon list and a list with everything twice, both with holes and without ids. Cause not found; I stopped looking |
| 91018 | A wrong name: a new 4★ weapon in the game's own record gets the name of another pull of its ten-pull, probably because the rounded id of that one equals its own (not traced). All ten rows are there |
| 90834 | Nine ids of the game are gone from a ten-pull. All ten rows are there. Cause not looked at |
| Lists 5473, 3614 | A whole id is gone; in 5473 with its pull, in 3614 a marked row stands for it |
| Lists 122, 373, 1212, 1845, 3799, 4853, 5496, 5616, 5645, 7753, 7928 | **A pull counted twice**, in lists that lack pulls. I looked at 122 only: no ids, and two orders that contradict each other |
| 65 lists | The same list once more changes the order (46), the numbers of Wishtory's own (8) or ids too (10); in 7604 it joins two names of a hero. **So "changes nothing at all" holds for the random histories, not for every file.** No pull is lost by it |
| Lists 273, 1361, 3623, 4753, 6489, 7174, 7619, 7819 | Read in turn over and over, the lists come to no end; in 273 an id comes and goes |

**For the next builder.** "Lists" are 1 to 8000 of a dense check I wrote: ten-pulls listed by several tools, each read twice. 56c39ab fails 240 of 8,000, 6bfc633 86. It is red, so it is not in the source: `bash e2e/out/s0/dense.sh 1 8000`, results in `e2e/out/s0/dense-*.txt`. Two attempts at the order that changed nothing are patches in `e2e/out/s0/left-out/`. Used up: random to 92000, lab to 252000. `Meeting::meet` now returns rows with offers; call `take_ids`, then `numbered`. **Not run:** `without.py` for the new rules, the workspace tests with `src-tauri`, `types:check`, the speed table.

| Skill | Opened (26 December) | What it changed |
| :--- | :--- | :--- |
| `tdd` | at the start, again 11:53 | Nine named tests in `db/tests/read_again.rs`, each red on the code before its repair |
| `principle-prove-it-works` | the same | "Suspect the observation method": the dense check gave old and new core the same numbers, because my times did not fit the ids and no id was tested |
| `principle-foundational-thinking` | the same | The offer as a type of its own, instead of one more exception in the check |

## Second round of fixes (r1a and r1b re-review): work log

The round stopped at 56c39ab, as the director asked. What is left is cut into steps in [core-steps.md](../briefs/core-steps.md). Of the sections below this one, "The findings of the two reviews", "The random histories" and "Speed" still describe a207243.

**Risk of losing pulls:** none is known. The lab lost no pull in 20,000 made-up histories that were new (230001 to 240000 on c11f41c, 240001 to 250000 on 56c39ab), at the upgrade or in a file of 0.8.1. Every history that had lost one before comes out whole on 56c39ab. One finding of the random histories is open; it changes the id of one row, and up to that point no pull was lost (see below).

| Step | Commit | State |
| :--- | :--- | :--- |
| 1. The upgrade: N1, N2, N15, N22, N8 | a45b59a | done, 369 tests pass, clippy clean. Lab histories 110001 to 116000: 5 lose a pull (both sources have holes at different places in one ten-pull); being closed with step 2 by comparing the order as well |
| 2a. How rows of one second are compared: N3, N4, N5, N6, N7, N9 to N14, N21 | 17eb01f and the one after it | done, 395 tests pass, clippy clean. Random histories 60001 to 66000: 3 failed (60765, 62424, 64612), fixed; 66001 to 67500: none; 70001 to 74000: 117, all with a UID that ends in 00 (a rule of the same day was too strict), fixed, 70001 to 71300 again: none. Lab 130001 to 135000: one lost a pull (133928), fixed; the few that keep a double are to be explained here with their numbers |
| 2b. N16 and N20: undo an import, a copy before a refresh or a catalog changes saved pulls, which copies stay | see `git log` ("Every import can be undone") | done, 401 tests pass, clippy clean |
| 2c. What a list of the game and a second prove: M6, M7, M8, M12, M18, and of step 3 M1, M10, M14 | fd088ed | done, 414 tests pass, clippy clean, random histories 75001 to 76000: none failed. All 16 rules taken out one by one: each noticed |
| 2d. The upgrade again: 13 of the 16 histories that lost a pull in lab 140001 to 150000 | 4779c94 | done, 416 tests pass, clippy clean, random histories 76001 to 77000: none failed |
| 2e. A row that may be a copy is kept, marked and counted in no number (the last 3 of the 16, and every case like them); the counters read each second the same way | fed3377 | done, 433 tests pass, clippy clean. Random histories 76001 to 76800, now with sources that lack pulls of a ten-pull: none failed. **Lab 140001 to 150000: no pull lost, at the upgrade or in a file** (before: 16) |
| 2f. The order in a ten-pull is only called certain when something proves it | 6edc1b8 | done, 447 tests pass, clippy clean. Random histories 77001 to 78000 (before the last fixes), 78001 to 80000: none failed after the fixes. Of 24 lab histories with a double or another order one after the other fixed: none left of the 19 looked at |
| 3a. The plan and "up to when": M4, M5 | dfd966e | done, 448 tests |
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

Paused by the owner on 26 December, 02:22. Last commit: 56c39ab, tree clean, nothing running, no rule left out of the source.

| Check | Result |
| :--- | :--- |
| `bash e2e/out/all.sh` (formatting, all library tests, Clippy, `git diff --check`), again after everything below | `test result: ok. 499 passed; 0 failed; 3 ignored`, GREEN |
| Lab against the real 0.8.1, 10,000 new numbers (240001 to 250000), finished | **No history lost a pull.** Two findings: 246412 and 246273, see the lab table |
| Random histories 88001 to 90000, new numbers, finished | **7 of 2,000 failed**, on an id and not on a lost pull: see "Open finding" |
| `python e2e/out/without.py`: each of 86 rules taken out | noticed 86, not noticed 0 |

**Open finding, not repaired:** a tool's file that lacks pulls, read a second time, gives one more row the rounded id of its pull (88181, 88540, 88700, 88709, 89167, 89369, 89807). In all seven only that id changes; the number of pulls, their names, times and order stay. I did not compare the marks. A history ends at its first finding, so what these seven would have shown after it is not checked. 88700 and 89167 fail on b50566a too, the other five only since c11f41c (`e2e/out/rand-88-kinds.txt`). The last three commits have no part in it.

**Not run on 56c39ab:** the workspace tests with `src-tauri`, `types:check`, the script tests, `npm run check`, the speed table. **Next step:** the finding above (step 3 of [core-steps.md](../briefs/core-steps.md)), then step 1.

### Was there a failing test first?

The director asked for this after the skill files had been read again. I ran the tests of every commit since 15:43 against the code before it (`e2e/out/audit.py`; the output of each is in `e2e/out/aud/`).

**Not always, and not for every test is there an output.** The table below shows that a test fails on the old code; it does not show that it was run before the new code was written.

- 45 results in the audit are red. Where a test file needs a type that the old code does not have, it cannot run there: 60 tests. For 57 of them there is another red output: a run at the time (`e2e/out/red-flag.txt`, `e2e/out/red/`), or their rule taken out (`without-all.txt`, `red/makeup-parts.txt`).
- **a8fcb53:** the code for the clocks was a minute older than its tests. The other two sentences had their tests first, but not run. All were run on the old code afterwards.
- **No red output exists for:** `the_date_of_an_answer_is_read_and_nothing_else`, `the_last_star_of_a_ten_pull_is_where_the_chances_put_it`, `an_average_player_gets_an_average_luck_whatever_the_history_begins_with`. The pause came before their rules were taken out.
- `a_pull_whose_place_nobody_knows_may_be_there_twice_when_two_names_turn_out_to_be_one` and `two_lists_of_ten_that_contradict_each_other_keep_every_pull` pass on the old code as well: they hold on to something that was right already. The second one fails with its rule taken out.
- **One rule no test notices:** that a hole somewhere behind the last star shortens its part to that star (`analysis/parts.rs`, `end_at_the_last_star`). It decides how much the part counts in the average beside another one. A test with a second part is missing.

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
| 240001 to 250000 | 56c39ab | **none** | 246412: one pull stood there twice in 0.8.1 and still does, and one more row keeps its mark. 246273: a ten-pull in another order. Both although every file was read again |

I played every number named here once more on 56c39ab, also 133928 and the 16 of the first row (`e2e/out/lab/named-56c39ab.txt`, `named2-56c39ab.txt`, `e2e/out/rand-named-56c39ab.txt`): no pull is lost in any. One kind is left: **153175, 175136, 203474 and 220954 have pulls 13 hours off.** In each a tool says "UTC+8" about an account in America and writes the times of the server. Its ids are numbers of its own, no pull is in common with the saved ones, and no limited 5★ came near the edge of its banner. Another tool that really writes UTC+8 makes the same file, byte for byte, so nothing in it can decide. The import reads it as it says, tells the person how many hours it may be off, and can be undone. The test: `what_nothing_shows_about_a_clock_is_said`.

| Random numbers | Result |
| :--- | :--- |
| 77001 to 82000 | 11 failed while the steps were built: 77070, 77228, 77375, 77572, 77995, 79369, 79765 (**lost a pull**), 79873, 80212, 80683, 80731. Each thousand was played again after the fix: none failed |
| 82001 to 84000 | 4 failed: 82315, 82569, 83252, 83899, fixed in b50566a |
| 84001 to 87000 | 4 failed: 84027, 85786, 86329, 86634, fixed in c11f41c |
| 87001 to 88000 | none |
| 88001 to 90000, on 56c39ab | **7 failed**, see "Open finding" above. 87001 to 88000 once more on 56c39ab: none |

### Output of steps 3a to 4h

What the audit printed, shortened (whole in `e2e/out/aud/` and `e2e/out/red/`). All of them pass on 56c39ab.

| Commit | Test | On the code before it |
| :--- | :--- | :--- |
| 4779c94 | `an_upgrade_keeps_a_pull_saved_from_paimon_and_from_the_game_once` | `left: ["1609833600000000001", "1609833600000000002"] right: ["1609833600000000001", "1609833600000000002", "46…` |
| 4779c94 | `a_new_item_with_two_names_pushes_no_known_one_out_of_a_ten_pull` | `[("7304874609111952500", "新しい英雄"), ("7304874609111952501", "Bloodtainted Greatsword"), ("1704394800000060416",…` |
| 4779c94 | `a_ten_pull_that_no_source_has_whole_keeps_every_row_that_can_be_a_pull_of_its_own` | `[Pull { id: "1704394800000063300", game: "hk4e", uid: "800000009", gacha_type: "301", gacha_id: "", item_id: "…` |
| 4779c94 | `two_sources_that_both_lack_pulls_can_lack_different_ones` | `left: (15, 0) right: (13, 2)` |
| 4779c94 | `a_file_of_an_older_version_keeps_two_rows_under_one_name` | `left: (2, 1) right: (3, 0)` |
| 6edc1b8 | `a_list_of_all_ten_pulls_shows_the_copy_an_older_version_had` | `left: ["Bloodtainted Greatsword", "Bloodtainted Greatsword", "Favonius Sword", "Favonius Sword", "Diluc", "Sli…` |
| 6edc1b8 | `the_numbers_of_a_tool_do_not_prove_an_order_after_an_upgrade` | `[("2", "Slingshot"), ("3", "Cool Steel"), ("4", "Raven Bow"), ("5", "Jean"), ("6", "Slingshot"), ("7", "Cool S…` |
| 6edc1b8 | `the_place_of_one_of_several_equal_pulls_is_not_known_after_an_upgrade` | `[("7304874609111952000", "Bloodtainted Greatsword"), ("7304874609111952001", "Favonius Codex"), ("730487460911…` |
| 6edc1b8 | `a_list_with_every_pull_is_the_best_guess_at_an_order_nobody_knows` | `left: ["Raven Bow", "Cool Steel", "Diona", "Cool Steel", "Slingshot", "Raven Bow", "Jean", "Magic Guide", "Rav…` |
| 6edc1b8 | `a_list_that_contradicts_and_adds_changes_nothing_the_second_time` | `left: (["7304874609111952500", "7304874609111952501", "7304874609111952502", "7304874609111952503", "730487460…` |
| 6edc1b8 | `a_rounded_id_that_ends_like_the_uid_does_not_make_two_pulls_one` | `left: [false] right: [false, true]` |
| 6edc1b8 | `a_pull_that_comes_with_the_whole_list_is_not_taken_for_the_marked_one` | `left: (["Raven Bow", "Raven Bow", "Cool Steel", "Slingshot", "Magic Guide", "Raven Bow", "Cool Steel", "Diona"…` |
| 6edc1b8 | `a_rounded_id_does_not_decide_which_of_two_pulls_is_there_twice` | `[("Slingshot", false), ("Cool Steel", false), ("Bloodtainted Greatsword", false), ("Cool Steel", false), ("Rav…` |
| 6edc1b8 | `a_whole_ten_pull_with_two_new_items_leaves_nothing_open` | `left: (14, 4) right: (10, 0)` |
| 6edc1b8 | `of_equal_pulls_the_ids_of_the_game_show_which_is_which` | `left: ["Raven Bow", "Cool Steel", "Cool Steel", "Slingshot", "Jean", "Magic Guide", "Diona", "Debate Club", "S…` |
| 6edc1b8 | `the_place_of_a_pull_in_a_list_that_contradicts_the_saved_one_is_not_known` | `["Raven Bow", "Cool Steel", "Slingshot", "Magic Guide", "Bloodtainted Greatsword", "Harbinger of Dawn", "Ferro…` |
| 6edc1b8 | `two_pulls_in_places_that_are_known_stay_two_when_their_names_turn_out_to_be_one` | `left: (11, 1) right: (11, 0)` |
| 50c56ea | `two_files_that_count_their_pulls_do_not_mix_up_a_ten_pull` | `[("7304874609111952500", "Raven Bow"), ("7304874609111952501", "Jean"), ("1704394800000060568", "Slingshot"), …` |
| 89b2f7d | `a_rounded_id_beside_the_one_it_can_be_made_of_is_no_pull_of_its_own` | `left: (2, 0) right: (1, 0)` |
| 89b2f7d | `two_ids_of_our_own_that_are_the_same_place_in_two_lists_do_not_say_which_of_equal_pulls_it_is` | `assertion failed: pulls[..10].iter().all(\|pull\| !pull.is_in_place)` |
| ea5c5e3 | `an_id_goes_to_a_pull_only_when_it_is_certain_which_one_it_is` | `it can have been the later sword left: ["1704394800000061700", "7304874609111952002"] right: ["730487460911195…` |
| 65e0053 | `a_new_item_with_two_names_hides_no_pull_that_another_place_shows` | `[("1704394800000060928", "Slingshot"), ("7304874609111952501", "新英雄"), ("7304874609111952502", "新英雄"), ("17043…` |
| 84091ff | `two_rows_that_no_file_can_have_had_both_are_one_pull_for_certain_and_one_perhaps` | `0 left: (2, 0) right: (2, 1)` |
| 34fee7c | `a_paimon_file_has_no_pull_that_may_be_there_twice` | `left: (2, 0) right: (1, 1)` |
| 34fee7c | `a_paimon_file_has_the_times_of_the_server` | `left: String("2024-01-05 03:04:05") right: "2024-01-04 14:04:05"` |
| 34fee7c | `a_pull_from_a_day_that_has_not_come_is_left_out_and_that_is_said` | `left: (4, 0) right: (2, 2)` |
| eb0acb3 | `a_bow_that_came_last_is_no_proof_of_a_pull_nobody_else_has` | `["Cool Steel", "Raven Bow", "Cool Steel", "Slingshot", "新しい英雄", "Raven Bow", "Amber", "Diluc", "Favonius Codex…` |
| eb0acb3 | `a_list_that_goes_on_around_a_pull_shows_that_it_was_made_alone` | `left: 1 right: 0` |
| d3e01e7 | `a_bow_that_came_last_is_no_proof_of_a_pull_nobody_else_has` | `["Cool Steel", "Raven Bow", "Cool Steel", "Slingshot", "Brand New Hero", "新しい英雄", "Raven Bow", "Amber", "Diluc…` |
| d3e01e7 | `rows_whose_rounded_ids_fell_together_take_their_places_from_a_list_that_has_all` | `0 left: 0 right: 1` |
| d3e01e7 | `the_only_pull_without_an_id_of_the_game_can_be_a_copy_when_a_tool_gave_that_id` | `[("1704394800000071068", "Slingshot"), ("1704394800000071268", "Raven Bow"), ("1704394800000071468", "Favonius…` |
| d3e01e7 | `an_unknown_name_is_no_other_one_against_the_order_of_the_ids` | `left: 1 right: 0` |
| 8610c8d | `two_names_of_a_new_item_are_one_pull_when_only_one_source_says_how_rare_it_is` | `left: 1 right: 0` |
| 8610c8d | `a_pull_without_a_rarity_is_saved_and_counts_once_somebody_knows_it` | `left: (1, 1) right: (2, 0)` |
| 8610c8d | `v4_import_fills_name_kind_and_rank_from_the_item_id` | `left: (1, 2, 1) right: (1, 3, 0)` |
| b50566a | `a_list_that_goes_on_around_a_pull_shows_that_it_was_made_alone` | `left: 1 right: 0` |
| b50566a | `a_rounded_id_that_several_pulls_have_stays_with_the_one_it_was_given_to` | `left: [("7304874609111952500", "Bloodtainted Greatsword"), ("1704394800000064256", "Raven Bow"), ("73048746091…` |
| c11f41c | `a_rounded_id_goes_to_no_other_of_equal_pulls_when_the_file_is_read_again` | `file 1 left: [("1704394800000076032", "Slingshot"), ("7304874609111952501", "Diona"), ("1704394800000076288", …` |
| c11f41c | `a_rounded_id_that_one_pull_has_is_not_given_to_its_neighbour` | `file 2 left: [("1704394800000080896", "Raven Bow"), ("7304874609111952001", "Cool Steel"), ("17043948000000811…` |
| c11f41c | `five_pulls_listed_twice_add_nothing_to_the_ten_they_are_of` | `left: (4, 0) right: (0, 0)` |
| c11f41c | `ten_rows_that_can_be_five_pulls_twice_prove_nothing` | `left: 0 right: 10` |
| c11f41c | `ten_pulls_that_one_list_had_stay_ten_when_two_names_turn_out_to_be_one_item` | `left: (11, 2, 1) right: (11, 2, 0)` |
| c11f41c | `a_file_cannot_add_a_copy_the_games_complete_list_does_not_have` | `["1 pull of UID 800000009 left out: the game's own history of the same moment is complete and does not have th…` |
| 00cadea | `an_upgrade_sees_from_a_banner_on_which_clock_an_account_is` | `left: 8 right: -5` |
| 56c39ab | `a_new_item_shows_the_clock_by_its_second_whatever_a_source_calls_it` | `left: Some(8) right: Some(-5)` |
| a8fcb53 | `a_five_star_shows_on_which_clock_its_banner_was_open` | `servers left: (Some(8), ["2024-01-09 19:00:00"]) right: (Some(-5), ["2024-01-09 19:00:00"])` |
| a8fcb53 | `a_five_star_every_wish_can_give_shows_no_clock` | `index out of bounds: the len is 0 but the index is 0` |
| a8fcb53 | `a_banner_that_was_open_on_the_saved_clock_too_leaves_that_one` | `left: (Some(-5), ["2024-01-31 03:00:00"]) right: (Some(8), ["2024-01-31 03:00:00"])` |
| a8fcb53 | `a_five_star_shows_the_clock_of_every_pull_on_its_banner` | `same left: Some(8) right: Some(-5)` |
| a8fcb53 | `what_nothing_shows_about_a_clock_is_said` | `[]` |
| a8fcb53 | `a_later_file_with_a_five_star_puts_a_wrong_clock_right` | `left: (Some(8), ["2024-01-05 03:04:05", "2024-01-09 19:00:00"]) right: (Some(-5), ["2024-01-05 03:04:05", "202…` |
| a8fcb53 | `pulls_that_may_be_of_a_rerun_channel_are_said` | `[]` |
| a8fcb53 | `a_file_without_a_five_star_in_ninety_pulls_lacks_some_and_that_is_said` | `[]` |

The simulation for M9 (players by the published chances, whose history begins anywhere): 50 pulls 62.9 (shown to 1,382 of 2,000), 100 pulls 62.2, 200 pulls 62.6, 400 pulls 62.6, 1,000 pulls 62.5; published 62.5. The record: 50.0% of 17,462 tosses at 200 pulls, 50.5% of 40,078 at 1,000; published 50%.

### Output of steps 2c to 2f

Failing first, then passing (`cargo test --locked -p wishtory-core --lib`, the lines as they were printed; the last column is the run after the fix):

| Test | Without the rule | With it |
| :--- | :--- | :--- |
| a new item with two names pushes no known one out of a ten-pull (upgrade) | `left: 2 right: 3` | ok |
| a ten-pull that no source has whole keeps every row that can be a pull of its own | `left: (5, 2) right: (9, 3)` | ok |
| a new item with two names hides no pull that another place shows | `left: 1 right: 2` | ok |
| a new item with two names can hide that a pull is missing | `left: (1, 3) right: (2, 4)` | ok |
| two names with a number nobody can check are one pull once the catalog knows both | `left: 9 right: 10` | ok |
| `a_pull_that_may_be_there_twice_is_shown_and_not_counted` | `left: (5, 3) right: (4, 2)` | ok |
| `a_ten_pull_with_a_hole_says_that_pulls_are_missing` | `left: (5, false, false) right: (1, true, true)` | ok |
| `a_ten_pull_with_a_hole_at_the_very_beginning_is_no_empty_counter` | `left: (5, false) right: (1, false)` | ok |
| `of_a_second_with_more_rows_than_pulls_ten_count` | `left: (2, true, true) right: (11, false, false)` | ok |
| `a_ten_pull_in_an_unknown_order_says_only_what_holds_for_every_order` | `left: (8, false) right: (5, false)` | ok |
| `a_ten_pull_that_two_sources_complete_has_no_order_until_one_has_it_whole` | `assertion failed: !is_in_place(&db)` | ok |
| `the_place_of_a_pull_between_equal_ones_is_not_known` | `assertion failed: pulls[..10].iter().all(\|pull\| !pull.is_in_place)` | ok |
| `a_new_item_is_found_in_its_place_when_the_pull_before_it_is_missing` | `left: 1 right: 0` | ok |
| `a_name_nobody_knows_makes_no_other_pull_a_copy` (a fault of my own fix, found by the test before it was committed) | `without 0: Brand New Sword 0 of 1` | ok |
| `two_names_that_can_be_one_item_give_up_no_pull` | `left: 8 right: 9` | ok |
| `two_pulls_in_places_that_are_known_stay_two_when_their_names_turn_out_to_be_one` | `left: (11, 1) right: (11, 0)` | ok |
| `a_whole_ten_pull_with_two_new_items_leaves_nothing_open` | `left: (14, 4) right: (10, 0)` | ok |
| `a_pull_that_comes_with_the_whole_list_is_not_taken_for_the_marked_one` | the last two pulls the other way round | ok |
| `the_place_of_one_of_several_equal_pulls_is_not_known_after_an_upgrade`, `the_numbers_of_a_tool_do_not_prove_an_order_after_an_upgrade` | ids that say "certain" for a wrong order | ok |
| `a_list_with_every_pull_is_the_best_guess_at_an_order_nobody_knows` | the order the two halves were put together in | ok |
| `a_list_of_all_ten_pulls_shows_the_copy_an_older_version_had` | the sword twice, a bow missing | ok |
| `a_rounded_id_that_ends_like_the_uid_does_not_make_two_pulls_one` (**lost a pull**; random history 79765) | `left: [false] right: [false, true]` | ok |
| `a_rounded_id_does_not_decide_which_of_two_pulls_is_there_twice` | `left: [1, 2] right: [1, 1]` | ok |
| `a_list_that_contradicts_and_adds_changes_nothing_the_second_time` | another order after the second time | ok |

```
test result: ok. 447 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 15.77s
1000 histories, the counters compared 6646 times and not 9637 times
```

**Open now:** ten steps in [core-steps.md](../briefs/core-steps.md): M11, M13, M15 to M17, M19, the end of Star Rail banners in America, Light Cone losses before 4.7, everything of "Raised to the best version", the additions to the random histories, the proofs for the older fixes with each rule taken out, `contract.md`. Of the brief are done: N1 to N22 (N9 has no test of its own yet, step 3), the changed tests, A11, the three sentences, M1 to M10, M12, M14, M18.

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

## For the owner: where this departs from the design

1. **The upgrade gives up a row only when something proves that it is a copy.** The design said it never deletes pulls. Versions up to 0.8.1 compared translated names, so a Paimon.moe file plus a game in another language saved every pull twice. What proves a copy: the two rows differ in what the old version compared (time, wish, rarity, name), so two sources had them, and the ten-pull has no room for both.
   - What may be a copy but is not proven to be one stays, with a mark in the history and in no number. A refresh or a file with the whole ten-pull settles it.
   - A pull that 0.8.1 had left out because its id was taken comes back when another row still says what it was.
   - The person is told once how many of each (`get_upgrade_notice`), in the same step.
   - The copy made before an upgrade is never pushed out by newer ones. **Restoring it gives nothing different**, because it is upgraded again, so the notice must not offer "undo". It is every row in the old format, which 0.8.1 can open.
2. **A first featured 5★ with an unknown state shows no result**, where the plan could be read as a win. A history that starts in
   the middle cannot tell a won 50/50 from a guaranteed one.
3. **The average is an outlook** as long as no run is saved from start to end: what the open run will take by the published chances. The interface has to say so (`avg_five_runs` is 0).
4. **Star Rail's Departure Warp is not listed until it was used**, although the game still has it. It is for new players only, and
   nothing in the saved data tells who is one.
5. **The app says "not known" more often than the design expected.** Where pulls may be missing (a wish the server did not answer
   for, a record nobody could read, a year without a refresh, two files with time between them), the counter starts again, shows
   "at least", and no guarantee is claimed. Before, it said things like "0, not guaranteed", which could be false.
6. **An item nobody knows yet can be there twice for a while.** When two sources call a brand-new item by different names, nothing
   can tell that they mean the same pull. Both rows are kept, because dropping one could lose a real pull. They become one as soon
   as a file or the catalog shows that the names belong together.
7. **The times in a file are not simply believed.** An id of the game begins with the hour the pull was made in. When a file says one
   time zone and its ids or the saved pulls show another, the app goes by what they show and tells the person so.
8. **Ids another tool made up may be replaced by ids of Wishtory.** Ids sort the pulls inside one second, and those of two tools do not
   go together. Ids of the game are never replaced.

## Could a pull still be lost, doubled or misplaced?

The random histories (below) found real faults, and every one is fixed and has a test of its own. The first two **lost pulls**:

| What went wrong | Test |
| :--- | :--- |
| Two of the same weapon in one ten-pull, from a tool that rounds ids, were taken for one pull listed twice | `two_of_one_weapon_under_one_rounded_id_are_two_pulls` |
| Two of a new item in one second, known to three sources under different names, became one when the catalog learned it | `a_ten_pull_keeps_two_of_a_new_item_in_their_places_whatever_every_source_calls_it`, `two_pulls_two_sources_have_one_of_each_stay_two_when_a_file_has_both` |
| A new item stayed doubled: three names, our own file exported before the catalog knew it, a refresh in another language, a file that knows both names, an id of the game that happens to end in zeros | `a_file_with_two_names_for_one_saved_pull_adds_nothing`, `a_pull_our_own_file_has_under_two_names_is_saved_once`, `a_refresh_that_names_an_item_in_another_language_finds_the_copy_a_file_has`, `a_file_that_knows_both_names_of_an_item_shows_that_two_rows_are_one_pull`, `an_id_of_the_game_that_happens_to_look_rounded_is_still_the_games` |
| A file without a time zone, or with a wrong one, was saved some hours off or a second time | `the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states`, `a_file_read_before_the_game_named_its_clock_is_moved_to_it` |
| The order inside a ten-pull was wrong: ids that count down, newest first, two tools with their own numbers | `ids_that_fall_while_time_goes_on_do_not_turn_a_ten_pull_around`, `two_wishes_of_one_pool_show_together_that_a_file_has_the_newest_pulls_first`, `a_ten_pull_two_tools_have_numbered_keeps_its_order` |
| "0, not guaranteed" was said for a wish that was not read, and across missing time | the six tests in `db/tests/gaps.rs` |
| After two rows became one, the page still showed the old numbers | `an_account_that_loses_a_second_copy_to_a_new_name_is_worked_out_again` |

Reading the write paths with "what if this runs twice, or stops halfway" found two more:

- **A restore was two steps.** An error in the second one told the person it had failed, although the history had been replaced. The
  copy is now finished first and put in place in one step: `a_copy_is_brought_back_whole_in_one_step`.
- **A restore during a catalog update** used the old catalog. It now takes it when it begins to write, like every other write:
  `a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards`.

**What nothing can tell:**

- A file, and a history from an older version, is taken to have everything between its oldest and its newest pull, except where 180 days pass in silence or more pulls came without a star than the games allow. Then the import says that some are missing.
- A file with a wrong time zone, no ids of the game, nothing in common with the saved pulls and no limited 5★ near the edge of its banner is saved with the times it states. The import says so and can be undone.
- Ids another tool made up to look like the game's cannot be told from real ones.
- A file with the newest pulls first, in which every wish was made in a single second, does not show its order.
- The second half of the Beginners' Wish looks like the first. A history that begins there is taken for one that begins with the account.
- When a refresh cannot read one wish, the numbers of that wish stay as they were at its last look. The summary names the wish.
- Zenless rerun channels are not in the files of other tools; the pulls then count for the ordinary channel, and the import says how many may be concerned.
- Five pulls that are left of a ten-pull and stand twice in a file with one or two seconds look like a whole ten-pull. They count until a list or a file with ids comes.
- One pull that is left of ten looks like a single one. An unfinished list of the game that ends inside a ten-pull lacks its beginning.
- Two whole lists of one ten-pull that contradict each other keep all rows, marked.
- Numbers of a tool that 0.8.1 saved do not prove the order inside a ten-pull. It stays open until the file is read again or a refresh has it.
- In Genshin two rounded forms of one single pull cannot be told from two real ids.
- Files of versions before 0.0.4 keep doubles under one name.

## State

| Check, on a207243, Windows 11 (56c39ab: see "The checks on 56c39ab") | Result |
| :--- | :--- |
| `cargo fmt --all --check` | pass |
| `CARGO_BUILD_WARNINGS=deny cargo clippy --locked --workspace --all-targets --all-features` | pass |
| `cargo test --locked --workspace` | 358 passed, 0 failed, 3 ignored, 42 s |
| Random histories 1 to 14000, optimized build | 0 failed (1 to 4000 on 793d5ec in 412 s, 4001 to 14000 on 88a64fc in 1103 s; after that only test code changed) |
| `npm run types:check` | pass |
| Python script tests; `bump_version.py --check` | 58 OK; pass |
| `npm run catalog:test` | 78 pass |
| `npm run check` (with the old interface) | 0 errors, 0 warnings |

The three ignored tests are the one that writes the contract file, an older timing check, and the new one for the table under Speed.

**`src/lib/backend/types.gen.ts` changed** in the second round: see "New for the interface so far". `contract.md` does not have it yet (step 10).

**Fewer tests on Windows than on Linux: none was lost.** At a9e1374 the source has 346 tests, three more than at aa096a7 (341 passed and
2 ignored on Linux). Windows runs 324 of them (322 and 2 ignored). The other 22 exist only on Unix: 14 in `wine.rs`, 5 in
`discover.rs`, 2 in `settings.rs`, 1 in `ops/files.rs`.

**Not tested:** the running app, any real game server, a real person's database or export, Linux and macOS in this round, a full disk
and a power cut during a restore (the earlier review tried both for upgrades), opening the folder in a real file manager.

## The findings of the two reviews

**Seen failing**: I broke the rule in the code, ran the named test, saw it fail, and put the rule back. The tool for it is
`e2e/out/undo.py` in the worktree (ignored by Git); it holds each change that was tried. All were run on this PC on 24 December.

Storage, import and export (`r1a-review.md`):

| # | Closed by | Test | Seen failing |
| :--- | :--- | :--- | :--- |
| A1 | A file of an older version gives up its second copies before anything is saved | `a_file_of_an_older_version_that_has_every_pull_twice_adds_each_once` (now also with the second character banner, where only this rule helps) | yes |
| A2 | A damaged history is said to be damaged, and a copy can take its place | `a_damaged_history_is_replaced_by_a_safety_copy_and_kept_beside_them`, `the_advice_for_a_file_that_does_not_open_names_a_copy_that_does` | first one |
| A3 | Rows of Paimon.moe have no ids any more; they are matched by what was pulled | `a_paimon_file_read_again_brings_back_the_item_an_older_version_left_out` | no: there is no single line left to undo |
| A4 | A download is not saved when its history was cleared, deleted or replaced meanwhile | `a_download_is_not_saved_when_its_history_was_taken_away_meanwhile` | yes |
| A5 | Rows that share an id are compared, and get ids of their own | `rows_that_share_an_id_or_have_none_are_all_saved_and_only_once` | yes |
| A6 | The catalog corrects a guessed rarity, never one the game gave | `a_rarity_only_a_file_said_is_corrected_and_the_one_the_game_said_stays` | yes, in both directions |
| A7 | Two names that turn out to be one item leave one pull | `a_pull_saved_under_two_names_is_kept_once_when_the_catalog_learns_that_they_are_one_item` | yes |
| A8 | An item number of 0 is none | `an_item_number_of_zero_is_none_and_the_name_counts` | yes |
| A9 | The clock comes from the ids and the saved pulls, then from what the file states | `the_times_of_a_file_are_on_the_clock_its_pulls_show_else_on_the_one_it_states` | yes, each of its four parts |
| A10 | Where the game's list is complete, a file adds nothing, and the summary counts what a refresh removed | `a_file_cannot_add_a_copy_the_games_complete_list_does_not_have` | yes |
| A11 | Odd values in an old row are read as far as they make sense | `one_odd_row_does_not_keep_the_history_from_opening` | not tried |
| A12 | What a run that was cut short left behind is removed first | `what_a_run_that_was_cut_short_left_behind_is_in_nobodys_way` | yes |
| A13 | Old Paimon.moe ids are sorted by the number at their end | `an_upgrade_keeps_the_order_of_rows_with_ids_that_are_no_numbers` | yes |
| A14 | Times from 2020 to tomorrow, ids of at most 19 digits | `a_time_that_cannot_be_right_is_left_out_and_an_id_that_cannot_is_replaced` | yes, both halves |
| A15 | Our own file is the same history again, unknown items and their language included | `our_own_file_is_the_same_history_again` | not tried |
| A16 | An upgrade uses the copy it already made | `an_upgrade_that_was_cut_short_does_not_fill_the_disk_with_copies` | yes |
| A17, B19 | What was read during a restore counts as the old history | `a_history_read_while_a_copy_is_brought_back_is_not_taken_for_the_new_one` | yes |
| A18 | Rows without an id are saved, with an id of Wishtory | `rows_that_share_an_id_or_have_none_are_all_saved_and_only_once` | with A5 |
| A19 | The export returns how many pulls it left out | `an_item_paimon_moe_cannot_name_does_not_stop_the_export` | yes |
| A20 | The three rules nobody tested have tests | `a_damaged_copy_is_refused_and_nothing_changes`, `an_upgrade_takes_the_rarity_of_a_known_item_from_the_catalog`, `an_item_the_catalog_learned_between_two_starts_is_identified_at_the_next` (new) | first and third |

Numbers, download and contract (`r1b-review.md`):

| # | Closed by | Test | Seen failing |
| :--- | :--- | :--- | :--- |
| B1 | A plan across missing pulls begins at 0 and says so | `a_plan_promises_nothing_when_pulls_are_missing` | yes |
| B2 | A plan for a Genshin weapon is about the one on the path | `a_plan_for_a_genshin_weapon_is_about_the_one_on_the_path` | yes |
| B3 | The times that are complete are saved, and a counter stops at every gap between them | `a_counter_does_not_run_across_the_time_between_two_sources`, `two_refreshes_further_apart_than_the_server_remembers_leave_a_gap`, `a_gap_counts_when_the_game_has_nothing_after_it` (new) and three more in `db/tests/gaps.rs` | yes |
| B4 | see A4 | | |
| B5 | Banner times leave the core in UTC, right for the server | `a_banner_opens_at_the_moment_it_opens_on_the_accounts_server` | not tried |
| B6 | A 5★ that cannot be placed leaves result and guarantee open | `a_five_star_that_cannot_be_placed_leaves_the_guarantee_open`, `a_five_star_that_fits_neither_its_banner_nor_the_loss_pool_is_left_open` | first one |
| B7 | Luck is measured only where the counter is known | `luck_is_measured_where_the_counter_is_known`, `an_average_player_gets_an_average_luck_whatever_the_history_begins_with` | not tried |
| B8 | **In `wt/io`** (b7e63ae). Closed when that is merged | there | |
| B9, B26 | The server's words are shown at most 200 letters long, and not at all when they hold the key in any spelling | `the_servers_words_are_shown_without_the_key_and_not_at_any_length`, `an_error_that_repeats_the_key_is_shown_without_it` (new: no test noticed when the rule was not used) | yes |
| B10 | Each of the four rules has a test | `a_plan_promises_nothing_when_pulls_are_missing`, `a_download_can_be_stopped_while_it_runs`, `newer_game_data_is_used_at_once`, `a_star_rail_version_opens_everywhere_at_the_same_moment` | yes, all four |
| B11 | The other wishes are read when one fails | `a_wish_that_fails_does_not_keep_the_others_out` | yes |
| B12, B13 | `at_least`, and a guarantee that can be null | `a_plan_promises_nothing_when_pulls_are_missing` | with B10 |
| B14 | A second refresh is refused while one runs | `a_second_refresh_is_refused_while_one_runs` | not tried |
| B15 | A cancel that arrives just before its refresh counts | `a_cancel_that_overtakes_its_refresh_stops_it` | yes |
| B16 | "Not guaranteed" for an empty wish only when the history is complete from the first day | `a_pool_without_pulls_is_known_to_be_empty_only_when_the_history_is_complete`, `a_wish_without_a_pull_is_only_empty_while_no_time_is_missing` | second one |
| B17 | Beginner pulls prove a complete start only as the oldest ones | `beginner_pulls_prove_a_complete_start_only_as_the_oldest_ones` | not tried |
| B18 | The text says what is computed: fewer 5★, and half of those with as many | read | |
| B20 | Every write takes the catalog after it has its turn | `a_pull_that_comes_in_while_the_catalog_changes_is_known_afterwards` | yes, for refresh, import and restore |
| B21 | One copy at most for the Departure Warp | `the_departure_warp_is_planned_for_its_one_certain_five_star` | not tried |
| B22 | Left as it is and named in `contract.md` | | |
| B23 | **Three of five.** aa096a7 took the end of 4.3 Phase II, 4.4 Main Warp and 4.4 Phase II from the official notices. 4.2 Phase II and 4.5 Phase II still end at 03:59:59. That is before the next version opens either way, so no pull is judged wrongly; only the shown end is some hours off. Needs the official notices | | |
| B24 | `Shell::new` is no command | `scripts/test_release_notes.py` | not tried |
| B25 | A wish the game does not have gets its own words | read | |
| B27 | The wrong comment is gone | read | |
| O1 | Copies made before a restore do not count among the five, nothing is copied while the history is one of the copies, and a copy that holds more than every newer one stays | `bringing_a_copy_back_pushes_no_other_out`, `a_copy_made_before_a_restore_pushes_out_none_made_before_a_deletion` (new), `a_copy_stays_while_it_holds_more_than_every_newer_one` | yes, each of the three rules |

One order has no test: `use_catalog` puts the new catalog in place before it lets the next write go on. When I turned the two
around, the test for B20 still passed, because the time between them is a few microseconds.

The findings of the first review (D1 to D22, P2, P4, P5, P7) stay closed; their tests still exist under the same names and pass.

## The random histories

`db/tests/random.rs` plays made-up accounts of all three games through every source in random order: a history of an older version
(schemas 0 to 5), Paimon.moe files, files of other tools (seven kinds of ids, any language, with or without item numbers, newest or
oldest first, a stated, a missing and a wrong time zone, every row twice), refreshes with wishes that fail and records that cannot
be read, our own exports, a cleared history, deleted accounts, safety copies brought back, restarts, and a catalog that learns the new
items late.

After every step:

1. Every pull a source has given and nobody removed is there exactly once. Only an item nobody knows yet may be there once for each
   of its names.
2. There is no row that no source has given.
3. A pull keeps its time, wish, item and rarity, and an id the game gave it is never replaced.
4. The pulls of one second are in the order they were made in.
5. No stretch of time is called complete in which a pull is missing.
6. What the app says for certain about a counter, a result or a guarantee is what really happened.
7. The same file once more changes nothing, and nothing touches another account.

At the end, after one complete file and one refresh, no source has anything to add, and our own file is the same history on another PC.

- The ordinary test run plays numbers 1 to 16. A number always gives the same history.
- More of them: `WISHTORY_FIRST_HISTORY=4001 WISHTORY_HISTORIES=10000 cargo test --locked -p wishtory-core --lib whatever_the_order -- --nocapture`.
  With `CARGO_PROFILE_DEV_OPT_LEVEL=2` it is several times faster.
- A failing history is made smaller by itself and printed with every step and pull.

**Result:** numbers 1 to 14000, none failed. Before the last fixes, 9 of the first 4000 did.

Rule 6 is only checked where the test can work out the truth. That was the case 92,074 times, and 134,774 times it was not, because an
item was still unknown or the counter had no known beginning.

## Speed

A Genshin account with 50,000 pulls in a release build, on this PC (Ryzen 7 5700X, Windows 11). The test makes seven runs and prints the middle
one with the fastest and the slowest. I ran it twice and the middle values agreed within 10%; this is the second time. Right before,
the processor was 0 to 2% busy. A browser and the programs of the other builder were open. Nothing was compiling when I looked before and after.

`cargo test --release --locked -p wishtory-core --lib -- --ignored --nocapture how_long`

| Step | Middle | Fastest to slowest |
| :--- | :--- | :--- |
| `get_pity`, first call after a change | 30.2 ms | 29.6 to 48.2 |
| `get_pity`, later calls | 0.1 ms | 0.1 to 0.2 |
| `get_history`, first call after opening | 35.0 ms | 33.4 to 50.6 |
| `get_history`, later calls | 8.6 ms | 7.0 to 14.2 |
| `get_history`, turning it into JSON (3.0 MB) | 5.3 ms | 5.1 to 7.4 |
| `get_insights` | 1.0 ms | 0.9 to 1.8 |
| Merge 20 new pulls, the first time and later | 0.7 and 0.2 ms | 0.7 to 1.0 and 0.2 to 0.3 |
| Merge 20 known pulls | 0.1 ms | 0.1 to 0.2 |
| Save all 50,000 | 213.9 ms | 208.3 to 324.6 |
| Save all 50,000 again | 184.5 ms | 178.7 to 283.7 |
| Import a UIGF file of 50,000 into an empty app | 706.1 ms | 651.9 to 1038.5 |
| Import it where everything is saved | 505.2 ms | 478.2 to 643.7 |
| Export UIGF | 258.3 ms | 247.5 to 294.4 |
| What a catalog release would change | 49.4 ms | 48.5 to 69.4 |
| Upgrade of an old file of 50,000 pulls, once | 495.2 ms | 480.0 to 767.6 |

The earlier table came from another machine that was shared with other builds, so the two do not say what got faster or slower. The large
imports take longest. I did not profile what holds them up.

## Skills

Opened as files, whole, and again after every summary of the conversation. The other ten of the list are for TypeScript, screens and motion, which this task does not have.

| Skill | Opened last | What it changed in the work |
| :--- | :--- | :--- |
| `tdd` | 25 December, 23:59 (before: 23:34, 22:49, 15:43) | The audit above, because the skill asks for the evidence and not only the outcome. The last two commits kept its order: test, red, code. **a8fcb53 did not:** the code for the clocks was a minute older than its tests, and those for the two other sentences were written first but not run. I ran all of them on the old code afterwards; eight failed for the right reason, one had to be shown with its rule taken out. "Do not weaken existing assertions" kept the two tests of the checkpoint as they were |
| `principle-prove-it-works` | 25 December, 23:59 (before: 23:34, 22:49, 15:43) | "Script the check": `all.sh` stands before every commit since A11 was first committed with a failing test (put right in the same commit, 8610c8d); `without.py` takes each rule out; `audit.py` runs new tests on old code. "Suspect the observation method first" found that `without.py` had counted a test that failed anyway, and that 210946 was a fault of the lab |
| `principle-foundational-thinking` | 25 December, 23:59 (before: 23:34, 22:49, 15:43) | The shape first: `Agreement` is an ordered type, so that no sign can be added to another; `is_proven` is a column and no guess made anew; the banners are passed to the import and not kept as state in `Db`, which several readers share |

## For the merge of `wt/io`

- `fetch.rs` and `ops/refresh.rs` changed on both sides. From here: `Fetched.gaps`, `skipped`, `newest_is_unknown` in `fetch_channel`,
  and `gaps` in the `Download` that `ops/refresh.rs` builds. Without them a counter runs across a record nobody could read.
- An error text of the server goes through `link.quote()`. `is_quoted_in` is gone. `an_error_that_repeats_the_key_is_shown_without_it`
  fails when the call is lost.
- `restore_safety_copy` does everything in `safety::restore` now. `safety::note_restored` is private.
- The export returns `ExportSummary { pulls, left_out }`.
- `ops::import_file` takes the banner store as well (`ops/files.rs`); `app/mod.rs` 503 in `wt/io` calls it without. `ops::import_text` kept its signature for `cloud`.
- New commands in `src-tauri`: `get_last_import`, `undo_import`.
- The end of the app writes the log of the database back (N17). `main.rs` here ends with `.build(context)` and `.run(|app, event| if matches!(event, tauri::RunEvent::Exit) { app.state::<commands::Shell>().close(); })`. In `wt/io` it is `.run(context)`, with a `Shell` that opens the app later: the same hook has to go there, or `wishtory.db` alone can be empty.
- Redirects are not followed by the client that has the key: the test for it is in `wt/io` (`net/mod.rs`) and has to stay.
- Its waiting tests are in `docs/handoff/pending/` (a cloud backup of 0.8.1 that holds pulls twice). They were not run here.

## For the interface

`contract.md` holds, and nothing in the contract changed. One text is new, among the warnings of an import: "The file says its times
are in UTC+8, but the pulls of UID … show that they are in UTC-5. They were read that way."

## How it works inside

- **Items.** An item is its number, found from any name, language or Paimon.moe key (`identity.rs`).
- **Ids.** `pull_id.rs` tells the ids of the game, ids that a tool rounded, ids that a tool made up, and those of Wishtory apart. A pull of a file is found
  by an id of the game, else by what came out of the same wish in the same second (`db/merge_file.rs`).
- **Gaps.** `db/coverage.rs` saves for which times each wish is complete. `analysis.rs` starts a counter again at every gap.
- **Removal during a refresh.** A refresh holds a ticket. When its history was taken away meanwhile, it ends as cancelled and saves
  nothing.
- **Database, schema 6.** One row per account, item and pull, whether a pull came from the game, and the complete times.

## Existing tests changed on purpose

- `an_item_paimon_moe_cannot_name_does_not_stop_the_export` also asks for the number of pulls left out.
- `a_file_of_an_older_version_that_has_every_pull_twice_adds_each_once` has one more pair of rows.
- The test for a catalog that changes while pulls come in has a new name and covers a restore too.
- The random histories were written again, with more sources and more rules.

## Open

- Collaboration odds rest on two community sites, and the dates of six Star Rail characters on the wiki.
- If the number and the name of an item in a file disagree, the number counts.
- Copies made before upgrades are never removed by the app. That is one per change of the tables, 21 MB each at 50,000 pulls.
- A data folder that an earlier commit of this branch wrote may lack tables. Delete such test folders. No release wrote one.
- On Windows the tests of `cloud` and `ops/releases` leave their folders behind (`wishtory-cloud-…`, `wishtory-release-…` in the
  user's Temp folder), because the database in them is still open. The tests of the core did the same and clean up now. About 370 MB of
  older `wishtory-uigf-…` folders are still there. I did not delete them, because another builder may have made some.
