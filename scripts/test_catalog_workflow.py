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
MATERIALS = "src/data/materials.json"
FILES = ["catalog/catalog.json", "catalog/banners.json", "catalog/manifest.json", MATERIALS]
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
        stub.write_text('#!/bin/bash\ncase "$*" in *"--json state"*) printf "%s" "$FAKE_PR_STATE";; *"--json body"*) printf "%s" "$FAKE_PR_BODY";; esac\n', newline="\n")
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

    def test_a_changed_materials_list_is_not_skipped(self):
        # Only the farming list differs from the pushed branch: it is part of the candidate, so it must be pushed.
        write(self.work, MATERIALS, '{"books": ["new"]}\n')
        self.assertFalse(self.skipped())

    def test_the_same_materials_list_on_the_branch_is_skipped(self):
        git(self.work, "checkout", "--", ".")  # drop the files setUp regenerated; they are written again below
        git(self.work, "checkout", "-B", "catalog-refresh", "main")  # one commit on main, now with both files
        write(self.work, FILES[0], '{"items": ["new"]}\n')
        write(self.work, MATERIALS, '{"books": ["new"]}\n')
        git(self.work, "commit", "-am", "chore: update game catalog and banner list")
        git(self.work, "push", "--force", "origin", "catalog-refresh")
        git(self.work, "checkout", "main")
        git(self.work, "fetch", "origin")
        write(self.work, FILES[0], '{"items": ["new"]}\n')
        write(self.work, MATERIALS, '{"books": ["new"]}\n')
        self.assertTrue(self.skipped())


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
        for name in [*FILES, "README.md", "catalog/rules.json", "src/data/icons.json"]:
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

    def test_the_materials_list_may_come_with_them(self):
        self.assertEqual(self.verdict("catalog/catalog.json", "catalog/manifest.json", MATERIALS), "accepted")

    def test_any_extra_file_is_held(self):
        for extra in ["catalog/banners.json", "catalog/rules.json", "README.md", "src/data/icons.json", "src/data/materials.json.bak", "app/assets/data/materials.json"]:
            with self.subTest(extra=extra):
                held = self.verdict("catalog/catalog.json", "catalog/manifest.json", MATERIALS, extra)
                self.assertTrue(held.startswith("HELD:"), held)
                self.assertIn(extra, held)
                held = self.verdict("catalog/catalog.json", "catalog/manifest.json", extra)
                self.assertTrue(held.startswith("HELD:"), held)

    def test_the_materials_list_alone_or_without_the_manifest_is_held(self):
        for changed in [(MATERIALS,), ("catalog/catalog.json", MATERIALS), ("catalog/manifest.json", MATERIALS), ("catalog/catalog.json",)]:
            with self.subTest(changed=changed):
                self.assertTrue(self.verdict(*changed).startswith("HELD:"))


class MaterialsPathAgrees(unittest.TestCase):
    """The script, both workflows and the docs must name one path, and a file must be there."""

    def test_script_workflows_and_the_bundled_file_name_the_same_path(self):
        script = (ROOT / "scripts" / "update-materials.mjs").read_text()
        match = re.search(r"export const DEFAULT_OUT = '([^']+)';", script)
        self.assertTrue(match, "update-materials.mjs has no DEFAULT_OUT")
        self.assertEqual(match.group(1), MATERIALS)
        self.assertTrue((ROOT / MATERIALS).is_file(), "the bundled materials file is missing")
        proposal, automerge = WORKFLOW.read_text(), AUTOMERGE.read_text()
        self.assertIn("npm run materials:update", proposal)
        self.assertRegex(proposal, rf"git add [^\n]*{re.escape(MATERIALS)}")
        self.assertIn(MATERIALS, cut(AUTOMERGE, "ALLOWED-FILES"))
        self.assertNotIn("app/assets", proposal + automerge + script)


if __name__ == "__main__":
    unittest.main()
