### Task R2: Network, cloud, catalog and shell

**Files:** `crates/wishtory-core/src/{net,catalog,cloud/*,update,logging,settings,about,authkey,discover,wine,fsutil}.rs` (split `catalog.rs`
into a folder), `src-tauri/**` except the command bodies R1 changes; create `src-tauri/src/art.rs`. `fetch.rs`, `ops.rs`, `db.rs` belong to R1.

**Produces**

| Command | Arguments | Returns |
| :--- | :--- | :--- |
| `cloud_sign_in` | `passphrase` | `CloudStatus`; checks the passphrase against the newest backup |
| `cloud_set_passphrase` | `passphrase, start_over` | `CloudStatus`; `start_over` keeps the old backups and begins a new set |
| `cloud_*` (others) | as today | new `CloudStatus`, `CloudBackup` |
| `import_file` | none | `ImportSummary \| null`; opens the dialog in Rust, null when closed |
| `export_file` | `format, game, uid` | `boolean`; opens the dialog in Rust, false when closed |
| `art://` scheme | `<host>/<path>` of the two picture hosts | the picture, from a disk cache |

**Decisions**
- Catalog feeds: unknown fields and unknown trait values are accepted and ignored, with the length and character limits kept; a row that
  cannot be used is skipped, not fatal. Because `deny_unknown_fields` is what stops one signed feed passing as another today, each
  parser requires the fields only its own feed has (`catalog_version`, `banners_version`, `rules_version`, `manifest_version`) and refuses a
  document that carries another feed's. The published format does not change.
- Backups: a random device id and the PC's name in Drive `appProperties`, with the pull count and a content hash. Unchanged content is not
  uploaded. Retention per device: newest 5, plus the newest of each of the last 4 weeks and 6 months. The backup with the most
  pulls over all devices is never deleted. Files without properties belong to no device and are never deleted automatically.
- An expired sign-in keeps the passphrase and shows the `expired` state.
- One shared HTTP client (`system-proxy`, gzip, read timeout), one retry helper for GET with growing pauses and `Retry-After`,
  bounded bodies, errors that name their cause but never a full address. Base addresses can be injected so tests use a local server.
- A stamp in the future counts as due. `NotReady` is asked again within the hour. Four feeds are fetched at the same time.
- Wine: known launcher places first, then breadth first with a budget per root; Steam's `libraryfolders.vdf`; Heroic. History links from every
  install, newest first; the next one is tried when a link is refused. The search result is cached for a minute.
- Remove the temp-copy fallback (S12), `chrono` in favour of `jiff`, and the dead code in S24. `rustls` stays on `ring`.
- Shell: `tauri-plugin-single-instance` (focus the window), `tauri-plugin-window-state`, window shown after the first paint with a matching
  background, a panic hook that writes to the log, capabilities cut to what is used, autofill off for the window, zoom allowed on Linux.
- Art cache: only the two hosts and `.png`, `.webp`, `.jpg` paths with plain characters; no redirects; 8 MB per picture, 300 MB in all, least
  recently used goes first; type checked by content; served with a long `Cache-Control` and `Access-Control-Allow-Origin` for the page.

**Tests:** S1 to S25 and P6 each get a failing test first where the behaviour can be driven on Linux.

### Task U1: Interface foundation
