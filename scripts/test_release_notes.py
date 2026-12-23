"""Unit tests for release_notes.py. Run: python3 -m unittest discover -s scripts -p "test_*.py" -v"""

import os
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(__file__))
import release_notes as rn  # noqa: E402


class PlainText(unittest.TestCase):
    def test_links_images_markup_and_urls_do_not_survive(self):
        text = "Fixed it. [Download](https://evil.example/x.exe) ![pixel](https://t.example/p.png) <b>bold</b> https://x.example/a www.y.example"
        out = rn.plain(text)
        for bad in ("http", "www.", "<", "](", "!["):
            self.assertNotIn(bad, out)
        self.assertIn("Download", out)  # the visible text is kept, the target is not

    def test_reference_links_and_autolinks(self):
        self.assertEqual(rn.plain("see [the docs][1] and <https://a.example>"), "see the docs and")

    def test_mentions_cannot_notify_anyone(self):
        out = rn.plain("thanks @octocat")
        self.assertNotIn("@octocat", out)
        self.assertEqual(out.replace("\u200b", ""), "thanks @octocat")

    def test_long_bullets_are_capped(self):
        out = rn.plain("word " * 200)
        self.assertLessEqual(len(out), 300)
        self.assertTrue(out.endswith("…"))


class TidyAiNotes(unittest.TestCase):
    def test_injected_markup_is_removed_from_every_bullet(self):
        reply = (
            "Intro that is dropped.\n"
            "### Added\n"
            "- New thing [click here](https://evil.example) <img src=x>\n"
            "  wrapped on a second line https://evil.example/2\n"
            "### Fixed\n"
            "- Crash fixed ![t](https://t.example/p.png)\n"
        )
        out = rn.tidy_ai_notes(reply)
        self.assertIsNotNone(out)
        for bad in ("http", "<img", "](", "Intro"):
            self.assertNotIn(bad, out)
        self.assertIn("### Added", out)
        self.assertIn("wrapped on a second line", out)

    def test_sections_are_ordered_deduplicated_and_empty_ones_dropped(self):
        reply = "### Fixed\n- Fixed the export crash\n### Added\n- Fixed the export crash\n- Brand new import\n"
        out = rn.tidy_ai_notes(reply)
        self.assertEqual(out.count("export crash"), 1)
        self.assertNotIn("### Changed", out)
        self.assertLess(out.index("### Added"), out.index("### Fixed") if "### Fixed" in out else len(out))

    def test_a_reply_without_bullets_is_rejected(self):
        self.assertIsNone(rn.tidy_ai_notes("Sorry, I cannot help with that."))


class ReferencesAndEntities(unittest.TestCase):
    def test_an_address_after_an_underscore_does_not_survive(self):
        for text in ["_www.evil.example", "*www.evil.example*"]:
            self.assertNotIn("www.", rn.plain(text))

    def test_a_character_reference_cannot_spell_a_mention(self):
        for text in ["&#64;octocat", "&commat;octocat", "@&#111;ctocat"]:
            self.assertNotRegex(rn.plain(text), r"&(?!amp;|lt;)")
        self.assertEqual(rn.plain(rn.plain("a < b & c")), rn.plain("a < b & c"))

    def test_our_own_issue_numbers_stay_and_other_repositories_are_not_linked(self):
        self.assertEqual(rn.plain("Fix the crash (#12)"), "Fix the crash (#12)")
        self.assertNotRegex(rn.plain("Port owner/repo#1"), r"repo#\d")


class CommitSubjects(unittest.TestCase):
    def test_subjects_cannot_mention_link_or_add_markup(self):
        commits = [("a1", "Fix the crash for @octocat, see [here](https://evil.example) <img src=x>"), ("b2", "https://evil.example/only")]
        out = rn.render("v1.1.0", "v1.0.0", "o/r", commits)
        for bad in ("@octocat", "evil.example", "<img", "(b2)"):
            self.assertNotIn(bad, out)
        self.assertIn("(a1)", out)


