# The interface

Svelte 5 with runes, TypeScript and plain CSS. No router, no component library, no global style names to learn beyond the tokens.

## Where things live

| Folder | What is in it |
| :--- | :--- |
| `App.svelte`, `shell/` | The frame around every page: game rail, page bar, account menu, shortcuts |
| `features/<page>/` | One folder per page, and `refresh/` for the refresh strip and the link dialog. Parts only one page needs stay in its folder |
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
npm run e2e:shell                               # a real browser: switching, keyboard, focus, refresh
```

The mock answers every command from the real catalog and a made-up history. Choose what it plays in the address:

| Address | Effect |
| :--- | :--- |
| `?gallery` | Every primitive in every state, instead of the pages |
| `?pulls=0`, `1`, `220`, `50000` | Pulls on each game's first account |
| `?accounts=0` | The first start, without any account |
| `?seed=3` | Other pulls; the same number always gives the same ones |
| `?slow=1` | Late answers in the wrong order. Try every page with it |
| `?cloud=ready`, `expired`, `passphrase_mismatch` | The state cloud backup starts in |

A test can replace one answer and see what was called:

```ts
window.__wishtoryMock = { get_pity: () => { throw { code: 'database', message: 'The history could not be read.' }; } };
window.__wishtoryCalls; // [{ cmd: 'list_accounts', args: undefined }, …]
```

A test of a store is named `*.svelte.test.ts`, so that runes work in it.

## Stores

All come from `lib/state`. Read them directly in a template or `$derived`; there is nothing to subscribe to.

| Store | For example |
| :--- | :--- |
| `session`: the open game, page and account | `session.info.name`, `session.account?.uid`, `session.openPage('history')`, `session.pickAccount(uid)` |
| `library`: what is saved about the open account | `library.pity`, `library.history`, `library.insights`, `library.poolStars('character', 5)`, `library.plan('character', 1)` |
| `catalog`: items and banners | `catalog.itemById(id)?.name`, `catalog.running`, `catalog.upcoming`, `catalog.pools`, `catalog.status` |
| `clock`: the time to count from | `duration(banner.end - clock.now)` moves by itself; never use `Date.now()` in a template |
| `refresh`: reading new pulls from the game | `refresh.start()`, `refresh.cancel()`, `refresh.state.phase`, `refresh.highlights` |
| `prefs`: choices that last | `prefs.mode = 'dark'`, `bind:checked={prefs.motion}` |
| `toasts`: short messages | `toasts.ok('Nickname saved.')`, `catch (e) { toasts.error(e); }` |
| `theme`: the colours in use, where CSS cannot reach | `theme.colours.accent`, `theme.dark` |
| `scenery`: what the backdrop takes from the page | `scenery.light(session.game, hues)` |
| `pictures`: which picture addresses work | `pictures.best(artUrls(item))`, then tell it `loaded(url)` or `failed(url)` |

`library` asks for a field when it is first read and answers `null` until it is there. It keeps answers under the account they belong to, so a page never has to check whether an answer is still wanted:

```svelte
{#if library.pity}
  {#each library.pity as pool (pool.pool)}…{/each}
{:else}
  <Skeleton height={120} />
{/if}
```

When an answer cannot be had, the shell says so above the page and offers to try again; a page does not handle that.

After a command that changes what is saved, call `await library.reload()`; after a catalog update, `await catalog.reload()`. Nothing else has to be told. After deleting an account also call `forgetAccounts([accountKey(account)])`.

What the backend sends is held raw: replace it, never change it in place.

## Primitives

All come from `lib/ui`; the gallery shows them and its source, `dev/Gallery.svelte`, uses each one.

```svelte
<Button kind="primary" onclick={save}>Save nickname</Button>       <!-- also plain, quiet, danger; small, icon, busy -->
<IconButton icon="copy" label="Copy the link" onclick={copy} />
<TextField label="Nickname" hint="Shown in place of the UID." error={problem} bind:value={name} />
<SelectField label="Theme" options={[{ value: 'ocean', label: 'Ocean' }]} bind:value={prefs.themeId} />
<Switch label="Animations" bind:checked={prefs.motion} />
<Choice label="Brightness" options={[{ id: 'dark', label: 'Dark' }]} bind:value={prefs.mode} />   <!-- one of a few, all in view -->
<Tabs label="Pools" tabs={[{ id: 'character', label: 'Character' }]} selected={pool} onselect={(id) => { pool = id; }} controls="pool" />
<ItemIcon id={star.item_id} name={star.name} rank={5} />             <!-- finds its own picture; `alone` where no name is next to it -->
<Panel title="Backups">…</Panel>
<Notice kind="ok" onclose={hide}>120 pulls added.</Notice>
<EmptyState title="No pulls yet">Refresh to read them from the game.</EmptyState>
<Skeleton height={48} />

<Menu label="Export" items={[{ label: 'UIGF', onselect: save }]}>
  {#snippet trigger(props)}<Button {...props} icon="down">Export</Button>{/snippet}
</Menu>

<Dialog bind:open title="Delete this account?">
  <p>A safety copy is kept.</p>
  {#snippet actions()}<Button onclick={() => { open = false; }}>Keep it</Button><Button kind="danger" onclick={remove}>Delete account</Button>{/snippet}
</Dialog>

<VirtualList label="Pulls" count={rows.length} height={44} remember="history|{session.view}">
  {#snippet row(i)}{rows[i].name}{/snippet}
</VirtualList>
```

Menu, tabs and dialog bring their keyboard handling and give focus back. `Toasts` is already on the page: use the store.

## How a page is laid out

The shell gives a page the space under the bar, with the gutter around it, and scrolls it. The page draws its own content and nothing of the frame. A page is built anew for every game and account, so its own variables start fresh; what should survive belongs in `prefs` (lasting) or in `session.historyFilter` (until the window closes). Scroll places are remembered by themselves.

- A page of panels starts with a grid of `Panel`s and a gap of `--space-4`.
- A page that is one long list sets `height: 100%` on its root and lets a `VirtualList` fill what is left, so only the list scrolls. A header row belongs in the list's `header`.
- `session.account` is `null` when a game has no account yet: say so with an `EmptyState` and offer the first refresh.
- History's search is a `TextField` with `type="search"`; Ctrl+F finds it by that.

Use the tokens in `styles/tokens.css`, never a colour or a font by name. Text that stands on the backdrop without a panel uses `--text` or `--muted`, whose contrast the scene keeps. `--font-display` is for names and big numbers. Numbers that line up in a column get the class `digits`. Animate only `transform`, `opacity` and `clip-path`; with animations off every CSS animation ends at once by itself, and code asks `motionOn()`.
