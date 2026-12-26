# Data core, second review, part A: saving, importing, exporting

Code: `D:/wishtory-wt/review-core` at a207243. Paths are relative to `crates/wishtory-core/src/`. The two verdicts are at the end.

My experiments are in `D:/wishtory-wt/review-core/e2e/out/` (ignored by Git). `lab/` links the real 0.8.1 (5ea08fa) next to the version under review; run `lab/target/debug/lab.exe <name>` from there. Its name is given with each finding.
**In short:** all 21 old findings are addressed as they were written. 22 new ones: 2 critical (N1, N2), 8 important (N3, N5, N6, N8, N12, N15, N16, N22), 12 minor. The numbers are in the order I found them.

"Made by" says whether the harm is new or was there in 0.8.1. "Who" names the files or tools that lead there, or says that I know of none.

## Findings

### A real pull is lost

**N1. The upgrade drops real pulls and tells the person they were there twice.** Critical. Sure. Reproduced with the real 0.8.1 (`lab rounded_then_paimon`, `upgrade_loss`, `upgrade_loss_single_tool`).
- Where: `db/schema.rs:361` with `db/merge.rs:585` (`second_copies`).
- Realistic input: 100 ten-pulls. First a UIGF file whose ids went through a floating-point number, then the Paimon.moe file of the same pulls. 0.8.1 reads 457 from the first (neighbours share an id), and the second fills in the other 543. **0.8.1 has all 1,000. After the upgrade there are 880**, and the notice says that 120 pulls were saved twice.
- Smallest input: two Raven Bows of one ten-pull, one saved from a tool's file and the other from the Paimon.moe file. After the upgrade there is one.
- What goes wrong: the rule takes a row of Paimon.moe for a copy of any other row with the same item in that second. Bringing the safety copy back upgrades it again, with the same loss.
- It can be told: 0.8.1 compared time, wish type, name and rank (its `pull_signature`), and so did every released version from 0.2.1 on. Two rows it had under **one** name and one wish type were two pulls already. Only rows under different names (another language), or under 301 and 400, can be one pull.
  The present code has this very rule for new items (`db/items.rs:174`: "Rows whose items were matched even then are two pulls"), but not here. Files below data version 2 are the exception: they hold real copies under one name.
- Fix: take rows of one item for copies only when they differ in what 0.8.1 compared: the lower-cased name, the exact wish type, the rarity. Not the item number, which 0.8.1 did not look at. For data below version 2 the present rule stays.
  **I tried it** in my copy, for the upgrade and for files (`e2e/out/r/trial-of-the-fix.diff`, about 60 lines, taken out again). 1,000 of 1,000 stay. In `lab wide` the losses go from 57 to 2 at the upgrade and from 113 to 2 in files, and the pulls that stay doubled from 467 to 8. The first of the 2 is N22; I did not look at every one of the rest. The order inside a ten-pull (N10) is not helped by it.
  Eight tests of the builder then fail (`db/tests.rs`, among them `:889`). All of them expect a row to go that has the **same** name as another in data of version 2 or later, which no 0.8.1 leaves behind as a copy. Give the second row there a name in another language.
- Made by: the new version. 0.8.1 had every pull.
- Who: people who read a Paimon.moe file after a UIGF file with rounded or repeated ids. Any program that opens such a file with JavaScript's ordinary JSON reader and saves it again rounds the ids, and so does a spreadsheet; the builder has a rule for such files because they exist. I know of no named tool. How many neighbours share an id depends on the form of the ids (N5). Reading the Paimon.moe file again brings the pulls back, but the notice says that nothing is missing.

**N2. The same loss when a file or a cloud backup of 0.8.1 is read,** and one more. Critical together with N1. Sure. Reproduced for a file (`lab rounded_then_paimon`: 880 of 1,000 on a new PC; `old_export_loss`, `two_rules`); the cloud restore uses the same importer, which I only read.
- Where: `uigf/import.rs:234` and `:278`, the same rule as N1. The person reads "120 pulls … left out: the file has them twice, from Paimon.moe and from the game."
- The second loss: `import.rs:242` then runs the rule for two names as well, and each of the two rules takes one row away for the same other row. Smallest input: 0.8.1 has two Favonius Swords from Paimon.moe and one "Épée de Favonius" with the id 5. The upgrade gives 2, which is right. Its file on a new PC gives **1**.
  That rule is for an item "nobody knew yet", but it does not ask whether the item was known.
