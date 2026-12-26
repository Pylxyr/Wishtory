# The builders' own tools, saved on 26 December 2026

Copies. They run in the folder they come from, which Git ignores; if that folder is gone, copy them back.

| Folder | Runs in | What for |
| :--- | :--- | :--- |
| `src/`, `numbers/`, `Cargo.toml`, `many.sh` | `D:/wishtory-wt/core/e2e/out/lab` | The lab against the real 0.8.1, made-up histories only: [README.md](README.md) |
| `tools-core/` | `D:/wishtory-wt/core/e2e/out` | `all.sh` every check, `h.sh` random histories, `without.py` with `rules.py` takes rules out one by one, `z.sh` makes a failing history small, `audit.py` tests against the code before them; `next/` holds the prepared tests of step 1 |
| `tools-overview/` | `D:/wishtory-wt/overview/e2e/out` | `mutate.mjs` takes rules out of the page, `shift.mjs`, `busy.mjs`, `pointer.mjs`, `forced.mjs` and others measure it |
