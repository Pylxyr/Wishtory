"""Runs three blocks of the catalog workflows for real.

1. The "skip if unchanged" block of .github/workflows/catalog-proposal.yml decides whether a daily run may leave
   the review branch, its pull request and the CI result alone. Getting it wrong either way hurts: skipping too
   eagerly hides a new candidate, skipping too rarely restarts CI every day.
2. The "open PR" check of catalog-proposal.yml decides whether a candidate updates the review pull request or opens
   a new one. Matching a merged pull request there hid every candidate from the owner for six weeks.
3. The "allowed files" check of .github/workflows/catalog-automerge.yml decides which pull requests merge by
   themselves: a wrong "yes" publishes something nobody looked at.

Each block is cut out of its workflow file (not copied here, so the two cannot drift apart) and run in temporary
git repositories, with `gh` replaced by a stub that answers from environment variables.
"""
import json
import os
import re
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "catalog-proposal.yml"
AUTOMERGE = ROOT / ".github" / "workflows" / "catalog-automerge.yml"
ICONS = "src/data/icons.json"
FILES = ["catalog/catalog.json", "catalog/banners.json", "catalog/manifest.json", ICONS]
# What scripts/candidate-fingerprint.mjs reads, as the repository starts.
BASE = {
    "catalog/catalog.json": {"catalog_version": 1, "generated_at": "a", "items": []},
    "catalog/banners.json": {"banners_version": 1, "generated_at": "a", "banners": []},
    "catalog/rules.json": {"rules_version": 1, "games": {}},
    "catalog/manifest.json": {},
    ICONS: {"genshin_icons": {}},
}
BODY = "Candidate generated.\n\n### New 5-star characters\n\n- Someone (nap)\n"


def cut(path: Path, name: str) -> str:
    """The lines between `# NAME ...` and `# END NAME` in a workflow file."""
    match = re.search(rf"^ *# {name}.*?\n(.*?)^ *# END {name}", path.read_text(), re.S | re.M)
    assert match, f"the {name} block is missing from {path.name}"
    return textwrap.dedent(match.group(1))


def block() -> str:
    return cut(WORKFLOW, "SKIP-IF-UNCHANGED")


def git(cwd, *args, check=True):
    env = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}
    return subprocess.run(["git", *args], cwd=cwd, env=env, check=check, capture_output=True, text=True).stdout.strip()


def write(root, name, text):
    path = Path(root, name)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, newline="\n")  # LF on every system: bash, git and the workflow compare bytes


