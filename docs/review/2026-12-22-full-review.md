# Full review, 2026-12-22

State reviewed: `42f6d6c` (0.8.1). Four reviews: interface, data core, network and security, tooling. **Tested** means the problem was
reproduced or measured here; **read** means the code path was followed but not run; **inferred** means likely, resting on
something that could not be checked. The Status column is filled in as the rework lands.

## Health checks

| Check | Result |
| :--- | :--- |
| Rust tests (core, api) | 238 pass, 1 ignored |
| `cargo fmt`, `cargo clippy` with warnings denied, whole workspace | clean |
| svelte-check | 0 errors, 0 warnings |
| Interface unit tests / catalog tooling / Python scripts | 11 / 78 / 57 pass |
| Browser smoke test | 62 of 62, 2 min 2 s, about 84% of it fixed waiting |
| npm audit | 0 vulnerabilities |
| cargo audit | 0 vulnerabilities; 4 "unmaintained" notices: `chrono` (used directly), `zvariant`, `zvariant_derive`, `zbus_names` (through `keyring` on Linux) |
| shellcheck, actionlint | clean |

## Data: numbers that can be wrong

| # | Severity | Finding | Evidence | Status |
| :--- | :--- | :--- | :--- | :--- |
| D1 | Critical | A lost 50/50 is only recognised by item id or **English** name. Genshin's server sends no id, so an account whose game runs in another language shows no loss and no guarantee | Tested | |
| D2 | Critical | Copies across sources are matched by translated name: a Paimon import plus a sync in another language stores every pull twice, doubling pity | Tested | |
| D3 | High | Six Star Rail characters that joined the loss pool later (Seele, Blade, Fu Xuan, Yunli, Argenti, Silver Wolf) count as 50/50 **wins** | Tested; the dates they joined come from the wiki | |
| D4 | High | UIGF v4 files without the optional name, type and rank import as nothing and leave an empty account | Tested | |
| D5 | High | Paimon export writes pity 1 for every 5★ and totals where counters belong | Tested | |
| D6 | High | UIGF export of Genshin pulls leaves the required item id empty | Tested | |
| D7 | High | After importing a file that holds only recent pulls, a normal refresh stops early and never fetches the older ones | Read | |
| D8 | High | A wrong row from a file can never be repaired by official data, not even by a full refresh | Tested | |
| D9 | High | Two real pulls of the same item in the same second can be merged into one | Tested | |
| D10 | Medium | A pull matched to a Paimon row loses its real id, so those banners are downloaded in full on every refresh | Tested in part | |
| D11 | Medium | Genshin wish types 301 and 400 are not matched to each other, which duplicates pulls | Tested | |
| D12 | Medium | Launch-evening pulls on American and European servers read as losses: dates are compared without the time zone | Tested | |
| D13 | Medium | A gap in the history gives impossible pity such as 120 of 90, with no hint | Tested | |
| D14 | Medium | The first 5★ of a history that starts mid-count drags the average down | Read | |
| D15 | Medium | The open 4★ counter is computed but never shown; a 5★ resets it, which paimon.moe does not do | Tested | |
| D16 | Medium | Genshin still shows 50%, without Capturing Radiance (5.0) | Read | |
| D17 | Medium | An unknown item in a Paimon file is dropped and shifts later pity; one unknown item fails the whole export | Tested | |
| D18 | Medium | Zenless files on a 3/4/5 rank scale read every A-rank as S-rank | Tested | |
| D19 | Medium | A catalog review can be applied although the data changed after it was made | Tested | |
| D20 | Medium | Star Rail collaboration warps have no odds or soft pity | Inferred | |
| D21 | Medium | A database from a newer version opens without complaint; a damaged one gives only "file is not a database"; nothing is copied before an upgrade, a clear or a delete | Tested | |
| D22 | Low | The import picker offers `.xlsx`, which nothing can read. A time ending in `Z` is taken as server time. Files without a time zone are always UTC+8 for Zenless. A file whose rows are all skipped leaves an empty account. The Beginners' Wish shows 90. Nicknames refuse correct Persian spelling and joined emoji | Tested or read | |

## Speed

| # | Severity | Finding | Evidence | Status |
| :--- | :--- | :--- | :--- | :--- |
| P1 | High | History search takes 245 to 526 ms per key at 50,000 pulls: every row is a deep reactive proxy and every row is in the page | Tested | |
| P2 | High | The whole history crosses to the window as 14.1 MB of JSON at 50,000 pulls | Tested | |
| P3 | Medium | Building the catalog index blocks the window for 189 ms; without the proxy it takes 0.8 ms | Tested | |
| P4 | Medium | Every screen loads and recomputes the whole account: 75 to 300 ms at 50,000 pulls, of which the calculation is 6 ms | Tested | |
| P5 | Medium | Reading stored banner matches (34 to 43 ms) is slower than working them out (9 to 13 ms), and opening History writes to the database | Tested | |
| P6 | Medium | Settings writes with a forced disk flush run on the main thread and can freeze the window | Read | |
| P7 | Medium | Merging 20 pulls costs as much as the account is large; text keys are repeated in every index | Tested | |
| P8 | Low | The backdrop reads computed styles every frame; Zenless cards use a repainting shadow filter; art is measured on the main thread | Read | |

