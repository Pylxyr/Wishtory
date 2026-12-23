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
import base64
import json
import os
import re
import shutil
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "catalog-proposal.yml"
AUTOMERGE = ROOT / ".github" / "workflows" / "catalog-automerge.yml"
RELEASE = ROOT / ".github" / "workflows" / "catalog-release.yml"
ICONS = "src/data/icons.json"
BOT_ISSUE = ROOT / "scripts" / "bot-issue.sh"
BOT = "github-actions[bot]"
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


# Answers like the GitHub CLI: from the environment, through the --jq filter. `gh issue list` ignores who wrote
# an issue, as the real search does unless told otherwise; `gh api .../issues` returns every author, so that
# the workflow's own check of the author is what gets tested. Anything that writes is logged.
GH_STUB = """#!/usr/bin/env python3
import json, os, subprocess, sys

args = sys.argv[1:]
option = lambda name, default="": args[args.index(name) + 1] if name in args else default
if args[:2] == ["pr", "list"]:
    data = json.loads(os.environ.get("FAKE_PRS", "[]"))
    state = option("--state", "open")
    if state == "closed":
        data = json.loads(os.environ.get("FAKE_CLOSED_PRS", "[]"))
    elif state != "all":
        data = [p for p in data if p.get("state", "OPEN") == state.upper()]
    data = data[: int(option("--limit", "30"))]
elif args[:2] == ["pr", "view"]:
    # By branch name, gh only finds a pull request from this repository.
    own = [p for p in json.loads(os.environ.get("FAKE_PRS", "[]")) if not p.get("isCrossRepository")]
    if not own:
        sys.exit(1)
    data = own[0]
elif args[:1] == ["api"]:
    if os.environ.get("FAKE_API_ERROR"):
        print('{"message":"Server Error"}')
        sys.exit(int(os.environ["FAKE_API_ERROR"]))
    path = next(a for a in args[1:] if a.startswith("repos/"))
    if "/contents/" in path:
        print(open(os.environ["FAKE_CONTENTS"]).read(), end="")
        sys.exit(0)
    state = "closed" if "state=closed" in path else "open"
    data = [i for i in json.loads(os.environ.get("FAKE_ISSUES", "[]")) if i.get("state", "open") == state]
elif args[:2] == ["issue", "list"]:
    data = json.loads(os.environ.get("FAKE_ISSUES", "[]"))
    data = [i for i in data if i.get("state", "open") == option("--state", "open")]
else:
    with open(os.environ["GH_LOG"], "a") as log:
        log.write(json.dumps(args) + "\\n")
    sys.exit(0)
if "--jq" not in args:
    print(json.dumps(data))
    sys.exit(0)
run = subprocess.run(["jq", "-r", option("--jq")], input=json.dumps(data), capture_output=True, text=True)
sys.stdout.write(run.stdout)
sys.stderr.write(run.stderr)
sys.exit(run.returncode)
"""


def fake_gh(folder):
    folder.mkdir(exist_ok=True)
    (folder / "gh").write_text(GH_STUB, newline="\n")
    (folder / "gh").chmod(0o755)