- Fix: one rule in place of the two, as in N1.
- Made by: the new version. Who: as N1, on a new PC or after a restore from the cloud.

**N16. Bringing a safety copy back twice can delete the only copy of a history.** Important. Sure. Reproduced (`lab restore_pushes_out`).
- Where: `db/safety.rs:264` (`thin_out`): of the copies made before a restore only the newest stays, and an older one only while it holds **more** pulls.
- Smallest input: account X with 100 pulls from a file. The person brings back an older copy with account Y and 200 pulls; X is kept as a "restore" copy. Then anything changes (a refresh brings one pull, or a nickname is set), and a copy is brought back again. The copy with X is deleted. No other holds X, and nothing is said.
- The report accepts this as "a replaced history of the same size with a few other pulls". It is any smaller history, whole accounts included. `db/mod.rs:714` promises "The present one is copied first, so this can be undone too".
- It can be told: compare what is in them (`already_copied` does so already for upgrades).
- Fix: remove a restore copy only when a newer copy holds each of its pulls, or keep the newest five of them too.
- Made by: the new version; it came with the fix of O1 in this diff. 0.8.1 had no safety copies. Who: somebody looking for the right copy who refreshes in between.

**N3. Two equal weapons under one rounded id are taken for one pull listed twice, when most other ids of the file are whole.** Important. Sure. Reproduced (`lab mixed_rounded`, `rounded_by_js`).
- Where: `db/merge_file.rs:154` (`are_rounded` is one answer for the whole file) and `:210`.
- Smallest input: two neighbours in a ten-pull, both Raven Bow, both `1704394800000000512`, and more than as many other rows with whole ids. One is dropped: "the file has the same pull more than once".
- With ids as the game makes them (see N5), a floating-point number joins two or three neighbours. In 28 made-up ten-pulls of 3★ weapons with 336 newer pulls that had whole ids, 5 pulls were lost.
- Fix: look at the rows of the second, not at the file. `is_the_games` already says why: "the rest of the file does not tell: it may be from several sources". Two rows with one id that looks rounded prove nothing.
- Made by: 0.8.1 dropped them too. The builder's fix covers a file that is rounded throughout and not a mixed one.
- Who: a file somebody or some tool put together from an older rounded one and a newer one. I know of no named tool.

**N4. An id made from the time and the item loses the second of two equal weapons.** Minor, because it needs such a tool. Sure. Reproduced (`lab ids_from_content`).
- Where: `db/merge_file.rs:203-215`. Smallest input: a ten-pull with two Raven Bows that share an id, while the other eight rows have their own. 9 saved.
- Fix: a second of one wish holds one pull or ten. Ten rows with one id repeated are ten pulls; twenty rows in pairs are ten pulls listed twice. The same count would settle N3, N6 and part of N1.
- Made by: 0.8.1 as well. The person is told, with a reason that is wrong. Who: I know of none.

### A pull is there twice

**N5. For one person in a hundred, no id of the game is believed.** Important. Sure about the code; quite sure about the ids, from three public records of one account.
- Where: `pull_id.rs:71` (`is_rounded`: an id that ends in `00` proves nothing), used by `got_from_the_game`, `is_whole` and `are_rounded`.
- The ids: in the example of github.com/LetMeFly666/genshinAPI the UID 257224768 has `1677121560000603768`, `1676963160001011068` and `1676963160001006168`. All end in the last two digits of the UID and go up in steps of 100. (They also begin six minutes past the hour, not with the hour as the comments say; `is_of_the_hour` still fits them.)
  So for a UID that ends in 00, **every** id ends in 00. For a UID divisible by 4, one in 64 is a multiple of 256. The comment "one in a hundred of the game's own does as well" spreads evenly over people what falls on a few of them.
