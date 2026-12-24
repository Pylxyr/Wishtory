# Review R1, part b: numbers, download, contract

Reviewed: `wt/core` at `2a60ff9` against `5ea08fa`. Every result below comes from that commit; I compared my copy with the
frozen one in `wt/core-review`. No project file was changed. My scripts are in `review/r1b-check/`.
Paths are inside `crates/wishtory-core/src/` unless they say otherwise.

## What I checked

- **An independent program.** `reference.py` and `fuzz.py` play 150 random accounts (58,110 pulls, 456 decided 5★) from the
  published rules, in all three games and three server zones. They cover shared banners, collaboration warps, the 5.0
  change, light cones at 75%, W-Engines, Bangboo, and histories cut in the middle.
  - Pity, results, averages, run chart, 50/50 record, streak and totals: no difference.
  - Odds per pull: identical. Luck: 60 cases, equal to 1e-9. Plan: 149 cases, equal to 3e-14.
  - `guaranteed`: 378 answers, 182 of them "unknown", 1 wrong (finding 16).
- So **the arithmetic is right**. The serious findings are about what the numbers are based on.
- **A pretend history server on this PC**: gaps, broken connections, rate limits, a key that expires half way, two
  refreshes at once, deleting and restoring during a refresh.
- **Contract:** samples of 21 answer types from the real `App` type-check against `types.gen.ts`, and a field renamed on
  purpose is caught. All 49 commands are registered.
- **Project checks:** 294 core tests pass and 2 are ignored, as the builder says. Formatting, clippy of the core crate, the
  contract check and 57 Python script tests pass.

**Limits.** My banner times read the list the same way the core does, so they test the use of that rule, not the rule. I
did not check against an outside source: the days characters joined the loss pool, and the odds of collaboration warps. I
did not build or lint `src-tauri`, and nothing ran against a real game server or on Windows.

## Critical

**1. After a gap, the planner promises a 5★ on the next pull.** Sure. Reproduced.
`insights.rs:532`, asserted by `insights/tests.rs:309-311` and `odds.rs:530-531`.
- Situation: pulls are missing and the counter reads more than hard pity, for example 95 of 90.
- What happens: the planner sets the counter to 89. On the Standard wish it says 100% on the next pull; on the character wish
  55%. A counter above 90 proves that a 5★ was missed, so the real counter is lower. It can be 0, where the chance is 0.6%.
- `PullPlan` has no field for "pulls are missing", so the interface cannot warn.
- Fix: plan from 0 when `run.incomplete`, and send `incomplete` with the plan. Change the two tests, which lock the fault in.

**2. The plan for a Genshin weapon is about "either featured weapon", not the one wanted.** Sure about the numbers, which use
the Epitomized Path as it is since 5.0. Computed. `insights.rs:519-541`, `odds.rs:277`.
- Two weapons share the 75%, so the first 5★ is the wanted one in 37.5% of cases. The core uses 75%, or 100% when guaranteed.

| Start | Pulls | App | One named weapon |
| --- | --- | --- | --- |
| Counter 0, not guaranteed | 80 | 80% | 51% |
| Counter 0, guaranteed on an earlier banner | 80 | **100%** | 60% (certain only at 160) |
| Counter 60, guaranteed on an earlier banner | 20 | **100%** | 54% (certain only at 100) |

- A guarantee won on the same banner with a path chosen is really certain. The core cannot tell the two cases apart.
- The word "Epitomized" appears only in a test comment. The interface track describes this call as "for one named 5★".
- Fix: model the path for this pool (37.5%, then 50% or certain). At least say in the contract that the plan means either
  weapon, and never call it certain for one.

**3. A gap of fewer than 90 pulls is invisible, and pity and "guaranteed" are stated as facts across it.** Sure. Reproduced
twice. `analysis.rs:161-171`, `fetch.rs:556-568`.
- Situation: a lost 50/50 and 10 pulls in 2024; the next refresh is in 2026, when the server only keeps the last year. The same
  happens with an old file followed by a refresh.
