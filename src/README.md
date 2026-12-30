# The interface

Svelte 5 with runes, TypeScript and plain CSS. No router, no component library, no global style names to learn beyond the tokens.

## Where things live

| Folder | What is in it |
| :--- | :--- |
| `App.svelte`, `shell/` | The frame around every page: game rail, page bar, account menu, the message above the page, the outline while a page loads, shortcuts |
| `features/<page>/` | One folder per page, and `refresh/` for the link dialog. Parts only one page needs stay in its folder |
| `lib/ui/` | Primitives every page shares |
| `lib/state/` | Stores: what the app knows and which page is open |
| `lib/domain/` | Rules without a screen: pity, banner times, search, CSV, themes, picture addresses. Pure functions with tests |
| `lib/backend/` | One typed function per Rust command. `types.gen.ts` is generated from Rust: never edit it. `mock/` answers in its place in a browser |
| `lib/motion/` | `navigate`, `countUp`, `motionOn` |
| `lib/scene/` | The live backdrop |
| `styles/` | Tokens, what each game changes, page transitions |
| `dev/` | The gallery, only on the mock |

Imports go one way: `features` and `shell` use `ui` and `state`, `state` uses `domain` and `backend`, and `domain` uses nothing but types.

## Run and test

```bash
VITE_MOCK=1 npx vite --port 1481 --strictPort   # the whole interface in a browser, on the mock
npm run check                                   # types and Svelte warnings; both must be zero
npm run web:test                                # Vitest: domain, stores and the mock
npm run e2e:shell                               # a real browser: switching, keyboard, focus, refresh, every window size
```

The mock answers every command from the real catalog and a made-up history. Choose what it plays in the address:

| Address | Effect |
| :--- | :--- |
| `?gallery` | Every primitive in every state, instead of the pages |
| `?pulls=0`, `1`, `220`, `50000` | Pulls on each game's first account |
| `?accounts=0` | The first start, without any account |
| `?start=fails` | A start that fails with the longest thing the Rust side can have to say; "Try again" works |
| `?seed=3` | Other pulls; the same number always gives the same ones |
| `?slow=1` | Late answers in the wrong order. Try every page with it |
| `?cloud=ready`, `expired`, `passphrase_mismatch`, `passphrase_undecided` | The state cloud backup starts in |
| `?day=2026-09-01` | The day of the banner schedule that is today. On this one a rerun period is open, so Zenless has two pools more |
| `?upgraded=120` | The notice about pulls that had been saved twice and were removed |
| `?repeats=12` | The next refresh finds out that a file had added 12 pulls twice, and removes them |

A history does not always tell everything, and a page has to be right with all of these. Pick the account in the account menu:

| To see | Open |
| :--- | :--- |
| A history from the first day on, with the next 5★ guaranteed | Genshin, Lumine |
| A counter that is a minimum (`at_least`), and nobody knows if the next 5★ is guaranteed | Genshin, Aether, the weapon wish. The saved history begins in the middle of a run |
| A time only the person knows about (`gaps`), which `answer_gap` settles for every pool | Genshin, Aether, the weapon wish: before the first saved pull. Star Rail, Caelus, the character warp: between two files, and with "I made no pulls in that time" the next 5★ is guaranteed |
| The first saved 5★ took "at least" so many, and has no result | Genshin, Aether, the character wish |
| Soft pity | Star Rail, Stelle, the character warp |
| Banners that run without a known end (`end` is `null`), two at once | Star Rail, any account, the collaboration warp |
| An account without a nickname and without a pull | Star Rail, the second one |
| Items that are not in the catalog yet, so without an id and a picture | Zenless, Belle, the Bangboo channel |
| Pulls missing since the last 5★, which the saved ones show themselves, so nobody is asked (`incomplete` and `at_least`, no `gaps`) and History has a line there (`holes`): the plan starts from the pulls after them | Zenless, Wise, the exclusive channel |
| Pulls missing long ago (`incomplete` alone): only averages, luck, one 5★ and the line in History show it | Zenless, Wise, the W-Engine channel |
| Safety copies: one with only 10 pulls, and one that cannot be read (`pulls` is `null`) | Accounts or Settings, the third and the last copy |
| An export that leaves pulls out | Import and export, the Paimon.moe format: 3 are left out. Any other leaves out none |