- Smallest inputs, for UID 800000100 (`lab uid_00`; UID 800000068 is right in all three):
  1. One pull listed twice in a file, with its id: saved twice. The builder's own test finds this one: history 22031.
  2. One pull of a new item, once in a Japanese file and once in an English one, with the same id of the game: saved twice until the catalog knows the item.
  3. A Paimon.moe file with three pulls, then a file with the ids of two of them: the ids of the game are thrown away. The report says they never are.
- With such ids in the builder's own random test, 54 of 300 histories fail for UIDs that end in 00, and none of 2,000 for the others.
- Fix: decide from the rows whether a file is rounded: shared ids, or all ids of the account ending in 00 although the UID does not. An id whose last two digits are those of the UID is whole.
- Made by: the new version for 1 and 2: the real 0.8.1 saved both once (`lab what_081_did`). In 3 it kept its own ids too. Who: files of every tool that keeps the ids, for people with such a UID.
- To make sure, compare the last two digits of the ids with the UID in one real file of the owner, for all three games. I know nothing about the ids of Star Rail and Zenless.

**N6. Ids that begin with the moment of the pull are taken for the game's, so the pull is saved twice for good.** Important. Sure. Reproduced (`lab ids_from_time`, `filled_in`).
- Where: `pull_id.rs:75` allows two days in both directions; `db/merge_file.rs` (`find_by_content`) then never compares the two rows.
- Smallest input: a file with `1704394800000000123 Raven Bow`, and one with `1704395045000000001 Raven Bow` at the same second (the second of the pull and a counter). Both are saved.
- The second way is in the format itself: UIGF 3.0 tells apps to fill in missing ids by counting down from the next pull that has one. Such an id begins **later** than its pull was made, which no id of the game does. The pulls of the two days before are then saved twice when a file with the real ids comes.
- A refresh settles both, for as long as the server still has the pulls. Older ones stay doubled, and no message says so.
- Fix: when the clock is known, an id of the game begins at most an hour before the pull and never after it (`is_of_the_hour` has this check already). One that begins with exactly the second of its pull is made up.
- Made by: the new version. The real 0.8.1 reads the same two pairs of files right, 2 and 3 pulls (`lab what_081_did`), because it compared names. Who: files of apps that fill in ids as UIGF 2 and 3 ask, read next to a file or an export with the real ones. For the first way I know of no named tool.
- The report accepts "ids made up to look like the game's cannot be told from real ones". These two can.

**N7. A file with every row twice is saved twice when it has no ids or rounded ones.** Minor. Sure. Reproduced (`lab twice_without_ids`): 20 pulls in one second, "20 added", no warning.
- Where: `db/merge_file.rs:195-222`. The random test leaves it out on purpose ("nobody can tell"), and the report says "every row twice" without that limit.
- It can be told: no game lets anybody make more than ten pulls in one second. Fix: as N4, or at least a warning.
- Made by: the new version, as the price of a real gain. The real 0.8.1 saved 0 of these 10 pulls without ids and 1 with a rounded one. Who: two exports put together by hand.

**N15. The upgrade leaves pulls doubled when the second source was no Paimon.moe file.** Important. Sure. Reproduced with the real 0.8.1 (`lab tool_in_another_language`).
- Where: `db/schema.rs:361`: only rows with an id of Wishtory can be copies.
- Smallest input: 0.8.1 read a French UIGF file with the id 1 for "Lance-pierres", then the game in English. It has the pull twice, because it compared translated names. After the upgrade there are two Slingshots in that second, no notice, and reading the file again changes nothing. The file of 0.8.1 on a new PC gives one, so the two ways do not agree.
- The report says "The upgrade applies the rule every import uses: per second, wish and item, as many rows stay as the source with more of them has". For these rows it does not. A refresh settles them while the server has the pulls; older ones stay doubled.
- Fix: with N1. Made by: 0.8.1; the new version sees it and says nothing. Who: a UIGF file in another language than the game, from a tool that numbers the pulls itself or rounds the ids.

### A pull is in the wrong place

