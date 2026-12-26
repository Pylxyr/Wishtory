# Network, cloud and shell: the next round

One job, after `wt/core` is reviewed. Then one review ([review.md](review.md)) of the whole branch from `0aa2837` on, which nobody has looked at since the first corrections. `this-pc.md`, `standard.md` and `skills.md` beside this file hold. Worktree `D:/wishtory-wt/io`, branch `wt/io`. Every change of behaviour starts with a test that fails.

| No. | What | Done means |
| :--- | :--- | :--- |
| 1 | **Merge `wt/core`** | The core's `link.quote()` wins over `is_quoted_in`; `Fetched.gaps`, `skipped` and `newest_is_unknown` stay; `export_file` gives `ExportSummary` or null; `get_banners` takes game and time zone; the test with the 0.8.1 backup in `pending/` must bring back 7 pulls, not 10. `types.gen.ts` is generated anew |
| 2 | **A start that failed can work the second time** | `Shell::app` (`src-tauri/src/commands.rs`) keeps only a success. Today a `OnceCell` holds the first error for good, so "Try again" cannot help |
| 3 | **A history that does not open can be put back** | While no history is open: list the safety copies, restore one, begin with an empty one. The file that did not open is kept beside it under a name of its own, never deleted. The error tells the causes apart: damaged, in use, from a newer version, no right to write, disk full. Kill the process at every step of the restore: afterwards either the old or the new file stands there whole |
| 4 | **One way back from a deleted account and from "Delete all saved history"** | The answer carries the id of its safety copy, and a command puts it back as long as nothing else was written since, like `undo_import` |
| 5 | **Warnings carry a code** | `warnings: [{ code, message }]` in place of joined sentences, in refresh and import. The list of titles in `reports/ui.md` says which there are |
| 6 | **Proxies by a setup script** | On Windows the system works them out (WinHTTP), also when the network changes while the app is open |
| 7 | **Enter never deletes** | In the question before cloud backups are deleted the safe answer has the focus, on Linux too |

The link of a history carries a login key: never in a log, an error or a test snapshot. Starting the app: only with `WISHTORY_DATA_DIR` on a new empty folder. Nothing is asked of the real Google Drive or of the person's Credential Manager.

Then the full checks, `reports/io.md` brought up to date with a section "For the interface", a commit after each step, no push. An independent review follows.