- What happens: pity 45, `guaranteed: true`, `incomplete: false`, no warning, and a plan that is certain after 45 pulls. The
  guaranteed 5★ may have come long ago.
- The download knows: there was a mark, the list ended, and the mark was not reached. That is dropped.
- For the file case there is another sign: 60 pulls without a 4★ is impossible, but `LONGEST_FOUR_RUN` (`analysis.rs:27`) only
  leaves the run out of the average.
- Fix: save "the list ended before the mark" with the account and treat it like a counter above hard pity: `guaranteed`
  unknown, `incomplete` true. Do the same for a 4★ run above 12. For a file, compare the oldest server pull with the newest
  saved one.

## Important

**4. Deleting, clearing or restoring during a refresh loses older pulls for good.** Sure. Reproduced.
`ops/refresh.rs:119-126`, `db/mod.rs:280-292`, `db/merge.rs:139-145`.
- The marks are read at the start and written at the end, without looking whether the history changed in between.
- Delete during a refresh: 20 of 65 pulls saved, and the mark says complete. The next normal refresh still has 20 of 65.
- Restore a safety copy during a refresh: pulls 41 to 45 stay missing.
- Only "download everything again" repairs it, and nothing tells the person to.
- Fix: in the save transaction, write a mark only if the mark used for reading is still the saved one.

**5. Star Rail version banners have the wrong time on American and European servers.** Sure. Core side reproduced, interface side
read. `contract.rs:86` and `:118-119`; `wt/ui/src/lib/domain/banners.ts:18-22`.
- The contract says `start` and `end` are on the server's clock. Entries starting `11:00:00` or ending `10:59:59` are in UTC+8,
  and only `banners.rs:37-52` knows that.
- Version 4.8 starts today. In America the core counts it open from 22:00 on 22 December; the interface shows it 13 hours
  later. In Europe it is 7 hours.
- 20 of 37 Star Rail starts and 4 ends are of this kind.
- Fix: send the moments already converted for the account, or in UTC.

**6. A 5★ the app cannot place is called a win and clears the guarantee.** Sure. Reproduced. `analysis.rs:198-206`,
`banners.rs:301-325`.
- Three 5★ in a row, Diluc and two unknown names, give loss, guaranteed, win, and `guaranteed: false`.
- This happens with an item newer than the catalog, or one that is neither featured on its known banner nor in the loss pool.
- Fix: no result and `guaranteed: null` when the item is unknown or contradicts its banner.

**7. Luck flatters everyone whose history starts in the middle.** Sure about the size. Computed. `odds.rs:224-255`,
`insights.rs`.
- Luck assumes a counter of 0 at the first saved pull. The server only keeps a year, so that is often untrue.
- An exactly average player is told 0.70 at 50 pulls, 0.77 at 75, 0.70 at 150, 0.63 at 300 and 0.59 at 600, instead of 0.50.
- Fix: when the start is unknown, begin with the first pull after the first saved 5★, or show no luck for small totals.

**8. One broken connection or a third "slow down" loses the whole wish.** Sure. Reproduced. `fetch.rs:640-725`.
- A connection dropped after the request, or in the middle of an answer, is not tried again. With 95 pulls, 0 were saved.
- Already changed in `wt/io` by `b7e63ae` (five tries, growing pauses). I read that commit but did not run it. This closes
  once it is merged.

**9. The key can come back out in its encoded form.** Sure about the code; unlikely in practice, because a server would have to
quote it. Reproduced. `fetch.rs:267-271` and `:717`.
- Only the decoded key is looked for. A server message with `secret%2Bkey%2F123%3D%3D` in it reached the error text unchanged.
- In the other cases I tried, the key reached neither the error text nor the log: the plain key, the whole address, HTML,
  redirects, no connection.
- Fix: look for the encoded form too, or never show the server's words, only the code.

**10. Four important rules can be broken without a test noticing.** Sure. I broke six, one at a time; two were caught.
- Not caught: an unknown guarantee planned as **certain** (`insights.rs:533`); a cancel that does nothing (`fetch.rs:316-319`);
  a cache that ignores a new catalog, banner list or rules (`app/analyses.rs:57`); the end of a Star Rail version read as
  server time (`banners.rs:46`).