**N8. The clock 0.8.1 had is believed, and right pulls move by hours.** Important. Sure. Reproduced with the real 0.8.1 (`lab old_clock`).
- Where: `db/schema.rs:200` and `:240` take the old clock as it is; `db/merge.rs:474` later moves all rows or none.
- 0.8.1 took over the clock a file states but left the times as they were in the file. Smallest input: an America account, whose last act in 0.8.1 was reading a file that has the server's times and says "timezone: 8". Two pulls, with the ids of the game.
  1. After the upgrade the account has UTC+8 and the right times.
  2. A right file (UTC-5) with three newer pulls: they are saved 13 hours late, to fit that clock.
  3. A refresh: three rows say "move", two say "stay", so all move. The two pulls that were right are now 13 hours early (`2024-01-01 03:04:05` became `2023-12-31 14:04:05`) and stay so. With one newer pull instead of three, that one stays 13 hours late.
- The move is only written to the log, and no safety copy is made before it.
- Their ids tell the right hour of every one of these pulls. A moved pull can fall on another banner, and it no longer matches its own row in a file without ids.
- Fix: at the upgrade, check the old clock against the ids of the game in the rows, and take the server's when they say so. When moving, let a row with an id of the game decide for itself.
- Made by: 0.8.1 saved the wrong clock, but every time was right. The new version moves them. The random test sets the right clock by hand after building the old file (`db/tests/random.rs:437`), so it never sees this.
- Who: accounts outside Asia with a file that states 8 although its times are the server's. That such files exist is what the builder's rule for "a wrong zone" assumes too.

**N9. One id of the game in a hundred can lose against a tool's "2", and the ten-pull changes its order.** Minor. Sure. Found by the builder's test: history 22219.
- Where: `db/merge_file.rs:335-383` with `is_rounded`. Smallest input: Slingshot `…797` and a new 4★ `…800` from the game (in 0.8.1, in another language); an English file that counts 1, 2; a file without ids that knows the new item by both names. The row `2` stays, the real `…800` goes, and `2` sorts before `…797`.
- Made by: the new version. Same cause as N5: a real id that looks rounded is worth no more than a made up one. Who: needs a new item and three sources.

**N10. A file that knows the place of a pull does not put it there.** Minor for most, up to nine pulls of pity for a 5★. Sure. Reproduced (`lab hole`, `paimon_first`).
- Where: `db/merge_file.rs:391` and `:543` only sort a second when a **new** row joins it, and only rows with made up ids.
- Smallest inputs:
  1. Paimon.moe has Raven Bow, Jean, Cool Steel, Slingshot. A file with the ids of the game lacks Jean. The three get their ids, Jean keeps the one of Wishtory and moves behind them. Reading the Paimon.moe file again changes nothing.
  2. In 0.8.1: Paimon.moe with a new item it leaves out, then the game in English, which has it. The new item stands before the ten-pull. Reading the Paimon.moe file again, which has it in its place, changes nothing.
  3. In 0.8.1: a file with rounded ids, then Paimon.moe (the input of N1, `lab wide`, history 28). The rows from Paimon.moe stand behind the others and stay there.
- Made by: 1 by the new version, 2 by 0.8.1; the new one cannot know better at the upgrade but could afterwards. Who: anybody with a Paimon.moe history who pulled an item 0.8.1 did not know yet. A refresh repairs it while the server has the pulls.
- The random test never plays either: there a source has every pull of a second or none, and the simulated 0.8.1 always asks the game first and Paimon.moe second.

**N11. Ids without any order sort a ten-pull.** Minor. Sure. Reproduced (`lab unordered_ids`). `db/merge_file.rs:229` only looks for ids that fall over time. Ids that go up and down, as a hash gives, are used, although the file has the right order. Fix: use a tool's ids only when they rise with time. Made by: 0.8.1 sorted by them too. Who: I know of none.

**N21. Two files that each count from 1 can put a new item in the wrong place of its ten-pull.** Minor. Sure. The builder's test: history 29106. Rebuilt by hand (`lab two_counters`).
- Where: `db/merge_file.rs:543`. Both files say Slingshot, Slingshot, new 4★, each with its own name for the new one. Saved: Slingshot, new 4★, Slingshot. Reading the first file again puts it right.
- Made by: the new version. Who: a new item, two tools that number the pulls themselves, two languages.

### Wrong in another way

