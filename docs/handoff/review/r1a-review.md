# R1a review: saving, merging, upgrading, importing and exporting pull histories

Code: `WORKTREES/core`, branch `wt/core` at 2a60ff9. Old code: 5ea08fa.
Paths below are relative to `crates/wishtory-core/src/`. No project file was changed; `git status` there is clean.
My experiments are in `docs/handoff/review/r1a-check/` (`lab/src/main.rs`, `prop.rs`, `wild.rs`; run `target/debug/lab <name>`). The name of the run is given with each finding.

## Verdicts

1. **Does it meet the task? Mostly, not fully.** 16 of the 19 findings in my part are closed. D2, D17 and D21 are closed only in part.
2. **Is it ready to merge? No.** Fix findings 1 to 4 first. Findings 5 to 7 should be fixed before a release. The rest can follow.

Counts: 1 critical, 6 important, 13 minor.

The normal paths are solid. I found no way in which an upgrade or a refresh alone loses a real pull.

## Findings

### Critical

**1. A backup or export made by 0.8.1 brings the doubled pulls back.** Sure. Reproduced (`lab e2`) through file import; the cloud restore uses the same importer (`cloud/mod.rs:404`), which I only read.
- Where: `db/merge.rs:120` (`look_for_copies`), `db/merge.rs:222` (rows whose id is in the batch are never taken as copies); the rule that would help exists only in the upgrade, `db/schema.rs:271-315`.
- Situation: 0.8.1 stored a history twice (Paimon.moe import plus a game in Japanese). The person exported it or has a 0.8.1 cloud backup.
- What goes wrong: the upgrade settles 4 rows to the right 2. Importing the 0.8.1 file then adds 2 again. Into an empty app (new PC, cloud restore) all 4 rows are stored. A later refresh does not repair pulls older than the server keeps. Pity and all counts are wrong, and nothing is said. No safety copy is made before an import, so there is no way back except deleting the account.
- Fix: apply the upgrade's rule for ids Wishtory made itself (`is_paimon_row`) to every incoming account, both inside the file and against saved rows, also for a new account. Add a test with a 0.8.1 export of a doubled history, into the upgraded app and into an empty one.

### Important

**2. A damaged file of the present version leaves no way back inside the app, and the message promises one.** Sure. Reproduced (`lab wild`, W2).
- Where: `db/mod.rs:182-191` (the check runs only for old files), `db/safety.rs:246` (a restore first copies the present history), `db/safety.rs:161` (message).
- Situation: one damaged page in a version 6 file.
- What goes wrong: the app opens and lists the account. History fails with "Close Wishtory and open it again: it will tell you how to go back to a safety copy". Opening again says nothing. Restoring a sound safety copy fails because the damaged history cannot be copied first, with the advice "Check that the disk has free space".
- Fix: after a `DatabaseCorrupt` error, or cheaply at start, run `quick_check` and show the `damaged()` advice. In `restore`, when the present history cannot be read, keep it as a plain file copy (with its `-wal`) and go on.

**3. Importing the same Paimon.moe file again after the upgrade loses one pull and doubles another.** Sure. Reproduced (`lab e1`).
- Where: `db/merge.rs:166-186` (equal ids are trusted without looking at the item), `uigf/paimon.rs:162-167` (the id holds the position in the second).
- Situation: 0.8.1 skipped an item it did not know and did not count it. The new importer counts it, so every later id in that second moves by one.
- What goes wrong: in a five-pull second with "Brand New Hero" in the middle, the new hero is not stored, Raven Bow is stored twice, and the summary says 1 added, 0 skipped, "The pulls were saved". This is the very case in which a person imports the file again: to get the dropped item back.
- Fix: for rows from a file, an equal id counts only when item and shared pool agree. Match ids Wishtory made itself by content (nth to nth in the second), then give the rest free ids.