def catalog(*ids, version=2, at="b"):
    return json.dumps({"catalog_version": version, "generated_at": at, "items": [{"game": "nap", "id": i} for i in ids]}) + "\n"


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
        for name, doc in BASE.items():
            write(self.work, name, json.dumps(doc) + "\n")
            write(self.runner / "main", name, json.dumps(doc) + "\n")
        write(self.work, "scripts/candidate-fingerprint.mjs", (ROOT / "scripts" / "candidate-fingerprint.mjs").read_text())
        git(self.work, "add", "-A")
        git(self.work, "commit", "-m", "base")
        git(self.work, "push", "origin", "main")
        # The branch an earlier run pushed: one commit on main holding the candidate.
        git(self.work, "checkout", "-b", "catalog-refresh")
        write(self.work, FILES[0], catalog("new", at="yesterday"))
        git(self.work, "commit", "-am", "chore: update game catalog and banner list")
        git(self.work, "push", "origin", "catalog-refresh")
        # Today's run starts from main again and regenerates it, with another timestamp.
        git(self.work, "checkout", "main")
        git(self.work, "fetch", "origin")
        write(self.work, FILES[0], catalog("new", at="today"))
        # `gh pr list` and `gh issue list`: answer from the environment through the --jq filter, as gh would.
        stub = root / "bin" / "gh"
        stub.write_text(
            '#!/bin/bash\nfilter="${@: -1}"\ncase "$1 $2" in\n'
            '"pr list") case "$*" in *"--state closed"*) jq -r "$filter" <<<"$FAKE_CLOSED_PRS";; *) jq -r "$filter" <<<"$FAKE_PRS";; esac;;\n'
            '"issue list") jq -r "$filter" <<<"$FAKE_ISSUES";;\n*) exit 9;;\nesac\n',
            newline="\n",
        )
        stub.chmod(0o755)
        self.path = f"{root / 'bin'}:{os.environ['PATH']}"

    def tearDown(self):
        self.tmp.cleanup()

    def fingerprint(self) -> str:
        out = subprocess.run(["node", "scripts/candidate-fingerprint.mjs", str(self.runner / "main"), "."], cwd=self.work, capture_output=True, text=True, check=True)
        return out.stdout.strip()

    def body(self, fingerprint=None) -> str:
        return f"{BODY}\n<!-- proposal:{fingerprint or self.fingerprint()} -->"

    def skipped(self, state="OPEN", body=None, keep="false", closed=(), issues=()) -> bool:
        write(self.runner, "pr-body.md", self.body() + "\n")
        fingerprint = self.fingerprint()
        prs = [{"state": state, "body": self.body() if body is None else body}] if state else []
        script = f'set -eo pipefail\nKEEP_BRANCH={keep}\nfingerprint={fingerprint}\nready_title=t\nmkdir -p "$RUNNER_TEMP/branch"\n{block()}\necho CONTINUED\n'
        env = {
            **os.environ, "PATH": self.path, "RUNNER_TEMP": str(self.runner), "GITHUB_STEP_SUMMARY": str(self.runner / "summary"),
            "FAKE_PRS": json.dumps(prs), "FAKE_CLOSED_PRS": json.dumps(list(closed)), "FAKE_ISSUES": json.dumps(list(issues)),
        }
        out = subprocess.run(["bash", "-c", script], cwd=self.work, env=env, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)
        return "CONTINUED" not in out.stdout

    def test_the_same_candidate_and_description_are_left_alone(self):
        self.assertTrue(self.skipped())

    def test_a_changed_description_is_not_skipped(self):
        # New problems or drafts in the report, with identical files, must still reach the pull request.
        self.assertFalse(self.skipped(body="an older description"))

    def test_a_closed_proposal_stays_closed_even_after_main_moved(self):
        closed = [{"state": "CLOSED", "body": self.body()}]
        self.assertTrue(self.skipped(state="CLOSED", closed=closed))
        git(self.work, "commit", "--allow-empty", "-m", "unrelated change on main")
        git(self.work, "push", "origin", "HEAD:main")
        git(self.work, "fetch", "origin")
        self.assertTrue(self.skipped(state="", closed=closed))

    def test_a_closed_ready_for_review_issue_counts_too(self):
        self.assertTrue(self.skipped(state="", issues=[{"body": self.body()}]))

    def test_a_closed_proposal_comes_back_when_its_content_changes(self):
        closed = [{"state": "CLOSED", "body": self.body()}]
        write(self.work, FILES[0], catalog("new", "another"))
        self.assertFalse(self.skipped(state="CLOSED", closed=closed))

    def test_a_merged_pull_request_is_not_an_answer(self):
        self.assertFalse(self.skipped(state="MERGED", closed=[{"state": "MERGED", "body": self.body()}]))

    def test_no_pull_request_yet_is_not_skipped(self):
        self.assertFalse(self.skipped(state=""))

    def test_a_different_candidate_on_the_branch_is_not_skipped(self):
        write(self.work, FILES[0], catalog("new", "another"))
        self.assertFalse(self.skipped())

    def test_a_branch_built_on_an_older_main_is_rebuilt(self):
        git(self.work, "stash")
        write(self.work, "README.md", "main moved\n")
        git(self.work, "add", "README.md")
        git(self.work, "commit", "-m", "unrelated change on main")
        git(self.work, "push", "origin", "main")
        git(self.work, "fetch", "origin")
        git(self.work, "stash", "pop")
        self.assertFalse(self.skipped())

    def test_a_branch_a_person_worked_on_is_never_skipped(self):
        self.assertFalse(self.skipped(keep="true"))

    def test_no_review_branch_is_not_skipped(self):
        git(self.work, "push", "origin", "--delete", "catalog-refresh")
        git(self.work, "fetch", "--prune", "origin")
        self.assertFalse(self.skipped())

    def test_changed_picture_names_are_not_skipped(self):
        write(self.work, ICONS, '{"genshin_icons": {"1": "a"}}\n')
        self.assertFalse(self.skipped())