A test can replace one answer and see what was called:

```ts
window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history could not be read.' }; } };
window.__wishtoryCalls; // [{ cmd: 'list_accounts', args: undefined }, …]
```

A test of a store is named `*.svelte.test.ts`, so that runes work in it.

`e2e/harness.mjs` opens a page in all fifteen windows of `SIZES` at once, from 640 by 480 to 5120 by 1440, and says what does not fit: text cut off or lying over other text, anything out of the window or scrolling sideways. Every page has such a check:

```js
import assert from 'node:assert/strict';
import { atEverySize, startApp } from './harness.mjs';

const app = await startApp();
assert.deepEqual(await atEverySize(app.url, {
  store: { 'wishtory.game': 'zenless', 'wishtory.page': 'overview' },
  oneScreen: true,             // the page must fit without scrolling
  shots: 'e2e/out/overview'    // a picture of each: overview-640x480.png, …
}), []);
app.stop();
```

`query` is the mock's address, `prefs` are saved choices, and `act: async (page) => {…}` opens something first, such as a dialog. In a test with a window of its own, `misfits(page)` says the same about what is on screen. Both also find text with more than 80 letters on a line and text that is centred over more than one, also where several boxes make up the line, and what stands in a `textarea`.

Every window shows the real pictures of the games. `e2e/pictures.mjs` fetches each one once, from the hosts the app itself uses, and keeps it under `e2e/out/pictures`, or in the folder that `E2E_PICTURES` names, which several checkouts can share. They are never committed. Where `CI` is set, as on GitHub, shapes are drawn in their place and nothing is fetched. A check about a picture that is late, missing or broken says so with `pictures`: `false` for hosts that are offline, `'drawn'` for shapes, or a function that is asked with the address, may take its time and answers whether there is one.

## Stores

All come from `lib/state`. Read them directly in a template or `$derived`; there is nothing to subscribe to.

| Store | For example |
| :--- | :--- |
| `session`: the open game, page and account | `session.info.name`, `session.accountName`, `session.openPage('history')`, `session.pickAccount(uid)` |
| `library`: what is saved about the open account | `library.pity`, `library.pool` (the pool that is looked at), `library.history`, `library.insights`, `library.poolStars('character', 5)`, `library.plan('character', 1)` |
| `catalog`: items and banners | `catalog.itemById(id)?.name`, `catalog.running`, `catalog.upcoming`, `catalog.pools`, `catalog.status` (`catalog.statusError` says why there is none). The two lists of banners are `null` until they are there, which does not mean that no banner runs |
| `clock`: the time to count from | `duration(until - clock.now)` moves by itself; never use `Date.now()` in a template |
| `refresh`: reading new pulls from the game | `refresh.start()`, `refresh.cancel()`, `refresh.openLink()`, `refresh.state.phase`, `refresh.highlights` |
| `prefs`: choices that last | `prefs.mode = 'dark'`, `bind:checked={prefs.motion}`, `prefs.poolOf[session.game] = pool`, `prefs.pullsToSpend[accountKey(account)] = 140` |
| `toasts`: short messages | `toasts.ok('Nickname saved.', { about: 'nickname' })`, `catch (e) { toasts.error(e, { about: 'nickname' }); }` |
| `theme`: the colours in use, where CSS cannot reach | `theme.colours.accent`, `theme.dark` |
| `scenery`: what the backdrop takes from the page | `$effect(() => scenery.stage(ids))` lights the scene in the colours of who is on stage. A page that only borrows it calls `const lent = scenery.lend()`, then `lent(ids)`, and the colours from before come back when it closes. Its warmth follows `library.pool` by itself |
| `pictures`: which picture addresses work | `pictures.best(artUrls(item))`, then tell it `loaded(url)` or `failed(url)` |