**N22. The upgrade can turn a 3★ into a 5★ that was never pulled.** Important. Sure. Reproduced with the real 0.8.1 (`lab wrong_number`).
- Where: `db/schema.rs:312`: `describe` goes by the item number and does not look at the name (`identity.rs:139`).
- Smallest input, two files that count from 1: the first says `1 Slingshot` without item numbers. The second is longer and has them: `1 Jean 10000003` four days earlier, `2 Slingshot 15304`. 0.8.1 takes the two rows with the id 1 for one pull and fills the empty number in: it has "Slingshot, 3★, item 10000003". It shows and counts a 3★.
- After the upgrade the pull is **Jean, 5★**, on a day without one. The counter starts again there, and nothing is said.
- It can be told: 0.8.1 took name, kind and rarity from one source and only filled in what was empty. When name and number are two different items, the name is right.
- Fix: at the upgrade, and for files of an older version, go by the name when the catalog knows it as another item than the number.
- Made by: 0.8.1 mixed the two up and lost the real Jean. The new version makes a 5★ of it. Who: two files with the same ids for different pulls, the first without item numbers (UIGF 2 did not need them), the second with. I know of no named tool that counts from 1. The report leaves "if the number and the name disagree, the number counts" open under "Open"; for old rows it has an answer.

**N12. A guess from a Paimon.moe file turns a known 5★ into a 4★.** Important while an item is new. Sure. Reproduced (`lab rank_guess`, `paimon_first`).
- Where: `db/merge_file.rs:498` and `:516-527`: a file with a key names an item without an id, and its whole item replaces the saved one, rarity included.
- Smallest input: three pulls, the third a new 5★. A UIGF file says 5. The Paimon.moe file of the same three pulls has no rarity; its counters fit both, so 4 is guessed, and 4 is saved. Reading the UIGF file again does not repair it. The pity of everything after it is wrong until the catalog knows the item.
- A pull a refresh of the new version saved is safe. One that came from a file, or from the game through 0.8.1, is not, because the upgrade marks all rows as from a file.
- Fix: a rarity a source stated wins over one that was worked out.
- Made by: the new version. 0.8.1 left out what it did not know and changed no rarity. Who: a new character in its first days, a Paimon.moe file, and either an upgrade or a UIGF file.

**N13. A complete list that ends in the middle of a second removes a pull with its own id of the game.** Minor. Sure about the code, unsure whether a server ever does it. Reproduced (`lab pages`).
- Where: `db/merge.rs:277-286` and `:371`. Smallest input: two Raven Bows `…121` and `…122` from a file; the server's list ends with `…122`. `…121` is removed for good.
- Fix: do not judge the oldest second of a download, or never remove a row with an id of the game. Made by: the new version. Who: I know of none; it takes a list that cuts a ten-pull.

**N14. The same file read a second time can change the number of a pull.** Minor. Sure. The builder's test: history 20785. `find_by_id` finds the number 26 taken by another pull and gives this one an id of Wishtory; by the second reading 26 is free, and the pull takes it. No pull is lost and none moves. It breaks the builder's seventh rule. Who: two files of a tool that counts from 1.

**N17. After closing, `wishtory.db` alone can be empty.** Minor. Sure for the core, not tried with the app (`lab after_closing`). `db/mod.rs:155-157`: the writer is closed before the readers, and a reader may not write the log back. With 900 pulls: `wishtory.db` has 4,096 bytes and no table, `wishtory.db-wal` has everything, until the next start. Nothing is lost for Wishtory itself. Somebody who copies the one file as a backup has nothing. Fix: close the readers first and write the log back when the app ends, or say in `docs/using.md` that the whole folder belongs together. Made by: 0.8.1 does the same once it has shown a history. Not from this diff.

**N18. A pull may be dated up to a year ahead.** Minor. Sure. Reproduced (`lab zone_unsaid`). `uigf/mod.rs:73-77`; the report says "to tomorrow". A row dated 300 days ahead is saved without a word and stands as the newest pull. Fix: two days beyond now, or a warning. Made by: 0.8.1 took any time. Who: a file somebody edited by hand, with day and month mixed up.

