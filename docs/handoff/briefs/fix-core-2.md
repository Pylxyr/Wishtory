# Data core, second round of fixes

The second review of your work is in two parts: `docs/handoff/review/r1a-rereview.md` (saving, importing, exporting: N1 to N22) and `docs/handoff/review/r1b-rereview.md` (numbers, download, contract). All of A1 to A20 and O1 are closed as they were written. What is new: **the upgrade drops real pulls**, and tells the
person that they were saved twice. The upgrade runs once for everybody, on histories that no server has any more.

`this-pc.md` and `skills.md` hold. Worktree `D:/wishtory-wt/core`, branch `wt/core`, from a207243.

## The rule above all others

**Doubt keeps the row.** A row is given up only when something proves that it is a copy; else both stay, and the person is told where it matters. A pull that stands there twice can be put right later; a pull that is gone cannot. Where a finding leaves you a choice, this decides it.
And what the app says about pulls it left out has to be true.

## Decisions, part A

| No. | Decision |
| :--- | :--- |
| N1, N2, N15 | One rule for the upgrade and for files of an older version, as the reviewer proposes: rows of one item are copies only when they differ in what the old versions compared (time, exact wish type, rarity, and the lower-cased name, or the number where there is no name). The director has checked `pull_signature` in v0.2.1, v0.4.0, v0.6.0-rc2, v0.7.2, v0.8.0 and 0.8.1: it is the same in all. For data below version 2 the present rule stays. `trial-of-the-fix.diff` in `docs/handoff/lab` is a sketch; write your own |
| The eight tests that fail then | They expect a row to go that no old version left behind as a copy. Give the second row a name in another language, as the reviewer says, and name each changed test in the report |
| N22 | As proposed: for old rows and files of an older version the name counts when the catalog knows it as another item than the number |
| N8 | As proposed: at the upgrade the old clock is checked against the ids of the game, and a row with such an id decides for itself when times are moved |
| N16 | A copy made before a restore goes only when a newer copy holds each of its pulls. However many that leaves |
| N20 | More than proposed: **every import can be undone.** A safety copy is made before each import, and before a refresh that is about to change or remove a saved pull. The result names it, so that the interface can offer "Undo import" for as long as nothing else has been written since. Copies before imports have a place of their own and push out no others |
| N5 | As proposed: whether ids are rounded is decided from the rows, and an id that ends like the UID is whole. Checked since on one real history, with the owner's yes and by counting only: in Star Rail and Zenless **every** id ends like the UID; in Genshin only a small part does, and nobody has looked why (rows from a Paimon.moe file have ids of Wishtory, also 19 digits long). So an ending like the UID speaks for an id of the game in all three games. **Another ending proves nothing in Genshin**: no row may be given up, or lose its id, because of it. Let the made-up ids of the random histories follow this |
| N6 | As proposed, both kinds |
| N12 | A rarity that a source stated wins over one that was worked out |
| N3, N4, N7 | Count: a second of one wish holds one pull or ten. More rows than that prove copies; as many or fewer prove nothing, and all stay. Where a file has more and it cannot be told which are the copies, all stay and the summary says so |
| N9, N10, N11, N14, N21 | As proposed. The place inside a ten-pull is the pity of a 5★ |
| N13 | A row with an id of the game is not removed because of the oldest second of a list |
| N17 | Readers are closed first and the log is written back when the app ends |
| N18, N19 | As proposed: two days ahead at most; the times of the server in a Paimon.moe file |
| A11 | An unknown item with a rarity nobody can read is counted in a message, not turned into a 3★ in silence |
| "What nothing can tell" | Three sentences at the import, each only when it applies: the time zone of the file does not fit the account's region; the pulls of a Zenless rerun channel were counted for the ordinary one; more pulls than the hard pity without a 5★ mean that pulls are missing. The last one also counts as a gap, so that no counter runs across it |

## The random histories

They found your faults and missed these, because they never play what leads there. Add what the reviewer lists under "What can happen to a person and is never played": above all an older version that read its sources **in any order** with the rule it really had, ids in the form the game gives them (also for a UID
that ends in 00), sources with a hole in a ten-pull, two kinds of ids in one file, filled-in ids, a wrong or missing rarity, a wrong clock left as it was. Add the two missing rules: what the app says about left-out pulls is true, and whatever was replaced is in one of the copies. Take out the two places
where the test excuses the fault (`random.rs:246`, `:722`).

Then run the reviewer's lab against your branch (`docs/handoff/lab/README.md`), which uses the real 0.8.1. **What has to come out: no history loses a pull, at the upgrade or in a file**, over at least 10,000 histories from numbers the reviewer did not use. Every history that keeps a double or a wrong place is either
fixed or explained in the report with its number.

## Decisions, part B

26 of B1 to B27 are closed, B8 lives in `wt/io`, and the two open times of B23 are right as they are. The odds are right to the last digit. What is left is about what goes into them. The rule here: **the app never says more than the saved pulls prove, and it does say what they prove.**

