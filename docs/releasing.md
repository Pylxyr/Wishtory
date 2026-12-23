# Releasing

Releases are built by GitHub Actions and contain the Windows setup installer (`Wishtory_<version>_x64-setup.exe`, the NSIS installer that `tauri build` makes, configured in `src-tauri/tauri.conf.json`), a portable zip and `SHA256SUMS.txt`. When the repository allows it, the installer and the zip also carry signed build provenance. There is no Linux download: Linux users build from source with `packaging/linux/install.sh` (see [docs/linux.md](linux.md)). CI checks, tests and lints the Rust code on Linux and Windows on every change, but does not package a Linux app.

## One click

Open **Actions -> Cut release -> Run workflow** on `main`, pick patch, minor or major (or type an exact version such as `0.2.0` or `0.2.0-rc1`; a `-` makes it a pre-release) and run it.

1. **Cut release** runs all of CI (`ci.yml`) on `main`; if anything fails, nothing is bumped or tagged.
2. It sets the new version in `package.json`, `src-tauri/tauri.conf.json`, the `[workspace.package]` section of `Cargo.toml` (the Rust crates inherit it), `Cargo.lock` and `_tag` in `packaging/arch/wishtory/PKGBUILD`, commits `Release X.Y.Z`, pushes the commit and the tag `vX.Y.Z` in one atomic push, and calls the **Release** workflow.
3. **Release** first checks that the commit is on `main`, then builds the app and the installer on `windows-latest`. The bundled catalog, banner list, rules and manifest are stamped with the published versions (see [Game catalog updates](game-catalog-updates.md)).
4. Its publish job writes the checksums, attests the build, writes the release notes and publishes the GitHub release.
5. A last job in **Cut release** fails the run if no published release exists for the tag.

The Rust version is the one in `rust-toolchain.toml` and the Node.js version the one in `.node-version`; crates and npm packages come from their lock files (`--locked`, `npm ci`). The Windows installer is not code-signed, so SmartScreen may warn on first run.

A pre-release (a version with `-`) leaves `_tag` at the last release. After a release, refresh the checksum of the Arch package: run `updpkgsums` in `packaging/arch/wishtory` and commit the `PKGBUILD`. The checksum is of the tag's archive, so the release itself cannot write it, and `makepkg` refuses the new tag until it is refreshed.

## Release notes

`scripts/release_notes.py` writes the changelog from the commits since the previous release, after the install text in `.github/release-notes-header.md`. It tries, in order:

1. An AI summary of the real diff, using the optional secret `ANTHROPIC_API_KEY` (model `claude-sonnet-5-6` unless the variable `RELEASE_NOTES_MODEL` names another), or `AI_API_KEY` with the variables `AI_BASE_URL` and `AI_MODEL` (any OpenAI-compatible service). A failed call, a refusal or a cut-off reply falls back to the next layer.
2. Commit messages grouped by their first word (`Add` -> Added, `Fix` -> Fixed; `feat:` and `fix:` prefixes work too).
3. For commits whose message says nothing, a read of the code: which parts changed, new or removed functions of the Rust API the interface calls, new or removed public Rust items and new screens.

The notes are published without a review step, so links, images, markup and @mentions are removed from every line, whether it comes from the model or from a commit subject. With no AI configured the notes still come out, from layers 2 and 3. The first stable release after only pre-releases is compared with the newest pre-release, so its notes are never empty. Edit the header file to change the install text. The script has unit tests (`python3 -m unittest discover -s scripts -p "test_*.py"`), and CI also lints every workflow with `actionlint`.

## Repository settings it relies on

- **Settings -> Actions -> General -> Workflow permissions** set to *Read and write*.
- If `main` is protected, a bypass for `github-actions[bot]`.
- Build provenance needs a public repository, or GitHub Enterprise Cloud for a private one. If it is unavailable the release is still published, without it.

## Other ways in

- Pushing a tag such as `v0.2.0` runs CI, then builds and publishes the version already in the files. The tag must match it and its commit must be on `main`.
- **Actions -> Release -> Run workflow** is a dry run: it runs CI, builds the installer and the zip, uploads them as workflow artifacts, and publishes nothing.
- `python scripts/bump_version.py 0.3.0` sets the version by hand, `--check v0.3.0` verifies it.

## Dependencies

Dependabot opens weekly PRs for GitHub Actions, the Rust crates, the Rust toolchain and the npm packages, with the Tauri packages grouped, and the Svelte ones. `@tauri-apps/*` and the `tauri` crates should also move together (same minor version) and are in different PRs, so merge those together. CI runs on every PR like on any other change.

Three things are pinned by hand: the Node.js version (`.node-version`), the cargo-audit release and its checksum (`audit.yml`), and `actionlint` (`ci.yml`).

## Checks that have a budget

CI fails when the built JavaScript or CSS, gzipped, passes the limits in `scripts/check-bundle-size.mjs`. Raise a limit in the change that needs the room.

## Catalog

The item catalog, banner list and pity rules are not part of an app release, and their versions are set automatically when they are published. See [Game catalog updates](game-catalog-updates.md).
