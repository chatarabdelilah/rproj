"""Exercise setup offline with disposable Git worktrees and simulated tool failures."""

from contextlib import chdir
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import start


class IndexTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        (self.root / ".codegraph").mkdir()

    def status(self, code=0, **changes):
        data = dict(projectPath=str(self.root), initialized=True, pendingChanges={})
        data.update(changes)
        return subprocess.CompletedProcess([], code, json.dumps(data))

    @patch("shutil.which", return_value="codegraph")
    @patch("subprocess.run")
    def test_refuse_uncertain_index(self, run, which):
        for result in [
            self.status(1, projectPath="elsewhere", initialized=False),
            self.status(1, worktreeMismatch=True),
            self.status(1, rebuildInProgress=True),
            self.status(1),
        ]:
            with self.subTest(result=result):
                run.side_effect = [result]
                with self.assertRaises((ValueError, subprocess.CalledProcessError)):
                    start.index(self.root)

    @patch("shutil.which", return_value="codegraph")
    @patch("subprocess.run")
    def test_recheck_after_init_and_retry_stale_index(self, run, which):
        stale = self.status(1, pendingChanges={"added": 1})
        run.side_effect = [self.status(1, initialized=False), None, stale]
        with self.assertRaisesRegex(ValueError, "stale"):
            start.index(self.root)
        run.assert_any_call(["codegraph", "init", "--yes", "."], cwd=self.root, check=True)
        run.side_effect = [stale, None, self.status()]
        start.index(self.root)
        run.assert_any_call(["codegraph", "sync", "."], cwd=self.root, check=True)


class StartTests(unittest.TestCase):
    def test_invalid_names(self):
        for name in ["../other", "Other", "--force", "one--two", "two.words", ""]:
            with self.subTest(name=name), self.assertRaises(ValueError):
                start.start(name)

    def test_isolation_and_recovery(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            main = root / "primary"
            main.mkdir()
            with chdir(main), patch.dict(os.environ):
                for key in list(os.environ):
                    if key.startswith("GIT_"):
                        del os.environ[key]
                os.environ.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
                self.exercise_worktree(root)

    def exercise_worktree(self, root):
        popen = subprocess.Popen

        def offline(args, **kwargs):
            if args[0] == "gh":
                args = ["git", "--version"]
            return popen(args, **kwargs)

        def git(*args):
            return subprocess.check_output(["git", *args]).strip()

        git("init", "-b", "main")
        git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
            "-c", "commit.gpgsign=false", "commit", "--allow-empty", "-m", "Fixture")
        git("remote", "add", "origin", ".")
        Path(".env").touch()
        with patch.dict(os.environ, CODEX_HOME=str(root / "test home")), \
                patch("shutil.which", side_effect=lambda tool: tool), \
                patch("subprocess.Popen", side_effect=offline):
            task = start.start("example")
            self.assertEqual(git("-C", task, "rev-parse", "HEAD"), git("rev-parse", "origin/main"))
            self.assertFalse((task / ".env").exists())
            draft = task / "draft"
            draft.touch()
            with self.assertRaisesRegex(ValueError, "already exists"):
                start.start("example")
            refused = subprocess.run(
                ["git", "worktree", "remove", task], stderr=subprocess.PIPE
            )
            self.assertNotEqual(refused.returncode, 0)
            self.assertTrue(draft.exists())
            self.assertTrue(Path(".env").exists())
            self.assertEqual(git("branch", "--show-current"), b"main")
            draft.unlink()
            git("worktree", "remove", task)
            self.assertFalse(task.exists())


if __name__ == "__main__":
    unittest.main()
