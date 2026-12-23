"""Runs packaging/linux/install.sh on a throw-away copy of the source tree, with every build tool stubbed."""

import fcntl
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

STUBS = {
    "cc": "exit 0",
    "tar": "exit 0",
    "xz": "exit 0",
    "pkg-config": "exit 0",
    "rustup": "exit 0",
    # The stamping rewrites a catalog file, as the real one does.
    "node": 'if [ "$1" = --version ]; then echo "$FAKE_NODE"; else echo stamped > "${2:-catalog}/catalog.json"; fi',
    "npm": """case "$1" in
  ci) mkdir -p node_modules ;;
  run)
    out="${CARGO_TARGET_DIR:-$PWD/target}/release"
    cp catalog/catalog.json "$SEEN"
    if [ -n "${KILL:-}" ]; then kill -9 "$PPID"; exit 1; fi
    mkdir -p "$out" dist
    printf '#!/bin/sh\\n' > "$out/wishtory"
    chmod +x "$out/wishtory"
    ;;
esac""",
}


@unittest.skipUnless(sys.platform.startswith("linux"), "the installer is for Linux")
class Install(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.src = self.tmp / "src"
        for name in ["packaging/linux/install.sh", "packaging/linux/wishtory.desktop", "rust-toolchain.toml", ".node-version"]:
            (self.src / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / name, self.src / name)
        shutil.copytree(ROOT / "src-tauri" / "icons", self.src / "src-tauri" / "icons")
        (self.src / "catalog").mkdir()
        (self.src / "catalog" / "catalog.json").write_text("original\n")
        (self.src / "catalog" / "catalog-public-key.txt").write_text("key\n")
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        for name, body in STUBS.items():
            self.stub(name, body)

    def stub(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/bash\n{body}\n")
        path.chmod(0o755)

    def originals(self):
        return [p.read_text() for p in self.src.glob(".wishtory-catalog-before*/before/catalog.json")]

    def catalog(self):
        return (self.src / "catalog" / "catalog.json").read_text()

    def install(self, *args, **env):
        env = {
            **os.environ,
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "HOME": str(self.tmp),
            "PREFIX": str(self.tmp / "prefix"),
            "SEEN": str(self.tmp / "seen.json"),
            "FAKE_NODE": "v26.0.0",
            **env,
        }
        if "CARGO_TARGET_DIR" not in env:
            env.pop("CARGO_TARGET_DIR", None)
        return subprocess.run(["bash", str(self.src / "packaging/linux/install.sh"), "--yes", *args], cwd=self.tmp, env=env, capture_output=True, text=True)

    def test_it_installs_and_removes_only_what_it_created(self):
        (self.src / "target").mkdir()
        (self.src / "target" / "mine").write_text("keep\n")
        run = self.install()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertTrue((self.tmp / "prefix/share/wishtory/wishtory").is_file())
        self.assertTrue((self.src / "target" / "mine").is_file())
        self.assertFalse((self.src / "node_modules").exists())
        self.assertFalse((self.src / "dist").exists())

    def test_the_build_sees_stamped_catalog_files_and_the_checkout_keeps_its_own(self):
        run = self.install()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.tmp / "seen.json").read_text(), "stamped\n")
        self.assertEqual((self.src / "catalog" / "catalog.json").read_text(), "original\n")

    def test_a_relative_cargo_target_dir_is_honoured(self):
        run = self.install(CARGO_TARGET_DIR="elsewhere")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertTrue((self.tmp / "prefix/share/wishtory/wishtory").is_file())
        self.assertFalse((self.tmp / "elsewhere").exists())
        self.assertFalse((self.src / "target").exists())

    def test_a_run_after_a_hard_kill_puts_the_checkouts_files_back_first(self):
        for args in [("--keep-build",), ()]:
            with self.subTest(args=args):
                killed = self.install(*args, KILL="1")
                self.assertNotEqual(killed.returncode, 0)
                self.assertEqual(self.catalog(), "stamped\n")
                run = self.install("--uninstall")
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                self.assertEqual(self.catalog(), "original\n")

    def test_a_file_changed_since_the_kill_is_never_overwritten(self):
        self.install("--keep-build", KILL="1")
        (self.src / "catalog" / "catalog.json").write_text("updated since\n")
        run = self.install("--keep-build")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.catalog(), "updated since\n")
        self.assertIn("catalog.json", run.stderr)
        self.assertEqual(self.originals(), ["original\n"], "the originals are kept")
        # The kept originals do not stop later runs from stamping.
        self.install()
        self.assertEqual((self.tmp / "seen.json").read_text(), "stamped\n")
        self.assertEqual(self.originals(), ["original\n"])

    def half_written(self, occurrence):
        """`cp` that writes half a file and fails, the given time it is asked to write into the checkout."""
        count = self.tmp / "writes"
        self.stub("cp", f'target="${{@: -1}}"; case "$target" in {self.src}/catalog/*catalog.json*) echo x >> "{count}"; '
                        f'if [ "$(wc -l < "{count}")" -eq {occurrence} ]; then printf half > "$target"; exit 1; fi;; esac; exec /bin/cp "$@"')

    def test_a_half_written_stamped_file_never_costs_the_original(self):
        self.half_written(1)
        self.install()
        self.assertEqual(self.catalog(), "original\n")
        self.assertEqual(sorted(p.name for p in (self.src / "catalog").iterdir()), ["catalog-public-key.txt", "catalog.json"])

    def test_a_half_written_restore_keeps_the_original(self):
        self.half_written(2)
        run = self.install()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.catalog(), "stamped\n", "the whole stamped file, not half of the original")
        self.assertEqual(self.originals(), ["original\n"])
        (self.tmp / "writes").write_text("")
        self.install("--uninstall")
        self.assertEqual(self.catalog(), "original\n")

    def test_it_does_not_need_cmp(self):
        self.stub("cmp", "exit 127")
        run = self.install()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.catalog(), "original\n")

    @unittest.skipUnless(shutil.which("flock"), "flock is not installed")
    def test_a_second_run_in_the_same_checkout_is_refused(self):
        self.install("--keep-build", KILL="1")
        held = os.open(self.src, os.O_RDONLY)
        self.addCleanup(os.close, held)
        fcntl.flock(held, fcntl.LOCK_EX)
        run = self.install()
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("Another run", run.stderr)
        self.assertEqual(self.catalog(), "stamped\n", "the other run's files are left alone")

    def test_a_failed_restore_is_reported_and_the_clean_up_goes_on(self):
        # The second time a file is copied into the checkout is the restore.
        copies = self.tmp / "copies"
        self.stub("cp", f'case "${{@: -1}}" in {self.src}/catalog/*catalog.json*) echo x >> "{copies}"; [ "$(wc -l < "{copies}")" -lt 2 ] || exit 1;; esac; exec /bin/cp "$@"')
        run = self.install()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("could not be put back", run.stderr)
        self.assertFalse((self.src / "node_modules").exists())
        self.assertFalse((self.src / "dist").exists())

    def test_a_failed_apt_get_update_stops_before_anything_is_installed(self):
        if shutil.which("pacman"):
            self.skipTest("this computer would use pacman")
        # An old Node makes the script ask the package manager for nothing else but the tools it lacks.
        self.stub("pkg-config", 'case "$*" in *webkit*) exit 1;; esac')
        self.stub("id", "echo 0")
        self.stub("apt-get", f'echo "$1" >> "{self.tmp}/apt.log"; [ "$1" != update ]')
        run = self.install()
        self.assertNotEqual(run.returncode, 0)
        self.assertEqual((self.tmp / "apt.log").read_text(), "update\n")
        self.assertFalse((self.tmp / "prefix").exists())

    def test_the_node_download_is_the_one_for_this_machine(self):
        if shutil.which("pacman"):
            self.skipTest("this computer would use pacman")
        self.stub("uname", "echo aarch64")
        sums = "1111  node-v26.0.0-linux-x64.tar.xz\\n2222  node-v26.0.0-linux-arm64.tar.xz\\n"
        self.stub("curl", f'case "$*" in *SHASUMS256*) printf "{sums}";; *) echo "$*" >> "{self.tmp}/curl.log"; exit 22;; esac')
        run = self.install(FAKE_NODE="v22.17.0")
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("linux-arm64.tar.xz", (self.tmp / "curl.log").read_text())


if __name__ == "__main__":
    unittest.main()
