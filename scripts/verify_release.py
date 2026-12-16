"""Verify the owner-published Cargo pair before finalizing a GitHub alpha release."""

import argparse
import hashlib
import io
import json
import os
import re
import subprocess
import tarfile
import tomllib
import urllib.error
import urllib.request

CRATES = {"rproj-core": "crates/rproj-core", "rproj": ""}
REPO = "chatarabdelilah/rproj"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def git(*args):
    return subprocess.check_output(["git", *args]).decode("utf-8")


def fetch(url, **kwargs):
    request = urllib.request.Request(url, **kwargs)
    request.add_header("User-Agent", f"rproj-release (https://github.com/{REPO})")
    with urllib.request.urlopen(request, timeout=30) as response:
        return response.read()


def github(path, payload=None, *, optional=False):
    headers = {"Authorization": "Bearer " + os.environ["GH_TOKEN"]}
    data = None
    if payload is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(payload).encode()
    try:
        return json.loads(fetch(f"https://api.github.com/repos/{REPO}/{path}",
                                headers=headers, data=data))
    except urllib.error.HTTPError as error:
        if optional and error.code == 404 and data is None:
            return None
        raise


def check_manifest(manifest, name, version):
    package = manifest["package"]
    require((package["name"], package["version"]) == (name, version),
            f"{name}: wrong manifest identity")
    if name == "rproj":
        require(manifest["dependencies"]["rproj-core"]["version"] == "=" + version,
                "rproj must pin the matching core")


def verify_crate(name, version, commit):
    index = fetch(f"https://index.crates.io/rp/ro/{name}")
    entries = [json.loads(line) for line in index.splitlines()]
    current = next((row for row in reversed(entries) if not row["yanked"]), None)
    require(current and current["name"] == name and current["vers"] == version,
            f"{name} {version} is not the latest non-yanked publication")
    root = f"{name}-{version}"
    data = fetch(f"https://static.crates.io/crates/{name}/{root}.crate")
    checksum = hashlib.sha256(data).hexdigest()
    require(checksum == current["cksum"], f"{name}: registry checksum mismatch")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        def read(path):
            member = archive.getmember(f"{root}/{path}")
            require(member.isfile(), f"{name}: invalid {path}")
            return archive.extractfile(member).read()

        check_manifest(tomllib.loads(read("Cargo.toml").decode()), name, version)
        info = json.loads(read(".cargo_vcs_info.json"))
        require(info["git"]["sha1"] == commit and not info["git"].get("dirty", False)
                and info["path_in_vcs"] == CRATES[name], f"{name}: wrong Git identity")
    print(f"Verified {root} at {commit}, SHA-256 {checksum}")


def verify_candidate(version, commit):
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?", version),
            "Expected an unprefixed Cargo version")
    require(re.fullmatch(r"[0-9a-f]{40}", commit), "Expected a full lowercase commit SHA")
    require(commit in git("rev-list", "--first-parent", "HEAD").splitlines(),
            "Commit is outside main history")
    runs = github(f"actions/workflows/ci.yml/runs?branch=main&event=push&head_sha={commit}")
    require(runs["workflow_runs"] and runs["workflow_runs"][0]["conclusion"] == "success"
            and runs["workflow_runs"][0]["head_sha"] == commit, "Missing successful main CI")
    # Documentation runs can be green without building either tarball.
    run_id = runs["workflow_runs"][0]["id"]
    jobs = github(f"actions/runs/{run_id}/jobs?filter=latest&per_page=100")
    require(any(job["name"] == "package" and job["conclusion"] == "success"
                and job["head_sha"] == commit for job in jobs["jobs"]),
            "Missing successful package job on the release commit")

    def source(path):
        return git("show", f"{commit}:{path}")

    for name, directory in CRATES.items():
        path = f"{directory}/Cargo.toml" if directory else "Cargo.toml"
        check_manifest(tomllib.loads(source(path)), name, version)
    locked = tomllib.loads(source("Cargo.lock"))["package"]
    for name in CRATES:
        require([p["version"] for p in locked if p["name"] == name] == [version],
                f"{name}: lockfile mismatch")
    notes = source(f"docs/releases/release-notes-{version}.md").strip()
    require(notes and f"## {version}" in source("CHANGELOG.md").splitlines(),
            "Missing release notes or changelog entry")
    for name in CRATES:
        verify_crate(name, version, commit)
    return notes


def check_tag(ref, commit, version):
    target = ref["object"]
    require(target["type"] == "tag", "Expected an annotated tag")
    tag = github("git/tags/" + target["sha"])
    require(tag["tag"] == version, "Annotated tag name mismatch")
    require(tag["object"]["type"] == "commit" and tag["object"]["sha"] == commit,
            "Tag points elsewhere. Never move a shipped tag.")


def existing_release(version, expected_tag):
    # The by-tag endpoint omits drafts. Recheck with write access before tagging.
    page = 1
    match = None
    while True:
        releases = github(f"releases?per_page=100&page={page}")
        for item in releases:
            if item["tag_name"] in (version, f"v{version}"):
                require(not item["draft"] and item["tag_name"] == expected_tag and not match,
                        "Conflicting draft, legacy or duplicate release")
                match = item
        if len(releases) < 100:
            return match
        page += 1


def complete(version, commit, notes, finalize):
    legacy = github(f"git/ref/tags/v{version}", optional=True)
    ref = github(f"git/ref/tags/{version}", optional=True)
    if legacy:
        require(not ref, "Duplicate legacy and unprefixed tags")
        require(not finalize, "Historical v-prefixed tag exists. Refusing a duplicate.")
        ref = legacy

    tag_name = f"v{version}" if legacy else version
    tag_path = f"git/ref/tags/{tag_name}"
    release_path = f"releases/tags/{tag_name}"
    release = existing_release(version, tag_name)
    require(not legacy or release, "Missing historical prerelease")
    require(ref or not release, "Release exists without its tag")
    title = f"rproj {tag_name}"
    if ref:
        check_tag(ref, commit, tag_name)
    elif finalize:
        tag = github("git/tags", {"tag": version, "message": title,
                                  "object": commit, "type": "commit"})
        github("git/refs", {"ref": f"refs/tags/{version}", "sha": tag["sha"]})
        check_tag(github(tag_path), commit, version)

    if not release and finalize:
        github("releases", {"tag_name": version, "target_commitish": commit,
                            "name": title, "body": notes, "prerelease": True})
        release = github(release_path)
        check_tag(github(tag_path), commit, version)
    if release:
        require(release["tag_name"] == tag_name and release["prerelease"]
                and not release["draft"] and not release["assets"]
                and release["name"] == title
                and release["body"].replace("\r\n", "\n").strip() == notes,
                "Existing GitHub release differs. Investigate before retrying.")
        print(f"Verified GitHub prerelease {tag_name} at {commit}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--finalize", action="store_true")
    args = parser.parse_args()
    version = os.environ["RELEASE_VERSION"]
    commit = os.environ["RELEASE_COMMIT"]
    if args.finalize:
        require(os.environ.get("GITHUB_REF") == "refs/heads/main"
                and os.environ.get("GITHUB_REPOSITORY") == REPO
                and os.environ.get("GITHUB_EVENT_NAME") == "workflow_dispatch",
                "Finalization requires a manual workflow dispatch on main")
    complete(version, commit, verify_candidate(version, commit), args.finalize)


if __name__ == "__main__":
    main()
