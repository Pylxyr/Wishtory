# Working on the owner's PC

The work moved here from Linux on 2026-12-24. Where another page in this folder disagrees with this one, this one holds.

**`standard.md` beside this file is the measure for everything: the best version, not one that is good enough.**

**Nothing that a test or debug run makes is ever committed:** builds, screenshots, logs, traces, databases, measurements. It goes into a folder that git ignores (`e2e/out`, `target`, `dist`). The source files of tests are committed as before.

## Where things are

| What | Where |
| :--- | :--- |
| Your code | `D:/wishtory-wt/<name>`, on branch `wt/<name>`. In older pages this is `WORKTREES/<name>` |
| Papers: `.ux-profile.md`, `docs/superpowers`, `docs/review`, `docs/handoff` | `D:/Wishtory`. They are not in your worktree, and must not be: they never reach `main` |
| Your report | `D:/Wishtory/docs/handoff/reports/<name>.md`, the only file you write in `D:/Wishtory`. Leave it uncommitted, the director commits it |
| Scratch files and pictures | `e2e/out/` in your worktree, which Git ignores. `SCRATCH/` is gone |

The owner's own work is in `D:/Wishtory` and on other branches. Change nothing there.

## The owner's pull history is on this PC

A real Wishtory keeps years of pulls in `%APPDATA%\app.wishtory.desktop`, and starting the app from one of these branches would convert that database.
- Do not start the desktop app (`tauri dev`, or a built `wishtory.exe`), except from `wt/io` with `WISHTORY_DATA_DIR` set to a new empty folder.
- Do not open, read or copy that folder, `%APPDATA%\app.wishtory`, or Wishtory's entries in the Windows Credential Manager.
- `cargo test` and the interface on the mock are safe: tests use temporary folders and a credential store in memory.

## Tools

- Windows 11, Rust 1.100, Node 24, Python 3.14 as `python` (not `python3`), ripgrep as `rg`. The Bash tool is Git Bash. Files have LF line endings; your worktree is set up for that.
- Playwright's own Chromium is not installed and need not be. Edge is, and it is the engine WebView2 uses:
  `export PW_CHROMIUM="C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" E2E_PORT=<your port>`
- The monitor is 2560 by 1440 and runs at 185 Hz since 26 December: a frame has 5.4 ms. Before that it ran at 60, so older numbers of missed frames were measured at 16.7 ms. Frame times are measured in a visible window, a hidden one has a clock of its own. Speed counts only while no `cargo` or `rustc` runs.
- There is no WebKitGTK here. Say so in the report where a task asks for it.
- Ryzen 7 5700X, 8 cores and 16 threads. One agent works at a time. Use `-j 4` for cargo and `E2E_SLOTS=3` for the browser checks, and run only one heavy thing at a time (a build, a test run or a browser suite). The PC crashed with a blue screen on 2026-12-24 while four builders worked: commit after every step that stands, since only what is committed is safe.

## Keeping checks quick

Run what does not depend on each other at the same time, in one command: type check, unit tests and build together; tests, Clippy (with `--target-dir target/clippy`) and the format check together.
`npm run e2e:shell -- <words>` runs only the checks with these words in their name. A script of your own for pictures or measurements should take about a minute; open several windows at once.
Every check still runs, and in full before you hand back. Speed is measured only while nothing else runs, so write a number down with what else was running, or leave it to the director.

## Commits

Commit after every working step. End each message with one attribution line, the one your own session was given. If it was given none, ask the director.

The code, its comments and other texts name no model. Do not push.

## Skills

`skills.md` beside this file names the 13 skills the owner chose on 25 December 2026, and when each is used. No others.

## Handing back

Finish the whole task before you reply. If a detail is unclear, choose the most sensible option, go on, and say what you chose. If you find a risk of losing someone's pulls, say it first.
Do the work yourself, without starting other agents: an independent review follows. Your last message is short: status, commits, one line on tests, concerns. The rest belongs in the report,
which says what failed, what you assumed and what you did not test.