`library` asks for a field when it is first read and answers `null` until it is there. It keeps answers under the account they belong to, so a page never has to check whether an answer is still wanted:

```svelte
{#if library.pity}
  {#each library.pity as pool (pool.pool)}…{/each}
{:else}
  <Skeleton height={7.5} />
{/if}
```

The banners work the same way. When an answer cannot be had, the shell says so above the page and offers to try again; a page does not handle that. Older figures stay in their place, and the shell says that they are old. It speaks of figures and banners on the pages of a game only. A page of the app that shows such an answer says itself when it is missing: Settings has `catalog.statusError` and `catalog.reloadStatus()`, Accounts has `library.accountsError` and `library.reload()`.

After a command that changes what is saved, call `await library.reload()`; after a catalog update, `await catalog.reload()`. It never fails: what could not be read is told by the shell. Nothing else has to be told. After deleting an account also call `forgetAccounts([accountKey(account)])`.

What the backend sends is held raw: replace it, never change it in place.

A 5★ or 4★ in these answers has no id, and one ten-pull can bring the same one twice in the same second. A list keyed by name and time then breaks the page. Number them instead: `{#each pool.recent_fives as star, i (pool.five_stars - i)}`, which also stays the same when a new one comes in front. A row of the history has its `id`.

`prefs.poolOf` is the pool last looked at: set it when another one is chosen. To read it use `library.pool`, because the game may not have that pool any more. `prefs.pullsToSpend` is how many pulls a person says they could make now, and is missing until they typed it in. `PullsSaved` below asks for it.

## Words and figures

Do not write these yourself: they are in `lib/domain`, with tests, and every page then says the same.

| For | Use |
| :--- | :--- |
| What a rank is called | `session.info.r5`, `.r4`, `.r3`, or `rankLabel(game, rank)`: S-Rank, A-Rank and B-Rank in Zenless, 5★, 4★ and 3★ in the other two. **No text names a rank by itself**, not even "5★" |
| What the game calls things | `session.info.wish` (Wish, Warp, Signal Search), `.currency`, `.pullCost`, `.historyPage`; a pool's name comes with it, as `label`. One pull is a pull in every game |
| What copies are worth | `copyLabel(game, kind, 3)`: `{ short: 'C2', name: 'Constellation 2', level: 2, most: 6, spare: 0 }`, `null` for a Bangboo. A W-Engine has no letter: `short` is "Overclock 2", and the game draws it as stars out of five, which mean copies and no rank |
| What a kind of item is called | `session.info.kinds.weapon`: weapons, Light Cones, W-Engines |
| What a 5★ was | `Outcome`, or `outcomeWords(outcome, odds)` for its text and colour |
| Whether the next one is guaranteed | `Guarantee`, or `guaranteeWords(game, pool)` for its short form in a tab or a table |
| Counted pulls | `pullsTaken(star.pity, star.at_least)`: "12 pulls" or "at least 12 pulls"; "12+" where there is no room, as under `ItemPity` |
| What a plan counts on | `planNotes(game, plan)`: sentences for an `Explain`, such as that the weapon must be chosen on the Epitomized Path |
| Soft pity | `inSoftPity(pool)`; `closeness(pool)` from 0 to 1; `pityBar(pull, pools)` for a bar in a list |
| Numbers | `groupDigits(12345)`: "12,345"; `plural(2, 'pull')`: "2 pulls"; `percent(0.64)`: "64%", never 0% or 100% for what is only nearly so; `fileSize(bytes)` |
| Times | `duration(ms)`: "13 d 11 h 24 m"; `ago(then, clock.now)`: "5 min ago"; `dayLabel(serverTime)`: "Dec 15"; `momentLabel(ms)` on this PC's clock; `utcLabel(8)`: "UTC+8" |
| Search | `matcher(query)` once per query, asked with `fold(name)`: fold each distinct name once and keep it |
| CSV | `csvRow(cells)`; it also stops a spreadsheet from running a cell |