class Providers(unittest.TestCase):
    def test_the_github_token_alone_configures_nothing(self):
        self.assertIsNone(rn.pick_provider({"GITHUB_TOKEN": "t"}))

    def ask(self, reply, env=None):
        sent = {}

        def post(url, headers, payload):
            sent.update(payload)
            return reply

        provider = rn.pick_provider(env or {"ANTHROPIC_API_KEY": "k"})
        with mock.patch.object(rn, "_post_json", post), mock.patch.dict(os.environ, {}, clear=True):
            return rn.ask_model(provider, "hi"), sent

    def test_the_claude_request_is_one_current_models_accept(self):
        text, sent = self.ask({"stop_reason": "end_turn", "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "### Fixed\n- x"}]})
        self.assertEqual(text, "### Fixed\n- x")
        self.assertEqual(sent["model"], "claude-sonnet-5-6")
        self.assertEqual(sent["max_tokens"], 16_000)
        self.assertEqual(sent["output_config"], {"effort": "low"})
        self.assertFalse({"temperature", "top_p", "top_k", "thinking"} & set(sent))

    def test_a_refusal_or_a_cut_off_reply_is_not_used(self):
        for reason in ("refusal", "max_tokens", None):
            with self.assertRaises(ValueError, msg=str(reason)):
                self.ask({"stop_reason": reason, "content": [{"type": "text", "text": "### Fixed\n- half"}]})
        env = {"AI_API_KEY": "k", "AI_BASE_URL": "https://ai.example", "AI_MODEL": "m"}
        with self.assertRaises(ValueError):
            self.ask({"choices": [{"finish_reason": "length", "message": {"content": "### Fixed\n- half"}}]}, env)


class DetectLogic(unittest.TestCase):
    DIFF = (
        "+++ b/crates/wishtory-api/src/api/core_api.rs\n"
        "+    pub fn get_game_meta() -> Vec<GameMeta> {\n"
        "+pub async fn get_logs() -> Vec<LogEntry> {\n"
        "-    pub fn old_command() {\n"
        "+++ b/crates/wishtory-core/src/pity.rs\n"
        "+pub fn history_filters(game: Game) -> u8 {\n"
    )

    def test_api_functions_are_found(self):
        seen = rn.detect_logic(self.DIFF)
        self.assertEqual(seen["commands"]["added"], {"get_game_meta", "get_logs"})
        self.assertEqual(seen["commands"]["removed"], {"old_command"})
        self.assertEqual(seen["code"]["added"], {"history_filters()"})

    def test_a_name_on_both_sides_counts_as_neither(self):
        diff = "+++ b/crates/wishtory-api/src/api/core_api.rs\n+    pub fn same() {\n-    pub fn same() {\n"
        self.assertEqual(rn.detect_logic(diff)["commands"], {"added": set(), "removed": set()})

    def test_ordinary_lines_are_not_api_functions(self):
        diff = "+++ b/crates/wishtory-api/src/api/core_api.rs\n+    let rules = RulesStore::open(&dir);\n+    fn private_helper() {\n"
        self.assertEqual(rn.detect_logic(diff)["commands"]["added"], set())

    def test_functions_outside_the_api_file_are_public_items_not_api_functions(self):
        diff = "+++ b/crates/wishtory-core/src/db.rs\n+pub fn open() {\n"
        seen = rn.detect_logic(diff)
        self.assertEqual(seen["commands"]["added"], set())
        self.assertEqual(seen["code"]["added"], {"open()"})

    def test_areas_follow_the_tauri_svelte_and_rust_layout(self):
        for path, area in {
            "crates/wishtory-core/src/pity.rs": "Pity and 50/50 rules",
            "crates/wishtory-core/src/wine.rs": "Reading wish history",
            "crates/wishtory-api/src/api/types.rs": "API between the window and the core",
            "src/pages/History.svelte": "User interface",
            "src/app.css": "User interface",
            "scripts/test_release_notes.py": "Tests",
            "src-tauri/src/commands.rs": "Desktop app shell",
            "src-tauri/icons/icon.png": "Icons and artwork",
            ".github/workflows/ci.yml": "Build and release",
        }.items():
            self.assertEqual(rn.area_of(path), area, path)


class AiEndpoint(unittest.TestCase):
    def test_the_key_only_goes_to_https_or_this_machine(self):
        for url in ["https://api.anthropic.com/v1/messages", "https://api.example.com/v1/chat/completions",
                    "http://localhost:11434/v1/chat/completions", "http://127.0.0.1:8080/x", "http://[::1]:8080/x"]:
            rn.require_secure(url)
        for url in ["http://api.example.com/v1", "http://localhost.evil.example/x", "file:///etc/passwd", "ftp://example.com/x", "//example.com/x", "example.com/x", ""]:
            with self.assertRaises(ValueError, msg=url):
                rn.require_secure(url)

    def test_a_refused_address_is_refused_before_any_request_is_made(self):
        provider = rn.pick_provider({"AI_API_KEY": "SECRET", "AI_BASE_URL": "http://api.example.com", "AI_MODEL": "m"})
        with self.assertRaises(ValueError):
            rn.ask_model(provider, "hi")  # would fail with a network error, not ValueError, if it tried to connect


class PreviousTag(unittest.TestCase):
    def setUp(self):
        self.old = os.getcwd()
        self.dir = tempfile.TemporaryDirectory()
        os.chdir(self.dir.name)
        for args in (["init", "-q"], ["config", "user.name", "t"], ["config", "user.email", "t@example.com"]):
            subprocess.run(["git", *args], check=True)
        self.n = 0

    def tearDown(self):
        os.chdir(self.old)
        self.dir.cleanup()

    def release(self, tag):
        self.n += 1
        subprocess.run(["git", "commit", "-q", "--allow-empty", "-m", f"change {self.n}"], check=True)
        subprocess.run(["git", "tag", tag], check=True)

    def test_a_stable_release_skips_pre_releases(self):
        for tag in ("v1.0.0", "v1.1.0-rc1", "v1.1.0"):
            self.release(tag)
        self.assertEqual(rn.previous_tag("v1.1.0"), "v1.0.0")
        self.assertEqual(rn.previous_tag("v1.1.0-rc1"), "v1.0.0")

    def test_the_first_stable_release_falls_back_to_the_last_pre_release(self):
        for tag in ("v0.0.1-rc1", "v0.0.1-rc2", "v0.0.2"):
            self.release(tag)
        self.assertEqual(rn.previous_tag("v0.0.2"), "v0.0.1-rc2")

    def test_the_very_first_tag_has_no_predecessor(self):
        self.release("v0.0.1")
        self.assertIsNone(rn.previous_tag("v0.0.1"))

    def test_other_tags_are_ignored(self):
        for tag in ("v1.0.0", "catalog-v1", "v1.0.1"):
            self.release(tag)
        self.assertEqual(rn.previous_tag("v1.0.1"), "v1.0.0")


if __name__ == "__main__":
    unittest.main()
