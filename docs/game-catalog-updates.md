# Game catalog updates

Wishtory separates metadata updates from app releases. The desktop app requests only signed data assets from this repository's `catalog-v1` GitHub Release: the item catalog, the banner list and the pity rules (three independent feeds, each published as `<name>.envelope.json`). It never sends a UID, pull, game cache path, or other account data with that request.

## Sources and review

- [EnkaNetwork processed stores](https://github.com/EnkaNetwork/API-docs/tree/master/store) provide stable item IDs, rarity, English names, localization hashes, and game traits for Genshin Impact, Honkai: Star Rail, and Zenless Zone Zero. The catalog updater normalizes source-specific values into Wishtory's game-specific traits.
- [Paimon.moe's published item data](https://github.com/MadeBaruna/paimon-moe/tree/main/src/data) provides exact native backup keys for Genshin items. Wishtory uses those keys to import and export native backups without guessing item names.
- [HoYoverse's wiki](https://wiki.hoyolab.com/) and the [UIGF](https://uigf.org/) dictionary of Zenless Zone Zero (MIT) provide its Bangboo, which Enka's store does not have (`scripts/zenless-wiki.mjs`). The number is the game's own, from UIGF. The name is the wiki's English one, else UIGF's. The rank is the one in the wiki's list in any language, never read from the number; a rank the wiki has wrong is corrected in `RANKS_BY_HAND`. A Bangboo that lacks a number, a rank or a name is not added, and the run warns about it. Neither source is promised to anybody: when one is away, the Bangboo already in the catalog stay and everything else is updated.
- The community wikis for [Genshin Impact](https://genshin-impact.fandom.com/), [Honkai: Star Rail](https://honkai-star-rail.fandom.com/) and [Zenless Zone Zero](https://zenless-zone-zero.fandom.com/) help verify newly introduced paths, attributes, specialties and banner dates when upstream data changes. They are references for checking game terminology; the updater reads the machine-readable sources above.

These projects and their data remain theirs; Wishtory is an independent, non-affiliated client. Catalog records are factual game metadata, and the source links above are provided for attribution and review.

The **Review game catalog updates** workflow runs every day and can also be run manually from GitHub Actions after a game patch. It builds a candidate, checks required metadata and minimum per-game counts, retains known rows omitted by an upstream refresh, and creates or updates a PR. If an earlier run already pushed the `catalog-refresh` branch but no PR was opened (for example Actions was not allowed to create one), the next run opens the PR for that branch even though it finds nothing new to commit. It also tracks the banner schedule (see below). A candidate that only adds items is merged by itself (see Automatic merge); review the diff of any other before merging it. The action never edits wish records, and it never edits the pity rules (`catalog/rules.json`, see below), which are changed by hand in a PR.

### Automatic merge

The **Merge safe game catalog updates** workflow (`catalog-automerge.yml`) merges the review PR by itself when CI has passed on it, and starts **Publish signed game catalog** (a merge made with the workflow token does not start it on its own). It merges only when all of this holds, and otherwise leaves the PR open and says why in the run summary:

- CI passed on the exact commit that is merged, and the branch is up to date with `main`, so the merged tree is the tree CI tested.
- Every commit is the bot's own: a commit by a person means a person wants to review it.
- The only files changed are `catalog/catalog.json` and `catalog/manifest.json` (each run keeps the manifest's component versions in step with the feeds through `npm run catalog:sync`; a Rust test requires them to match), and with them, optionally, `src/data/materials.json`, the Genshin materials list (see below). A change to `catalog/banners.json`, a change to the materials list on its own, or any other file always waits for you. `scripts/test_catalog_workflow.py` runs this check from the workflow file.
- Every entry of the change log this release would publish is `info` (new items with a name no other item has). A rename, trait fix, rarity change or removal (`minor` or `major`) waits for you.

New 5★ characters need a banner entry. Only Genshin's banners are drafted from a published schedule (Paimon.moe). Honkai: Star Rail and Zenless Zone Zero banners are entered by hand from the official announcements: for Zenless Zone Zero the report offers draft rows with dates inferred from the version cadence, which are a starting point to check, and for Honkai: Star Rail it only gives context (see below). Rows for a version that is announced but has not started are marked as such in the commit message. When a merged PR listed any, the workflow opens the issue "New 5-star character needs a banner entry" (or adds to the open one) and copies that part of the PR description into it, draft rows included, because the description is gone from view after the merge and the next check no longer reports a character that is already in the catalog.

To switch it off, set the repository variable `CATALOG_AUTOMERGE` to `false` (Settings, Secrets and variables, Actions, Variables). It needs *Allow rebase merging* on, and it cannot merge if a branch rule demands a review, since the workflow token cannot approve its own PR; the run then fails with a message and you merge by hand. Loosen the severity rule in the "Check that the candidate is safe to merge" step if you want minor changes merged too.

After merge, **Publish signed game catalog** sets the versions, signs the catalog, the banner list and the rules using the repository secret and updates the `catalog-v1` release assets (`catalog.envelope.json`, `banners.envelope.json`, `rules.envelope.json`). It only publishes a file whose content differs from what is published now. The app checks once per day when online and keeps its last valid cache when a feed is unavailable or invalid.

Two details keep the version numbers trustworthy:

- The workflow reads what is published through `scripts/fetch-published.sh`. Only "the release does not exist yet" counts as a first publish; any other failure (network, rate limit) stops the run, because publishing from a wrong baseline could produce a version lower than the live one, which every app ignores.
- The app prefers a cached feed over the copy bundled in its installer when the cache's version is not lower. The **Release** workflow therefore stamps the published versions into the bundled `catalog/*.json` before building (`prepare-catalog.mjs --stamp`), so a fresh install is never outranked by older cached content after an upgrade.

App versions up to 0.0.2 asked for `catalog.json` and `banners.json`, names the workflow never uploaded, so their update checks always ended in a 404. The workflow keeps a copy of both envelopes under those old names so those apps start receiving updates.

## Pictures

Addresses of pictures are no part of the catalog: apps that are installed today refuse the whole item list over a field they do not know. `npm run icons:update` writes them to `src/data/icons.json`, which comes with the next app version, and reports every item without a picture and every name it cannot match for certain. It takes Zenless's larger pictures from the wiki, matching W-Engines and agents by name (those no rule can tell are listed in `BY_HAND` in `scripts/update-icons.mjs`) and Bangboo by number. A Bangboo that was added since the last version shows the game's emblem until then.

## Banner list

`catalog/banners.json` lists banner events: which 5★ items each one featured and when it ran. It is signed with the same key and published as the `banners.envelope.json` asset of the `catalog-v1` release. The app checks it once per day and when you press **Update banners**, and keeps the last valid copy when the feed is unavailable or invalid.

- `start` and `end` are inclusive **server-local** clock times (`YYYY-MM-DD HH:MM:SS`), the same clock as the `time` of each wish record, so they are compared with it directly. Genshin Impact Phase II starts at `18:00:00` server time and the previous phase ends at `17:59:59`. Phase II ends at `14:59:59` on the day before the next version (HoYoverse's event wish notices give `14:59`), and that version's Phase I is listed from `15:00:00` the same day, so windows never overlap. The real start is the update time (11:00 UTC+8, a different clock time per server), and event wishes cannot be pulled before it. Zenless Zone Zero follows the same rule: Phase II starts at `12:00:00`, Phase I of a version is listed from `15:00:00` the day before it opens, and a phase ends at `11:59:59` (Phase I) or `14:59:59` the day before the next version (Phase II). Exclusive Rescreening, the selectable rerun channel, is listed as its own event beside the live Exclusive Channels, with its three selectable agents as `featured_5`. A phase with two concurrent banners (Genshin Character Event Wish and Wish-2, ZZZ's two Exclusive Channels) lists both banner titles in `name`, joined with ` / ` in `featured_5` order.
- `pool` is the banner key used by the pity rules: `character` or `weapon` for every game, plus `collab` and `collab_weapon` for Honkai: Star Rail.
- `featured_5` holds the game item IDs of every 5★ featured in that event. A Genshin character event with two concurrent banners lists both characters. `gacha_ids` holds the `gacha_id` values the game reports for the banner (Honkai: Star Rail and Zenless Zone Zero) and may be empty: the app then learns which `gacha_id` belongs to which banner from the 5★ pulls that a listed banner features. Where several banners run at once, list one event per phase with every featured 5★ of that phase.
- A phase can feature a 5★ that a lost 50/50 gives as well, as Star Rail did with Blade from 23 July to 12 August 2025, beside the warps of Firefly and Jingliu. List it like every other. The app then leaves the result open, unless the 5★ before was lost, or another 5★ with the same `gacha_id` shows whose warp it was.
- An `end` in 2099 (`2099-12-31 23:59:59`) says that nobody has named an end. The list has to give one, because versions up to 0.8.1 refuse a list with an `end` that is no clock time; those count the days down to it. Newer ones keep such a banner open and say nothing about its end. Both collaborations of Honkai: Star Rail are listed this way, since HoYoverse only says that they stay for a long time. Give them their real end when there is one. The start of the first (`hkrpg-collab-version-3-4`, 2025-07-11 at 12:00 server time) is inferred from the second, not official.
- Add new events in a PR. You never bump a version: when the file is published, `scripts/prepare-catalog.mjs` sets `banners_version` (and `catalog_version`) to one above the published value, or keeps the file's own number if that is already higher. Clients ignore lower or equal versions, so every correction is published as a newer version. Every `featured_5` ID must exist in `catalog/catalog.json` with rarity 5; a test checks this.

### When it runs

Every day at 08:24 UTC, and by hand from the Actions tab. The game data it reads (EnkaNetwork, Paimon.moe, the wiki and UIGF) is itself only updated some hours or days after a game patch, so running daily keeps the delay down to that lag, instead of adding up to a week on top of it. A day on which nothing changed does nothing: when the review branch already holds the same candidate on top of today's `main`, with the same PR description (or when you closed that PR), the run leaves the branch, the PR and its CI result alone, instead of replacing an identical commit and restarting CI every day. GitHub switches scheduled workflows off in a public repository after 60 days without activity, so if the check goes quiet, start it by hand once.

### Tracking the banner schedule

The daily workflow runs `npm run banners:track`. Paimon.moe publishes Genshin Impact's schedule as data, so for Genshin character and weapon events (Paimon.moe's `characters` and `weapons` lists; its Chronicled Wish list is not tracked) the script:

- **drafts** events that are newer than the list, with windows converted to the conventions above (a character draft has only the first banner's title, so add the second before merging; a weapon event is always "Epitome Invocation", so its draft is complete). Both kinds follow the same windows: every weapon event since 2023-07-05 in the list agrees with Paimon.moe under these conventions;
- corrects Paimon.moe's end time for the last phase of an update. HoYoverse's event wish notices end it at `14:59` (server time) on the day before the next update opens, but Paimon.moe lists 3.8 and 6.0 ("Luna I") as `17:59:59`. A `17:59:59` end on the day before an update launch is read as `14:59:59`, so the tracker does not report it as a difference;
- **reports** existing events that differ from Paimon.moe, without changing them, because the list was checked by hand against HoYoverse's notices;
- **reports** 5★ characters that are new in the item catalog, for every game, with what can be said about their schedule. Honkai: Star Rail and Zenless Zone Zero have no public schedule, so this is how their new characters get noticed:
  - **Zenless Zone Zero:** draft rows. Every window in the list opens the second the last one ends, so the next start is reliable; the end is a guess, because windows lately alternate between 20 days (12:00:00 to 14:59:59) and 22 days (15:00:00 to 11:59:59) but have run from 12 to 38. Which of the next two windows a new agent is in is not known, so each is offered in both. Ids follow the list (a window opening at 15:00:00 counts from the next day, and a second agent gets a name suffix). Banner titles and the agent's W-Engine banner are not drafted.
  - **Honkai: Star Rail:** no dates. Window lengths vary and a new version has opened between 0 and 20 hours after the last one ended, so neither end can be inferred; the report names the list's latest window instead.

Genshin drafts go into the review PR as changes to `catalog/banners.json`. The Zenless drafts and the Star Rail note are only text in the report, on purpose: a row with inferred dates must never reach the published list unless a person checked it, and keeping `banners.json` untouched also keeps an item-only update eligible for automerge. You paste the row you want after checking the notice. When the check changes no file but has something to review, it opens or updates one issue titled "Banner list needs review", and closes it when there is nothing left. Always check drafts against the official notice: Paimon.moe is a community source and can lag or be wrong.

### Genshin materials list

After the banner tracking, the workflow runs `npm run materials:update` (`scripts/update-materials.mjs`). It reads Paimon.moe's data modules as plain data (never running them) and writes `src/data/materials.json`: which talent books and weapon materials can be farmed on which weekday, and which characters and weapons use them. Items are matched to the catalog through `paimon_key` and written by catalog name; anything that cannot be matched is reported in the log, never guessed. Paimon.moe lists no farm days for the weapon series of the newest regions, so those come from `SERIES_OVERRIDES` in the script; add the three series of a new region there, checked against the in-game domain schedule.

- A failure of this step only prints a warning; the catalog update goes on without it. The script refuses a result with fewer than ten series of either kind, or with far fewer characters and weapons than the file already has.
- The file is part of the review PR (and of the "identical candidate" comparison above). It is bundled with the app, so it only reaches people with the next app release. The window does not read it yet: it is kept current for the Genshin farming screen, which does not exist.

## Zenless rerun channels

Exclusive Rescreening and W-Engine Reverberation are separate Signal Search channels with their own counters: cumulative over every period, independent of the Exclusive and W-Engine channels (HoYoverse's channel notices). Wishtory handles them as two more pity pools, `rescreening` and `reverberation`.

- **Fetching:** the history API takes them as `real_gacha_type` 102 (Rescreening) and 103 (Reverberation) together with `init_log_gacha_base_type`, and reports their records as the ordinary types 2 and 3. Wishtory therefore stores the channel it asked for, and keeps a rerun channel's records only if none of them also came back from an ordinary channel (a server that ignored the request would otherwise relabel the Exclusive history). A channel the server cannot answer for is skipped and mentioned after the refresh; the other channels are still saved.
- **Banner list:** the list's shape is fixed for installed apps, so the rerun periods are ordinary `character` / `weapon` entries whose **id ends in `-rescreening` or `-reverberation`**. That suffix is how a pull finds its entry, and how Exclusive and W-Engine channel pulls avoid matching one. Keep it when adding a period; the tracker script does not draft these (they are not in Paimon.moe's data).
- **Pity numbers:** `rules.json` uses 90 for Rescreening and 80 for Reverberation, inherited from the channels they mirror. HoYoverse does not publish a count for them, so treat both as working figures.
- **No win / loss tracking:** the first S-Rank of each period is the player's own pick (the Special Guarantee), so there is no coin flip to record.
- **UIGF:** the standard lists only channels 1, 2, 3 and 5. Wishtory exports a rerun pull as 2 / 3 and adds a `wishtory_gacha_type` field that it reads back on import; other tools ignore the field and see ordinary channels.
- A live fetch also corrects pulls that were imported as the ordinary channel (for example from another tool), because it reads them from the rerun channel.

## What an app does with data it does not know

Apps after 0.8.1 read the feeds leniently, because an app stays installed for longer than a game stays the same:

- Unknown fields are ignored. An unknown element, path or specialty is kept as long as it is a plain lowercase word (`a` to `z`, `0` to `9`, `_`, `-`, at most 40 characters).
- An item, banner or change that cannot be used (another game, a kind or pool the app does not know, a text that is too long, a date that does not exist) is left out, and the rest of the file is used. A file without a single usable row is refused.
- A release with a change the app cannot read is never applied by itself. It waits for a review.
- Every feed must carry its own counter (`catalog_version`, `banners_version`, `rules_version` or `manifest_version`) and none of the others. This is what stops one signed file from being served in the place of another.

Apps up to 0.8.1 refuse the whole release instead. Until those are gone, a new element or path still needs an app release first.

## Pity rules

`catalog/rules.json` holds what used to be tables in the Rust code: each banner's hard and soft pity and 50/50 odds, the permanent pool of every game (ids and English names), permanent-pool items that were also featured for a window of dates, and Zenless Custom Search. It is signed and published like the other feeds (`rules.envelope.json`, version `rules_version`), so a game change reaches users as a data update instead of an app release.

- Edit it by hand in a PR. The app validates the whole file and ignores one that is malformed. Apps up to 0.8.1 also reject unknown fields, so a new field has to wait until those are no longer in use (see "What an app does with data it does not know").
- Soft pity values are community estimates; hard pity values are the in-game guarantees. The Chronicled Wish numbers follow secondary sources and are the least certain.
- A featured window (`from` / `to`, server-local dates, inclusive) makes a pull of that item inside the window count as featured, never as a lost 50/50.
- `custom_search.from` is the server-local time from which Custom Search applies; its `engines` map each W-Engine to its agent. An agent that Custom Search takes in has to be named there, or the result stays open when a lost search gives them.
- Seele, Blade and Fu Xuan (version 3.2) and Yunli, Argenti and Silver Wolf (4.2) joined Star Rail's permanent pool. Whether their Light Cones did is not known, so the app leaves the result of one open where no banner is listed (`MAY_HAVE_JOINED` in `banners.rs`). With a source that they joined, add them to the permanent pool here.
- Changing a banner's `key` is an app change: keys must match what `pity.rs` derives from the game's gacha types (a test checks this).

## Catalog releases, the manifest and the change log

People see one **Game catalog**, labelled with the day its manifest was published (UTC), such as `2026.12.04`: the status bar and Settings show the date from the manifest's `generated_at`. The counters stay internal, because apps compare them to decide which release is newer and ignore any that is not higher, so they only ever go up and are never shown. Two releases on one day show the same label. Underneath, the three feeds above are unchanged (`catalog.envelope.json`, `banners.envelope.json`, `rules.envelope.json`, plus the legacy `catalog.json` and `banners.json` copies). A fourth signed asset, `manifest.envelope.json`, names the exact version of each (`components`) and carries the change log (`changes`). Its `manifest_version` is the counter apps compare; users see its `generated_at` day instead. Older apps ignore it.

- **Publishing order.** `catalog-release.yml` signs everything, uploads the component feeds first (step "Publish component feeds") and the manifest last (step "Publish manifest"). A manifest is published when a component is newer than the one the published manifest names, or when none is published yet. `manifest_version` is the published one plus one (never below the number in `catalog/manifest.json`). Run the workflow manually with `force` to republish.
- **When something is missing.** An app that sees a manifest whose component is missing, older or newer than named treats the release as not ready: it changes nothing and asks again within the hour (apps up to 0.8.1: the next day). If a run stops after the components but before the manifest, run the workflow again.
- **Change log.** `scripts/changelog.mjs` compares the new feeds with the published ones and writes one entry per change with a severity: `major` (can change how saved pulls are read: banner removed or its dates, featured 5-stars or pool changed, a pity or 50/50 rule, the permanent pool or featured windows, an item's rarity), `minor` (small corrections: names, aliases, traits, `gacha_id`s added, 4-star lists) or `info` (new items and banners). The review PR description lists the generated entries, so you see what users will be told.
- **Notes and overrides.** Add `catalog/changes.json` in the same PR: `{ "schema_version": 1, "notes": [{ "id": "banners:window:hk4e:<banner id>", "note": "Plain words for users.", "severity": "minor" }] }`. Ids are shown in the generated list's source (`node scripts/changelog.mjs --new <dir> --published <dir> --out <file> --summary <file>`); a note whose id is not in the release is ignored. Notes only apply when a manifest is built, so keep them in the PR that changes the data.
- **Bundled manifest.** `catalog/manifest.json` names the bundled component versions and gives the lowest manifest version. `release.yml` stamps it with the published versions, like the feeds.

### What users see

Wishtory downloads and verifies a newer release but does not use it yet, then checks on the person's own PC which saved pulls it would read differently (banner, 50/50 result, pity number, displayed name or rarity). A release that affects no pull is applied by itself (a setting turns that off) and noted in the catalog history. A release that affects even one pull waits: a notice at start-up and a badge on Settings, and a review page with the change log by severity and the affected pulls per account, with **Apply** and **Not now**. Severity does not decide this for items and banners: any affected pull needs a review. The one exception is a `major` change to the pity rules (hard or soft pity, the 50/50 odds): it changes what the Pity page says about every account even when no saved pull is placed differently, so it always waits for a person, whatever the setting says. Nothing about the person's history leaves the PC: the check is a plain request for the fixed public files.

## One-time setup

1. In GitHub, open **Settings → Secrets and variables → Actions → New repository secret**.
2. Name the secret `CATALOG_SIGNING_KEY`.
3. Set its value to the complete PEM text from the ignored local file `catalog/catalog-signing-key.pem`.

The public half is checked in at `catalog/catalog-public-key.txt` and embedded into the app for signature verification. Never commit or paste the private key into an issue, PR, or chat. The private file is excluded by `.gitignore`.

## Replacing the signing key

Every installed app trusts only the key(s) built into it (`catalog/catalog-public-key.txt`, one base64 key per line; `#` comments and blank lines are ignored; at most two). An app can only learn a new key from an **app release**, so replace the key in two steps, never one:

1. **Pin both.** Generate the new key pair and add the new public key as a second line below the current one. Release the app. Keep signing with the old key (`CATALOG_SIGNING_KEY` unchanged): every app, old or new, still accepts the feeds. `scripts/sign-catalog.mjs` accepts a signing key that matches either line.
2. **Switch the signer.** Once most people run a release that carries both keys, set `CATALOG_SIGNING_KEY` to the new private key and run **Publish signed game catalog** by hand (`workflow_dispatch`, force). Apps that carry the new key accept it; apps that do not keep their current data and the app update notice reaches them.
3. **Drop the old key.** In a later app release remove the old line, so a leaked old key can no longer sign anything those apps accept.

Replacing the key in a single step (what a one-line change to `catalog-public-key.txt` does) stops catalog updates for every app released before it, and the published feeds must be re-signed at the same time or new builds reject them. If the old private key has leaked, do step 1 and 2 as fast as possible: apps that only carry the old key keep trusting it until they are updated.

## Rollback

If a catalog PR introduced bad metadata, restore the prior item data in a new PR. Merge it to publish a new signed asset: the version is raised automatically, because clients reject lower versions and a rollback must be published as a newer version containing the restored data.

The local scripts are `npm run catalog:test`, `npm run catalog:update`, `npm run catalog:sync`, `npm run banners:track`, `npm run materials:update` and `npm run catalog:sign`. `scripts/prepare-catalog.mjs` and `scripts/fetch-published.sh` are run by the workflows only. A local catalog update needs internet access to the upstream sources; the scheduled GitHub Action has that access.