**Never say more than the saved pulls prove.** People spend money on these numbers.

- What is missing under a counter is said in one place, `missingPulls(pool, now)` in `features/overview/words`: the question for the person, what they said, or what the saved pulls show. `gapWords(gap, now)` names the time: "between Mar 3 and Sep 20". `gapSentence(gap, now)` is the question about it, and its answer once there is one: `GapQuestion` asks it on every page. Where its lines are narrow, `--question: pre-line` breaks it at one place whatever its dates are, so that the room it takes does not change with them.
- `null` for an outcome, a guarantee, an average or a luck means that nobody can know, not that the answer is no.
- `at_least` means that a number is a minimum, and it always says so. In a history the rows in `pity_at_least` are the ones. A pool with a `total` of 0 has it too, but there is nothing to say "at least" about.
- `incomplete` means that pulls are missing somewhere in the pool, or may be: also in a gap that nobody has spoken about. It stays true until a source or an answer closes the time, and it names none, so a page does not either. Whether the open run is affected is `at_least`.
- Where pulls are missing is what the core says, and no page works it out from the counters: they also begin again where nothing is missing. `holes` of a history are the places where it is certain, each with the time it can be in and the pull its line stands above. `gaps` of a pool are the times only the person knows about. No place is in both. `starts_late` names the pools whose first saved pull may not be the first one made.
- Luck names what it was measured on: "based on 110 pulls", from `luck.pulls`.

## Primitives

All come from `lib/ui`; the gallery shows them and its source, `dev/Gallery.svelte`, uses each one. Every size they take is in `rem`, so `height={2.75}` is the 44 pixels of a control and grows with the window.

