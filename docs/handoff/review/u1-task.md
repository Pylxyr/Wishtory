### Task U1: Interface foundation

**Files:** create `src/lib/backend/{client,mock/*}.ts`, `src/lib/domain/*.ts`, `src/lib/state/*.svelte.ts`, `src/lib/ui/*.svelte`, `src/lib/motion/*.ts`,
`src/styles/*.css`, `src/features/<page>/<Page>.svelte` as empty pages; rewrite `src/App.svelte`, `src/main.ts`, `index.html`; delete `src/lib/*.ts`,
`src/components`, `src/pages`, `src/app.css` once nothing needs them; modify `package.json`, `vite.config.ts`, `tsconfig.json`.

**Produces** (binding for U2 to U7)
- `backend`: one object with one typed function per command of R1 and R2 (camelCase names); `asError(e): ApiError`; `artSrc(url)`, which
  turns a picture address into the `art` scheme in the app and leaves it alone in a browser; `VITE_MOCK=1` swaps in the mock, which answers
  the whole contract with believable, deterministic data: `?seed=` and `?pulls=` in the address choose the size (0, 1, 220, 50000).
- `state`: `session` (`game`, `page`, `account`, `info`, `openGame()`, `openPage()`, `pickAccount()`), `library` (`accounts`, `pity`, `history`,
  `insights`, `reload()`; cached per account, `$state.raw`), `catalog` (`items`, `banners`, `status`, `itemById()`, `itemByName()`),
  `refresh` (`state`, `start()`, `cancel()`, `highlights`), `prefs`, `toasts`, `clock` (`now`, ticks once a minute and at the next banner
  start or end).
- `ui`: `Button`, `IconButton`, `Tabs`, `Menu`, `Dialog`, `Switch`, `SelectField`, `TextField`, `ItemIcon`, `EmptyState`, `Skeleton`, `Notice`,
  `VirtualList`, `Panel`, `Toasts`.
- `motion`: `navigate(fn)` (view transition with fallback), `countUp`, `motionOn()`.
- `styles`: `tokens.css` (`--bg --panel --panel-2 --line --control --text --muted --accent --accent-ink --gold --purple --ok --err`,
  `--font-display --font-body`, `--radius`, spacing and type scale), `games.css`, `base.css`, `transitions.css`.

**Decisions:** game rail 76 px; page bar with the game's name, page tabs, account menu and refresh; page scroll and History filters live in state.
Preferences keep their storage key and are migrated. Ctrl+1/2/3 opens a game, Ctrl+F searches History, Ctrl+R refreshes.

### Task U2: Live backdrop
