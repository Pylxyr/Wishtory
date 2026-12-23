"""fetch-published.sh must treat only a missing release as "nothing published"."""

import os
import stat
import subprocess
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(__file__), "fetch-published.sh")

STUB = """#!/usr/bin/env bash
case "$1" in
  api)
    case "$STUB_MODE" in
      missing) echo "gh: Not Found (HTTP 404)" >&2; exit 1;;
      broken)  echo "error connecting to api.github.com" >&2; exit 1;;
      ok|flaky)
        if [ "$STUB_MODE" = flaky ] && [ ! -e "$0.tried" ]; then touch "$0.tried"; echo "HTTP 502" >&2; exit 1; fi
        printf '%s.envelope.json\\n' catalog banners rules manifest;;
      partial) printf 'catalog.envelope.json\\nbanners.envelope.json\\nbanners.json\\n';;
      uploading) n=$(($(cat "$0.lists" 2>/dev/null || echo 0) + 1)); echo "$n" > "$0.lists"
        printf '%s.envelope.json\\n' catalog banners manifest
        if [ "$n" -ge 3 ]; then echo rules.envelope.json; fi;;
      vanishing) printf '%s.envelope.json\\n' catalog banners rules manifest;;
      empty)   ;;
    esac;;
  release)
    while [ $# -gt 0 ]; do case "$1" in --pattern) pat="$2";; --dir) dir="$2";; esac; shift; done
    if [ "$STUB_MODE" = vanishing ] && [ "$pat" = rules.envelope.json ] && [ ! -e "$0.gone" ]; then
      touch "$0.gone"; echo "no assets match the file pattern" >&2; exit 1
    fi
    echo '{"payload":"e30=","signature":"x"}' > "$dir/$pat";;
esac
"""


class FetchPublished(unittest.TestCase):
    def run_script(self, mode, **extra):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        stub = os.path.join(tmp.name, "gh")
        with open(stub, "w") as f:
            f.write(STUB)
        os.chmod(stub, os.stat(stub).st_mode | stat.S_IXUSR)
        out = os.path.join(tmp.name, "published")
        env = {**os.environ, "PATH": f"{tmp.name}:{os.environ['PATH']}", "STUB_MODE": mode, "GITHUB_REPOSITORY": "o/r", "RETRY_DELAY": "0", **extra}
        run = subprocess.run(["bash", SCRIPT, out], env=env, capture_output=True, text=True)
        files = sorted(os.listdir(out)) if os.path.isdir(out) else []
        return run, files

    def test_a_missing_release_means_nothing_is_published(self):
        run, files = self.run_script("missing")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(files, ["assets.txt"])

    def test_a_failure_is_not_mistaken_for_a_first_publish(self):
        run, _ = self.run_script("broken")
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("Could not read the catalog release", run.stderr)

    ALL = ["assets.txt", "banners.envelope.json", "catalog.envelope.json", "manifest.envelope.json", "rules.envelope.json"]

    def test_every_published_feed_is_downloaded(self):
        run, files = self.run_script("ok")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(files, self.ALL)

    def test_one_bad_answer_is_tried_again(self):
        run, files = self.run_script("flaky")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(files, self.ALL)

    def test_an_existing_release_without_a_feed_stops_the_job(self):
        for mode in ["partial", "empty"]:
            with self.subTest(mode=mode):
                run, _ = self.run_script(mode)
                self.assertNotEqual(run.returncode, 0)
                self.assertIn("lacks:", run.stderr)
                self.assertIn("rules.envelope.json", run.stderr)

    def test_an_upload_in_progress_is_waited_for(self):
        for mode in ["uploading", "vanishing"]:
            with self.subTest(mode=mode):
                run, files = self.run_script(mode)
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertEqual(files, self.ALL)

    def test_missing_feeds_can_be_accepted_by_hand(self):
        run, files = self.run_script("partial", ALLOW_MISSING="true")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(files, ["assets.txt", "banners.envelope.json", "catalog.envelope.json"])


if __name__ == "__main__":
    unittest.main()
