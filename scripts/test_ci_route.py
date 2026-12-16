"""Exercise CI routing without GitHub or a writable checkout."""

import unittest
from unittest.mock import patch

import ci_route as ci

BASE, HEAD, MERGE = ("a" * 40, "b" * 40, "c" * 40)
EDIT = f":100644 100644 {BASE} {HEAD} M\0".encode()
DOC = EDIT + b"AGENTS.md\0"
PUSH = {"before": BASE, "after": HEAD, "forced": False}
PR = {"pull_request": {"base": {"sha": BASE}, "head": {"sha": HEAD}}}


class RoutingTests(unittest.TestCase):
    def test_exact_document_edits(self):
        self.assertTrue(ci.docs_only(DOC + EDIT + b"docs/plan.md\0"))
        for path in [
            b"README.md", b"CHANGELOG.md", b"docs/releases/release-notes-1.md",
            b"docs/releasing.md", b"docs/prototypes/test.html", b"docs/unknown.md",
            b"Cargo.toml", b"Cargo.lock", b"src/main.rs", b"crates/rproj-core/src/lib.rs",
            b"scripts/verify_release.py", b".github/workflows/ci.yml", b"agents.md",
            b"AGENTS.md\nsrc/main.rs", b"\xff.md",
        ]:
            with self.subTest(path=path):
                self.assertFalse(ci.docs_only(DOC * 301 + EDIT + path + b"\0"))

    def test_uncertain_changes(self):
        for diff in [
            b"", DOC[:-1], DOC + b"extra\0", DOC.replace(b"M", b"D", 1),
            DOC.replace(b"100644", b"120000"), DOC.replace(b"M", b"R100", 1) + b"x\0",
        ]:
            with self.subTest(diff=diff):
                self.assertFalse(ci.docs_only(diff))

    def test_pull_request_and_push(self):
        for event, payload, sha, commit in [
            ("pull_request", PR, MERGE, f"{MERGE} {BASE} {HEAD}"),
            ("push", PUSH, HEAD, f"{HEAD} {BASE}"),
        ]:
            with self.subTest(event=event), patch.object(ci, "git", side_effect=[commit.encode(), DOC]):
                self.assertEqual(ci.route(event, payload, sha), "docs")

    def test_package_exclusions_must_still_hold(self):
        for exclusions in [['docs/'], ['/AGENTS.md', 'docs/', '!docs/plan.md']]:
            with self.subTest(exclusions=exclusions), patch.object(
                ci, "git", side_effect=[f"{HEAD} {BASE}".encode(), DOC]
            ), patch.object(ci.Path, "read_text", return_value=f"[package]\nexclude={exclusions}"):
                self.assertEqual(ci.route("push", PUSH, HEAD), "full")

    def test_require_exact_history(self):
        with patch.object(ci, "git", return_value=f"{HEAD} {MERGE}".encode()):
            self.assertEqual(ci.route("push", PUSH, HEAD), "full")
            self.assertEqual(ci.route("pull_request", PR, MERGE), "full")
        self.assertEqual(ci.route("push", dict(PUSH, forced=True), HEAD), "full")
        self.assertEqual(ci.route("workflow_dispatch", {}, HEAD), "full")


if __name__ == "__main__":
    unittest.main()