## Interface

| # | Severity | Finding | Evidence | Status |
| :--- | :--- | :--- | :--- | :--- |
| F1 | High | After a catalog update is applied, also at start, **every picture on the Overview disappears** until the next restart | Tested: 9 pictures, then 0 | |
| F2 | High | "Time left" never moves and banners never start or end while the app is open | Tested over five simulated hours | |
| F3 | Medium | On Linux the art is never centred: the CSS it relies on does not exist in WebKitGTK | Tested on 2.52.6 | |
| F4 | Medium | A failed refresh names the menu of the game on screen, not of the game being refreshed | Tested | |
| F5 | Medium | Every page change rebuilds the page and loses History's filters and scroll position | Read | |
| F6 | Medium | A refresh cannot be cancelled | Read | |
| F7 | Medium | "Version X is available" has no way to get it; the credits' links, releases and issues addresses are never used | Read | |
| F8 | Medium | The core can show which of your pulls an update changes, past updates and found game folders; the interface never does | Read | |
| F9 | Medium | Display fonts exist only on Windows, so Linux shows plain ones. The stated reason (the security policy) is wrong: fonts are already bundled | Tested | |
| F10 | Medium | Error messages vanish after 7 seconds, cannot be closed and are not announced to screen readers | Read | |
| F11 | Medium | Tabs ignore arrow keys; the link popover does not close on an outside click | Read | |
| F12 | Low | Both Genshin corner ornaments sit in the top-left corner; "right now.The next" misses a space; History faces overlap; the sticky header's corners show | Seen | |
| F13 | Low | The same pity number appears three times; art sits in dark boxes with much empty space; no luck, 50/50 record, monthly view or planner | Seen | |
| F14 | Low | State, API and styles are one object, one list and 397 dense global lines; types are kept by hand in three places | Read | |
| F15 | Low | Storage reads at start and file-dialog errors are not guarded | Read | |

## Network, security, cloud and game catalog

No critical finding, and the security core (signatures, sign-in, backup encryption, link handling) is sound. The serious problems are
quiet data loss.

| # | Severity | Finding | Evidence | Status |
| :--- | :--- | :--- | :--- | :--- |
| S1 | High | Cloud backup keeps the newest 5 files over all PCs, whatever is in them: five small backups from a second PC delete the only full one. It also uploads when nothing changed | Tested | |
| S2 | High | A new element or path in a game makes every installed app refuse the whole catalog release, silently | Tested | |
| S3 | High | When Google's sign-in expires, the saved backup passphrase is deleted and automatic backup turns off without a word | Tested | |
| S4 | High | A different or mistyped passphrase on a second PC is accepted, and its backups then push out the good ones | Tested | |
| S5 | Medium | A dropped connection is not retried and loses the whole banner; being rate limited throws away pages already fetched | Tested | |
| S6 | Medium | Zenless rerun pulls from files are only partly corrected by a refresh | Tested | |
| S7 | Medium | Automatic backup runs only at start, before the day's refresh, and hides failures | Read | |
| S8 | Medium | A half-published catalog release delays updates by 24 hours; that window exists on every publish | Tested | |
| S9 | Medium | If the clock was once wrong, periodic checks stop until that date passes | Tested | |
| S10 | Medium | A large folder hides Wine prefixes on Linux; some launcher layouts are never looked at | Tested in part | |
| S11 | Medium | With two installs of a game only the first one's history link is tried | Read | |
| S12 | Medium | A fallback would write the cache that holds the login key to the temp folder, which SECURITY.md rules out. It cannot work and should go | Read | |
| S13 | Medium | The Windows system proxy is ignored | Read; effect inferred | |
| S14 | Medium | Catalog checks make four slow, uncompressed requests, each with a new connection pool | Read | |
| S15 | Medium | Password-store calls can hold up the network threads | Read | |
| S16 | Medium | PRIVACY.md asks for security reports in public issues, SECURITY.md forbids it | Read | |
| S17 | Medium | The pasted history link may be remembered by the web view's autofill | Inferred | |
| S18 | Medium | The page can name any file path to read or write; the dialogs should open on the Rust side | Read | |
| S19 | Low | Shell: broader permissions than used, zoom keys dead on Linux, no crash record, a second start opens an error window, white flash at start, window size forgotten | Read | |
| S20 | Low | Catalog: one damaged cached file falls back to the bundled release; old files never deleted; parts named by version, not by hash; no disk flush; no age shown | Read | |
| S21 | Low | Network: errors hide their cause; replies are read without a size limit; no compression | Tested in part | |
| S22 | Low | Cloud: Cancel can be lost; large browser cookies break sign-in; "connected" shows too early; no retry; storage-full guess on rate limits; passphrase not normalised | Tested in part | |
| S23 | Low | Privacy: the log can hold UIDs, which PRIVACY.md does not say; About shows an internal description and says pictures are kept on the PC | Read | |
| S24 | Low | Dead code, duplicated file writers, dependency versions repeated per crate, `ring` marked deprecated by rustls, no tests for page fetching or a full sign-in | Read | |
| S25 | Low | The disk is searched again for every link lookup, Settings visit and export | Read | |