| No. | Decision |
| :--- | :--- |
| M1, M14 | How far a list goes back is worked out among wishes that are kept equally long. Star Rail: 24 months for the collaboration, 12 for the others, from the day the official post names; 180 days before that, and for the other two games as long as nothing official says more |
| M4 | `PoolPity` gets `complete_to`, the moment up to which this wish is known. The interface says "as of 10 March" when it is older than the newest refresh |
| M5 | The plan starts from the proven counter, with "at least"; the guarantee stays unknown |
| M6 | As proposed, for a short page and for an empty list: the pulls are saved, the mark stays, nothing is called complete, and the person is told which wish |
| M9 | As proposed: no toss counts in the record when it was unknown whether the 5★ was owed. The average has the same kind of fault below about 200 pulls. Not a cut-off: use an estimator that takes the runs without a beginning or an end for what they prove (Kaplan and Meier's way, for example), show with a simulation at 50, 100, 200, 400 and 1,000 pulls that it is not biased, and say in one sentence how a player can understand the number |
| M10 | **"Not known".** Where a source that says nothing about its coverage is silent in all wishes for more than 180 days, the stretch ends. It is wrong for people who really paused, and their next 5★ settles it; the other choice promises a guarantee that may not exist |
| M2, M3 | As proposed |
| M11 | As proposed: all 20 pulls, or Noelle among the first ten; all 50 for the Departure Warp |
| M12 | The `Date` of the server's answer, else the clock of the PC; a stretch never ends later than that |
| M13 | As proposed |
| M15 | A Departure Warp that is over is left out of the counters |
| M7, M8, M18 | As proposed |
| M16, `four_pity`, server time next to UTC | Say it in `contract.md` and in the comments of the contract |
| M17 | Look once for an official end of the collaboration. If there is none, it does not end in our list either; change the format of the list and what reads it, if that needs it |
| M19 | A test for each of the three rules. In the random histories the collaboration is kept twice as long |
| Shown end of a Star Rail banner in America | It ends at the latest when the next version opens on that server |
| Light Cones that may have joined the loss pool | Nobody could find a source. Such a loss before 4.7 stays open instead of being called a win |

## Raised to the best version (`standard.md`)

| What | The version we want |
| :--- | :--- |
| **A gap only the person can explain** (M10, and every gap that nothing proves) | The app asks the one who knows. `PoolPity` says from when to when pulls may be missing, and a command takes the answer "I made no pulls in that time". The stretch is then complete, the counter runs on, and the guarantee is known again. The answer is saved, survives an export and a backup, and falls when a pull from that time turns up or the numbers prove that pulls are missing; where they prove it already, the answer is not offered |
| **A history that does not open** | One press in place of moving files by hand: a call that works without an open history, puts the newest copy that is whole in its place in one step, keeps the damaged file beside it, and says before it does so from when that copy is and how many pulls it has |
| **The real 0.8.1 in the ordinary tests** | A small set of databases and exports that the real 0.8.1 has written, checked in as test data, with what has to come out of each: every finding of the lab, and the histories that failed. Made-up data only |
| **Large imports** | Look with a profiler where the 0.7 s for 50,000 pulls go, and take out what need not be. The same for `get_history`. Write down before and after |
| **The order inside `use_catalog`** | A test that holds the moment between the two steps open, so that turning them around is always noticed |
| **Folders the tests leave behind** | None, in `cloud` and `ops/releases` too |

If one of these needs more than a day's work or turns the design around, commit what stands and tell me before you go on.

## The order

1. What the upgrade does, because it happens once and to everybody: N1, N2, N15, N22, N8. Commit.
2. What can lose or double a pull later: N16, N20, M6, N5, N6, N12, N3, N4, N7. Commit.
3. What is said and not proven: M1, M4, M5, M9, M10. Commit.
4. The rest, and what was raised to the best version. Then the random histories and the lab.

If a decision turns out to be wrong when you try it, do what the two rules in bold ask for, and say so in the report.

## When you are done

The full checks; every fix seen failing without its rule; `docs/handoff/reports/core.md` brought up to date, with a table of this round and the first section for the owner corrected (point 1 no longer holds as it is written). List every change of `types.gen.ts` for the interface, and correct `contract.md`. Commit after every step, do not push.

## Decided on 26 December, after the builder's hand-over

- **M11:** as the builder found it. Only the whole Beginner banner (20 pulls, in Star Rail 50) proves the first day; Noelle among the first ten proves nothing about the second ten. Replaces what stands above. Where it stays open, the app asks the person (step 4).
- **M17:** the collaboration's `end` stays a clock in the list, in 2099, so that 0.8.1 can still read it; the core reads that as no end, and `BannerEntry.end` becomes `string | null`. The interface says nothing about an end then.
