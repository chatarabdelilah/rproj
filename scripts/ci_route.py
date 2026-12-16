"""Opt into documentation CI only for a complete, known Git comparison."""

import json
import os
from pathlib import Path
import re
import subprocess
import tomllib


# Review package exclusions and build/release consumers before adding a path.
DOCUMENTS = {
    b"AGENTS.md",
    b"docs/architecture.md",
    b"docs/contributing.md",
    b"docs/plan.md",
    b"docs/windows-install-acceptance.md",
}


def git(*args):
    return subprocess.check_output(["git", *args])


def docs_only(diff):
    # --raw -z with renames disabled gives metadata/path pairs. Accept edits to
    # existing regular files only, including neither side of a rename.
    fields = diff.split(b"\0")
    if not diff or fields.pop() or len(fields) % 2:
        return False
    return all(
        re.fullmatch(rb":100644 100644 [0-9a-f]{40} [0-9a-f]{40} M", meta)
        and path in DOCUMENTS
        for meta, path in zip(fields[::2], fields[1::2])
    )


def route(event, payload, sha):
    if event == "pull_request":
        pr = payload["pull_request"]
        parents = [pr["base"]["sha"], pr["head"]["sha"]]
    elif event == "push" and payload["after"] == sha and not payload["forced"]:
        parents = [payload["before"]]
    else:
        return "full"

    # Compare the tested merge tree to its exact base, or a single push to
    # its predecessor. Shallow history and multi-commit pushes fall back.
    if git("log", "-1", "--format=%H %P").decode().split() != [sha, *parents]:
        return "full"
    diff = git("diff", "--raw", "--no-abbrev", "--no-renames", "-z", parents[0], sha, "--")
    if not docs_only(diff):
        return "full"

    package = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["package"]
    exclude = package["exclude"]
    if ("include" in package or not {"/AGENTS.md", "docs/"}.issubset(exclude)
            or any(pattern.startswith("!") for pattern in exclude)):
        return "full"
    return "docs"


if __name__ == "__main__":
    try:
        data = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_bytes())
        result = route(os.environ["GITHUB_EVENT_NAME"], data, os.environ["GITHUB_SHA"])
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError):
        print("Could not establish documentation scope. Running full CI.")
        result = "full"
    print(f"CI route = {result}")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        print(f"route={result}", file=output)