```svelte
<Button kind="primary" onclick={save}>Save nickname</Button>       <!-- also plain, quiet, danger; small, icon, busy; icon="down" stands after the words -->
<GameMark game="zenless" />                                              <!-- the game's official app icon, unchanged; its name stands beside it -->
<Swatches label="Theme" options={themes} bind:value={prefs.themeId} />  <!-- looks chosen by seeing them: `features/settings/Look` -->
<IconButton icon="copy" label="Copy the link" keys="Ctrl+C" onclick={copy} />   <!-- the label is also its tooltip -->
<button {@attach tip('Honkai: Star Rail', { keys: 'Ctrl+2' })}>SR</button>      <!-- a tooltip for anything else; never `title` -->
<TextField label="Nickname" hint="Up to 40 characters." check={wrong} bind:error bind:value={name} />
<TextField label="Search pulls" type="search" bind:value={query} />             <!-- brings its magnifier and clear button -->
<SelectField label="Theme" options={[{ value: 'ocean', label: 'Ocean' }]} bind:value={prefs.themeId} />
<Switch label="Show animations" bind:checked={prefs.motion} />                  <!-- applies at once -->
<Checkbox label="Download all pulls again" bind:checked={full} />               <!-- counts when the button of its form is pressed -->
<Choice label="Brightness" options={[{ id: 'dark', label: 'Dark' }]} bind:value={prefs.mode} />   <!-- one of a few, all in view -->
<Tabs label="Pools" tabs={[{ id: 'character', label: 'Character' }]} selected={pool} onselect={(id) => { pool = id; }} controls="pool" />
<Tabs label="Pools" {tabs} {selected} {onselect} controls="pool">               <!-- a tab that is more than a word; its text is its name -->
  {#snippet tab(pool, chosen)}<MiniDial … /> {pool.label}{/snippet}
</Tabs>
<TextField label="Passphrase" type="password" bind:value={passphrase} />        <!-- brings the button that shows what is typed -->
<NumberField label="Copies" max={7} bind:value={copies} />                      <!-- a whole number, or null while it is empty; `slider={180}` -->
<PullsSaved />                                                                  <!-- the same for the pulls the open account could make now -->
<ItemIcon id={star.item_id} name={star.name} rank={5} />             <!-- finds its own picture; `alone` where no name is next to it; `size="place"` fills the width of its place -->
<ItemPity item={star} odds={pool.featured_odds} />                   <!-- a face with its pulls under it, "14+" for at least 14, for a row of the last ones -->
<Outcome outcome={star.outcome} odds={pool.featured_odds} />         <!-- "Won 50/50", "Lost 75/25", "Guaranteed", "Not known yet" -->
<Guarantee {pool} />                                                 <!-- "Next 5★ is guaranteed", or why that is not known yet -->
<GapQuestion {gap} {answers} {place} />                               <!-- "Did you pull between Mar 3 and Sep 20?" with its two answers; `answers = gapAnswers()` from `state/gaps` -->
<Explain>Only pulls made since March are saved.</Explain>            <!-- "Why?" with a short answer; `ask` for another question -->
<Dial label={pool.label} rates={pool.rates} {...counterOf(pool)} fours={pool.current_fours} />   <!-- one tick per pull, as wide as its place -->
<MiniDial {...counterOf(pool)} hard={pool.hard_pity} soft={pool.soft_pity} size={3} />           <!-- the same in 3 rem, for a strip or a row -->
<Art id={item.id} name={item.name} reach={0.14} />                 <!-- the large picture; fills its place, which needs a width and a height -->
<Panel title="Backups">…</Panel>
<Facts facts={[{ name: 'Version', value: '0.9.0' }, { name: 'New version', value: link }]} />   <!-- a value may be a snippet; null leaves it out -->
<Notice kind="error" title="The file could not be read" onclose={hide}>Check that it is still there.</Notice>   <!-- also info, ok -->
<EmptyState title="No pulls yet">Refresh to read them from the game.</EmptyState>   <!-- in the middle of its place, its lines at one edge -->
<Skeleton height={3} />

<Menu label="Export" items={[{ label: 'UIGF', value: '1,200 pulls', detail: 'For other trackers', onselect: save }]}>
  {#snippet trigger(props)}<Button {...props} icon="down">Export</Button>{/snippet}
</Menu>

<Dialog bind:open confirm title="Delete Lumine’s 1,200 pulls?">
  <p>A safety copy is kept.</p>
  {#snippet actions()}<Button onclick={() => { open = false; }}>Keep them</Button><Button kind="danger" onclick={remove}>Delete account</Button>{/snippet}
</Dialog>

<VirtualList label="Pulls" count={rows.length} height={2.75} remember="history|{session.view}">
  {#snippet row(i)}{rows[i].name}{/snippet}
</VirtualList>

<SidePanel open={item !== null} title={item?.name ?? ''} onclose={() => { item = null; }}>
  {#snippet beside()}…the list, which stays usable{/snippet}
  …the details
</SidePanel>
```

Menu, tabs, tooltip, dialog and messages bring their keyboard handling and give focus back or hand it on. `Toasts` and `Tooltip` are already on the page: use the store and `tip`.

