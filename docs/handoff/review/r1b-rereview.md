# Data core, second review, part B: numbers, download, contract

Code: `D:/wishtory-wt/review-core` at a207243. Paths are relative to `crates/wishtory-core/src/`. The two verdicts are at the end.

My experiments are in `D:/wishtory-wt/review-core/e2e/out/rb/` (ignored by Git). The names in brackets are tests in `gaps_rb.rs` (append it to `db/tests/gaps.rs`; what they print is in `gaps_rb.txt`) and `fetch_tests_rb.rs` (put it in place of `fetch/tests.rs`). `check_odds.py`, `bias.py` and `break.py` run from there.

**In short:** 26 of the 27 old findings are addressed. B8 waits for the merge of `wt/io`, as planned. 19 new ones: none critical, 6 important (M1, M4, M5, M6, M9, M10), 13 minor. The arithmetic is right to the last digit. The faults left are about what goes into it: a hole nobody notices, or something known that is not used.

"Made by" says whether the harm is new or was there in 0.8.1. "Who" says who can run into it. The numbers are in the order I wrote them down.

## Findings

### A guarantee or a counter is stated that is not true

**M1. Star Rail: one old pull on the collaboration hides a hole of up to a year in every other warp.** Important. Sure about the code and the rule. Reproduced (`rb_collab_24_months`).
- Where: `db/coverage.rs:109-110`: "The list of one wish goes back as far as the list of any other." `reaches` is the oldest pull of **any** wish in the download.
- The rule: the game keeps Character, Light Cone, Stellar and Departure Warps for 12 months and the Fate[UBW] collaboration for **24** (official, "[New Tool] Warp Records", https://www.hoyolab.com/article/46452547). The collaboration was announced as "available long-term" (official, https://x.com/honkaistarrail/status/2073027730107514949).
- Smallest input: refresh in September 2025 with Himeko (a lost 50/50) and 30 more pulls. Next refresh in December 2026: 20 Character Warps of this month, and one collaboration warp of July 2025 that the server still has. The pulls from October 2025 to December 2025 are gone from the server.
- It says "50, guaranteed: yes, nothing missing". Without the one collaboration warp the same history gives "at least 20, not known", which is right. The plan then promises the featured character within 40 pulls; it can take up to 160.
- The same through a file: `add_file` takes the oldest pull of any wish for the beginning of all of them, so a file of another tool that asked the server for everything carries the same mistake.
- Fix: work out `reaches` from the pools that are kept equally long: the collaboration pools for themselves, the others for themselves. In files as well.
- Made by: the new version (0.8.1 looked for no holes at all and says "guaranteed" in both cases; by reading). Who: people who come back to Star Rail after more than a year and have pulled on the collaboration.

**M2. Twelve 3★ in a row are taken for possible.** Minor. Sure. Reproduced (`rb_ten_threes`).
- Where: `analysis.rs:31` (`LONGEST_FOUR_RUN` 12) and `:299`. The limit counts every pull that is not a 4★, a 5★ among them.
- Smallest input: a file with Jean, a 4★ and twelve times a 3★. A 4★ **or better** is certain in every ten, so pulls are missing. It says "13, guaranteed: yes".
- Fix: a second counter for 3★ in a row, which breaks at the tenth. Keep the 12 for the run with a 5★ in it.
- Made by: 0.8.1 did not look either. Who: files somebody has cut or put together.

**M3. A hole that is noticed late leaves the 5★ before it as if nothing were missing.** Minor. Sure. Reproduced (`rb_four_run_after_a_five`).
- Where: `analysis.rs:299-303`. The comment says "Somewhere since the last 5★ **or 4★**", but only the open run is broken off, not the 5★ made since the last 4★.
- Smallest input: Jean, a 4★, seven 3★, Navia, six 3★. Thirteen pulls without a 4★ prove a hole, and it may lie before Navia. She stays "9 pulls, exact, the guaranteed one", is the "earliest 5★" and counts in the average.
- Fix: when the 4★ run breaks, take `whole` and the result away from every 5★ since the last 4★.
- Made by: the new version for the claim "exact". Who: as M2.

**M4. A wish that could not be read keeps its old answer, and nothing in the answer says how old it is.** Important. Sure. Reproduced (`rb_wish_not_read`).
- Where: `insights.rs:310` (`pity`), `contract.md` "PoolPity".
- Smallest input: refresh in March with Jean and 30 pulls. In December the Character Wish fails (the summary names it once), the others are read. The Pity screen says "30, guaranteed: yes, nothing missing" from then on. Nine months of that wish were never looked at.
- The core knows it: the stretch of this pool ends in March, that of the others today. No field carries it.
- Fix: a field `complete_to` in `PoolPity` (the end of the last stretch), so that the interface can say "as of 10 March". It also serves people who have not refreshed for months.
- Made by: 0.8.1 did the same. The new version is the one that promises to say when something is not known.

**M5. The plan starts from nothing although the counter beside it knows better.** Important. Sure. Reproduced (`rb_plan_after_gap`).
- Where: `insights.rs:587` (`if run.is_broken() { 0 }`).
- Smallest input: a hole, then 75 pulls without a 5★. The Pity screen says "at least 75". The plan says 0.33% for the next pull and up to 180 pulls. The pulls since the hole are proven, so at most 15 are left to the next 5★ and 105 to the featured one, and the chance of the featured one on the next pull is at least 9%.
- This is "not known" said where the app does know, and two screens that contradict each other. Fix: start from `run.pity`; the guarantee stays unknown.
- Made by: the new version (0.8.1 took the counter). Who: everybody with a hole, or with a file older than the newest refresh.

### The download

**M6. A page that is too short loses pulls for good, and nothing is said.** Important for the harm; I know of no case where the server really did this. Sure. Reproduced with the pretend server (`rb_odd_answers`).
- Where: `fetch.rs:701` (`next_cursor`: fewer than 20 rows are the last page), `:596-690`, and `read_all`, which then moves the mark.
- Smallest input: the mark stands at pull 45. The server has 160 pulls now but answers once with only the ten newest. The refresh says "10 new", the wish counts as complete, and the mark moves to 160. The next refresh, with a healthy server, stops at its first page: 66 of 161 pulls are saved, **95 are missing for good**, and the wish is recorded as complete. The counter and the guarantee run across the hole.
- 0.8.1 healed itself here: it read on until a page had nothing new.
- The proof is there: the list ended and did not reach the mark, although the pull of the mark is days old and the games keep at least 180 days (`KEPT`).
- Fix: when a wish has a mark younger than `KEPT` and the list ends above it, treat the wish as one that could not be read: save the pulls, do not move the mark, record no stretch, and say so.
- An **empty** list, and `"data": {}`, are taken in the same way: "0 new", no warning, complete until now. That one heals at the next refresh, because the mark stays. The same check catches it.
- Made by: the new version for the loss.

**M7. One full stop is missing.** Minor. `fetch.rs` (`request_page`: `"empty response"`, `Failures::notes`). When the server answers without data, the person reads "The server returned an error: empty response Everything else was saved."

**M8. The first record decides whose history it is, even when it names nobody.** Minor. Sure, tried (`rb_no_uid`). `fetch.rs:519`: when the first record has no UID and the others do, the account is called "" and every other pull is thrown away in silence, while the marks say complete. `is_uid` exists and is asked in the importers only. Fix: ask it here too, and count rows of another UID as unreadable. Both versions do it. I know of no server that does.

### A number is out although nothing is claimed as certain

**M9. The 50/50 record makes nearly everybody look unlucky.** Important. Sure. Computed by simulation (`bias.py`, 12,000 histories for each row).
- Where: `insights.rs:517` (`featured_record`) with `analysis.rs:350` (`decide`).
- What goes wrong: when nobody knows whether a 5★ was owed, a featured one gets no result (right), but a lost one is counted as lost. So the first 5★ of every history that begins in the middle can only make the record worse, and so can the first one after every hole. The record is then shown next to the published chance (`odds`).
- Everybody together, wins of all tosses, when the real chance is 50% (75%):

  | Saved pulls | Character, app | Character, first one left out | Light Cone, app | first one left out |
  | ---: | ---: | ---: | ---: | ---: |
  | 100 | **27%** | 50% | **59%** | 75% |
  | 200 | 40% | 50% | 69% | 75% |
  | 400 | 45% | 50% | 72% | 75% |
  | 1,000 | 48% | 50% | 74% | 75% |
- Smallest input: one saved Himeko. The record says "0 of 1 won, at 50%". A saved featured character instead gives no record at all.
- Fix: keep the result "lost" in the history, but leave it out of the record when the state before it was unknown. The last column shows that this is enough. It is the same mistake as B7 (luck), which is closed for luck only.
- Made by: 0.8.1 did it too. Who: everybody whose history does not begin with a Beginner pull, which is nearly everybody.
- Smaller, the same kind: the average number of pulls per 5★ is 49 instead of 62.5 for a history of 100 pulls, because only short runs fit in. From 200 pulls on it is right. It stands beside `expected_pity`.

### More places where "known" and "not known" are mixed up

**M10. A silence of years inside one source is called complete.** Important. Sure about the code; whether it is true for a person nobody can know. Reproduced for a file (`rb_silence_in_a_file`); the upgrade does the same by reading (`db/coverage.rs:217`).
- Where: `db/coverage.rs:181` (`add_file`) and `:217` (`add_upgraded`): one stretch from the first to the last pull.
- Smallest input: one file with Jean and five pulls of January 2024, and six pulls of June 2026. No wish has a pull in the 29 months between. It says "11, guaranteed: yes, nothing missing".
- The games forget after 12 months at the latest (24 for the collaboration), and an old tool or 0.8.1 only had what was there when somebody refreshed. So a silence longer than that has two explanations: the person did not play, or nobody refreshed. The contract promises null "wherever it is not proven", and this is B3 again for everything that comes from 0.8.1.
- Fix: in a source that says nothing about its coverage, end the stretch where **all** wishes are silent for more than `KEPT`. The price is a "not known" for people who really paused; the next 5★ settles it.
- Made by: 0.8.1 as well. Who: people who upgrade or import and once went more than half a year to a year without a refresh.

**M11. The second ten of the Beginners' Wish are taken for the first day.** Minor. Sure. Reproduced (`rb_second_half_of_beginners`, `rb_one_beginner_pull`). (Left to me by part A.)
- Where: `analysis.rs:107` (`Start::new`): the oldest saved pull is a Beginner pull, so the history is complete from the first day.
- Smallest input: **one** pull of the Beginners' Wish and one of the Character Wish. It says: first 5★ "1 pull, exact, won", weapon wish "0, not guaranteed", luck counted from the first day.
- The wish has no end date and 20 pulls. Somebody who made ten in 2024 and ten in 2026 has only the second ten on the server.
- It can be told in Genshin: the first ten always hold Noelle, the second ten only "a 4★ or above" (official, https://www.hoyolab.com/article/19139). So the start is proven by all 20 pulls, or by Noelle among the first ten saved. For Star Rail's Departure Warp all 50 prove it; fewer do not.
- 0.8.1 did not claim it.

**M12. A clock that was ahead once hides later holes.** Minor. Sure. Reproduced (`rb_clock_ahead`).
- Where: `db/coverage.rs:106-108`. The comment covers a clock that is slow. With one that is far ahead at a single refresh, the stretch ends in the future, and every real hole up to that day is called complete. Tried with a clock at June 2027, pulls of January 2024 and new ones of December 2026: "30, guaranteed: yes".
- Fix: the answers of the server have a `Date` header; or never go further than the newest pull plus a day unless the last refresh agrees. Made by: the new version.

**M13. Rescreening pulls in another tool's file spoil the Exclusive Channel.** Minor, because I know of no tool that writes them. Sure. Reproduced (`rb_rescreening_in_a_file`).
- Where: `uigf/import.rs:489-497` keeps them on channel 2 (nothing else is possible), and `banners.rs:349-359` then judges them.
- Smallest input: a UIGF file with Yuzuha on 25 August 2026 as channel "2". She was on the Rescreening channel that day. It says "lost" and "guaranteed: yes" for the Exclusive Channel.
- Before Custom Search (28 July 2026) the same gives "not known", which is right.
- Fix: for a pull that did not come from the game's own list, an agent (or engine) that a Rescreening (Reverberation) period features at that moment gets no result and leaves the guarantee open. A refresh then puts it right, as it does now.
- Made by: 0.8.1 too. UIGF has no numbers for these channels (https://uigf.org/en/standards/uigf.html lists 1, 2, 3, 5), so a file of Wishtory that went through another tool loses them as well.

**M14. "Not known" for a wish that is known, because the games keep more than 180 days.** Minor. Sure about Star Rail; for the other two I found no official number.
- Where: `db/coverage.rs:20`. Reproduced (`rb_quiet_wish`): the last Light Cone Warp in November 2025, a Light Cone of the loss pool and 30 pulls since; refreshes in April and in December 2026. The server keeps 12 months, so its empty list proves that nothing came after April. The app says "0 at least, not known", and "30, guaranteed" is gone for good.
- A pull of any wish that is older than the April refresh and still on the server closes the hole, so only people who pulled little are hit. Fix: `KEPT` per game, 365 days for Star Rail.

**M15. The Departure Warp keeps counting after its end.** Minor. Sure. Reproduced (`rb_departure_over`).
- `get_pity` lists it with "40 of 50" and rates that end in a certain 5★, although it is closed after 50 pulls and makes only one 5★ certain. `is_over` knows, and `plan` refuses it for that reason, but `PoolPity` has no field for it.
- Fix: leave it out of `counters` when it is over, or send `over`. Made by: 0.8.1 showed it too.

**M16. Rescreening and Reverberation are planned as "any 5★".** Minor. Quite sure about the rule.
- The first S-Rank of each period **is** the one the person picked, and later ones follow the ordinary guarantee (official post, https://x.com/ZZZ_EN/status/2001989918646730753, and the wiki). A plan for one copy is right for the first S-Rank of a period. For two and more it is right only for "any S-Rank".
- `PullPlan.featured` is false there, which is honest, but `contract.md` ("What the interface has to say") names only the Chronicled Wish. The Standard, Bangboo and rerun channels belong in that line.

**M17. The collaboration of Star Rail ends in the list, not in the game.** Minor. Not sure. Not from this diff.
- `catalog/banners.json`, `hkrpg-collab-version-4-4`: 24 July to 4 September 2026. The official post says "will be available long-term after 2026/07/24 12:00 (server time)" (https://x.com/honkaistarrail/status/2073027730107514949), and I found no end. If it still runs, people without a pull there do not see its counters (`analysis.rs:497`). The first run (July 2025) is not in the list at all; its 5★ are still judged right.

**M18. A shortened key can be shown.** Minor; needs a server that shortens and quotes the key. Sure, tried (`rb_quote`).
- `fetch.rs:274` looks for whole runs of letters and digits. "bad key 9fJ2kQ0zAaBcDeFgHi..." is shown as it is when the run is longer than what was quoted. A real key has runs far longer than eight.
- What is shown is not enough to sign in, so this is about the promise, not about harm. Fix: look for the first and the last eight letters of every run, not for the whole run.

**M19. Three rules can be broken without a test noticing.** Minor. Sure, tried (`break.py`: 30 breaks, one at a time: 26 noticed by the ordinary tests, one more only by the random histories).
- The login key follows a redirect (`fetch.rs:311`, `.redirect(Policy::none())` taken out).
- The address with the key stays in the text of a network error (`error.rs:121`, `without_url` taken out). Both are right in the code. `wt/io` has tests for the first one (`net/mod.rs:770-815`); I saw none there for the second.
- `reaches` looks at the pulls of the other wishes (`db/coverage.rs:110`). The random histories do not notice it either, and their server keeps every wish for the same number of days, so they could not find M1. Give the collaboration pools twice as many days there.

## The three things part A left to me

| Question | Answer |
| :--- | :--- |
| The second ten of the Beginners' Wish look like the first | True, and it can be told in Genshin. See M11 |
| 100 pulls without a 5★ as proof of a hole | The app uses the proof: the counter starts again at the 90th pull (80th, 50th), says "at least", and the guarantee is "not known" (`analysis.rs:298`, tried in `rb_hundred_without`: 89 pulls "89, guaranteed", 90 pulls "at least 1, not known", 100 pulls "at least 11, not known"). Two things are missing: the person is not told at the import, and a hole proven by the 4★ is found late (M2, M3) |
| The rerun channels of Zenless have counters of their own | Right by the rules: the count runs on over the periods and is independent of the other channels (https://x.com/ZZZ_EN/status/2001989918646730753). For a download the split is right. For a file of another tool see M13, for the plan M16 |

## The numbers, worked out a second time

`check_odds.py` follows every plan pull by pull and counts every number of 5★ pull by pull. The core multiplies whole runs instead, so the two ways share nothing but the rules of the games. All 16 pools, 7 plans each (1 to 7 copies, counters from 0 to 60, with and without a guarantee) and 7 histories each for luck.

| What | Largest difference |
| :--- | ---: |
| Chance on every pull | 2e-14 |
| Plans, every entry of the curve, and the worst case | 3e-14 |
| Luck | 2e-14 |
| Average number of 5★ | 2e-13 |

| Kind of wish | Base / with the guarantee | Certain at | Rises from | Featured | One copy: half have it within / always within |
| :--- | :--- | ---: | ---: | :--- | :--- |
| Genshin character | 0.6 / 1.6% | 90 | 74 | 55% (50% before 5.0) | 80 / 180 |
| Genshin weapon | 0.7 / 1.85% | 80 | 63 | 37.5%, 50% with a guarantee carried over, then certain | 80 / 160 |
| Star Rail character, collaboration | 0.6 / 1.6% | 90 | 74 | 50% | 81 / 180 |
| Star Rail Light Cone, collaboration | 0.8 / 1.87% | 80 | 66 | 75% | 69 / 160 |
| Star Rail Departure Warp | 0.6% | 50 | none | any 5★ | 50 / 50 |
| Zenless agent | 0.6 / 1.6% | 90 | 74 | 50% | 81 / 180 |
| Zenless W-Engine | 1.0 / 2.0% | 80 | 65 | 75% | 67 / 160 |
| Zenless Bangboo, Reverberation | 1.0 / 2.0% | 80 | 65 | any S-Rank | 65 / 80 |
| Standard, Chronicled, Rescreening | 0.6 / 1.6% | 90 | 74 | any 5★ | 76 / 90 |

- The arithmetic is right. What is wrong is what goes in (M1, M5, M10) and one record (M9).
- What is certain or published: the three chances and the certain pull. The pull from which the chance rises is a figure of players' collections; no game states it. The step is chosen so that the published average comes out.
- Where the rules come from. Official: 55% with Capturing Radiance (https://www.hoyolab.com/article/32168979). By guides: one Fate Point since Genshin 5.0 (esports.gg, Genshin wiki), 0.6 / 1.6% and 90 for Zenless agents (Icy Veins), 1% and 80 for W-Engines (Game8), 50% and 75% for the collaboration. From my own knowledge, and I found no page to name: 1.85% (Genshin weapons), 1.87% (Light Cones), 2.0% (W-Engines, Bangboo). One look at the details page in each game settles these.

## The findings B1 to B27

"Broken" means that I broke the rule in my copy and the named test failed (`break.py`, one rule at a time). Tests are named without their module.

| # | Verdict | Where | What shows it |
| :--- | :--- | :--- | :--- |
| B1 | ADDRESSED | `insights.rs:587` | A counter beyond the certain pull is no longer planned as 89 of 90. It went too far the other way: M5 |
| B2 | ADDRESSED | `odds.rs:93` | 37.5%, then 50% or certain. My own calculation agrees to 3e-14 |
| B3 | ADDRESSED as written | `db/coverage.rs`, `analysis.rs:134`, `:278` | Its input gives "at least 20, not known". Ways around it that are left: M1, M6, M10, M12 |
| B4 | ADDRESSED | `db/mod.rs:349` | Part A (A4) |
| B5 | ADDRESSED | `banners.rs:71`, `contract.rs:132` | Broken twice (no conversion; version start read as server time): `a_banner_opens_at_the_moment_it_opens_on_the_accounts_server` fails both times. Three zones worked out by hand for 4.5 and 4.6: right |
| B6 | ADDRESSED | `banners.rs:330-361`, `analysis.rs:350` | Broken twice: "fits nowhere is featured" fails 3 tests, "unknown is featured" fails `a_five_star_that_fits_neither_its_banner_nor_the_loss_pool_is_left_open` (the second test, not tried by the builder) |
| B7 | ADDRESSED | `analysis.rs:258`, `:321`, `insights.rs:509` | Broken twice (from the first saved pull; first 5★ counted): both named tests fail. The same mistake is still in the 50/50 record: M9 |
| B8 | **NOT ADDRESSED here** | `fetch.rs` (`request_page`) | Known and planned: it is in `wt/io` (b7e63ae: five tries, longer pauses, broken answers too; test `a_page_whose_connection_broke_off_is_asked_for_again`). I read it and did not run it. **When merging:** that branch still has the old key check (`is_quoted_in`, `fetch.rs:270`) and shows the server's words at any length. The `quote` of this branch has to win, or B9 and B26 come back |
| B9 | ADDRESSED | `fetch.rs:274` | The first review's encoded key is not shown. Two harmless forms are left: M18 |
| B10 | ADDRESSED | four tests | I broke three of the four again (an unknown guarantee planned as certain, a cancel that does nothing, a version start read as server time): each noticed. The fourth, newer game data, is read |
| B11 | ADDRESSED | `fetch.rs:462-490` | `a_wish_that_fails_does_not_keep_the_others_out`; read |
| B12 | ADDRESSED | `insights.rs:316`, `:593` | Broken in both places: `a_plan_promises_nothing_when_pulls_are_missing` and two tests of the counters fail |
| B13 | ADDRESSED | `insights.rs:595` | Broken ("false when unknown"): the same test fails |
| B14 | ADDRESSED | `app/running.rs:36` | Broken: `a_second_refresh_is_refused_while_one_runs` and `a_second_refresh_waits_for_the_first` fail |
| B15 | ADDRESSED | `app/running.rs:59-72` | Read, and its test |
| B16 | ADDRESSED | `analysis.rs:268`, `:313` | Broken: `a_pool_without_pulls_is_known_to_be_empty_only_when_the_history_is_complete` (the first test, not tried by the builder) and three more fail |
| B17 | ADDRESSED as written | `analysis.rs:108`, `:408` | Broken ("any Beginner pull"): only `beginner_pulls_prove_a_complete_start_only_as_the_oldest_ones` fails, as it should. The second ten: M11 |
| B18 | ADDRESSED | `odds.rs:236` | The text says what is computed |
| B19 | ADDRESSED | `db/mod.rs:535-570` | Part A (A17) |
| B20 | ADDRESSED | `db/mod.rs:357`, `:368` | Part A |
| B21 | ADDRESSED | `insights.rs:573-585` | Broken twice (seven copies; planned after the end): `the_departure_warp_is_planned_for_its_one_certain_five_star` fails both times. The counter of the same warp is not: M15 |
| B22 | ADDRESSED | `contract.md` | Both are named. One line is missing there: M16 |
| B23 | ADDRESSED for three; two **settled below** | `catalog/banners.json:293`, `:300` | See the next section |
| B24 | ADDRESSED | `scripts/release_notes.py:168` | Broken (old pattern): `test_methods_are_not_api_functions` fails. 19 tests pass |
| B25 | ADDRESSED | `insights.rs:564` | Its own words, read |
| B26 | ADDRESSED | `fetch.rs:275` | 200 letters, tested |
| B27 | ADDRESSED | `fetch.rs:408` | The comment is right now |

26 of 27 are addressed. B8 waits for the merge of `wt/io`.

## B23: the two open times

| Banner | Listed end | Official |
| :--- | :--- | :--- |
| 4.5 Phase II | 2026-09-28 03:59:59 | **2026/09/28 03:59 (server time)**, HonkaiSR Official: https://www.hoyolab.com/article/46634922. Phase I until 2026/09/12 11:59: https://www.hoyolab.com/article/46439490 |
| 4.2 Phase II | 2026-06-01 03:59:59 | I did not find the notice itself. A repost of it says "2026年5月13日12:00至6月1日03:59" (https://www.taptap.cn/moment/803042837066156900). The official update notes end other events of 4.2 on 2026/06/01 03:59 and the version on 2026/06/01 06:00 (UTC+8): https://www.hoyolab.com/article/44742273 |

- So both listed times are right, and no change of the list is needed.
- One sentence of the report is not right: "before the next version opens either way". In America the next version opens at 22:00 on the evening before (11:00 in UTC+8). There the old banner ends **6 hours after** the new one has opened, in Europe one second before. Tried for America at 23:00 on 27 September (`rb_two_versions_at_once`): results are judged right, only the shown end is late. Nobody pulls in the hours before, because the servers are down from 06:00 (UTC+8).
- If the shown end should be right, let a Star Rail banner end when a later version opens on that server.

## Every way a pull can be missing, and every number that depends on it

| | Counter | Guarantee | Plan | Luck, average, run chart, earliest and latest | 50/50 record |
| :--- | :--- | :--- | :--- | :--- | :--- |
| History begins in the middle | "at least" | not known until a 5★ settles it | from the counter, "at least" | first run left out | **M9** |
| Hole between two sources or refreshes | starts again, "at least" | not known | **M5** | broken run left out | **M9** |
| Hole in the same place, but Star Rail with a collaboration pull | **M1** | **M1** | **M1** | **M1** | **M1** |
| Hole inside one source (0.8.1, a file) | **M10**, unless 90 pulls or 13 without a 4★ prove it | same | same | same | same |
| One record that cannot be read | starts again at its second | not known | **M5** | right | **M9** |
| A wish that could not be read this time | **M4** | **M4** | **M4** | right for the time they cover | right |
| The server's list ends too early | **M6** | **M6** | **M6** | **M6** | **M6** |
| An item nobody can place | right | not known | counts on nothing | right | left out |

"Not known" although the app knows: the plan after a hole (M5), wishes with few pulls (M14). Copies in `collection` and the totals count saved pulls and say so in the contract.

## The download

| What happens | What is saved | Said |
| :--- | :--- | :--- |
| One wish fails (error, broken answer, web page instead of an answer) | The others whole, of this one nothing; its mark stays | Yes, by name |
| The key expires half way | What was read whole before | Yes, with every wish that is missing |
| No connection for two wishes in a row | What was read whole before | Yes |
| Cancelled at any moment before the saving begins | Nothing | Ends as cancelled |
| The history is deleted, cleared or replaced meanwhile | Nothing | Ends as cancelled |
| One record cannot be read | All others; the mark stays, and the counter starts again there | "1 pull could not be read" |
| `data` is missing | As a failed wish | Yes, with M7 |
| An empty list, or `data` without a list | Nothing new, and it counts as complete | **No** (M6), heals next time |
| A last page that comes too early | The short part, and it counts as complete | **No, and the rest is lost** (M6) |
| The first record has no UID | One pull of an account called "" | **No** (M8) |

- Tried with the pretend server: the last four rows, and the builder's 13 tests for the others, which I read.
- The login key: I looked at every place where a text is made from a request or an answer (`fetch.rs`, `error.rs`, `ops/refresh.rs`). Progress lines, warnings, errors and log lines carry no address, and the server's words pass `quote`. One harmless form is left (M18).

## The contract

I compared every field of `types.gen.ts` that this diff changed, and those they stand next to, with the code that fills it. **They say what the code does**, with these exceptions:

| Field | What is missing or not right |
| :--- | :--- |
| `PoolPity` | Nothing says up to when the wish was read (M4), or that the warp is over (M15) |
| `PullPlan.pity`, `.incomplete` | As described, but the description is the fault (M5) |
| `FeaturedRecord.odds` | "The chance the wins are measured against": they cannot be, as long as M9 stands |
| `PullPlan.featured` | False for Standard, Bangboo, Rescreening and Reverberation too; `contract.md` names only the Chronicled Wish (M16) |
| `four_pity` | Can be 10 and more: a 5★ on the tenth pull pushes the 4★ back. The interface must not draw it as "of 10" without a limit. Not said |
| `time`, `first`, `last`, `day` | On the server's clock, while `BannerEntry.start` and `end` are UTC since this diff. No comment says so for the pulls. Whoever compares the two needs the time zone of the account |

"`pity` never reaches hard pity" holds: 89 is the most (tried). The generated file agrees with the Rust types (the test behind `npm run types:check` passes).

## Not looked at, and not settled

- **Light Cones in Star Rail's loss pool.** The rules let Seele, Blade and Fu Xuan (3.2) and Yunli, Argenti and Silver Wolf (4.2) come from a lost 50/50, but none of their Light Cones (`catalog/rules.json`). I found no source that says whether the Light Cones joined too. If they did, such a loss before version 4.7, from which on the list has Light Cone banners, would be called a win and clear the guarantee (`banners.rs:361`). Worth one look at the details page in the game.
- **How long Genshin and Zenless keep pulls today.** No official number found. M10 and M14 depend on it.
- Which agents Custom Search offers. `banners.rs:349` takes every agent who is not live for a possible loss.
- The two posts on x.com were read through a search engine, because the site does not answer automated reading. The HoYoLAB post on how long warps are kept, and those for 4.5, were read themselves.
- `wt/io` was read for B8 only and not run. `src-tauri` was not built. No real server, no real account and no real data were used, and the desktop app was not started.
- The random histories ran in their ordinary form (16 of them), and only for the two rules of M19.

## Verdicts

- **Does it meet the task?** Yes for the list: 26 of 27 are closed, 1 is closed elsewhere, and every fix of the list that I broke on purpose was noticed. Not fully for its aim, that nothing is said for certain that is not: M1, M6 and M10 are left.
- **Is it ready to merge?** Not yet. M1, M5, M6 and M9 come first. Each is a change of a few lines in one place. M4 adds a field, so it should come before the interface is built on the contract. M10 needs a decision: "not known" for people who really paused, or "guaranteed" for some who are not. After that, merge `wt/io` for B8 and keep the `quote` of this branch. The minor ones can follow.