**N19. A Paimon.moe export of an account on another clock than the server's writes the times of that clock.** Minor. Sure. Reproduced (`lab own_formats`). The format has no field for the clock and every reader takes the server's, ours too. An America account that a file has put on UTC+8 comes out 13 hours off elsewhere. `uigf/paimon.rs` (`write`). Fix: write the server's times. Made by: 0.8.1 as well.

**N20. Reading a file can change saved pulls, and there is no way back.** Minor, a decision for the owner. Sure, read (`db/mod.rs`, `save_file`; `ops/files.rs`, `import`). A file can give saved pulls other ids, another rarity (N12), a new place in their second, and join two into one. A safety copy is made before an upgrade, a clear, a deletion and a restore, but not before an import or before the first refresh moves the times (N8). For N6, N8 and N12 such a copy would be the only way back. Fix: make one when an import or a move is about to change or remove a saved pull, and count it among the five.

## A1 to A20 and O1

All 21 are addressed as they were written. "But" names what is left or what the fix brought with it.
"Broken" means: I took the rule out in my copy, the named test failed, and I put it back (`e2e/out/undo_mine.py`, `undo_more.py`, `undo_last.py`). It is my own list, not the builder's.

| # | Verdict | Where | What shows it | But |
| :--- | :--- | :--- | :--- | :--- |
| A1 | ADDRESSED | `uigf/import.rs:234`, `:278` | Broken | **The fix loses real pulls: N2** |
| A2 | ADDRESSED | `db/mod.rs:176`, `db/safety.rs:221`, `:359`, `:425`, `error.rs:98` | **Second test tried:** with the newest copy in place of the newest sound one it fails. I also damaged each of the 61 pages of a history in turn (`lab damaged_pages`): the copy came back in all 59 that open, and the other 2 name it. Following the advice by hand works, also with a log file left over (`lab advice_by_hand`) | |
| A3 | ADDRESSED | `uigf/paimon.rs:210`, `db/merge_file.rs:260`, `:300` | **Tried:** two rules hold it. With ids by place alone the test still passes; with the id also trusted without a look at the item it fails (0 added, 1 skipped). The real 0.8.1 and then the same file: 5 pulls in the right order (`lab a3`) | N10 when the game came in between |
| A4 | ADDRESSED | `db/mod.rs:318`, `:349`, `ops/refresh.rs:41`, `:58` | Broken. The ticket is taken before the marks are read | |
| A5 | ADDRESSED | `db/merge_file.rs:192` | Broken | N3 |
| A6 | ADDRESSED | `identity.rs:184` | Broken | N12: a stated rarity is overwritten by a guess |
| A7 | ADDRESSED | `db/items.rs:175`, `:203` | Broken | |
| A8 | ADDRESSED | `identity.rs:207` | Broken | |
| A9 | ADDRESSED | `uigf/import.rs:178-205` | Broken | N8 |
| A10 | ADDRESSED | `db/merge_file.rs:375`, `db/merge.rs:275` | Broken | |
| A11 | ADDRESSED | `db/schema.rs:151`, `:161`, `:251` | **Tried:** broken in three ways (texts, numbers, any zone), the test fails each time and names the odd value | A rarity nobody can read becomes 3★ for an item nobody knows. No message |
| A12 | ADDRESSED | `db/safety.rs:191`, `:201` | Broken | |
| A13 | ADDRESSED | `pull_id.rs:132` | Broken | |
| A14 | ADDRESSED | `uigf/mod.rs:73`, `pull_id.rs:17` | Broken | N18 |
| A15 | ADDRESSED | `uigf/export.rs:159-163`, `uigf/import.rs:163`, `uigf/coverage.rs:46` | **Tried:** broken in four ways (key, language, UID, the field that marks our files), the test fails each time | The test has UIGF 4 only. UIGF 3 and Paimon.moe were right in `lab own_formats`, but for N19 |
| A16 | ADDRESSED | `db/safety.rs:230` | Broken | |
| A17 | ADDRESSED | `db/mod.rs:535`, `:540`, `:558`, `:574` | Broken in `load`. The test is a race; it found the fault in its first round | |
| A18 | ADDRESSED | `db/merge_file.rs:391`, `:543` | With A5 | N7 |
| A19 | ADDRESSED | `uigf/paimon.rs:325` | Broken | |
| A20 | ADDRESSED | `db/safety.rs:369`, `db/schema.rs:312`, `db/mod.rs:240` | **Second test tried:** when the upgrade believes the rarity of a file, it fails (4 instead of 5) | |
| O1 | ADDRESSED | `db/safety.rs:259` | All three rules broken, each seen failing | **N16: a related way to lose a history is new** |