- **Dials.** `counterOf(pool)` in `lib/domain/dial` gives `pity` and `atLeast`, and says no more than the saved pulls prove: "at least 12" where the run began before them, "?" where pulls are missing after the last one, and a plain empty dial for a pool without a pull. Never hand on `pool.pity` by itself. `fours` are the pulls of the run that gave a 4★. The dial does not say whether the next 5★ is guaranteed; that stands next to it, in words.
- **Art.** `reach` lets the picture spill over each side, as a share of the width of its place; leave it out where nothing may lie under it. A page whose layout changes with its room says it in CSS instead: `--reach`, a length such as `10cqw`, a tenth of that width, and `--stretch` for how many times as high as its place is wide a painting may get (1.8). A painting fills the height of its place, and its sides melt away where the room ends; `whole` instead shows all of it, as large as that allows, for one that stands alone. Its paint is measured for that, so say `whole` to `fetchAhead` too. A small picture or none at all stands in the game's emblem, so there is never a hole to fill. A change keeps the old picture until the new one can be drawn. `alone` where no name stands next to it. `game` on all three is only for something of another game than the open one.
- **Fields.** `check` is asked when the person leaves the field and answers what is wrong and how to put it right, or `null`. The message goes away as soon as they type. Keep the send button enabled: when it is pressed, set `error` and call `field.focus()` (`bind:this={field}`) on the first field that is wrong. `hideLabel` is only for a field that takes the place of the text it changes, as when renaming in a list.
- **Dialogs.** `confirm` is for a question before something is lost or overwritten: focus starts on the first button, which must be the safe one. Any other starts on its first field that can be used, in a group of radios on the chosen one, and never on a link; put `data-autofocus` on a field or around it to start there instead. The field with focus stays in view with its label and what is wrong with it, for everything that stands in a `.field`, a `fieldset` or a `label`. A dialog in which something was typed does not close on a click beside it. `locked` keeps it open while something is being done. `onclose` runs once each time it closes, also when a button only set `open` to false: forget there what was typed.
- **Tabs.** The element they change has `id={controls}`, `role="tabpanel"` and `aria-labelledby="{controls}-tab-{selected}"`.
- **Side panel.** It fills the height it is given, so its parent needs one: `height: 100%` on a page. Opening it makes the list narrower; bring the chosen item back into view if it moved. In little room it covers the list.
- **Messages.** Three places, by what a person has to do about it:

  | What it is | Where |
  | :--- | :--- |
  | It went well, or is good to know | `toasts.ok(…)`, `toasts.info(…)`: in the corner, gone after ten seconds. Nothing that must be read belongs there |
  | Something the person just did went wrong | `toasts.error(e, { about })`, or a `Notice` next to the thing itself, such as in its panel. A toast offers "Copy error details" when the cause is not one the person can put right; in a place of your own that button is `<CopyDetails {problem} />`, with `words` on an empty page. It leaves out links and account numbers and says "Copied" on itself |
  | It concerns the whole app: figures that cannot be read, a refresh that failed | The strip above the page, from the list in `shell/messages.svelte.ts`. One at a time, the most urgent first; the others behind "2 more". A page adds nothing there. An error comes at once and stands until it is settled; news that asks nothing of anybody has `waits` and comes with the next page. A refresh that runs says so in the place of its button (`shell/RefreshPlace.svelte`) |

  `about` is a name for the action, one that no other action has. An error stays until somebody closes it, or until its action has worked: `ok` and `info` with the same `about` take it away, and `toasts.settled(about)` does where there is nothing to say. So give an error its `about` wherever the person can try again. Nothing else hides an error. Notes stand beside it, and of several errors the newest stands and says "3 more".

  While a dialog is open nothing outside it can be used, so a toast that comes then stands in the dialog, above its buttons, with room for one note and one error. What nobody has read goes on in the corner when the dialog closes.

  The title of a message says what happened, and the text under it what that means or what to do. In our own words each takes one line, so a strip is 56 pixels high; what the Rust side says may take more.

  A `Notice` is read out by itself. Where several can come and go, give their box `aria-live="polite"` and keep the box when it is empty: the box then does the reading, and the notices in it know that they must not. Never put `role="alert"` or `role="status"` around or inside one.
- **Waiting.** `Skeleton` and the `busy` button show themselves only after 100 ms. Use a `Skeleton` as large as what will stand there, never a spinner for a page.

## How a page is laid out

The shell gives a page the space under the bar, with the gutter around it, and scrolls it when it is longer. The page draws its own content and nothing of the frame. A page is built anew for every game and account, so its own variables start fresh; what should survive belongs in `prefs` (lasting) or in `session.historyFilter` and `session.collectionFilter` (until the window closes). Scroll places are remembered by themselves.