class OpenPr(unittest.TestCase):
    """Only an OPEN pull request is edited; after a merge or close a new one must be opened."""

    def is_open(self, state: str) -> bool:
        with tempfile.TemporaryDirectory() as tmp:
            stub = Path(tmp, "gh")
            stub.write_text('#!/bin/bash\ncase "$*" in "pr view catalog-refresh --json state --jq .state") printf "%s" "$FAKE_PR_STATE";; *) exit 9;; esac\n', newline="\n")
            stub.chmod(0o755)
            script = f'set -eo pipefail\n{cut(WORKFLOW, "OPEN-PR")}\nif open_pr; then echo EDIT; else echo CREATE; fi\n'
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "FAKE_PR_STATE": state}
            out = subprocess.run(["bash", "-c", script], env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stderr)
            return out.stdout.strip() == "EDIT"

    def test_an_open_pull_request_is_edited(self):
        self.assertTrue(self.is_open("OPEN"))

    def test_a_merged_pull_request_gets_a_new_one(self):
        self.assertFalse(self.is_open("MERGED"))

    def test_a_closed_pull_request_gets_a_new_one(self):
        self.assertFalse(self.is_open("CLOSED"))

    def test_no_pull_request_gets_a_new_one(self):
        self.assertFalse(self.is_open(""))

    def test_the_workflow_uses_the_check_before_editing(self):
        proposal = WORKFLOW.read_text()
        self.assertRegex(proposal, r"if open_pr; then\s+gh pr edit catalog-refresh")
        self.assertNotIn("gh pr view catalog-refresh --json number", proposal)


class AllowedFiles(unittest.TestCase):
    """catalog-automerge.yml merges only a pull request that touches exactly these files."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        origin, self.work = root / "origin.git", root / "work"
        git(root, "init", "--bare", "-b", "main", str(origin))
        git(root, "clone", str(origin), str(self.work))
        git(self.work, "checkout", "-b", "main")
        for name in [*FILES, "README.md", "catalog/rules.json"]:
            write(self.work, name, "{}\n")
        git(self.work, "add", "-A")
        git(self.work, "commit", "-m", "base")
        git(self.work, "push", "origin", "main")

    def tearDown(self):
        self.tmp.cleanup()

    def verdict(self, *changed: str) -> str:
        """Runs the workflow's check on a review branch that changes `changed`; returns 'accepted' or the hold message."""
        git(self.work, "checkout", "-B", "catalog-refresh", "main")
        for name in changed:
            write(self.work, name, f'{{"changed": "{name}"}}\n')
        git(self.work, "add", "-A")
        git(self.work, "commit", "-m", "candidate")
        git(self.work, "push", "--force", "origin", "catalog-refresh")
        git(self.work, "checkout", "main")
        git(self.work, "fetch", "origin")
        script = f'set -euo pipefail\nhold() {{ echo "HELD: $1"; exit 0; }}\n{cut(AUTOMERGE, "ALLOWED-FILES")}\necho ACCEPTED\n'
        out = subprocess.run(["bash", "-c", script], cwd=self.work, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out.stderr)
        return "accepted" if out.stdout.strip() == "ACCEPTED" else out.stdout.strip()

    def test_the_item_catalog_and_its_manifest_are_accepted(self):
        self.assertEqual(self.verdict("catalog/catalog.json", "catalog/manifest.json"), "accepted")

    def test_the_picture_names_may_come_with_them(self):
        self.assertEqual(self.verdict("catalog/catalog.json", "catalog/manifest.json", ICONS), "accepted")

    def test_any_extra_file_is_held(self):
        for extra in ["catalog/banners.json", "catalog/rules.json", "README.md", "src/data/icons.json.bak", "app/assets/data/icons.json"]:
            with self.subTest(extra=extra):
                held = self.verdict("catalog/catalog.json", "catalog/manifest.json", ICONS, extra)
                self.assertTrue(held.startswith("HELD:"), held)
                self.assertIn(extra, held)
                held = self.verdict("catalog/catalog.json", "catalog/manifest.json", extra)
                self.assertTrue(held.startswith("HELD:"), held)

    def test_the_picture_names_alone_or_without_the_manifest_is_held(self):
        for changed in [(ICONS,), ("catalog/catalog.json", ICONS), ("catalog/manifest.json", ICONS), ("catalog/catalog.json",)]:
            with self.subTest(changed=changed):
                self.assertTrue(self.verdict(*changed).startswith("HELD:"))


if __name__ == "__main__":
    unittest.main()
