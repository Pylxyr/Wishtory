# Cloud backup

## For users

Back up your history to **your own Google Drive**: sign in once in **Settings, then Cloud backup**, then press **Back up now** or let it run by itself. Restore on any PC with the same Google account and passphrase. It is off until you set it up.

- **Encrypted on your PC first.** You choose a passphrase, and Google only ever stores a file it cannot read. **If you forget the passphrase, the backups cannot be opened**, and nobody can recover them. You can start over with a new one; the old backups stay where they are.
- **Wishtory sees nothing else in your Drive.** It asks Google for a single permission: access to its own hidden app folder.
- **Your Google password never reaches Wishtory**, and the sign-in and passphrase are kept in Windows Credential Manager or the Linux Secret Service, never in a file.
- **Use the same passphrase on every PC.** Wishtory tries it on your newest backup and uploads nothing until it opens that one, so a typing mistake is noticed at once.
- **Old backups are tidied.** Each PC keeps its latest 5, the last one of each of its 4 latest weeks and 6 latest months with a backup, and every backup that holds more pulls than each later one. It never deletes a backup of another PC.
- **Update Wishtory on every PC.** A PC that still runs 0.8.1 neither sees nor deletes the backups of newer versions. It still deletes the oldest of the earlier ones, whichever PC made them.
- **Restoring only adds.** It never removes a pull. **Disconnect** ends the access and removes the saved passphrase from this PC, so write it down first. Your other PCs may have to sign in again. **Disconnect and delete backups** also deletes every backup in your Drive, after asking once more.

Cloud backup needs a build that includes a Google client ID. If your copy has none, Settings says so and nothing is sent. The rest of this page is for developers.

Optional backup of the wish history to the person's own Google Drive. The code is in
`crates/wishtory-core/src/cloud/`, and `src-tauri/src/backup.rs` wakes the automatic backup.
For what users are told, see the "For users" section above.

## How it works

1. **Sign in.** Settings → Cloud backup asks for a passphrase, opens Google's sign-in page in the browser
   (OAuth 2.0 authorization code flow with PKCE and a loopback redirect, RFC 8252) and waits for the redirect
   on a one-shot listener on `127.0.0.1`. The only permission requested is
   `https://www.googleapis.com/auth/drive.appdata`: Drive's hidden app-data folder.
2. **Check the passphrase.** If there are backups, the newest one has to open with it. If it does not, the state is
   `passphrase_mismatch`, and nothing is uploaded until the right passphrase is given (`cloud_set_passphrase`) or
   the person starts over with a new one. If another passphrase is already saved on this PC and there is no backup to
   try the new one on, the state is `passphrase_undecided`: the saved one stays, because it may be the only copy, and
   the person chooses. The check runs again before an upload when another PC has uploaded since. If there are backups
   and none of the newest three can be read, nothing is uploaded either.
3. **Back up.** The history is exported as UIGF v4 (the same file as Export, plus a small `wishtory` section with your
   account nicknames, which UIGF has no place for), encrypted with the passphrase and uploaded as
   `wishtory-history-<UTC time>.wshb`. If nothing changed since this PC's newest backup, nothing is uploaded.
   `cloud_cancel` stops a backup that takes too long; what is in Drive stays.
4. **Tidy up.** `cloud/retention.rs` decides which backups this PC may delete: only its own, only of the passphrase in
   use, never one that holds more pulls than each newer one of this PC, and never one made by a release that did not
   say which PC it came from.
5. **Restore.** The chosen file is downloaded, decrypted and merged with the existing import code, which skips
   what is already stored. A restore never deletes a pull.
6. **Automatic backup** is opt-in. It runs 45 seconds after the last change to the saved pulls. When the app starts and
   once an hour, it runs if pulls are waiting or the last backup is over 24 hours old. An app that was closed too early
   therefore backs up at its next start. A failure is kept and shown until a backup works. Nothing runs in the
   background while the app is closed.