- `height: 100%` on the root of a page is exactly what is left below the bar and the messages, so a page can be one screen that never scrolls. Where that is too low for it, it scrolls. A page gets 34 by 22 `rem` in the smallest window, 52 by 26 in a quarter of a 1080p screen, 70 by 35 at 1280 by 640, 110 by 60 at 1080p and 140 by 77 in 4K.
- A page that is one long list does the same and lets a `VirtualList` fill the rest, so only the list scrolls. A header row belongs in the list's `header`.
- A row that leaves a `VirtualList` is used again for another index, so everything in it is read from the index in a `$derived`. What must not pass from one thing to the next, such as a button somebody is on, goes in a `{#key}`.
- `session.account` is `null` when a game has no account yet: say so with an `EmptyState` and offer the first refresh.
- People share pictures of the pages of a game, so those say `session.accountName` ("Lumine", or "Account 2" without a nickname) and never a UID. The UID stands in the account menu and on Accounts.
- The search of History and of Collection is a `TextField` with `type="search"`; Ctrl+F finds it by that. From a page without one it opens History.

### Every window from 640 by 480 to 5120 by 1440

- **Sizes.** `rem` everywhere, or a token. One `rem` is 16 pixels up to a 1080p window, 19.2 in a 1440p one and 25.6 in a 4K one, so a page that is right at 1080p has the same proportions there. Only hairlines and focus rings are in `px`. Where code needs pixels, `rem.px` in `lib/state` says how many a `rem` is now.
- **Width.** An ultrawide window is as high as a common one but twice as wide, and a thin column at its left looks broken. Do one of two things with it, by a class on the root of the page:

  | Class | For | What happens |
  | :--- | :--- | :--- |
  | none | A stage or a table that fills any width with something worth seeing | The page is as wide as the window |
  | `wide` | Lists and panels | Fills every common screen; ends at `--wide`, centred, on an ultrawide one |
  | `column` | Text, forms and settings | Ends at `--column`, centred |

  `panels` lays `Panel`s side by side, as many as fit, with the right gap, and those in one row end together: `<div class="wide panels" style:--columns="2">`. Name the most columns the page is made for, so that a wide window does not deal them out anew. Put panels of about the same height side by side: a short one beside a long one is stretched, and most of it is empty. Running text ends at `--measure` by itself.
- **Another layout** in less room asks the page's own box, not the window: `@container page (width < 50rem) { … }`, and `(height < 30rem)` for a low one. `cqw` and `cqh` are hundredths of it. Do not use a media query for this: a `rem` in one is always 16 pixels.
- **Measured sizes** change. The window is hidden while the app starts and is 0 by 0 until it is shown, so never measure once: use CSS, `bind:clientWidth`, or something else that hears about every resize.
- **Low windows** matter as much as narrow ones. Half of a 1080p screen is 960 wide and 1008 high, a quarter only 504 high.

### The shape of each page

Each page has one shape, and keeps it while it is empty, loading or broken:

| Page | Shape |
| :--- | :--- |
| Overview | Dashboard, with stages in place of number cards |
| History | List |
| Collection | A wall of shelves beside a stage with the chosen one. In an upright window the stage is above the wall, in a small one it opens over it |
| Insights | Charts and what they mean |
| Import and export | Form |
| Accounts | List, renamed in place |
| Settings | Settings |
| About | Detail |

## How it looks and reads

The stage on the Overview is the one bold thing, and the backdrop the one thing that keeps moving. Everything else is quiet.

