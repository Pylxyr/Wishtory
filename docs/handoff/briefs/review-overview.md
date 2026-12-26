# Review of the Overview

One reviewer. [review.md](review.md) says what counts and how; this page says what is special here. The change is `git -C D:/wishtory-wt/overview diff 11b0559 619a0bb`: about 900 lines of page and 800 of shared parts. `src/data/icons.json` is generated, leave it out; of the checks in `e2e/` read only what you doubt.

**Read:** `docs/design/spec.md`: "For every screen", "4. Overview", "Motion". `reports/overview.md`: "Where it stands", "What the page is made of", "Decisions", "To decide". The plan's "Task U3".

**Look first at**
- What the page claims: "At least", "Not known yet" and nothing at all are three different answers, and each has to fit the saved pulls.
- Pool, game and account changed within a second, with slow pictures: never another account's number, never a face under another name.
- The parts that History, Collection and the reveal will use too: `Art`, `ArtEmblem`, `Dial`, `leave.ts`, `ahead.ts`, `stage.ts`. Can the next person use them without knowing their story?

- The strip, `PoolTab.svelte` and `Overview.svelte`: the newest code. Five and six pools, low windows and those from 960 to 1100 wide, Star Rail with both collaborations.
- The cost of a change of pool: 13 ms in the middle beside a Rust build, 7.8 before. Measure it once, only while no `cargo` or `rustc` runs; otherwise say so and leave it to the director.

Port 1492, a build of that commit, output in `e2e/out/review/`. Never start the desktop app. Findings go to `D:/Wishtory/docs/handoff/review/u3-review.md`.
