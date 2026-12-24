# Review of the network, cloud, catalog, discovery and shell track (wt/io, 0aa2837)

Compared with the released 5ea08fa (0.8.1). No project file was changed. My copy, tests (`review_*`) and the hostile page are in
`docs/handoff/review/r2-check/`. Only servers on this machine were used.

**What I ran:** core tests 359 passed, 2 ignored; shell tests 6 passed (both as the builder says). 13 experiments of my own, and the
real shell on a virtual screen with a hostile page. I did not repeat fmt and Clippy. Nothing was run on Windows, and nothing against
Google, HoYoverse, GitHub or Enka.

"Reproduced" means I saw it happen. "By reading" means the code says so and I did not run it. Paths without a folder are in
`crates/wishtory-core/src/`.

## Findings

### Critical

**1. A PC's own last full backup is deleted when another PC has a larger one.** Sure. Reproduced.
- Where: `cloud/retention.rs:28-34`; the test at `:195-197` even requires it.
- Situation: PC A backs up 1,999 pulls of one account, PC B 899 pulls of another. B's history is lost (reset, damaged, cleared), B is
  refreshed and backs up a few new pulls at a time.
- What goes wrong: after the 5th small backup in the same week and month, B's full one is deleted. It is no longer among the newest
  5, the small ones stand for its week and month, and "the one with the most pulls" is A's, of another account. Those 899 pulls are
  then nowhere. More pulls does not mean that the same pulls are in it.
- The task's decision ("the most pulls over all devices is never deleted") is met to the letter, but it does not protect this case.
- Fix: also keep this PC's own largest in the set. Better: keep every own backup that has more pulls than each newer own one.

**2. A PC that still runs 0.8.1 deletes the new backups of every PC.** Sure of the mechanism. Reproduced with the released loop against
the fake Drive, not with the 0.8.1 program.
- Where: `cloud/drive.rs:19` keeps the name `wishtory-backup-…wshb`; 0.8.1 `cloud/mod.rs` deletes everything with that name after the
  5th newest, whoever made it.
- Situation: two PCs, one updated. 0.8.1 with automatic backup uploads every day, also when nothing changed.
- What goes wrong: 5 uploads later the full backup, the weekly and monthly ones and all older passphrase sets are gone. A PC that is
  still used uploads again; one that is retired does not. Nothing updates by itself, so mixed versions are normal.
- `docs/cloud-backup.md:11` ("It never deletes a backup of another PC") and `PRIVACY.md:67` say otherwise and give no warning.
- Fix: give new files a name that 0.8.1 does not match and read both names. Cost: 0.8.1 cannot see or restore the new ones. At the
  very least say in the guide, the release notes and on the backup page: update every PC first.

### Important

**3. Starting over can stop half-way, and the old set goes on under the new passphrase.** Sure. Reproduced (interruption made by hand).
- Where: `cloud/mod.rs:363-367` saves the passphrase first, then the settings; `:623-627` then skips the check, because the newest
  backup is one this PC knows.
- Situation: the app is closed, the disk is full or the settings cannot be written between the two.
- What goes wrong: state "Ready", and all 7 backups that followed went into set 0 under the new passphrase. Tidying removed this PC's
  older ones; only the other PC's file still opened with the old passphrase. That other PC then stopped with "wrong passphrase".
- Fix: save the settings first (new set, nothing known to open), then the passphrase. Or keep with `opens` which passphrase it was.

**4. Signing in can overwrite the only copy of the passphrase.** Sure. Reproduced twice.
- Where: `cloud/mod.rs:261-265` and `:289-291`. The code itself says "the saved one may be the only copy".
- Situation a: signed in to account X, sign in again but choose account Y, which has no backups, with another passphrase. "Nothing to
  test" counts as fitting, so the passphrase of X's backups is replaced.
- Situation b: the settings were lost (see 6) and a typing mistake is made. A saved passphrase is only looked at when the settings name an
  account, so the right one is replaced by the wrong one.
- Fix: always read the saved one. Replace a different one only when the new one opened a backup, or after an explicit yes.