- **Colour and font.** Use the tokens in `styles/tokens.css`, never a colour or a font by name. The accent is for what can be pressed or is chosen. Text that stands on the backdrop without a panel is `--text`, `--muted` or `--gold` and nothing else: the scene keeps the contrast of these three. Text in the accent, purple, green or red stands on a panel, and so do links, the danger button and fields, which use them. A line or a shape in these colours may stand anywhere. Behind a 5★ or a 4★ lies `--gold-wash` or `--purple-wash`. Gold as a sign (a tick of a dial, the frame of a 5★) is `--gold-bright`, which shines also on a light look; words are `--gold`; text in the accent does not stand on the purple one either. In the contrast themes of Windows every surface has the same colour: what says by its surface alone that it is chosen needs `forced-color-adjust: none` and system colours, as `Choice` has them.
- **Three worlds.** Each game has its own hand, also where there is no stage: display face, corner, cut, strength of lines and the mark under the chosen tab. The primitives do all of it; `styles/games.css` holds what differs. For a surface of your own in the same shape, give it the class `cut` and

  ```css
  .card { --surface: var(--panel); --edge: var(--line); --cut: var(--cut-control); border-radius: var(--radius-control); }
  ```

  and neither a background nor a border. The surface lies behind the content, so a focus ring stays whole. Any other frame is `var(--stroke) solid`: 2 pixels in Zenless, 1 in the others; hairlines between rows stay at 1 everywhere. A capital or a number in the display face that stands in the middle of a box gets `position: relative; top: var(--display-shift)`; `h1` and `h2` have it.
- **Type.** What a page says is 16 (the default) or 14 (class `small`). 12 (class `note`) is only for times, notes and keys. Weights are 400, 500 and 600. `--font-display` is for names and big numbers, always with `--display-weight`: `font: var(--display-weight) var(--size-h2) / 1.2 var(--font-display)`. The three faces look equally large at one size, so no page corrects that. Numbers that line up in a column get the class `digits`. Paragraphs end at `--measure`, about 65 letters, and text of more than one line is never centred.
- **Space and depth.** Gaps come from `--space-*`. A panel is a surface with a line around it. Only what floats above the page has `--float`. No blur, no glow, no gradient on a button or a border, no pill around a fact.
- **Movement.** `--instant`, `--quick`, `--calm` and `--slow` are 100, 150, 200 and 300 ms. `--ease-out` for what comes and what goes, `--ease-in-out` for what changes its place, `linear` for what turns; nothing eases in. Animate only `transform`, `opacity` and `clip-path`. What is used all day long, or opened by a key, does not animate. With "Show animations" off every CSS animation ends at once by itself. Where the system asks for less motion, fades of at most 150 ms stay and nothing else; code asks `motionOn()` before it moves something, and a keyframe that moves stands under `:root[data-motion='on']`.
- **What opens and closes.** One way for all of it, in `styles/opens.css` and `lib/ui/opens.ts`: `<div class="opens" transition:opens>` inside an `{#if}` or an `{#each}`. The state changes with the click, and the rest only shows it: what closes takes no click and no focus from then on, and opened again meanwhile it turns round where it is. So open and close in an `$effect` that follows the state, never in an attachment or when a movement ends. A place of your own that opens from a control calls `place` or `opensFrom` in `lib/ui/place.ts`, so that it grows out of that control. Never write keyframes for this.
- **Zoom.** The smallest window can be zoomed to 200%, which leaves 320 by 240: everything must still be reachable and nothing may scroll sideways.
- **Not now.** What cannot be used loses its colour and its line, whichever part it is, and says why beside it or in its menu row: `disabled` on the shared parts does the first half. Nothing goes half transparent. A send button stays enabled.
- **Pressing.** What can be pressed is `--control-height` high (44), `--control-height-small` when it is secondary (36), 2rem only inside dense rows. Nothing may depend on hovering, and what hovering changes stands inside `@media (hover: hover) and (pointer: fine) { … }`: a finger would leave it behind on what it touched.
- **Names** of items, accounts and banners wrap; they are never cut off.
- **Words.** Sentence case and plain words. Buttons start with a verb and say what happens: "Export history", not "OK". An error says what happened and what to do next. A question names the account and what is lost. No dots or dashes as decoration between facts, no arrows on buttons.