def issue(title="t", body="", state="closed", author=BOT):
    return {"number": 7, "title": title, "body": body, "state": state, "user": {"login": author}}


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
        fake_gh(root / "bin")
        write(self.work, "scripts/bot-issue.sh", BOT_ISSUE.read_text() if BOT_ISSUE.exists() else "")
        shutil.copy(self.work / "scripts" / "bot-issue.sh", self.runner / "bot-issue.sh")
        self.path = f"{root / 'bin'}:{os.environ['PATH']}"

    def tearDown(self):
        self.tmp.cleanup()

    def fingerprint(self) -> str:
        out = subprocess.run(["node", "scripts/candidate-fingerprint.mjs", str(self.runner / "main"), "."], cwd=self.work, capture_output=True, text=True, check=True)
        return out.stdout.strip()

    def body(self, fingerprint=None) -> str:
        return f"{BODY}\n<!-- proposal:{fingerprint or self.fingerprint()} -->"

    def skipped(self, state="OPEN", body=None, keep="false", closed=(), issues=(), prs=None) -> bool:
        write(self.runner, "pr-body.md", self.body() + "\n")
        fingerprint = self.fingerprint()
        if prs is None:
            prs = [{"state": state, "body": self.body() if body is None else body, "isCrossRepository": False}] if state else []
        script = f'set -eo pipefail\nKEEP_BRANCH={keep}\nfingerprint={fingerprint}\nready_title=t\nmkdir -p "$RUNNER_TEMP/branch"\n{block()}\necho CONTINUED\n'
        env = {
            **os.environ, "PATH": self.path, "RUNNER_TEMP": str(self.runner), "GITHUB_STEP_SUMMARY": str(self.runner / "summary"),
            "GITHUB_REPOSITORY": "o/r", "GH_LOG": str(self.runner / "gh.log"),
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
        closed = [{"state": "CLOSED", "body": self.body(), "isCrossRepository": False}]
        self.assertTrue(self.skipped(state="CLOSED", closed=closed))
        git(self.work, "commit", "--allow-empty", "-m", "unrelated change on main")
        git(self.work, "push", "origin", "HEAD:main")
        git(self.work, "fetch", "origin")
        self.assertTrue(self.skipped(state="", closed=closed))

    def test_a_closed_ready_for_review_issue_counts_too(self):
        self.assertTrue(self.skipped(state="", issues=[issue(body=self.body())]))

    def test_a_closed_proposal_comes_back_when_its_content_changes(self):
        closed = [{"state": "CLOSED", "body": self.body(), "isCrossRepository": False}]
        write(self.work, FILES[0], catalog("new", "another"))
        self.assertFalse(self.skipped(state="CLOSED", closed=closed))

    def test_a_stranger_cannot_answer_for_a_person(self):
        fork = {"state": "CLOSED", "body": self.body(), "isCrossRepository": True}
        self.assertFalse(self.skipped(state="", closed=[fork]), "a closed pull request from a fork")
        self.assertFalse(self.skipped(state="", issues=[issue(body=self.body(), author="stranger")]), "an issue by someone else")
        self.assertFalse(self.skipped(state="", issues=[issue(title="t and more", body=self.body())]), "another title")

    def test_a_fork_does_not_stand_in_for_the_review_pull_request(self):
        fork = {"state": "OPEN", "body": "from a fork", "isCrossRepository": True}
        write(self.runner, "pr-body.md", self.body() + "\n")
        env_prs = [fork, {"state": "OPEN", "body": self.body(), "isCrossRepository": False}]
        self.assertTrue(self.skipped(prs=env_prs))

    def test_a_merged_pull_request_is_not_an_answer(self):
        self.assertFalse(self.skipped(state="MERGED", closed=[{"state": "MERGED", "body": self.body(), "isCrossRepository": False}]))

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

    def is_open(self, state: str, fork=False) -> bool:
        with tempfile.TemporaryDirectory() as tmp:
            fake_gh(Path(tmp))
            script = f'set -eo pipefail\n{cut(WORKFLOW, "OPEN-PR")}\nif open_pr; then echo EDIT; else echo CREATE; fi\n'
            prs = [{"state": state, "isCrossRepository": fork}] if state else []
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "FAKE_PRS": json.dumps(prs)}
            out = subprocess.run(["bash", "-c", script], env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stderr)
            return out.stdout.strip() == "EDIT"

    def test_a_pull_request_from_a_fork_is_not_ours(self):
        self.assertFalse(self.is_open("OPEN", fork=True))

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


class AutomergePr(unittest.TestCase):
    """The automerge takes the review pull request of this repository, never one a fork offers."""

    def found(self, prs) -> str:
        with tempfile.TemporaryDirectory() as tmp:
            fake_gh(Path(tmp))
            script = f'set -euo pipefail\n{cut(AUTOMERGE, "FIND-PR")}\necho "$pr"\n'
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "FAKE_PRS": json.dumps(prs)}
            out = subprocess.run(["bash", "-c", script], env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stderr)
            return out.stdout.strip()

    def test_a_fork_is_passed_over(self):
        fork = {"number": 9, "headRefOid": "bad", "isCrossRepository": True}
        own = {"number": 4, "headRefOid": "abc", "isCrossRepository": False}
        self.assertEqual(self.found([fork, own]), "4 abc")
        self.assertEqual(self.found([fork]), "")
        self.assertEqual(self.found([]), "")


