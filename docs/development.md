# Developer guide

For installing and using Wishtory, see the [README](../README.md).

## Build

Prerequisites: Rust (the version pinned in `rust-toolchain.toml`; rustup installs it on first use) and [Node.js](https://nodejs.org) 22 or newer for the Svelte interface and the catalog scripts. System libraries:

- **Windows 10/11:** Visual Studio Build Tools (the C++ desktop workload) and WebView2 (included in Windows 11).
- **Arch / CachyOS:** `sudo pacman -S --needed base-devel git rust nodejs npm webkit2gtk-4.1 libappindicator-gtk3 xdg-utils`.
- **Debian / Ubuntu:** `sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libssl-dev libayatana-appindicator3-dev xdg-utils`.

```sh
npm install
npm run tauri dev         # the app, with hot reload
npm run tauri build       # an installer for this system
```

### Keeping your own history out of it

A debug build never opens the data of an installed Wishtory. It uses the folder `app.wishtory.desktop.dev` next to it. To choose the folder yourself, name it in `WISHTORY_DATA_DIR`, which works for a release build too:

```sh
WISHTORY_DATA_DIR=/tmp/wishtory-test npm run tauri dev
```

Such a copy keeps its history, settings, pictures and window data in that folder, has its own entries in the system's password storage, and can run beside the installed one. Its window title names the folder (`crates/wishtory-core/src/place.rs`). A release build without the variable is the installed Wishtory, whichever folder you start it from.

### Looking at the interface without the game

The Svelte interface can run in a plain browser against a mock backend (`src/lib/mock.ts`: real catalog and banner data, a made-up wish history). `npm run shots` starts it, drives it with Playwright (Overview and History of every game, Settings, a refresh, light mode) and saves screenshots to `e2e/out/`. Run `npx playwright install chromium` once first. Set `PW_CHROMIUM` to use a browser you already have.

```sh
VITE_MOCK=1 npm run dev   # http://localhost:1420, no Rust needed
npm run check             # svelte-check
```

Releases are described in [Releasing](releasing.md).

Checks to run: `cargo fmt --all --check` and `cargo test --locked --workspace`; `npm run types:check` (after changing a Rust type the interface uses, `npm run types:gen`); `npm run check`; `npm run catalog:test`; `python3 -m unittest discover -s scripts -p "test_*.py"`.

## Project layout

```
src/                  Svelte 5 interface: pages/, components/ and lib/ (state, themes, per-game motion, API, mock)
src-tauri/            Tauri 2 shell: commands that forward the window's calls to the core
e2e/                  Playwright script that screenshots the interface against the mock backend
crates/wishtory-core/ Rust core: app (the one handle the shell holds), identity (which item a record means), db,
                      odds, banners, analysis and insights (what the screens show), fetch, uigf, ops, catalog
                      (signed feeds), rules (pity rules), net (every request goes through it), cloud (backup),
                      art (pictures and their disk cache), schedule, discover, wine, authkey, fsutil, update,
                      about, settings
catalog/              Banner list, pity rules and signing public key (the item catalog is generated and signed in CI)
assets/icons/         App icons
packaging/            Windows installer script, Linux package script and desktop file, Arch PKGBUILDs
scripts/              Catalog tooling (update, banner tracking, signing), release notes and the version bump script
docs/                 This guide, building, releasing, catalog updates, design notes
.github/              CI, release and catalog workflows
```

## Safety model

Wishtory is designed to be as safe as the well-known community tools: it uses a read-only look at files the game already wrote, plus the official history API.

- It never attaches to, injects into, or talks to the game process.
- It never modifies, locks, or writes to any game file or folder.
- It never sets a system proxy and never uses man-in-the-middle techniques.
- It never needs administrator rights (the installer is per user).
- On Linux it only reads inside the Wine or Proton prefixes it finds (`wine/`) and the folders you add under Settings → Game locations. It never copies the file that holds the history link.
- It only performs **read-only** file access (from Rust) to:
  - `Player.log` / `output_log.txt` (to find where the game is installed), and
  - the newest `webCaches/<version>/Cache/Cache_Data/data_2` (to find the history link the game already created). It is opened so that the running game can go on using it, and it is never copied: it holds your login key.
  - on Linux, the settings files in which Lutris, Heroic, Bottles and the anime-game launchers say where their prefixes are.
- The history link (authkey) is only ever sent to the official HoYoverse history API for the matching game. Redirects are not followed, so it cannot be forwarded elsewhere.

This is the same approach used by Paimon.moe's PowerShell scripts and other community tools. The other network traffic is the signed catalog, banner list and pity rules and the release check, all from this repository's GitHub releases (`catalog/`, `update.rs`), the item pictures (`art.rs`) and the optional cloud backup (`cloud/`, encrypted). Nothing else carries an account or wish data. The page in the window reaches no server: it asks the core for pictures at `art://localhost/<host>/<path>` (on Windows `http://art.localhost/<host>/<path>`), and the content policy refuses everything else. The window cannot leave its page. On Windows the web view also runs with switches that take the network away from it (`window.rs`), because it sends the request for another page before the app can refuse. With the development server it keeps the network. Links the app opens in the browser are limited to a fixed list and the release pages of this repository (`about.rs`).

## Game metadata updates

Wishtory checks its signed, data-only catalog quietly at startup, at most once per day. Wish records and account identifiers are never sent with this request. A verified catalog is cached locally for offline use; names and rarities already stored in wish history remain usable if an item is missing from the catalog.

The daily **Review game catalog updates** workflow reads EnkaNetwork's public game metadata, Paimon.moe's item-key catalog and, for Zenless's Bangboo, HoYoverse's wiki with UIGF's numbers, validates all three games, preserves previously known entries, and opens a review PR. One that only adds items, under names that no other item has, is merged by itself once CI passes; any other waits for a maintainer to review and merge it. The **Publish signed game catalog** workflow then updates the rolling data-only release. Catalog changes do not alter wish or guarantee mechanics.

See [Game catalog updates](game-catalog-updates.md) for source details, secret setup, review cadence, and rollback steps.

To enable publishing, add a repository Actions secret named `CATALOG_SIGNING_KEY` with the PEM contents of the locally generated `catalog/catalog-signing-key.pem`. The matching public key is pinned in `catalog/catalog-public-key.txt`; the private key is ignored by Git. Until the secret is configured and the first catalog PR is merged, the app continues using its bundled catalog and existing offline item mappings.

Run `npm run catalog:test` for source-shape and regression fixtures, `npm run catalog:update` to build a candidate locally, `npm run banners:track` to draft banner events from Paimon.moe's schedule, `npm run materials:update` to rebuild the Genshin materials list (`src/data/materials.json`), and `npm run catalog:sign` to create a signed envelope when the signing key is available. Catalog, banner list and rules versions are set automatically when they are published.

## Import and export details

The README lists the supported formats. Details:

- UIGF v4.x covers Genshin, Star Rail and Zenless; export is v4.2 (including Star Rail event pool types 21/22).
- Older UIGF (v2.x / v3.x, hk4e) and SRGF v1.0 (hkrpg) are import-only, plus export to UIGF v3.0 (hk4e) and SRGF v1.0 (hkrpg) for older trackers.
- Times are kept as the account's server-local time and normalised to `YYYY-MM-DD HH:MM:SS`; a missing time zone is guessed from the UID region.
- Rows without a rarity cannot be used for pity and are skipped (the import summary reports how many).

### Paimon.moe

Wishtory imports and exports Paimon.moe's native Genshin local-data JSON backup. Since those rows do not contain HoYoverse record IDs or rarities, Wishtory derives rarity and item names from its bundled or updated Paimon item catalog and creates stable local IDs for repeat-import deduplication. Unknown catalog items are reported as skipped rather than assigned an assumed rarity. Paimon.moe exports cover one Genshin account at a time; API-synced item IDs are mapped through exact catalog keys or English names. An unmapped or localized name may not be exportable in this format. UIGF remains the recommended format for moving records between trackers.

## App update check

`update.rs` reads this repository's GitHub releases and compares tags with the running version. A release build is only offered releases; a pre-release build is also offered newer pre-releases. Tags that are not versions, such as `catalog-v1`, are ignored, and only release pages of this repository are ever opened. It never downloads or installs anything.
