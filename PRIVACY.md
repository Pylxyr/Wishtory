# Wishtory Privacy Policy

_Last updated: 30 December 2026_

Wishtory is a free, open-source desktop app for Windows and Linux. It shows your wish history, pity and 50/50s for Genshin Impact, Honkai: Star Rail and Zenless Zone Zero.

## In short

- **The developer collects nothing.** Wishtory has no accounts, no servers, no analytics, no advertising and no crash reporting. Nothing you do in the app is sent to the developer.
- **Your wish history stays on your PC.** It leaves your PC only if you choose to export it, or turn on the optional Google Drive backup.
- **Cloud backup is off until you turn it on.** If you do, your history is encrypted on your PC with a passphrase only you know, and stored in a hidden folder of your own Google Drive.
- **You can check all of this.** Wishtory is open source, so anyone can read exactly what it does.

## 1. What Wishtory handles

| Data | Where it comes from | Where it is kept | Does it leave your PC? |
| :--- | :--- | :--- | :--- |
| Wish history (pulls, UIDs, banners, times) and account nicknames | The games' official history service, or a file you import (nicknames: you) | A local database on your PC | Only if you export it (exports never contain nicknames), or use cloud backup (encrypted; it also carries nicknames) |
| Game history link | A cache file the game already saved on your PC, which Wishtory only reads, or a link you paste | Not saved by Wishtory | Sent only to the official history service of that game, to fetch your records |
| Settings and preferences (theme, game folders, last-refresh times, size and place of the window) | You | Your PC | No |
| Item pictures and banner artwork | enka.network, Paimon.moe's open-source repository on GitHub, and the picture hosts of HoYoverse's wiki | A folder on your PC, up to 300 MB; the pictures unused the longest are deleted first | No (they are downloaded, never uploaded) |
| Diagnostics log (optional) | The app, only if you switch it on | Memory only, never written to disk, cleared when switched off. It can name accounts by the last three digits of their number | Only if you copy it yourself |
| Crash note | The app, only when it stops because of an error | One small file on your PC, `last-crash.txt`, replaced by the next one. It holds the time, the version and the error, cleaned as section 4 says | Only if you send it yourself |
| Google account email, Google sign-in token, backup passphrase, and a random number for this PC | Google, you and the app (only if you use cloud backup) | See section 3 | See section 3 |

Wishtory only reads game files. It never changes, locks or writes to them.

Where your data lives:

- Windows: `%APPDATA%\app.wishtory.desktop`
- Linux: `~/.local/share/app.wishtory.desktop`

Uninstalling Wishtory keeps this folder, so your history survives a reinstall. On Windows, the uninstaller can delete it: **leave its box for deleting the application data empty if you want to keep your history.** Deleting the folder removes your history with its safety copies (in the folder `backups`), your saved catalog updates, your settings file and the crash note. A few things live elsewhere:

- Downloaded pictures: `%LOCALAPPDATA%\app.wishtory.desktop\pictures` on Windows, `~/.cache/app.wishtory.desktop/pictures` on Linux. You can delete this folder at any time.
- What the window itself keeps, such as the theme, your view choices and which account was last shown: `%LOCALAPPDATA%\app.wishtory.desktop` on Windows, the folder of your history on Linux.
- On Linux, the size and place of the window: `~/.config/app.wishtory.desktop`.
- Only if you turned cloud backup on, the Google sign-in and passphrase in your operating system's credential store (**Disconnect** in Settings removes them).

## 2. Where Wishtory connects to the internet

| Service | Why | What is sent |
| :--- | :--- | :--- |
| HoYoverse history service (official game servers) | To fetch your wish records when you press Refresh | Your game history link, to the official service for that game only |
| GitHub (this project's releases and files, on `api.github.com`, `github.com` and GitHub's file hosts under `githubusercontent.com`) | A check for new app versions, and for updates of the banner list, the item catalog and the pity rules | Standard web request data |
| enka.network | To load item pictures and the artwork behind live banners the first time they are shown | Standard web request data. No account data, but each picture's address names an item, so the service can see which items the app displays, which includes the items you pulled |
| GitHub (`raw.githubusercontent.com`, only the pictures in Paimon.moe's open-source repository) | To load pictures for items enka.network does not have yet | Standard web request data. No account data, but each picture's address names an item, as above |
| HoYoverse's wiki (`act-webstatic.hoyoverse.com` and `act-upload.hoyoverse.com`, only the wiki's pictures) | To load pictures of Zenless agents, W-Engines and Bangboo | Standard web request data. No account data and nothing of your game account, but each picture's address stands for an item, so HoYoverse can see which of these pictures are loaded from your IP address |
| Google (only if you use cloud backup) | Sign-in, and uploading and downloading your encrypted backups | See section 3 |

Standard web request data is what every website receives, such as your IP address. Wishtory adds its name and version. If a proxy is set in Windows, or in the variable `HTTPS_PROXY`, the requests go through it. These services have their own privacy policies. The developer receives none of this data.

## 3. Optional Google Drive backup

Cloud backup is off until you turn it on in **Settings, then Cloud backup**.

**What Wishtory accesses.** One Google permission only: `https://www.googleapis.com/auth/drive.appdata`. It gives access to a hidden app-data folder that exists only for Wishtory. Wishtory cannot see, list, read or change any other file in your Google Drive, and you will not see the backups in the normal Drive view. Wishtory also reads your Google account email address, to show you which account is connected and to notice when you sign in with another one.

