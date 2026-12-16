"""Offline release checks. No registry, GitHub credentials or Git writes needed."""

import hashlib
import io
import json
import tarfile
import unittest
from unittest.mock import patch

import verify_release as release

VERSION = "1.2.3-alpha.1"
SHA = "a" * 40
RUNS = {"workflow_runs": [{"id": 123, "head_sha": SHA, "conclusion": "success"}]}
PACKAGE = {"name": "package", "head_sha": SHA, "conclusion": "success"}
NOTES = "Test notes"
REF = {"object": {"type": "tag", "sha": "b" * 40}}
TAG = {"tag": VERSION, "object": {"type": "commit", "sha": SHA}}
PRERELEASE = {
    "tag_name": VERSION, "name": f"rproj {VERSION}", "body": NOTES,
    "draft": False, "assets": [], "prerelease": True,
}


def manifest(name):
    return (f'[package]\nname="{name}"\nversion="{VERSION}"\n'
            f'[dependencies.rproj-core]\nversion="={VERSION}"\n')


def archive(name, sha=SHA, dirty=False):
    data = io.BytesIO()
    vcs = {"git": {"sha1": sha, "dirty": dirty}, "path_in_vcs": release.CRATES[name]}
    with tarfile.open(fileobj=data, mode="w:gz") as tar:
        for path, body in [("Cargo.toml", manifest(name)), (".cargo_vcs_info.json", json.dumps(vcs))]:
            member = tarfile.TarInfo(f"{name}-{VERSION}/{path}")
            member.size = len(body)
            tar.addfile(member, io.BytesIO(body.encode()))
    return data.getvalue()


class PublicationTests(unittest.TestCase):
    def check_archive(self, data, **updates):
        row = dict(name="rproj", vers=VERSION, yanked=False, cksum=hashlib.sha256(data).hexdigest())
        row.update(updates)
        with patch.object(release, "fetch", side_effect=[json.dumps(row).encode(), data]):
            release.verify_crate("rproj", VERSION, SHA)

    def test_archive(self):
        self.check_archive(archive("rproj"))

    def test_disagreeing_or_unavailable_publications(self):
        for changes in [{"yanked": True}, {"vers": "1.2.2"}, {"cksum": "wrong"}]:
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                self.check_archive(archive("rproj"), **changes)
        for changes in [{"dirty": True}, {"sha": "c" * 40}]:
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                self.check_archive(archive("rproj", **changes))

    def test_reject_invalid_inputs_before_io(self):
        for version, sha in [("v1.2.3", SHA), ("../notes", SHA), (VERSION, "main")]:
            with self.assertRaises(ValueError):
                release.verify_candidate(version, sha)

    @patch.object(release, "git", return_value=SHA)
    @patch.object(release, "github", return_value={"workflow_runs": []})
    def test_require_main_ci(self, github, git):
        with self.assertRaisesRegex(ValueError, "main CI"):
            release.verify_candidate(VERSION, SHA)

    @patch.object(release, "git", return_value=SHA)
    def test_require_verified_packages(self, git):
        for jobs in [[], [dict(PACKAGE, conclusion="skipped")],
                     [dict(PACKAGE, name="validate")], [dict(PACKAGE, head_sha="b" * 40)]]:
            with self.subTest(jobs=jobs), patch.object(release, "github",
                                                       side_effect=[RUNS, {"jobs": jobs}]):
                with self.assertRaisesRegex(ValueError, "package job"):
                    release.verify_candidate(VERSION, SHA)

    @patch.object(release, "verify_crate", side_effect=[None, ValueError("unpublished")])
    @patch.object(release, "github")
    @patch.object(release, "git")
    def test_second_archive_failure_blocks_writes(self, git, github, verify):
        lock = "".join(f'[[package]]\nname="{n}"\nversion="{VERSION}"\n' for n in release.CRATES)
        git.side_effect = [SHA, manifest("rproj-core"), manifest("rproj"), lock, NOTES, f"## {VERSION}"]
        github.side_effect = [RUNS, {"jobs": [PACKAGE]}]
        with self.assertRaisesRegex(ValueError, "unpublished"):
            release.verify_candidate(VERSION, SHA)
        self.assertEqual([call.args[0] for call in verify.call_args_list], ["rproj-core", "rproj"])
        self.assertEqual(github.call_count, 2)


class FinalizationTests(unittest.TestCase):
    def run_release(self, responses, finalize=True):
        with patch.object(release, "github", side_effect=responses) as api:
            release.complete(VERSION, SHA, NOTES, finalize)
        return [call.args for call in api.call_args_list if len(call.args) > 1]

    def test_read_only_default(self):
        self.assertEqual(self.run_release([None, None, []], False), [])

    def test_preserve_legacy_tag(self):
        with self.assertRaisesRegex(ValueError, "Historical"):
            self.run_release([REF, None])
        tag = dict(TAG, tag="v" + VERSION)
        old = dict(PRERELEASE, tag_name="v" + VERSION, name="rproj v" + VERSION)
        self.assertEqual(self.run_release([REF, None, [old], tag], False), [])
        for responses in [
            [REF, REF],
            [REF, None, []],
            [REF, None, [old, PRERELEASE]],
            [REF, None, [dict(old, prerelease=False)], tag],
            [REF, None, [old], dict(tag, object={"type": "commit", "sha": "wrong"})],
        ]:
            with self.subTest(responses=responses), self.assertRaises(ValueError):
                self.run_release(responses, False)

    def test_block_draft_on_second_page(self):
        older = [{"tag_name": "0.1.0"}] * 100
        with self.assertRaisesRegex(ValueError, "draft"):
            self.run_release([None, None, older, [dict(PRERELEASE, draft=True)]])

    def test_new_release(self):
        writes = self.run_release([None, None, [], {"sha": "tag"}, REF, REF, TAG,
                                   PRERELEASE, PRERELEASE, REF, TAG])
        self.assertEqual([path for path, _ in writes], ["git/tags", "git/refs", "releases"])
        self.assertEqual(writes[0][1]["object"], SHA)
        self.assertEqual(writes[1][1]["ref"], "refs/tags/" + VERSION)
        self.assertTrue(writes[2][1]["prerelease"])

    def test_resume_and_repeat(self):
        writes = self.run_release([None, REF, [], TAG, PRERELEASE, PRERELEASE, REF, TAG])
        self.assertEqual([path for path, _ in writes], ["releases"])
        self.assertEqual(self.run_release([None, REF, [PRERELEASE], TAG]), [])

    def test_refuse_conflicts(self):
        for responses in [
            [None, TAG, []],
            [None, REF, [], {"tag": VERSION, "object": {"type": "commit", "sha": "other"}}],
            [None, None, [PRERELEASE]],
            [None, REF, [dict(PRERELEASE, prerelease=False)], TAG],
            [None, REF, [dict(PRERELEASE, body="different")], TAG],
        ]:
            with self.subTest(responses=responses), self.assertRaises(ValueError):
                self.run_release(responses)


if __name__ == "__main__":
    unittest.main()