- Fix: one test for each.

## Minor

11. **One failing wish stops the ones after it**, on every refresh. `fetch.rs:385-393`. Reproduced: an error on the character
    wish, and the four others were never asked for.
12. **The counter of a history that starts in the middle is a lower bound**, but nothing says so. `insights.rs:50`. Reproduced: 12
    saved pulls give pity 12, `incomplete: false`. `guaranteed` is rightly unknown. The error is on the safe side.
13. **`PullPlan.guaranteed` is `false` when it is unknown.** `insights.rs:533`. Safe, but the interface cannot say so. Read.
14. **Two refreshes at once are not prevented.** `app/mod.rs:190-206`. The interface blocks it. The data stays right
    (reproduced); requests double, and one cancel stops both (read).
15. **A cancel that arrives before the refresh starts is lost.** `app/mod.rs:190-206`. Reproduced.
16. **`guaranteed: false` for a wish without saved pulls can be wrong** after a long pause. `analysis.rs:274-278`. Reproduced by the
    random accounts. As I understand it, this was a decision, so it is only noted.
17. **A Beginner pull marks the whole history as complete from the start**, also when it was made late. `analysis.rs:246`. Read.
18. **The luck text is not what is computed.** `odds.rs:217` says "fewer"; half of the ties are included. No 5★ in 50 pulls gives
    0.37, though nobody can have fewer.
19. **A load during a restore could keep old data in the cache.** `db/mod.rs:439-444`, `:470-517`. The restore number is read after
    the snapshot. It also needs the same account number and revision, so it is very unlikely. Fix: read it first. Read.
20. **A pull saved during a catalog update may stay unidentified in the file** until the next start. `db/mod.rs:285`. It is still
    shown correctly. Read.
21. **Departure Warp can be planned for up to 7 copies**, though it closes after 50 pulls. `insights.rs:519`. Read.
22. **Two game rules are simplified:** the Chronicled Wish is "any 5★" without its chosen path, and Capturing Radiance is a flat
    55% without its effect after several losses. `odds.rs:31-32`. Worth a sentence in the interface.
23. **Five Star Rail banners end at `03:59:59`** in `catalog/banners.json`, which looks like a time from another zone. Not from
    this branch. Not sure.
24. **`scripts/release_notes.py:165-172` counts `Shell::new` as a new command.** Reproduced.
25. **The planner's error for a wish the game does not have** says "no pull of it is certain to be a 5★". `insights.rs:526-530`.
26. **A server's error text is shown at any length.** `fetch.rs:717-724`. Read.
27. **The comment at `fetch.rs:402` is wrong** when an older mark exists: the channel is not read from the start. Harmless. Read.

## Earlier findings this task claims to close

| | Really closed? |
| --- | --- |
| D3 | Yes. The joining dates themselves are not checked. |
| D7 | Yes. A file with 20 recent pulls, then a normal refresh: 70 of 70. Finding 4 is a new way to the same loss. |
| D12 | Yes for the results. The interface still gets unconverted times (finding 5). |
| D13 | **Partly.** `get_pity` flags a counter above hard pity. The planner turns it into certainty (1), and smaller gaps are silent (3). |
| D14 | Yes. |
| D15 | Yes. |
| D16 | Yes, 55% from the 5.0 moment on every server. |
| D20 | Yes. They have odds and soft pity, copied from the ordinary warps. |
| P4 | Yes in design: worked out once, then kept. SPEEDLINE |

The rest of the cache is sound: it notices every write, never mixes accounts, and SQLite does not reuse account numbers.

## Verdicts

- **Does it meet the task?** Not yet. The calculations are correct, but in findings 1 to 3 the app states a certainty it does not
  have.
- **Is it ready to merge?** No. Fix 1 to 7, 9 and 10 first, and merge the change for 8. The minor ones can follow.

Counts: 3 critical, 7 important, 17 minor.