**What it does with it.**

- Your wish history is **encrypted on your PC** before upload, using a key made from a passphrase you choose (Argon2id and ChaCha20-Poly1305). Google, and anyone with access to your Google account, see only an unreadable file and a short label on it.
- The label is not encrypted. It holds the name of your PC, a random number that stands for the PC, how many pulls the backup has, and a number that goes up when you start over with a new passphrase. The name of the file says when it was made. Wishtory needs this to show you which backup is which, and to let each PC delete only its own old backups.
- Backups go only between your PC and your own Google Drive. They never pass through a server run by the developer.
- Restoring downloads a backup, decrypts it on your PC and merges it into your history. It never removes existing pulls.

**What is stored, and where.**

- The backup files are stored in your Google Drive's hidden app-data folder. Each PC keeps the latest 5 it made, the last one of each of the 4 latest weeks and the 6 latest months in which it made any, and every backup that holds more pulls than each later one. It deletes only its own other ones, and none from before you last started over with a new passphrase.
- Your Google sign-in token and your backup passphrase are stored in your system's password storage (Windows Credential Manager, or the Linux Secret Service such as KWallet or GNOME Keyring). They are never written to a plain file. If your system has no password storage, cloud backup stays off.
- Your Google account email address and your backup preferences (automatic backup on or off, time of the last backup, why the last one failed) are stored in Wishtory's settings file on your PC.
- The same file holds the random number for this PC, a short code made from that number and the id your operating system gave the PC, and a checksum of what was last backed up. The code tells Wishtory when the file was copied to another PC. The checksum tells it when there is nothing new to upload. Neither the code nor the checksum is sent anywhere.
- **Disconnect** removes all of this from the settings file except the random number and its code. They stay so that this PC still knows its own backups if you connect again, and go when you delete the data folder.

**Your passphrase.** Wishtory cannot recover it, and neither can the developer. If you forget it, your existing backups cannot be opened. You can start over with a new passphrase; the old backups stay in your Drive until you delete them.

**Sharing.** Data received from Google is not shared with anyone, sold, used for advertising, used to build profiles, or read by humans.

**Google API Services User Data Policy.** Wishtory's use and transfer of information received from Google APIs to any other app adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements. Data from Google is used only to provide the backup and restore feature you asked for.

## 4. Security

- Backups are encrypted before they leave your PC. Each backup uses its own random salt, and any change to a backup file is detected when it is opened.
- All connections to other computers use HTTPS. The one exception stays on your own PC: while you sign in to Google, a temporary address on `127.0.0.1` receives the sign-in answer from your browser and closes again.
- Google sign-in happens on Google's own page in your browser, so your Google password never reaches Wishtory.
- The diagnostics log and the crash note remove links, sign-in tokens, passphrases, email addresses and the name in your home folder's path from anything they record. They shorten account numbers to the last three digits.
- The window of the app loads nothing from the internet itself. Pictures and data are fetched by the app, which accepts only the addresses listed in section 2.

No software can promise perfect security. If you find a problem, please report it privately (see Contact).

## 5. Your choices and how to delete your data

| To | Do this |
| :--- | :--- |
| Delete your history on this PC | Use **Delete all saved history** on the Accounts page (it removes every account with its nickname, and forgets last-refresh times). Wishtory makes a safety copy first, so that you can undo it; the folder `backups` inside the data folder shown in section 1 holds the last 5 copies, and besides them every copy made before an upgrade. To remove everything for good, delete the data folder |
| Stop cloud backup | Press **Disconnect** in Settings, then Cloud backup. This removes your sign-in and passphrase from this PC and ends Wishtory's access with Google. Your other PCs may have to sign in again. The backups stay in your Drive, and **only your passphrase opens them, so write it down first**. If Google cannot be reached at that moment, also remove the access as described below |
| Delete your backups from Google Drive | Choose **Disconnect and delete backups**. Wishtory asks once more, then deletes all of them, including those of your other PCs. Google Drive's settings (Manage apps) can also delete an app's hidden data |
| Remove Wishtory's access from outside the app | Open [myaccount.google.com/permissions](https://myaccount.google.com/permissions) and remove Wishtory. Google may delete the backups with it |
| Move your history elsewhere | Use **Export**. You get a standard UIGF file |

The developer holds none of your data, so there is nothing to request from the developer. Everything above is under your control.

## 6. What Wishtory does not do

- No analytics, tracking, advertising or crash reporting.
- No accounts, and no data sent to the developer.
- No selling or sharing of personal data.
- No reading, changing or locking of game files, and no interaction with the running game.

## 7. Children

Wishtory is not directed at children under 13 and does not knowingly collect information from anyone.

## 8. Changes

If this policy changes, the new version is published in this repository with an updated date, and you can see every change in the repository history.

## 9. Contact

Questions and concerns: open an issue at [github.com/Pylxyr/Wishtory/issues](https://github.com/Pylxyr/Wishtory/issues). Issues are public, so please leave out account numbers and history links.

Security problems: please report them **privately**, with **Security, then Report a vulnerability** on the [repository's page](https://github.com/Pylxyr/Wishtory). See [SECURITY.md](SECURITY.md).

Wishtory is an unofficial fan project, not affiliated with or endorsed by HoYoverse / COGNOSPHERE or Google.