## Tooling, releases, documentation

| # | Severity | Finding | Evidence | Status |
| :--- | :--- | :--- | :--- | :--- |
| T1 | High | A push to main signs and publishes the game catalog without running any test, so a bad banner reaches every user | Read, confirmed twice | Fixed: a test job must pass before signing. Not yet run on GitHub |
| T2 | High | That workflow can be started by hand from any branch, with the signing key | Read, confirmed twice | Fixed in the workflow: main only, and only the newest data on main. **Waiting on the owner:** move the key into the `catalog-signing` environment and delete the repository secret |
| T3 | Medium | If an upload of a feed fails half-way, the next run can publish a lower version, which every app then ignores | Read | Fixed: a missing file stops the run, and recovery cannot go to a lower number (`test_fetch_published.py`, `prepare-catalog.test.mjs`) |
| T4 | Medium | Release notes: the free AI fallback service closed on 2026-07-30; the Anthropic request sends a setting current models refuse, so it always falls back | Read | Fixed (`test_release_notes.py`). The new request was not sent to the paid service |
| T5 | Medium | A version tag releases without checking that the commit is on main, and skips several test suites | Read | Fixed: the commit must be on main and all of CI runs. Not yet run on GitHub |
| T6 | Medium | A closed catalog proposal comes back; a conflict fails daily in silence; a change in Paimon.moe's format stops the whole update | Read | Fixed: closed proposals stay closed, failures open one issue, each game is updated on its own (`test_catalog_workflow.py`, `update-catalog.test.mjs`) |
| T7 | Medium | Scripts need Node 22.18 but 22 is accepted: on older ones they silently do nothing | Read | Fixed: 22.18 is the minimum everywhere it is checked, and CI reads `.node-version` |
| T8 | Medium | The Linux installer deletes `target`, `node_modules` and `dist` even if they were there before; ignores a failed `apt-get update`; downloads the wrong Node on ARM | Tested in part | Fixed (`test_install_sh.py`, with stand-in tools). Not run for real, nor on ARM |
| T9 | Medium | Linux packages do not stamp catalog versions, so an old downloaded catalog wins over a newer bundled one. The Arch package still builds 0.7.0 | Read | Fixed: `stamp-catalog.mjs`, used by the installer, both Arch packages and the release (`stamp-catalog.test.mjs`). `makepkg` was not run. The Arch checksum is refreshed by hand after a release |
| T10 | Medium | A farming schedule is generated every day, tested and credited, and nothing uses it | Tested | Fixed: removed |
| T11 | Medium | The picture name table is never regenerated: 240 of 386 Genshin items miss an entry and use the second-best picture | Tested | Fixed: regenerated by the daily update; Genshin went from 146 to 386 entries (`update-catalog.test.mjs`) |
| T12 | Medium | Release notes publish raw @mentions and links from commit subjects | Tested | Fixed (`test_release_notes.py`, `markdown.test.mjs`) |
| T13 | Medium | The release guide describes an installer that no longer exists, and CI steps that do not run | Read | Fixed |
| T14 | Low | CI: no cancelling of outdated runs, no browser cache, no failure screenshots, no size budget; the audit job compiles its tool every time; Dependabot does not group packages that must move together | Read | Fixed; the size limit is measured again once the new interface is in. Not yet run on GitHub |
| T15 | Low | The browser test waits a fixed 106 s, one of its checks can never fail, and a new unit test file is skipped until it is added to a list | Tested | |
| T16 | Low | Catalog data: aliases always empty; few 4★ rate-ups; Star Rail and Zenless banner history starts late; two sources of truth for Genshin reruns | Tested | Documented in `docs/game-catalog-updates.md`; the missing data itself is not added, because no reliable source for it was found |
| T17 | Low | Several documents describe older versions of the app or of the workflows | Read | |

## Worth keeping

Signed, versioned catalog feeds with review before they change results. All-or-nothing imports and migrations. WAL with separate
read connections. Atomic file writes. Strict content policy. The history link kept out of logs and errors. Actions pinned by hash,
least-privilege jobs, tested workflow scripts. Browser checks that target real regressions.
