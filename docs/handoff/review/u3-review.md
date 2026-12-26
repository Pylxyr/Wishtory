# Review of the Overview (U3)

Commit 619a0bb against 11b0559. **0 must, 6 should.** Pictures: `D:/wishtory-wt/overview/e2e/out/review/`.

**Does it do the job?** Yes. What it claims fits the saved pulls in every state I tried, and nothing keeps it from being joined. The six below are worth correcting first.
**Can others build on it?** Yes. The two traps are 5 and 6.

## Findings

1. **should** · `src/features/overview/Figures.svelte:83` with `PoolStage.svelte:54` · `b-genshin-1440x900.png`, `n-genshin-1280x720.png`, `p-genshin-1280.png`
   - **What happens:** Text lies on the art, which `.ux-profile.md` bans. For somebody without saved pulls the step numbers "1" and "2" stand on the edge of the picture. With an unknown guarantee the sentences begin on it as well. This is in Genshin from 1280x720 to 1536x864, so on the first page a new user sees. In Zenless the place overlaps as much, but the two figures of now do not fill it.
   - **Cause:** The art reaches 34 px over its place, and the gap to the text is 24 px. The lean adds up to 6 px more.
   - **Correction:** Where the text begins at the edge of its column (`.instead` and `.prose`), make the gap wider than the reach, or let the art not reach on that side.
   - Seen; 10 px measured.

2. **should** · `src/features/overview/Numbers.svelte:59` · `acc-wi-char.png`, `m-zenless15-1100x700.png`
   - **What happens:** In Zenless the answer breaks inside the rank: "18% chance of the featured S-", and "Rank" on the next line. It happens where the words stand as sentences (pulls missing, guarantee unknown), at 960x1008, 1100x700 and 1280x720.
   - **Correction:** Keep the rank on one line, as `Guarantee.svelte:19` already does with `.rank`. One small shared piece for a rank in a sentence would cover the 4★ line too.
   - Seen.

3. **should** · `src/features/overview/PoolStage.svelte:50` · `a-star_rail-640x480.png`
   - **What happens:** In the smallest window with more than two on the stage (Star Rail, four characters) the figures fill the window. The dial, the guarantee and the field for saved pulls are below the fold. The design says for this size: "dial and answer first, then the figures". Only the page for beginners follows that.
   - **Correction:** Give a crowded stage the same order that `.instead` has there.
   - Seen.

4. **should** · `src/lib/ui/leave.ts:58-61`, `src/lib/ui/Art.svelte:50,78` · `race.mjs pool`
   - **What happens:** On a first visit with a slow connection the last pool's faces stay under the new pool's names. The wait of 400 ms starts anew with every change, so quick clicking keeps them longer. Anastasya and Danica stood under "Weapon" and then "Standard" for about half a second. The job says never a face under another name. Once the pictures were fetched it does not happen.
   - **Correction:** Count the 400 ms from the first change that is still waiting, not from the last one.
   - Seen, with pictures that came 1.2 s late.

5. **should** · `src/lib/ui/NumberField.svelte:56` with `src/styles/fields.css:6`
   - **What happens:** The width of the field and the general `.field .control { width: 100% }` weigh the same, so only the order of the style files decides. The app has the right order. A production build with the mock has the other one: the field is 245 px wide and "pulls saved" falls to a second line. Whoever judges a page by such a build sees a fault that is not there, and splitting the app's styles would bring it into the app.
   - **Correction:** Make the field's own rule the stronger one, for example `.number .control`.
   - Seen in a plain `VITE_MOCK=1` build. All pictures here are from a build with the app's order.

6. **should** · `src/lib/ui/leave.ts:11,15`, `src/lib/ui/Art.svelte:63` with `src/styles/tokens.css:54-55`
   - **What happens:** The length and the curve of the change between pictures are written twice, as `--calm` and `--ease-out` and again as `MELT` and `COMES`. `LEAVING` (250) has to be longer than both and does not say so. Whoever changes the tokens gets pictures that leave and come at different speeds, and nothing tells them.
   - **Correction:** One source for the scripts, read from the tokens or kept next to them, with `LEAVING` worked out from it.
   - Read, not seen.

## Good, and must stay