**4. Clearing, deleting or restoring during a refresh leaves a gap that every later refresh calls complete.** Sure for the database, reproduced for a clear (`lab e11`). Restore and delete follow from the code. I did not check whether the new window blocks these buttons during a refresh; the core does not.
- Where: `ops/refresh.rs:117-126` (marks are read when the download starts), `db/merge.rs:139-145` (new marks are written whatever happened since), `app/mod.rs:255-319` (no check for a running refresh).
- Situation: 200 pulls saved and complete. A refresh reads the marks and downloads only the newest page. Meanwhile the history is cleared.
- What goes wrong: 20 pulls are saved with a mark that says everything up to the newest is there. The next refreshes read one page and stop. Only "download everything" repairs it, and only while the server still has the pulls. After restoring an old copy, the pulls between the copy and the newest page are missing in the same way.
- Fix: remember the marks (or the account's stamp) the download was based on. In `save_download`, if they are no longer the saved ones, save the pulls but not the marks. Or refuse these three actions while a refresh runs.

**5. Rows of a file that share an id are dropped without a word.** Sure about the behaviour; unsure how common such files are. Reproduced (`lab e6`). 0.8.1 did the same.
- Where: `db/merge.rs:128-130`, `db/merge.rs:166-186`.
- Situation: a tool that numbers each wish from 1.
- What goes wrong: 4 pulls in the file, 2 saved, skipped 0, no warning. A second file with ids 1 and 2 for other pulls: 0 added, nothing said, although item and time differ.
- Fix: compare item and time before calling two rows the same. Give clashing rows an id of our own, or at least count them as skipped and warn.

**6. A guessed rarity stays for ever.** Sure. Reproduced (`lab e5`).
- Where: `identity.rs:192`.
- Situation: a Paimon.moe file with an item the catalog does not know yet. The rarity is guessed from the counters: a 5★ early in the file is guessed as 4★.
- What goes wrong: when the catalog learns the item, id, name and kind are corrected but the row stays 4★. Importing the file again changes nothing. Pity is wrong from there on.
- Fix: in `identify`, take the catalog's rarity unless the item was saved from the game's server. The `items` row does not say where its rank came from, so check its pulls' `official` flag or store that the rank was guessed.

**7. A brand-new item can be stored twice and stays so after the catalog knows it.** Sure. Reproduced (`lab e4`).
- Where: `db/items.rs:64-90`, `identity.rs:184`, `identity.rs:199-209`.
- Situation: a new character, once from a Chinese file with its id, once from the game in English without an id, before the catalog update.
- What goes wrong: two rows for one pull. After the update both point to id 10000999 and stay two. The first one also keeps its Chinese name, because `identify` skips items whose id is known. A refresh settles it only if it reads that page again.
- Fix: after `identify`, settle the seconds of the changed items with the same rule as the upgrade. Update name, kind and language of an item whose id the catalog now knows.

### Minor

**8. Genshin rows with `item_id` "0" are never recognised.** Sure about the behaviour, unsure how common. Reproduced (`lab wild`, W10). `identity.rs:141` treats "0" as an id newer than the catalog and ignores the name "Jean"; `same_item` then lets the game's record of the same pull in as a second one. Fix: read "0" as no id.

**9. A file's own `timezone` is ignored without a word when the account is saved with another.** Sure about the behaviour, unsure how common. Reproduced (`lab e7`). `uigf/import.rs:82-87`. An America account and a file that states 8 with its times in UTC+8: the pull is stored a second time, 13 hours later. The UIGF text says times are in the stated zone. Fix: convert from the stated zone to the saved one, or warn. Many tools state a wrong zone, so check first which of the two makes known ids agree.

**10. Import and refresh can add and remove the same row for ever, and the removal has no safety copy.** Sure. Reproduced (`lab e8`). `db/merge.rs:178-186`. A file with two copies of a sword in one second where the server has one: each import adds 1, each refresh removes 1. The removal is only written to the log. Fix: when a complete download disagrees, remember it, or tell the person how many repeated rows were removed.

**11. One odd row stops the whole upgrade and the message does not help.** Sure. Reproduced (`lab wild`, W1). `db/schema.rs:191-259`. A rank stored as text, 3.5 or 300, a count of -1, a name stored as a blob or a zone stored as text: the app does not open and says "Try again… (Invalid column type Text at index: 8…)". The old file stays unchanged. I know no version that writes such rows. Fix: read these columns leniently (the catalog settles the rank), or name the row and the way out.

**12. A crash during a restore makes the next restore of a sound copy fail once.** Sure. Reproduced (`lab journal`). `db/safety.rs:229-253` removes `restoring.part` but not `restoring.part-journal`. The next restore says "This safety copy is damaged and cannot be brought back". The second try works. Fix: remove `-journal`, `-wal` and `-shm` before copying.

**13. The upgrade changes the order of old `pmoe-` rows inside a second.** Sure about the order, unsure how many people still have such rows. Reproduced (`lab e9`). `db/schema.rs:200`: `CAST` gives 0 for all of them, then they are sorted as text: 1, 10, 11, 2, 3. 0.8.1 shows 1, 2, 3 … 11. A 5★ in a ten-pull moves, so pity shifts by up to nine. Fix: sort by the number after the last hyphen.

**14. Impossible times and ids of any length are accepted.** Sure. Reproduced (`lab wild`, W10). `clock.rs:135-143`: years 0024 and 2124 are saved, and an offset can give year 10000, whose five digits sort before 2024. An id of a million digits is stored whole. Fix: accept 2020 to next year after moving the zone, and ids of 1 to 19 digits plus the ones Wishtory made.

**15. Export and import again is not the same for a few rare rows.** Sure. Reproduced (`lab wild`, W12). An account with a UID 0.8.1 accepted but the new rule does not ("12345") is exported and then refused, so a cloud backup cannot bring it back (`models.rs:396`; a warning is shown). An unknown item takes the file's main language. `pmoe-` ids and empty `item_id` are exported, which UIGF v4 does not allow for other tools. For all other rows the round trip was identical.

**16. Safety copies on a nearly full disk.** Sure. Reproduced with a 6 MB disk and a kill loop. `db/safety.rs:183-198`. The first try can write the copy and then fail in the upgrade; the second then fails at the copy, because it writes another one before noticing that it has the same content. A `.part` file of a killed start is never removed: one was left after 45 kills and stayed after a good start. Nothing was lost in either case. Fix: compare before writing (or use the copy whose content already matches), and remove old `.part` files at start.

**17. Pulls read during a restore could be kept as the new ones.** Unsure, read only. `db/mod.rs:517` takes the generation after the rows were read. If a restore finishes in between and the revision is the same, the old analysis is shown until the next change. Fix: read the generation before the transaction starts.

**18. Rows without a record id are left out.** Sure, reproduced. A warning is shown. UIGF requires the id, so this is allowed, but SRGF and older files from other tools lose these pulls although `stable_id` could make ids for them. A decision for the owner.

**19. A Paimon.moe export does not tell the person what it left out.** Sure, read only. `uigf/paimon.rs:314-320` writes it only to the log. A person who then moves to Paimon.moe is short some pulls. Fix: return the count with the result.

**20. Tests that pass although the code is wrong.** Sure. I broke the code in seven ways in a private copy and ran the `db`, `uigf`, `identity` and `app` tests. Four were caught, three were not:
- `db/safety.rs:235`: a damaged copy is restored without complaint.
- `db/schema.rs:322`: the upgrade keeps the old rank of a known item.
- `db/mod.rs:197`: unknown items are not looked at again when the app starts.

Also missing: any test for findings 1 to 7.

## Is each review finding closed?

| Finding | Verdict | Basis |
|---|---|---|
| D1 | Closed | Property test with Japanese histories. The names table covers every Genshin catalog item but the Traveler, who is never pulled |
| D2 | **In part** | Closed for new imports and upgrades. Open for 0.8.1 backups (1) and for items newer than the catalog (7) |
| D4 | Closed | Tested by the builder's tests and mine |
| D5 | Closed | Read, builder's tests |
| D6 | Closed | Known items get their id; an unknown one still has none (15) |
| D7 | Closed | The test really covers it. Finding 4 opens a similar gap by another way |
| D8 | Closed | Property test: every official row ends as the server says |
| D9 | Closed | 32,613 seconds with the same item more than once, none merged wrongly |
| D10 | Closed | Property test, marks |
| D11 | Closed | Property test |
| D12 | Closed | 13 launch-time pulls on three server clocks: no featured item read as a loss. Launch-day pulls of Genshin and Zenless show no banner name, because the list starts them at 18:00 and 12:00 |
| D17 | **In part** | The item is kept and the export works. Open: importing again after 0.8.1 (3), and the guessed rarity (6) |
| D18 | Closed | Builder's tests, mine |
| D19 | Closed | The fingerprint follows every write; checked again inside the write. Tests cover it |
| D21 | **In part** | Newer files are refused, damaged old files are explained, copies are made before upgrade, clear, delete and restore. Open: damage in a present file (2) |
| D22 | Closed in my part | `Z` times, Zenless zones, empty accounts, nicknames. The `.xlsx` picker and the Beginners' Wish number are not mine |
| P2 | Closed as read | History goes out in columns with an item table. Size not measured by me |
| P5 | Closed as read | No stored matches; opening History writes nothing |
| P7 | Closed | Measured: 20 new pulls into 1,000 saved: 0.3 ms; into 100,000: 0.9 ms; into 300,000: 4.3 ms |

`catalog/rules.json`: the six new Star Rail ids, names and rarities agree with `catalog.json`, and 0.8.1 accepts the new file.

## What I tried that held

- **Property test, 2,500 random histories:** 0.8.1 syncs and imports, upgrade, then downloads and files in random order, each file twice. 220,942 rows checked, 168,463 official ids: none lost, none doubled, order kept, export into an empty app identical. Its limits: every item was known to the catalog, and no 0.8.1 exports were fed in. Findings 1, 3, 6 and 7 lie outside those limits.
- **Interrupted upgrade:** 85 kills at random moments, 40 of them around the commit: always a sound file, either old or new, with all 60,000 pulls.
- **Full disk, folder without write permission, file locked by another program:** the old file is unchanged, the messages are right, and the next start works.
- **Copy before the upgrade:** written to disk before it gets its name and before anything is changed.
- **Following the advice for a damaged old file by hand,** with a leftover `-wal`: works.
- **56 MB file with 300,000 pulls:** 3.4 s, again 2.7 s with 0 added.
- **The crate's own tests:** 294 passed, 2 ignored. I did not run clippy or fmt.

No secrets in the errors or log lines I read. Error texts can hold the path of the history file, which includes the name of the PC's user; that matters only if the person shares the log. I found no needless complexity worth changing.
