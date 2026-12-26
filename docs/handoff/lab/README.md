# The real 0.8.1 beside the new core

Made by the second reviewer of the data core. It links the core of 0.8.1 (commit 5ea08fa) and the one under review into one program, lets both read the same made-up files, and compares. It lives in a folder that Git ignores, `e2e/out/lab` of a worktree; this is a copy, so that it is not lost.

To set it up in a worktree: unpack the old version beside it with `git archive 5ea08fa Cargo.toml Cargo.lock crates catalog rust-toolchain.toml | tar -x -C e2e/out/old`, remove `crates/wishtory-api`, set `members = ["crates/wishtory-core"]` and `version = "0.8.0"` there
(two packages cannot have the same name and version), copy this folder to `e2e/out/lab`, and build it with a target folder of its own.

- `lab <name>` plays one finding of `review/r1a-rereview.md` by its name there. `lab wide 1 3000` plays made-up histories through 0.8.1, the upgrade, the files again and a newer catalog.
- `trial-of-the-fix.diff` is the reviewer's trial for N1, N2 and N15. It is a sketch, not the fix.

`numbers/` holds the tools of part B (`review/r1b-rereview.md`): `gaps_rb.rs` is appended to `db/tests/gaps.rs`, `fetch_tests_rb.rs` stands in for `fetch/tests.rs`, `check_odds.py` works the odds out a second way, `bias.py` simulates the 50/50 record, `break.py` breaks one rule at a time.