- **The claims.** "At least", "Not known yet", "at most" and "Some of your pulls here are missing" stand exactly where the pulls prove no more. The chance never says 100% for nearly.
- **Changes.** Pool, account and game changed within a second, with slow answers and slow pictures: never another account's number, dial, chance or saved pulls, and it always ends on the last click.
- **Motion.** Interrupted early, late and five times in a second, no picture jumps and no hole shows. Keys, "Show animations" off and reduced motion change at once.
- **The look.** Three games that look like themselves, the figures large and unboxed, the dial readable at every size.
- **The strip.** Five and six pools stay in one row from 960 up, and no tab moves away from under the mouse.
- **Rough conditions.** Offline, failing and slow answers, no banners, a banner that ends while the page is open, 0 and 50,000 pulls: always a sensible page, no errors.
- **Keyboard.** Everything can be reached, the focus shows, and choosing a stage beside takes the focus to its tab.
- **`stage.ts`.** Plain rules in one place, readable without the story behind them.

## Speed

One look in a visible window of 2552x1308 at 185 Hz with 50,000 pulls, no `cargo` or `rustc` running:

- **Change of pool:** 27 changes, and in the middle one no frame took longer than usual (5.6 ms). One took 38 ms, the first after the start. Nothing stutters or comes late.
- **Change of game:** one frame of about 16 ms at the click.
- **First change to Star Rail in a new browser profile:** it stands still once for about 0.2 to 0.3 s. It is gone from the second start on, and it is there from History too, so it does not belong to this page.

This measures frames, not the cost in script, so it does not repeat the builder's 13 ms.

## Not looked at

- The desktop app itself and real saved pulls. All of this is Edge with the mock.
- A real Windows contrast theme (emulated here) and a real screen reader (names and roles only).
- Windows larger than 3840x2160.

## Second look

Commit 9362361 against 619a0bb. **All six are corrected. One correction broke a sentence (7), one moves the dial (8).** The Overview is finished once 7 is corrected. Pictures: `S2-a.png`, `S2-b.png`, `S3.png`, `S4.png`.

| Finding | | What I saw |
| :--- | :--- | :--- |
| 1. Text on the art | Corrected | No word on the art in three games at 1280x720, 1440x900 and 1536x864, without pulls and with an unknown guarantee. The narrower art cannot be told from before, up to 3440x1440 |
| 2. Broken rank | Corrected | "20% chance of the featured S-Rank" is whole at 960x1008, 1100x700 and 1280x720. But see 7 |
| 3. Order at 640x480 | Corrected | Dial, answer and field come first. In 640x1040 and 700x1100 it helps too: the dial of the light cones was below the window there. But see 8 |
| 4. Faces under other names | Corrected | With slow pictures the last faces began to go about 400 ms after the first click, over two changes |
| 5. Width of the field | Corrected | 68 px and one line in the build that showed 245 px |
| 6. Length and curve twice | Corrected | Read: the tokens are the only source. Interrupted changes are as smooth as before |

7. **must** · `src/lib/ui/Ranked.svelte:11`, seen in `Numbers.svelte:77` · `none-genshin-1440.png`, `none-zenless-1440.png`
   - **What happens:** "No 5★ from here is saved yet." stands on three lines: "No", "5★", "from here is saved yet." Everybody sees it in every pool that gave no 5★ yet. I saw it in Genshin and Zenless, from 640x480 to 1920x1080; Star Rail uses the same line.
   - **Cause:** `Ranked` puts loose text and a `span` side by side. The paragraph is a grid, so each of them becomes a line of its own.
   - **Correction:** Let `Ranked` put its sentence into one element. Then no later page falls into the same trap.
   - Seen.

8. **should** · `src/features/overview/PoolStage.svelte:73` · `new-sw0-800.png`, `new-sw2-800.png`
   - **What happens:** In a window of 800x1000 the dial and the field jump 500 px when the pool changes from Character to Stellar, because only the crowd stands below the dial. Before, they stayed in their place, and everything was in sight without scrolling.
   - **Correction:** Use the new order only where the page scrolls: in low windows, and where every banner has a line of its own.
   - Seen.

While the owner's game was running, and for some minutes after, the page crashed several times in my test browser, each time with the build before the corrections. I did not find the cause, and it did not come back. The corrected build took 246 changes of pool in a minute without a crash, and its memory did not grow.