class BotIssue(unittest.TestCase):
    """scripts/bot-issue.sh only ever touches an issue the workflows opened themselves."""

    def run_script(self, *args, issues=()):
        with tempfile.TemporaryDirectory() as tmp:
            fake_gh(Path(tmp))
            log = Path(tmp, "log")
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "GITHUB_REPOSITORY": "o/r", "GH_LOG": str(log), "FAKE_ISSUES": json.dumps(list(issues))}
            out = subprocess.run(["bash", str(BOT_ISSUE), *args], env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stderr)
            calls = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
            return out.stdout.strip(), calls

    def test_only_the_bots_issue_with_exactly_this_title_is_found(self):
        others = [issue("Title", state="open", author="stranger"), issue("Title!", state="open"), issue("Title", state="closed")]
        self.assertEqual(self.run_script("number", "Title", issues=others)[0], "")
        self.assertEqual(self.run_script("number", "Title", issues=[*others, issue("Title", state="open")])[0], "7")

    def test_a_report_updates_the_open_issue_or_opens_one(self):
        self.assertEqual(self.run_script("report", "Title", "body.md", issues=[issue("Title", state="open")])[1],
                         [["issue", "edit", "7", "--body-file", "body.md"]])
        self.assertEqual(self.run_script("report", "Title", "body.md", issues=[issue("Title", state="open", author="stranger")])[1],
                         [["issue", "create", "--title", "Title", "--body-file", "body.md"]])

    def test_resolving_closes_only_the_bots_issue(self):
        self.assertEqual(self.run_script("resolve", "Title", "done", issues=[issue("Title", state="open", author="stranger")])[1], [])
        self.assertEqual(self.run_script("resolve", "Title", "done", issues=[issue("Title", state="open")])[1],
                         [["issue", "close", "7", "--comment", "done"]])

    def test_a_failed_lookup_stops_instead_of_opening_a_second_issue(self):
        # An error exit, and an error body handed over as if it were the answer.
        for status in ["1", "0"]:
            for args in [("number", "Title"), ("report", "Title", "body.md"), ("resolve", "Title", "done")]:
                with self.subTest(status=status, args=args), tempfile.TemporaryDirectory() as tmp:
                    fake_gh(Path(tmp))
                    log = Path(tmp, "log")
                    env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "GITHUB_REPOSITORY": "o/r", "GH_LOG": str(log), "FAKE_API_ERROR": status}
                    out = subprocess.run(["bash", str(BOT_ISSUE), *args], env=env, capture_output=True, text=True)
                    self.assertNotEqual(out.returncode, 0, out.stdout)
                    self.assertFalse(log.exists(), "nothing is written")

    def test_a_failed_checkout_still_reports(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake_gh(Path(tmp))
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "GITHUB_REPOSITORY": "o/r", "RUNNER_TEMP": tmp, "FAKE_CONTENTS": str(BOT_ISSUE)}
            out = subprocess.run(["bash", "-c", f"set -eo pipefail\n{cut(WORKFLOW, 'FETCH-HELPER')}"], env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stderr)
            self.assertEqual(Path(tmp, "bot-issue.sh").read_text(), BOT_ISSUE.read_text())

    def test_the_workflows_look_issues_up_no_other_way(self):
        for path in (ROOT / ".github" / "workflows").glob("*.yml"):
            text = path.read_text()
            self.assertNotIn("gh issue list", text, path.name)
            for call in re.findall(r"gh pr (?:list|view catalog-refresh)[^\n]*(?:\\\n[^\n]*)?", text):
                self.assertIn("isCrossRepository", call, f"{path.name}: {call}")


class ConflictReport(unittest.TestCase):
    """A conflict asks for the branch to be deleted, which closes the pull request: that close is not an answer."""

    def test_the_proposal_line_leaves_the_pull_request(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake_gh(Path(tmp))
            log = Path(tmp, "log")
            script = f'set -eo pipefail\ngit() {{ [ "$1 $2" != "merge --no-edit" ]; }}\n{cut(WORKFLOW, "CONFLICT-REPORT")}\n'
            prs = [{"state": "OPEN", "body": "text\n<!-- proposal:abc -->", "isCrossRepository": False}]
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "RUNNER_TEMP": tmp, "GH_LOG": str(log), "FAKE_PRS": json.dumps(prs)}
            out = subprocess.run(["bash", "-c", script], env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 1, out.stderr)
            self.assertEqual([json.loads(line) for line in log.read_text().splitlines()], [["pr", "edit", "catalog-refresh", "--body", "text"]])
            self.assertIn("delete the branch", Path(tmp, "failure.md").read_text())