7. **Disconnect.** `cloud_sign_out` revokes the sign-in and removes both secrets from this PC. According to
   [Google](https://developers.google.com/identity/protocols/oauth2/native-app), a revocation ends the tokens of the
   whole project, so expect the other PCs to go to the state `expired` and ask to sign in again. With
   `delete_backups`, Rust asks in a dialog of the system that names the account and the number of backups; the page
   must not ask as well.

What a file says about itself is not encrypted (Drive's `appProperties`, listed in `drive::property`): the random id of
the PC (`device`), its name (`device_name`), the number of the passphrase set (`set`) and the number of pulls (`pulls`).
The checksum that shows whether anything changed stays in the settings file of the PC.

**Names.** Release 0.8.1 called its files `wishtory-backup-…` and deleted the oldest files with that name, whoever made
them. The new name keeps the new backups out of its reach. Files with the old name are still listed and restored, and
since then no version deletes them by itself.

**The id of a PC.** It is random, stays after Disconnect, and lies in `settings.json` with a sign of the machine
(`cloud/device.rs`). When the settings are copied to another machine the sign does not fit, and that PC gets an id of
its own. Two PCs with one id would delete each other's backups.

**Sets.** Backups that share a passphrase form a set, numbered from 0. Starting over begins the next number and leaves
the older sets alone. Every PC works with the highest number, so it notices by itself that the passphrase changed.

## Security design

| Concern | What is done |
| :--- | :--- |
| Google can read the data | It cannot. Backups are encrypted on the PC (`cloud/vault.rs`): Argon2id (64 MiB, 3 passes, 1 lane, fresh 16-byte salt per backup) derives a 256-bit key, ChaCha20-Poly1305 (via `ring`) encrypts, and the whole header is authenticated as associated data. |
| Weak passphrase | At least 10 characters is enforced. A copied file can be attacked offline, so the passphrase is the only protection, and the "For users" section above says so. |
| Malicious backup file | The Argon2 cost in a file is read before hashing, so it is capped (256 MiB, 10 passes, 4 lanes); downloads are capped at 64 MiB; ids from Drive must match `[A-Za-z0-9_-]{6,128}` before they enter a URL. |
| Token theft from disk | Nothing secret is written to a file. The refresh token and the passphrase live in the OS credential store (`keyring`: Windows Credential Manager, or the Secret Service on Linux). If there is none, cloud backup refuses to run instead of falling back to a file. The short-lived access token is kept in memory only. |
| Access beyond Wishtory's files | The `drive.appdata` scope cannot see any other Drive file. |
| Forged sign-in callback | The listener checks the `Host` header, the path and a random `state` (single use, 256 bits), ignores anything else, and gives up after 5 minutes. PKCE protects the code exchange. |
| Open redirect / phishing link | The sign-in URL is built in Rust and must be `https://accounts.google.com/...` before it is opened. It does not go through the window's link allow-list. |
| Leaking secrets in logs and errors | Nothing secret is logged on purpose, and `logging.rs` cuts links, tokens, passphrases and email addresses out of whatever an error text holds. Google's error bodies are not shown; HTTP errors become fixed messages without addresses. |
| A page that was taken over deletes the backups | `cloud_sign_out` with `delete_backups` asks in a dialog that Rust opens and the page cannot answer. Cancel is the default button on Windows. |
| Leaving a sign-in behind | Disconnect revokes the refresh token with Google and removes both secrets. If Google reports the sign-in as revoked or expired, the refresh token is removed but the passphrase is kept, because it may be the only copy; signing in again continues with it. |
| Unwanted uploads | Cloud backup does nothing until the person signs in, and the automatic backup is a separate switch. A build without a client ID has the feature disabled. |

Not covered: someone with the passphrase and access to the Google account (they can read the backups, which is the
point), and malware running as the same user (it can read what the user can). Such a program can read the
history from its file and Wishtory's memory as well. The passphrase, the tokens and a decrypted backup are overwritten
in memory after use, but copies that libraries and the web view made are not.

## Setting it up for a build

A desktop app cannot keep a Google client secret confidential, and
[Google's documentation](https://developers.google.com/identity/protocols/oauth2/native-app) says that is expected for installed
apps: security comes from PKCE and the loopback redirect, not from the secret. The ID and secret are still kept out
of the repository, and are compiled in at build time.

1. In the [Google Cloud console](https://console.cloud.google.com/), create a project (any name).
2. **APIs & Services → Library**: enable **Google Drive API**.
3. **OAuth consent screen** (Google Auth platform → Branding / Audience): user type **External**, fill in the app
   name, support email and developer email. Under **Data access** add only the scope
   `.../auth/drive.appdata`. It is a non-sensitive scope, so no Google verification review is needed.
4. **Publish the app** (Audience → *In production*). While it is in *Testing*, Google expires refresh tokens after
   7 days, and backups would silently stop. With only a non-sensitive scope, publishing does not require verification.
5. **Credentials → Create credentials → OAuth client ID → Desktop app.** Copy the client ID and secret.
6. Give them to the build:
   - **GitHub releases:** add repository secrets `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`
     (Settings → Secrets and variables → Actions). `release.yml` passes them to the build as
     `WISHTORY_GOOGLE_CLIENT_ID` and `WISHTORY_GOOGLE_CLIENT_SECRET`. Without them the release is built without cloud
     backup, and the Settings page says so.
   - **Linux, from source:**
     `WISHTORY_GOOGLE_CLIENT_ID=... WISHTORY_GOOGLE_CLIENT_SECRET=... bash packaging/linux/install.sh`
   - **Development:** export the same two variables before `cargo build` / `npm run tauri -- dev`. They are read with
     `option_env!`, so changing them rebuilds the core.

On Linux the credential store must provide the Secret Service API (KDE Wallet and GNOME Keyring do). A minimal
window manager with neither will see "your system's password storage is not available" and cloud backup stays off.

## Removing access

The person can remove Wishtory under Google Account → Security → Third-party access
([myaccount.google.com/permissions](https://myaccount.google.com/permissions)), or press **Disconnect** in the app
(optionally deleting the backups from Drive too). Google
[deletes the hidden folder](https://developers.google.com/workspace/drive/api/guides/appdata) with every backup when the
app is disconnected in Drive's own settings (Manage apps).

## Backup file format

```text
"WSHB" | version u8 (2) | kdf u8 (1 = Argon2id) | m_cost_kib u32 | t_cost u32 | p_cost u32 | salt[16] | nonce[12] | ciphertext + 16-byte tag
```

Integers are little-endian. The plaintext is a UIGF v4 JSON file (as it is in version 1, compressed with DEFLATE in version 2; both are read), with an optional `wishtory` section holding the nicknames. On restore a nickname is only given to an account that has none, so a restore never replaces one you set on this PC. Changing the version or the format later means a
new `version` byte; older files stay readable.

## Tests

`cargo test -p wishtory-core cloud` covers the container (round trip, wrong passphrase, tampering, hostile cost
parameters), the PKCE example from RFC 7636, the loopback listener (strays, forged state, wrong host, timeout), the
token exchange, and the whole backup / restore / prune / sign-out flow against a fake Google server that runs in the
test. It also covers two PCs with different passphrases, an expired sign-in, a slow credential store, which backups are
deleted, and an app that stops at any moment of a backup, a sign-in, a sign-out or a change of the passphrase.
Nothing in the tests talks to Google or to a real credential store.
