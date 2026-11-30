"""Runs the "skip if unchanged" block of .github/workflows/catalog-proposal.yml for real.

The block decides whether a daily run may leave the review branch, its pull request and the CI result alone.
Getting it wrong either way hurts: skipping too eagerly hides a new candidate, skipping too rarely restarts CI
every day. So the block is cut out of the workflow file itself (not copied here, so the two cannot drift apart)
and run in temporary git repositories, with `gh` replaced by a stub that answers from environment variables.
"""
import os
import re
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

WORKFLOW = Path(__file__).resolve().parent.parent / ".github" / "workflows" / "catalog-proposal.yml"
FILES = ["catalog/catalog.json", "catalog/banners.json", "catalog/manifest.json"]
BODY = "Candidate generated.\n\n### New 5-star characters\n\n- Someone (nap)\n"


def block() -> str:
    text = WORKFLOW.read_text()
    match = re.search(r"^ *# SKIP-IF-UNCHANGED.*?\n(.*?)^ *# END SKIP-IF-UNCHANGED", text, re.S | re.M)
    assert match, "the skip block is missing from catalog-proposal.yml"
    return textwrap.dedent(match.group(1))


def git(cwd, *args, check=True):
    env = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}
    return subprocess.run(["git", *args], cwd=cwd, env=env, check=check, capture_output=True, text=True).stdout.strip()


def write(root, name, text):
    path = Path(root, name)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


class SkipIfUnchanged(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.origin, self.work, self.runner = root / "origin.git", root / "work", root / "runner"
        self.runner.mkdir()
        (root / "bin").mkdir()
        git(root, "init", "--bare", "-b", "main", str(self.origin))
        git(root, "clone", str(self.origin), str(self.work))
        git(self.work, "checkout", "-b", "main")
        for name in FILES:
            write(self.work, name, "{}\n")
        git(self.work, "add", "-A")
        git(self.work, "commit", "-m", "base")
        git(self.work, "push", "origin", "main")
        # The branch an earlier run pushed: one commit on main holding the candidate.
        git(self.work, "checkout", "-b", "catalog-refresh")
        write(self.work, FILES[0], '{"items": ["new"]}\n')
        git(self.work, "commit", "-am", "chore: update game catalog and banner list")
        git(self.work, "push", "origin", "catalog-refresh")
        # Today's run starts from main again and regenerates the same files (unstaged, as the workflow has them).
        git(self.work, "checkout", "main")
        git(self.work, "fetch", "origin")
        write(self.work, FILES[0], '{"items": ["new"]}\n')
        # `gh pr list ... --json state|body --jq ...`: answer from the environment, as gh's --jq would.
        stub = root / "bin" / "gh"
        stub.write_text('#!/bin/bash\ncase "$*" in *"--json state"*) printf "%s" "$FAKE_PR_STATE";; *"--json body"*) printf "%s" "$FAKE_PR_BODY";; esac\n')
        stub.chmod(0o755)
        self.path = f"{root / 'bin'}:{os.environ['PATH']}"
        write(self.runner, "pr-body.md", BODY)

    def tearDown(self):
        self.tmp.cleanup()

    def skipped(self, state="OPEN", body=BODY.rstrip("\n"), keep="false") -> bool:
        script = f'set -eo pipefail\nKEEP_BRANCH={keep}\n{block()}\necho CONTINUED\n'
        env = {**os.environ, "PATH": self.path, "RUNNER_TEMP": str(self.runner), "FAKE_PR_STATE": state, "FAKE_PR_BODY": body}
        out = subprocess.run(["bash", "-c", script], cwd=self.work, env=env, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)
        return "CONTINUED" not in out.stdout

    def test_the_same_candidate_and_description_are_left_alone(self):
        self.assertTrue(self.skipped())

    def test_a_changed_description_is_not_skipped(self):
        # New problems or drafts in the report, with identical files, must still reach the pull request.
        self.assertFalse(self.skipped(body="an older description"))

    def test_a_closed_pull_request_with_the_same_candidate_stays_closed(self):
        self.assertTrue(self.skipped(state="CLOSED", body="anything"))

    def test_no_pull_request_yet_is_not_skipped(self):
        self.assertFalse(self.skipped(state="", body=""))

    def test_a_different_candidate_is_not_skipped(self):
        write(self.work, FILES[0], '{"items": ["new", "another"]}\n')
        self.assertFalse(self.skipped())

    def test_a_branch_built_on_an_older_main_is_rebuilt(self):
        git(self.work, "checkout", "main")
        write(self.work, "README.md", "main moved\n")
        git(self.work, "add", "README.md")
        git(self.work, "commit", "-m", "unrelated change on main")
        git(self.work, "push", "origin", "main")
        git(self.work, "fetch", "origin")
        git(self.work, "checkout", "-B", "scratch", "origin/main")
        write(self.work, FILES[0], '{"items": ["new"]}\n')
        self.assertFalse(self.skipped())

    def test_a_branch_a_person_worked_on_is_never_skipped(self):
        self.assertFalse(self.skipped(keep="true"))

    def test_no_review_branch_is_not_skipped(self):
        git(self.work, "push", "origin", "--delete", "catalog-refresh")
        git(self.work, "fetch", "--prune", "origin")
        self.assertFalse(self.skipped())


if __name__ == "__main__":
    unittest.main()