class SignStep(unittest.TestCase):
    """The versioning and signing step of catalog-release.yml, run with a throw-away key."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        shutil.copytree(ROOT / "scripts", self.root / "scripts", ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(ROOT / "catalog", self.root / "catalog", ignore=shutil.ignore_patterns("*.pem", "*.envelope.json"))
        make = (
            "const{generateKeyPairSync}=require('node:crypto');const k=generateKeyPairSync('ed25519');"
            "console.log(JSON.stringify([k.privateKey.export({format:'pem',type:'pkcs8'}),"
            "k.publicKey.export({format:'der',type:'spki'}).subarray(-32).toString('base64')]))"
        )
        self.key, public = json.loads(subprocess.run(["node", "-e", make], check=True, capture_output=True, text=True).stdout)
        (self.root / "catalog" / "catalog-public-key.txt").write_text(public + "\n")
        (self.root / "published").mkdir()
        (self.root / "published" / "assets.txt").write_text("")

    def publish(self, name, doc):
        payload = base64.b64encode(json.dumps(doc).encode()).decode()
        (self.root / "published" / f"{name}.envelope.json").write_text(json.dumps({"payload": payload, "signature": "x"}))

    def publish_all_but(self, *missing):
        versions = {"catalog": 8, "banners": 16, "rules": 3}
        for name, version in versions.items():
            if name not in missing:
                doc = json.loads((self.root / "catalog" / f"{name}.json").read_text())
                self.publish(name, {**doc, f"{name}_version": version})
        if "manifest" not in missing:
            self.publish("manifest", {"manifest_version": 10, "components": versions, "changes": []})

    def sign(self, **env):
        script = f"set -euo pipefail\n{cut(RELEASE, 'SIGN')}"
        env = {**os.environ, "CATALOG_SIGNING_KEY": self.key, "FORCE": "false", "ALLOW_MISSING": "false", "MANIFEST_MIN": "", "FEED_MIN": "",
               "GITHUB_OUTPUT": str(self.root / "output"), "GITHUB_STEP_SUMMARY": str(self.root / "summary"), **env}
        return subprocess.run(["bash", "-c", script], cwd=self.root, env=env, capture_output=True, text=True)

    def signed(self, name):
        return json.loads(base64.b64decode(json.loads((self.root / "out" / f"{name}.envelope.json").read_text())["payload"]))

    def test_a_missing_feed_is_published_above_the_manifests_number(self):
        self.publish_all_but("banners")
        run = self.sign(ALLOW_MISSING="true")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.signed("banners")["banners_version"], 17)

    def test_a_missing_manifest_needs_its_number(self):
        self.publish_all_but("manifest")
        run = self.sign(ALLOW_MISSING="true")
        self.assertNotEqual(run.returncode, 0)
        self.assertIn("manifest_min", run.stderr)
        run = self.sign(ALLOW_MISSING="true", MANIFEST_MIN="11")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(self.signed("manifest")["manifest_version"], 11)

    def test_a_first_publish_needs_nothing(self):
        run = self.sign()
        self.assertEqual(run.returncode, 0, run.stderr)


class PublishTrigger(unittest.TestCase):
    def test_every_change_the_main_check_compares_starts_a_run(self):
        self.assertIn('paths: ["catalog/**"]', RELEASE.read_text())


class OnlyCurrentMain(unittest.TestCase):
    """An old publish run, started again, must not sign old data as the newest."""

    def check(self, then) -> subprocess.CompletedProcess:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            origin, work = root / "origin.git", root / "work"
            git(root, "init", "--bare", "-b", "main", str(origin))
            git(root, "clone", str(origin), str(work))
            git(work, "checkout", "-b", "main")
            write(work, "catalog/catalog.json", "1\n")
            git(work, "add", "-A")
            git(work, "commit", "-m", "base")
            git(work, "push", "origin", "main")
            old = git(work, "rev-parse", "HEAD")
            write(work, then, "2\n")
            git(work, "add", "-A")
            git(work, "commit", "-m", "later")
            git(work, "push", "origin", "main")
            git(work, "checkout", "--detach", old)
            script = f'set -eo pipefail\n{cut(RELEASE, "CHECK-MAIN")}\necho SIGNING\n'
            return subprocess.run(["bash", "-c", script], cwd=work, capture_output=True, text=True)

    def test_an_old_catalog_is_refused(self):
        run = self.check("catalog/catalog.json")
        self.assertNotEqual(run.returncode, 0)
        self.assertNotIn("SIGNING", run.stdout)
        self.assertIn("no longer what main holds", run.stdout)

    def test_other_changes_on_main_do_not_matter(self):
        run = self.check("README.md")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("SIGNING", run.stdout)

    def test_it_runs_before_the_key_is_used(self):
        text = RELEASE.read_text()
        self.assertLess(text.index("# CHECK-MAIN"), text.index("secrets.CATALOG_SIGNING_KEY"))


class PublishFailureIssue(unittest.TestCase):
    """A publish that fails leaves one issue, and the next one that works closes it."""

    def report(self, test, publish, open_issue=False):
        with tempfile.TemporaryDirectory() as tmp:
            fake_gh(Path(tmp))
            log = Path(tmp, "log")
            script = f"set -euo pipefail\n{cut(RELEASE, 'REPORT')}"
            issues = [issue("Publishing the game catalog failed", state="open")] if open_issue else []
            env = {**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "GITHUB_REPOSITORY": "o/r", "GH_LOG": str(log), "RUNNER_TEMP": tmp,
                   "FAKE_ISSUES": json.dumps(issues), "TEST_RESULT": test, "PUBLISH_RESULT": publish, "RUN_URL": "https://run"}
            out = subprocess.run(["bash", "-c", script], cwd=ROOT, env=env, capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stderr)
            return [json.loads(line)[:2] for line in log.read_text().splitlines()] if log.exists() else []

    def test_a_failure_opens_or_updates_the_issue(self):
        for results in [("success", "failure"), ("failure", "skipped"), ("success", "cancelled")]:
            with self.subTest(results=results):
                self.assertEqual(self.report(*results), [["issue", "create"]])
                self.assertEqual(self.report(*results, open_issue=True), [["issue", "edit"]])

    def test_a_success_closes_it(self):
        self.assertEqual(self.report("success", "success", open_issue=True), [["issue", "close"]])
        self.assertEqual(self.report("success", "success"), [])

    def test_the_job_that_writes_issues_has_no_key(self):
        text = RELEASE.read_text()
        job = text[text.index("\n  report:"):]
        self.assertNotIn("CATALOG_SIGNING_KEY", job)
        self.assertNotIn("environment:", job)
        self.assertNotIn("contents: write", job)
        self.assertEqual(text.count("issues: write"), 1)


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

    def icons_verdict(self, before, after) -> str:
        write(self.work, ICONS, json.dumps(before) + "\n")
        git(self.work, "commit", "-am", "picture names", "--allow-empty")
        git(self.work, "push", "origin", "main")
        return self.verdict("catalog/catalog.json", "catalog/manifest.json", ICONS, contents={ICONS: json.dumps(after) + "\n"})

    def test_new_picture_names_are_accepted(self):
        before = {"genshin_icons": {"1": "a"}}
        after = {"genshin_icons": {"1": "a", "2": "b"}, "zenless_icons": {"3": "c"}}
        self.assertEqual(self.icons_verdict(before, after), "accepted")

    def test_a_large_picture_table_is_still_compared(self):
        before = {"genshin_icons": {str(n): "x" * 40 for n in range(4000)}}
        self.assertEqual(self.icons_verdict(before, {"genshin_icons": {**before["genshin_icons"], "new": "y"}}), "accepted")

    def test_a_changed_or_removed_picture_name_is_held(self):
        before = {"genshin_icons": {"1": "a", "2": "b"}, "element_by_name": {"X": "Pyro"}}
        for after in [
            {"genshin_icons": {"1": "a", "2": "other"}, "element_by_name": {"X": "Pyro"}},
            {"genshin_icons": {"1": "a"}, "element_by_name": {"X": "Pyro"}},
            {"genshin_icons": {"1": "a", "2": "b"}},
            {"genshin_icons": [], "element_by_name": {"X": "Pyro"}},
        ]:
            with self.subTest(after=after):
                self.assertTrue(self.icons_verdict(before, after).startswith("HELD:"))

    def verdict(self, *changed: str, contents=None) -> str:
        """Runs the workflow's check on a review branch that changes `changed`; returns 'accepted' or the hold message."""
        git(self.work, "checkout", "-B", "catalog-refresh", "main")
        for name in changed:
            write(self.work, name, (contents or {}).get(name, f'{{"changed": "{name}"}}\n'))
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
