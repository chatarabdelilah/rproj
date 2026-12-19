"""Start an isolated rproj task or retry CodeGraph in the current checkout."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import uuid


def index(root):
    if not (root / ".codegraph").is_dir():
        return
    tool = shutil.which("codegraph")
    if not tool:
        raise ValueError("CodeGraph is unavailable. Use focused source reads.")

    def status():
        result = subprocess.run(
            [tool, "status", "--strict", "--json", "."], cwd=root, stdout=subprocess.PIPE
        )
        data = json.loads(result.stdout)
        if data.get("projectPath") != str(root) or data.get("worktreeMismatch"):
            raise ValueError("CodeGraph reported a different checkout.")
        if data.get("rebuildInProgress"):
            raise ValueError("A CodeGraph rebuild is already running.")
        # Strict status exits 1 for both an empty checkout and pending changes.
        if result.returncode == 1 and data.get("initialized") is False:
            return "init"
        if data.get("initialized") is not True:
            raise ValueError("Cannot verify the CodeGraph index.")
        if result.returncode in (0, 1) and any(data["pendingChanges"].values()):
            return "sync"
        result.check_returncode()

    action = status()
    if action:
        args = ["init", "--yes"] if action == "init" else ["sync"]
        subprocess.run([tool, *args, "."], cwd=root, check=True)
        if status():
            raise ValueError("The CodeGraph index is still missing or stale.")


def start(name):
    if not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", name):
        raise ValueError("Use a lowercase kebab-case task name.")
    for tool in ("git", "gh"):
        if not shutil.which(tool):
            raise ValueError(f'Cannot find "{tool}" on PATH.')

    def git(*args):
        return subprocess.check_output(["git", *args]).decode().strip()

    subprocess.run(["git", "worktree", "list"], check=True)
    subprocess.run(["git", "status", "--short", "--branch"], check=True)
    if git("branch", "--show-current") != "main" or not Path(".git").is_dir():
        raise ValueError("Run from the primary checkout root on main.")
    # The open PR list and fetch are independent network requests.
    with subprocess.Popen(["gh", "pr", "list", "--state", "open"]) as prs:
        subprocess.run(["git", "fetch", "origin"], check=True)
        if prs.wait():
            raise subprocess.CalledProcessError(prs.returncode, prs.args)
    base = git("rev-parse", "--verify", "refs/remotes/origin/main")
    branch = f"codex/{name}"
    if git("for-each-ref", "--format=%(refname)", f"refs/heads/{branch}",
           f"refs/remotes/origin/{branch}"):
        raise ValueError(f'Branch "{branch}" already exists. Inspect it before continuing.')

    home = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex"))
    root = (home / "worktrees" / uuid.uuid4().hex / "rproj").resolve()
    if not home.is_absolute() or root.is_relative_to(Path.cwd().resolve()) or root.exists():
        raise ValueError("Expected a fresh external worktree path.")
    subprocess.run(
        ["git", "worktree", "add", "--no-track", "-b", branch, root, "origin/main"],
        check=True,
    )
    print(f'Created "{branch}" in "{root}".', flush=True)
    if git("-C", str(root), "rev-parse", "HEAD") != base:
        raise ValueError("Unexpected base commit. Inspect the worktree before continuing.")
    return root


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("name", nargs="?", help="task name without the codex/ prefix")
    mode.add_argument("--index-only", action="store_true", help="retry in the task root")
    args = parser.parse_args()
    try:
        if any(key in os.environ for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE")):
            raise ValueError("Run outside a Git hook without checkout overrides.")
        root = Path.cwd() if args.index_only else start(args.name)
        index(root)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Setup failed. {error}")