**5. The page can take the window to any address on the internet, with data in it.** Sure on Linux. Reproduced in the real shell.
- Where: no `on_navigation` anywhere in `src-tauri/src`. The content policy does not cover this.
- What happened: my page read `list_accounts` and set `location.href` to a server on this machine. The server received the data, and its
  page then stood in the Wishtory window. The foreign page could call no command. `fetch`, pictures, frames, `eval`, the dialog, file and
  event plugins were all refused, so this is the one hole of its kind.
- Needs a script in our page first, which the policy makes unlikely; 0.8.1 has the same gap. But `PRIVACY.md:83` ("The window of the app
  loads nothing from the internet itself") and `src-tauri/src/main.rs:7` promise it.
- Fix: a small plugin with `on_navigation` that allows only `tauri://localhost`, `http://tauri.localhost` and the dev address.

**6. One failed read of the settings file wipes it.** Sure of the mechanism. Reproduced with a file over the size limit; a locked file on
Windows takes the same path, by reading.
- Where: `settings.rs:106-116` gives defaults for every failure, `:127-140` writes them back. `keep_damaged_copy` (`:195`) only helps when
  the file can be read but not understood.
- Situation: a virus scanner or sync program holds `settings.json` for a moment while a refresh marks a backup as due.
- What goes wrong: account, PC id, passphrase set, automatic backup and game folders are gone without a word. The page says "signed out".
  The next id is a new one, so the old backups of this PC are never tidied; then see 4b.
- Fix: only "not found" means defaults. For any other error, do not write.

**7. A folder like `\\host\share` in `set_game_locations` makes Windows sign in to that host.** Fairly sure. By reading (Windows).
- Where: `settings.rs:168-181` calls `is_dir()` on any absolute path; `app/mod.rs:172` does not check that folders are unsupported on Windows.
- What goes wrong: a hostile page sends the person's Windows password hash to a host of its choice.
- Fix: refuse the command where `supported` is false; accept only paths with a drive letter otherwise.

### Minor

8. **Closed during a backup, new pulls wait up to a day.** Sure, reproduced. `cloud/mod.rs:518-525` clears `pending` before the upload; after a
   kill it stays cleared and the last backup looks recent. Fix: clear it after the upload, unless something changed meanwhile.
9. **"Less than a minute after new pulls" is not always true** (`docs/cloud-backup.md:36`). Sure, by reading. Closing within 45 s means the
   next start. `cloud_restore` and `cloud_sign_in` do not wake the timer (`src-tauri/src/commands.rs:368,425`), so up to an hour.
   Restoring a safety copy never marks a backup as due.
10. **The `art` scheme accepts any path on both hosts.** Sure, reproduced on the address check. `art.rs:91-103` allows
    `raw.githubusercontent.com/somebody/else/main/<200 characters>.png`: any repository, and a way out for data in the name. `PRIVACY.md:47` and
    `:83` name only Paimon.moe's repository. Fix: allow only `enka.network/ui/` and `MadeBaruna/paimon-moe/main/static/images/`, which is
    all wt/ui uses.
11. **The crash note keeps more than PRIVACY.md says.** Sure, reproduced. `PRIVACY.md:23` and `:82` say that links and passphrases are removed.
    `logging.rs:70-126` cuts only the values of known parameters: the rest of a link, a quoted passphrase, `authkey%3D…`, `"authkey":"…"`,
    an email address and `C:\Users\Jane Doe\` stay. I found no crash message that holds such a thing. Fix the words, or cut whole links.
12. **The checksum in the open label.** Sure, by reading. `PRIVACY.md:61` says "nothing can be read from" it. It is a plain SHA-256 of the
    contents (`cloud/content.rs:32`), so whoever has a copy of the history can prove that it is in this backup. Fix: key it with a secret
    all PCs share, or soften the sentence.
13. **A foreign link in the cache stops the refresh.** Sure, reproduced in parts. `authkey.rs:115-143` does not look at the host, and
    `ops/refresh.rs:99-102` gives up on every error but "expired". One link of another host in front hides a good one. The same for a server
    that cannot be reached or an account without pulls when a second install would work. Fix: filter by host, go on after these errors.
14. **A wrong passphrase counts as right when the newest 3 backups cannot be read.** Sure, reproduced. `cloud/mod.rs:667-684`. Happens when a later
    Wishtory changes the format and an older one is still used. Fix: refuse to upload when there are backups and none could be tested.
15. **The proxy is read once.** Sure for the code, not tried. `net/mod.rs:66-69` builds one client for the whole run. Switching a VPN or proxy
    program on or off needs a restart of Wishtory, and no message says so. Proxy scripts (automatic configuration) are not supported by
    the library (`hyper-util` `win.rs:86-99`).
16. **An account without an email address in Google's answer switches automatic backup off.** Fairly sure, by reading. `cloud/mod.rs:299-308`: the
    name becomes "Google account", which counts as another account. Nothing tells the person.
17. **Two PCs with one id.** Sure, by reading. A copied data folder, or `%APPDATA%` in a roaming profile, carries `settings.json` with the id.
    Both PCs then tidy each other's backups.
18. **The PC's id outlives Disconnect**, and PRIVACY.md does not say so (`settings.rs:44`, `cloud/mod.rs:419`, `PRIVACY.md:69`). Sure, by reading.
19. **All cloud backups can be deleted by one call of the page** (`cloud_sign_out` with `delete_backups`), with no question outside the page. Sure, by
    reading. Same condition as 5. Fix: ask in a dialog made by Rust.
20. **One unreachable picture host stops the other.** Fairly sure, by reading. `art.rs:229-246`: 8 turns for both hosts, up to 2 tries each,
    and failures are not remembered.
21. **A server or proxy that takes an upload and never answers** blocks cloud backup for up to 3 x 15 minutes, without a way to stop it.
    Fairly sure, by reading (`net/mod.rs:164`, `cloud/drive.rs:28`). A dead line is noticed after about 30 s on Linux.
22. **A network folder that hangs** holds the one search lock, so refresh, Settings and export wait with it (`discover.rs:273-293`). Fairly sure,
    by reading.
23. **Invisible and right-to-left characters pass** in PC names from Drive and in catalog texts (`cloud/device.rs:21`, `catalog/feed.rs:85`). Sure,
    reproduced for the names. Nicknames refuse them already.
24. **The panic message goes to the error output uncleaned** (`logging.rs:213`), on Linux often into the system journal. Sure, by reading.
25. **`explorer` with a comma in the path** opens another folder (`about.rs:259`). Unsure, Windows only.
26. **The decrypted history and the passphrase stay in ordinary memory** after use: `cloud/mod.rs:727`, and the copy the page sent. Sure, by reading.
    Low value to an attacker who can already read this process.
27. **Google may do more on Disconnect than expected.** Unsure, needs a real account. Revoking on one PC may sign out the others, and removing
    the app may delete its hidden folder.
28. `fsutil.rs:39`: one comment line is far over the width. Cosmetic.

### Outside this track, for the data core

**O1. Looking through the safety copies deletes the oldest ones.** Important. Sure, reproduced. `db/safety.rs:204-212`: a restore makes a copy
first, and only 5 are kept besides the one being restored. With 5 copies, restoring the newest deleted the oldest, which was the only full one
(499 pulls). Fix: do not count copies made by a restore, or always keep the largest.

## Judged sound

By reading, together with the builder's tests, unless it says reproduced.

- **Encryption** (`cloud/vault.rs`): Argon2id 64 MiB with a new salt each time, a new random nonce, the whole header authenticated, cost limits
  before hashing, one spelling of a passphrase. Nothing to add.
- **Sign-in**: PKCE, a single-use state, the `Host` check, only `127.0.0.1`, the token only in the system's store.
- **Secrets**: network errors never carry an address; the history link goes only to the fixed servers; no redirect outside GitHub's hosts.
- **Two PCs, one account**: a third PC with a wrong passphrase uploads nothing. Expired sign-in keeps the passphrase. A wrong clock does not
  matter, because Drive's own time decides what is old. Two PCs tidying at once keep the largest.
- **Signed data**: an older release, a mixed one and a feed in another's place are refused; a damaged file costs one release. That an attacker can
  hold back new data unnoticed is the settled exception (no expiry).
- **The wall**: IPC, ids, links to open and safety copy names refuse hostile values. Reproduced for all of these but a Drive id, which
  has a unit test.
- **Two starts** (reproduced): the second ends after 71 ms; without a session bus it says "already open"; both at the same moment leave one.
- **Hidden start and remembered windows**: the window library does not show a hidden window when it is maximized on Windows, by reading.

## The old findings

"Yes" means: I read the code, and the named test, where there is one, passes in my run.

| # | Closed? | Note |
| :--- | :--- | :--- |
| S1 | **Not fully** | The tested case is. The only full backup can still go: findings 1 and 2 |
| S2 | Yes | |
| S3 | Yes | See 4 and 6 for other ways to lose the passphrase |
| S4 | **Mostly** | The described case is. Ways around the check: 3, 4, 14 |
| S5 | Yes | |
| S6 | Not mine | The data core's; its test passes in my run |
| S7 | Yes | Delays remain: 8, 9 |
| S8 | Yes | |
| S9 | Yes | |
| S10 | Yes | |
| S11 | **Mostly** | Only "expired" leads to the next link: 13 |
| S12 | Yes | By reading: no code copies the cache any more. No test |
| S13 | Yes, by reading | Not tried on Windows. Limits: 15 |
| S14 | Yes | |
| S15 | Yes | |
| S16 | Yes | |
| S17 | Yes, by reading | Rust side for Windows; wt/ui sets `autocomplete="off"`. Not tried on Windows |
| S18 | Yes | For files. Folders: 7 |
| S19 | Yes | Second start and permissions seen in the real shell, the rest by reading |
| S20 | Yes | Except hashes and expiry, the settled exception |
| S21 | Yes | |
| S22 | Yes | |
| S23 | Yes | The crash note's wording is a new point: 11 |
| S24 | Yes | |
| S25 | Yes | |
| P6 | Yes | |

**Tests that would not notice wrong code:** `retention.rs:195-197` demands finding 1. The fake Drive gives all files nearly the same time, so
no test from start to end covers weeks or months. No test interrupts two saves that belong together, loses the settings, or navigates away.

## What a person must try on a real Windows PC, in order of risk

1. **Update from 0.8.1 with cloud backup on.** Is the sign-in still there, does the first backup work, are the old backups listed and does one restore?
2. **Two PCs, one account.** Same passphrase, then a wrong one, then start over. Does each PC say the right thing, and are the old backups still there?
3. **Disconnect on one PC.** Is the other still signed in? After signing in again, are the backups still there? (27)
4. **Settings held open.** Lock `%APPDATA%\app.wishtory.desktop\settings.json` with another program, then refresh. Account and folders must survive. (6)
5. **Refresh while the game runs**, for each game. The link must be found, and the game must not be disturbed.
6. **A proxy.** Set one in Windows, start Wishtory and refresh. Then switch it off with Wishtory open. Also with a setup script. (15)
7. **Pictures.** They must appear (`http://art.localhost`), and again without a network.
8. **Close the window** during a refresh, during a backup and during the start of a large first conversion. Start again: history complete, backup made?
9. **Import and export dialogs**: in front of the window, a name without an ending, a folder with special letters, a file that exists.
10. **The window**: a second start with the first minimized; maximized, closed, started; two monitors with different scaling; a monitor unplugged.
    No white or dark flash.
11. **Disk nearly full** and **sleep during an upload.**
12. **Open the folder of the safety copies**, also with a comma in the user name. (25)
13. **Zoom keys**, and that a pasted link is not offered again.
14. **The installer** over 0.8.1, and removing the app: the history must stay.

## Verdicts

- **Does it meet the task? Almost.** Every command and decision is there and the claimed tests pass. S1 is not fully closed, S4 and S11 have
  gaps, and PRIVACY.md promises things the code does not do (5, 10, 11, 12).
- **Ready to merge? No, not yet.** Fix 1 to 7 first. Each is a small change in one or two places. The minor ones can follow, but the sentences in
  PRIVACY.md must be true before a release.

**Counts:** 2 critical, 5 important, 21 minor. One more important one outside this track (O1).