Full run on a207243 in my copy: 358 passed, 0 failed, 3 ignored, as the report says. `cargo fmt` and `clippy` pass.

## The places that give up a row or join two

| Place | Can a real pull go? |
| :--- | :--- |
| Second copies at the upgrade | **Yes: N1** |
| The same for a file of an older version | **Yes: N2**, by two rules |
| Equal ids in one file | **Yes: N3, N4** |
| A row whose id is saved with another item | No: it needs an id of the game, and is counted and told |
| Matching by item and second | No. Each row of a file takes one saved pull at most |
| A complete list removes file rows | Only at the end of a list that cuts a second: N13 |
| Two names become one item | No at the upgrade, on a catalog update and for a file that knows both. Only in a file of 0.8.1: N2 |
| The restore in one step | No. I killed the program 120 times while it brought two copies of 20,000 and 30,000 pulls back in turn: always one of the two, whole and sound (`lab kill_restores`). But the copy of the present history can go later: N16 |
| An item number that belongs to another pull | The pull stays, as another item: N22 |
| Two items with one name | No. In the table of Genshin names only one pair shares names, and the rarity tells them apart. Every other double name is a Traveler or a Trailblazer, or March 7th, whose first id is the one that can be pulled |

## The seven rules

They are the right ones, and they are checked against a list of what was made, not against what the code says. The sources are built from that list, and the counters of the truth are counted in `world.rs`. Some things are borrowed from the code under test: the shared wish type, the clock, the ids of Wishtory, the banner index and the odds. An error in one of these would be in both.

- **Where the test excuses the fault:** `random.rs:722` leaves out every id that looks rounded, and `:246` never lists a pull twice without real ids ("nobody can tell"). N5 and N7 lie behind these two.
- **Rule 1** has "exactly once", but the ids it plays are not like the game's: they end in 1 to 9 and begin with the full hour. With the form of the real ones and a UID that ends in 00, 54 of 300 fail.
- **Rule 3** does not count that a stated rarity can be replaced (N12), because no source disagrees.
- **Rule 7** fails in history 20785 (N14).
- **Two rules are missing.** 8: what the app says about pulls it left out is true (N1 to N3 say "twice" about real pulls). 9: whatever a clear, a deletion or a restore replaced is in one of the copies (N16).

**What can happen to a person and is never played:**

| Not played | Leads to |
| :--- | :--- |
| 0.8.1 read a Paimon.moe file after another source; ids that clash there; a UIGF file in another language | N1, N2, N10, N15 |
| 0.8.1 had a wrong clock (the test sets it right by hand, `random.rs:437`) | N8 |
| A source with a hole in a ten-pull | N10 |
| Two kinds of ids in one file | N3 |
| Ids that were filled in, made from the time or from the item | N4, N6, N11 |
| Two files with the same ids for different pulls in 0.8.1, one with item numbers | N22 |
| Ids as the game makes them | N5 |
| A wrong or missing rarity | N12 |
| Two accounts in one file; our own files as UIGF 3, SRGF and Paimon.moe; an import during a download | Nothing found in what I tried by hand (the first two) |

A better older version for the test is the real one: `lab/` shows how to link 0.8.1 beside the present code.

## "What nothing can tell"

