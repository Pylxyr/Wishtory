"""Runs packaging/linux/install.sh on a throw-away copy of the source tree, with every build tool stubbed."""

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
    "node": 'if [ "$1" = --version ]; then echo "$FAKE_NODE"; else echo stamped > catalog/catalog.json; fi',
    "npm": """case "$1" in
  ci) mkdir -p node_modules ;;
  run)
    out="${CARGO_TARGET_DIR:-$PWD/target}/release"
    mkdir -p "$out" dist
    printf '#!/bin/sh\\n' > "$out/wishtory"
    chmod +x "$out/wishtory"
    cp catalog/catalog.json "$SEEN"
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
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        for name, body in STUBS.items():
            self.stub(name, body)

    def stub(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/bash\n{body}\n")
        path.chmod(0o755)

    def install(self, **env):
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
        return subprocess.run(["bash", str(self.src / "packaging/linux/install.sh"), "--yes"], cwd=self.tmp, env=env, capture_output=True, text=True)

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
