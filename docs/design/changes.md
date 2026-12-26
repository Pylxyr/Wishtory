# What the motion and layout pass changed

25 December 2026. Checked: the spec (`spec.md`) and the code of the foundation (`wt/ui`, 11b0559), Settings (`wt/settings`, 5e258ec), History (`wt/history`, 6b7d313) and the Overview as it stood that day. "Before" is the design of 22 December or that code. The spec already says what stands under "After";
the code follows in the task named in the last column.

## Measured

In Edge, on the mock, with late answers (`?slow=1`), at 1440 by 900 and 960 by 1008. Positions in pixels.

| What was tried | Result |
| :--- | :--- |
| Refresh, from the click to its end | The whole page goes from 72 down to 128 and back up to 72. In the real app the way back comes after many seconds, under the pointer |
| Settings, opened | The facts of the catalog go from 348 to 629 when a waiting update arrives, 2.3 s after the start. Sum of shifts 0.078 at 1440 and 0.147 at 960 |
| Every page, opened | The page tabs move to the right by 2, 9 and 13 when the font arrives. The same in the account button, by 5 |
| History, opened | The buttons of the filter and the count move left by 34 when the count is there |
| `Ctrl+2` | Starts one view transition. A key should start none |
| A second message while a first one stands | The first one stays as it is (opacity 1 in every frame). I had expected it to arrive again; it does not |
| Import, Accounts, About | Nothing but the font |

Not measured here: the Overview (its builder does, with the same script), menus and dialogs interrupted with a real pointer (`interrupt-ui`, in the polish task), and frame times on the real screen.

## Motion (emil-design-eng, review-animations, interrupt-ui, animation-performance)

| Before | After | Why | Where |
| :--- | :--- | :--- | :--- |
| What leaves uses `--ease-in` (`tokens.css:55`, `transitions.css:10`, `23`, `29`) | `--ease-out`, shorter than the way in; the token goes | A slow start is exactly where the eye is | polish |
| `bloom` with the browser's own `ease-out` (`transitions.css:19`) | `var(--ease-out)` | The built-in one is too weak to look meant | polish |
| Changing game or page by a key plays the full move | At once | Somebody who uses keys does it all day; movement makes them wait | polish |
| Menus, "Why?", lists, dialogs, side panel, tooltips and toasts come with `@keyframes` and are simply gone when they close | Transitions with `@starting-style`, and a shorter way out | A transition turns round where it is, a keyframe starts again. What comes from a place should go back to it | polish |
| Menus and lists slide down by 0.25 rem | They grow from their button, each game in its own hand | They belong to that button, and the games differ here too | polish |
| Tooltips fade only | From 0.97 at their control, 125 ms; the next one beside it at once | A pure fade comes from nowhere. Going along a row of icons should not wait each time | polish |
| Shade of a dialog that closes | Lets clicks through as soon as closing starts | A click must never be lost | polish |
| Spinner in a button turns in 900 ms | 600 ms | The same wait feels shorter | polish |
| Reduced motion and "Show animations" off are one thing: everything at 0 s | The system's setting keeps fades up to 150 ms and drops movement; the app's own switch turns off all of it | Gentler is what it asks for; somebody who switches it off in the app means off | polish |
| The art leans through a CSS variable on the stage that every element below inherits (`Overview.svelte:88`, `Figures.svelte:73`, `ArtPrint.svelte:41`) | `translate` written on the figures themselves, by a soft spring that stops when it has arrived | Every move of the pointer makes the browser work out the styles of all that stands on the stage, the ticks of the dial included | Overview |
| `will-change: opacity` on every picture (`Art.svelte:109` there) | Only if a measured frame needs it | Up to five large layers held in memory for nothing | Overview |
| The dial takes 700 ms for every change | 700 after a refresh, 300 for another pool, at once by a key | Pools are changed many times in one visit | Overview, foundation (`countUp`) |
| Rows of lists fade their pictures in | Only the first time a picture is ever shown | Scrolling back would flicker | History |
| A new 5★ leaves by itself after 2.5 s | It stays until the person goes on; going on works at once, also halfway | People take pictures of it, and a moment that runs away is none | Refresh and reveal |

Kept as it is, on purpose: `cubic-bezier(0.16, 1, 0.3, 1)` as `--ease-out` (strong, and used everywhere); 200 ms for pages and 300 ms for games; the 900 ms of the backdrop when a game is entered, because nobody waits for it; the hard steps of Zenless, which move and do not flash.

## Layout (fix-layout-shift)

| How bad | Before | After | Why | Where |
| :--- | :--- | :--- | :--- | :--- |
| Mis-tap | A strip above the page while a refresh runs | Progress and Cancel in the place of the Refresh button | Nothing moves, and the answer is where the finger was | polish |
| Mis-tap | A waiting catalog update opens in full by itself | One line of fixed height, "An update is waiting. It reads 1 saved pull differently", with "Show what changes" | The page can be used before the answer is there | Settings |
| Mis-tap | A message nobody asked for may push the page at any time | It comes with the first content or with the next change of page; a dot until then | Nobody expects it, so nobody waits with the click | polish |
| Jump | Text is measured before its font is there | The window shows itself (`window_ready`) once the fonts are loaded, all three display faces included; in a browser they are preloaded | They lie on the same disk, so this costs a few milliseconds. The other two are for the first change of game | polish |
| Jump | The count of History takes its room when it arrives | Its room is there from the start, as wide as the largest count | | History |
| Jump | Opening an item in the Collection would make the wall narrower | The stage has its place from the start | | Collection |

What stays: a strip that says that a refresh failed still moves the page by 56 px. The person has just asked and waits for it, it is rare, and it carries a button that must not lie over anything. It comes as a page change does, in 200 ms.