| Accepted | Really undecidable? | Is the person told when it matters? |
| :--- | :--- | :--- |
| A file has everything between its oldest and newest pull | Yes in general. But 100 pulls without a 5★, or a counter in a Paimon.moe file that does not fit, proves a hole. I did not try what the app does then | No |
| A wrong time zone, no ids, nothing in common | Yes. But the file contradicts the UID, and that is known | **No.** Import says nothing. The next refresh moves the times by 13 hours, right ones too, without a word (`lab zone_unsaid`). One sentence at the import would do |
| Made up ids that look like the game's | **No, for two kinds: N6** | No |
| Newest first, every wish in one second | Yes without ids of the game | No. Rare |
| The second half of the Beginners' Wish | Yes. It is about the numbers, so for the other reviewer | |
| A wish that could not be read | It is no question of telling. The summary names it | Yes |
| Zenless rerun channels | Yes for most pulls. A featured 5★ that only the rerun channel had at that time shows it (not tried). A refresh corrects the pulls the server still has (read, `fetch.rs`, `stored_gacha_type`) | **No,** and it matters: these channels count on their own, so the counter of the ordinary one is wrong. A sentence at the import of a Zenless file with pulls since 2.5 would do |
| Only the newest copy before a restore stays | **No: N16.** What is in the copies can be compared. It is also not only "a few other pulls" | **No** |

Missing in that list: files with every pull twice (N7), the clock of 0.8.1 (N8), pulls 0.8.1 has twice under two names (N15).

## The builder's random histories, from 20001 on

| Numbers | Result |
| :--- | :--- |
| 20001 to 25000, unchanged code, 299 s | **3 failed:** 20785 is N14, 22031 is N5, 22219 is N9 |
| 25001 to 30000, unchanged code, 215 s | **1 failed:** 29106 is N21 |
| 30001 to 32000, ids in the form of the real ones | none failed |
| 20001 to 20300, the same with UIDs that end in 00 | **54 failed:** N5 |

So 4 of 10,000 fail where the report has none of 14,000. I did not play its numbers again.

## Made-up histories through the real 0.8.1

The builder's test writes the rows of an old version by hand and always lets the game come first. Mine (`lab wide 1 3000`, 176 s) lets the real 0.8.1 read one to four sources in any order, then upgrades, reads every file again and lets the catalog learn the new item.

| What was wrong | Of 3,000 | Finding |
| :--- | ---: | :--- |
| The upgrade loses a pull 0.8.1 had | 57 | N1 |
| A file of 0.8.1 loses one on a new PC | 113 | N2 |
| A pull 0.8.1 had twice stays so, without rounded ids / with them | 190 / 277 | N15 |
| A ten-pull keeps a wrong order although a file with the right one was read again | 315 | N10 |
| The clock of 0.8.1 was wrong and a pull is at another time | 55 | N8 |
| An item with the number of another one | some of the first rows | N22 |
| The new version itself doubles a pull, or puts one in the wrong place that 0.8.1 had right | 0 in this run | N5, N6, N9, N21 need other input |

The shares say nothing about real people: a third of my sources were tools with odd ids.

## What held

- 120 kills during a restore; 61 damaged pages, one at a time; the advice for a damaged file, followed by hand.
- 0.8.1 with a Paimon.moe file that lacks the new hero, then the same file again.
- One UID in two blocks of a file. A `gacha_id` that a later list no longer has. Our own UIGF 4, UIGF 3 and Paimon.moe files on an empty PC, on the server's clock.
- 9,996 of 10,000 random histories on the unchanged code.

## Not looked at

The running app, a real server, a real person's file or database, Linux, a full disk, SRGF files beyond the builder's tests, and the numbers (odds, guarantee), which the other reviewer has. Of `db/tests/gaps.rs` I only know that it passes. The form of the ids rests on three public records of one Genshin account.

## In which order I would fix them

1. N1, N2, N15 together: one rule. Then N22, at the same place. An upgrade runs once for everybody, so these have to be right before the release.
2. N8, also at the upgrade.
3. N16, N5, N6, N12.
4. N3 with N4 and N7: count ten pulls in a second.
5. The rest.

Then let the random test start from the real 0.8.1, with ids as the game makes them.

## Verdicts

1. **Meets the task: mostly, not fully.** A1 to A20 and O1 are addressed. But the task is that no saved pull is lost, doubled or misplaced, and the way A1 was closed loses pulls 0.8.1 had right.
2. **Ready to merge: no.** N1 and N2 first, with N15, N22 and N8, because they happen in the one upgrade everybody goes through. N16, N5, N6, N12 and N3 before a release.
