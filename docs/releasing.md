# Releasing rproj

The published baseline is **[`0.29.1`](releases/release-notes-0.29.1.md), public alpha**.
Both crates.io archives record clean commit
`30a85792de75c77a8c799fa8e9e59eb8f87bc761` from PR #272.
Main CI run `49722509121` and read-only verification run `49724169339` passed.
GitHub Actions run `49724234841` verified both archives again, created the
annotated `0.29.1` tag at that commit and published the notes-only prerelease.
The owner confirmed the [Desktop upgrade from `0.29.0`](windows-install-acceptance.md).
Use Rust `1.100.1` for packaging and publication.

| Published crate | SHA-256 verified against the crates.io index |
| --- | --- |
| [`rproj-core`](https://crates.io/crates/rproj-core/0.29.1) | `32c35f72666f1be60217698f7ec320f89cc9648231b7ffa62c2ad7c3998fbb4d` |
| [`rproj`](https://crates.io/crates/rproj/0.29.1) | `05ab4fd3626ef8111f9f87ce878e4e3364569db1fdb8d86c7fc3cb95a5d620b5` |

The previous published baseline was **[`0.29.0`](releases/release-notes-0.29.0.md), public alpha**.
Both crates.io archives record clean commit
`6630853097edf517f64b8e66001fb96b9d1b8ba9` from
[PR #267](https://github.com/chatarabdelilah/rproj/pull/267).
[Main CI](https://github.com/chatarabdelilah/rproj/actions/runs/49675759025)
and [read-only verification](https://github.com/chatarabdelilah/rproj/actions/runs/49677585089)
passed. [GitHub Actions](https://github.com/chatarabdelilah/rproj/actions/runs/49677682128)
rechecked both archives and created the annotated `0.29.0` tag at that commit
and the [notes-only prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/0.29.0).
This release raised the CLI-only Rust minimum to match Desktop.

| Published crate | SHA-256 verified against the crates.io index |
| --- | --- |
| rproj-core | `c3a79d54f2b54267c4e00cc98c7166fcc0356794c6f91e92a7b2b17c518f2948` |
| rproj | `d2ce9d87f7a9698611f63be0fe50b3bc78defe3c034ffd81faa4800b66299548` |

The previous published baseline was **0.28.0, public alpha**. Both crates.io archives
record clean commit `8928821f3574e69d97721d05955060d38b682939` from
[PR #264](https://github.com/chatarabdelilah/rproj/pull/264).
[Main CI](https://github.com/chatarabdelilah/rproj/actions/runs/49580901460)
and [read-only verification](https://github.com/chatarabdelilah/rproj/actions/runs/49663257797)
passed. [GitHub Actions](https://github.com/chatarabdelilah/rproj/actions/runs/49663404468)
verified both archives again and created the annotated `0.28.0` tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/0.28.0).
The tag points to the same commit and the prerelease contains only the
[release notes](releases/release-notes-0.28.0.md).

| Published crate | SHA-256 verified against the crates.io index |
| --- | --- |
| rproj-core | `5b4b1c7c03f7b18d2d3c36b54b39152e3b30cf284c3a8b7ee5e36ad69bacc3be` |
| rproj | `6c6db8511aee13fc925acb08cff3d06b23cf2109a6e38c4128c32107723d3044` |

The previous published baseline was **0.27.0, public alpha**. Both crates.io archives
matched their registry checksums and the locally verified archives from clean
commit `39144d07990c4ed1b7bc1adbabf8c7cbcc48d3b5`. The annotated tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.27.0)
match that commit. Cargo is the only distribution channel for this release.
An isolated Windows install from crates.io with Rust 1.99 built both executables.
Desktop's self-check confirmed its matching CLI. At release time, live upgrades between
published versions were unverified. See the [release notes](releases/release-notes-0.27.0.md)
and [release CI](https://github.com/chatarabdelilah/rproj/actions/runs/49502210330).

The previous published baseline was **0.26.0, public alpha**. Both crates.io archives
matched their registry checksums and recorded clean commit
`038bf5daf81ac9048560e005454946985d34e4ed`. The annotated tag and the portable
Windows x64 ZIP on the [GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.26.0)
match that commit. The downloaded ZIP matched its published SHA-256 checksum.
See the [release notes](releases/release-notes-0.26.0.md) and
[release CI](https://github.com/chatarabdelilah/rproj/actions/runs/46457387514).

The previous published baseline was **0.25.0, public alpha**. Both crates.io archives
matched their registry checksums and recorded clean commit
`b29e14d1ea0c434aad56a81f0289e5d732585e77`. The annotated tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.25.0)
match that commit. See the [release notes](releases/release-notes-0.25.0.md)
and [release CI](https://github.com/chatarabdelilah/rproj/actions/runs/46231062535).

The previous published baseline was **0.24.1, public alpha**. Both crates.io archives
matched their registry checksums and recorded clean commit
`a9cedf3a46d9863a777bde54097aa3868f931e3d`. The annotated tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.24.1)
match that commit. See the [release notes](releases/release-notes-0.24.1.md)
and [release CI](https://github.com/chatarabdelilah/rproj/actions/runs/46173590522).

The previous published baseline was **0.24.0, public alpha**. Both crates.io archives
matched their registry checksums and recorded clean commit
`4fc281041165a41ca625abdb31cbe8450c4277f3`. The annotated tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.24.0)
point to that commit. See the [release notes](releases/release-notes-0.24.0.md)
and [release CI](https://github.com/chatarabdelilah/rproj/actions/runs/46139082674).

The previous published baseline was **0.23.2, public alpha**. Both crates.io archives
matched their registry checksums and recorded clean commit
`1a757558b9d8c21bb6c0c0d9414c36960bf12eae`. The annotated tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.23.2)
point to that commit. See the [release notes](releases/release-notes-0.23.2.md).

The previous published baseline was **0.23.1, public alpha**. Both crates.io archives
matched their registry checksums and recorded clean commit
`64a35162ddcac702629e82ef3226ab8f4f9fec80`. The annotated tag and
[GitHub prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.23.1)
point to that commit. See the [release notes](releases/release-notes-0.23.1.md).

The previous published baseline was **0.23.0, public alpha**, at
`40b903dd446edeb52b4e565800135812beabdf45`. Both crates.io archives matched
the registry checksums and recorded that clean Git commit. The annotated tag
and [GitHub alpha prerelease](https://github.com/chatarabdelilah/rproj/releases/tag/v0.23.0)
point to the same release. Public distribution covers the Cargo CLI and core library.
The desktop workspace version tracks the CLI for matching worker builds.
At that release, the portable desktop ZIP was a CI artifact and native host
acceptance was paused. The owner lifted the pause on November 23, 2026. See the [release notes](releases/release-notes-0.23.0.md).

The previous published baseline was **0.22.0, public alpha**, at
`9dfc1a4cc7f13ac94839b84d601adc72bf00c927`. Owner publication, the official
archive checksum and clean Git identity, annotated tag and
[GitHub alpha release](https://github.com/chatarabdelilah/rproj/releases/tag/v0.22.0)
are verified. The tagged Cargo manifest and root lockfile identify 0.22.0. See
[published notes](releases/release-notes-0.22.0.md), [audit evidence](archive/release-audit.md),
and [release PR #104](https://github.com/chatarabdelilah/rproj/pull/104).

The release includes the semantic Selene preservation fix and Ratatui Upgrade
file-diff review with default-No Apply-all confirmation from
[PR #102](https://github.com/chatarabdelilah/rproj/pull/102) and
[PR #103](https://github.com/chatarabdelilah/rproj/pull/103). A minor version
reflects the intentional interactive behavior change. The release preparation
changed only root version metadata and documentation; source, tests,
dependencies and CI matched reviewed main `7a5d3cd`. Both required local
reviews and all four final-head/merged-main CI jobs passed before publication.
The release branches were verified and removed. Existing shipped tags remain
unchanged.

Every public version must use the same version number in `Cargo.toml`, `Cargo.lock`, the Git tag, the crates.io package, and the GitHub release.

The agent owns preparation, CI and review follow-through, merging, post-merge verification, merged-branch cleanup, and tag/GitHub release alignment after publication. The repository owner alone runs `cargo publish --locked`.

## Maintainer preparation

The owner published **0.20.3** on October 7, 2026, after [PR #88](https://github.com/chatarabdelilah/rproj/pull/88)'s first-attempt final-head and merged-main CI passed. Registry checksum `f2403a0d54155e7ec3c37dee9a9f99d9adfee66f0a242cdc2d98f4bfb3ea013c`, archive Git identity, annotated tag and GitHub alpha prerelease match clean release commit `2932862af2cfc7a7670e54da06e133c799a53592`. The merged candidate branch was verified and removed. Fresh-Windows installation/retry and deferred acceptance gaps remain unverified; VM provisioning stays deferred.

The owner published **0.20.2** on October 7, 2026, after [PR #85](https://github.com/chatarabdelilah/rproj/pull/85)'s first-attempt final-head and merged-main CI passed. Registry checksum `260f61d5baa9b5e1ea422b4f85a4356d790bb2fd36c24fbc91a874f09c526745`, archive Git identity, annotated tag and GitHub alpha prerelease match clean release commit `eaa0447d73751f147c2138b106f1ceb263617e10`. The merged candidate branch was verified and removed. Fresh-machine/Open Cloud/platform Studio acceptance remains unverified; VM provisioning remains deferred.

The owner published **0.20.1** on October 6, 2026, after [PR #80](https://github.com/chatarabdelilah/rproj/pull/80)'s reviewed-head and merged-main CI passed. Registry checksum `17085cc851e7d73cbdf3de2671380e86bde3ff664a5ecaebd3aa594b329fd0bf`, archive Git identity, annotated tag and GitHub alpha prerelease match clean release commit `07634cc90dc638abbea113574134d3ddc501df4b`. The merged candidate branch was verified and removed. Fresh-machine installation acceptance remains unverified; VM provisioning remains deferred.

The owner published **0.20.0** on October 6, 2026, after [PR #75](https://github.com/chatarabdelilah/rproj/pull/75)'s reviewed-head and merged-main CI passed. Registry checksum `175f1bb4b3b746960c623bfdaf29600c3069707bd3e70c253ff8deb421b2f190`, archive Git identity, annotated tag and GitHub alpha prerelease match the clean release commit `f3cdea8d1c88a8acb5831c00a3d7f44c2d6654b0`. The merged release branch was verified and removed. Fresh-machine installation acceptance remains unverified.

The owner published **0.19.1** on October 4, 2026, after [PR #53](https://github.com/chatarabdelilah/rproj/pull/53)'s reviewed-head and merged-main CI passed. Registry checksum `be193ef19a8277f78d788bb9494834d91ba3146d7d7a6daf1d32e7f854cdb210`, archive Git identity, annotated tag and GitHub prerelease match the clean release commit `957a0aa67fa679dca4194e6fd3c739594c409dc6`. Fresh-machine installation acceptance remains unverified.

1. Establish scope from verified defects and approved changes. Test-only and documentation-only changes do not require a version bump or Cargo publication.
2. Check semantic version progression, including alpha suffixes. Align both
   Cargo manifests, the exact core dependency, Cargo.lock and current docs.
   Add a minimal `## X.Y.Z` heading and concise user-facing bullets to
   CHANGELOG.md plus dedicated release notes. Never add a 0.0.0 entry.
3. Run `cargo fmt --all --check`, `cargo test --locked`, and `cargo clippy --locked --all-targets -- -D warnings`.
   Run `cargo audit` from the workspace root to check the release candidate's
   `Cargo.lock` against the RustSec advisory database. Resolve reported
   vulnerabilities before requesting publication and record remaining warnings
   with the candidate's residual risks.
4. Run applicable ignored/live tests serially on a deliberately provisioned environment. Record commands, tool versions, outcomes, and missing prerequisites. Skipped tests are not passes; follow [the roadmap's workflow coverage](plan.md).
5. Run `cargo package --locked -p rproj-core -p rproj` and inspect both packaged file lists. Cargo verifies the interdependent archives using its local registry overlay; no publication is needed for this check.
   Before merging, also run
   `cargo publish --dry-run --locked -p rproj-core -p rproj` on the clean
   candidate with the release toolchain. Record both package and dry-run
   results. Only the owner may run publication without `--dry-run`.
6. Open `Prepare release X.Y.Z` with the exact version and concise verification
   evidence. Complete local review, address feedback and verify all applicable CI.
7. Squash merge the reviewed head into `main` and verify main CI. Remove merged local and remote branches only after checking their work is preserved. Do not delete unmerged experiments as if they were merged.
8. Request publication only with a ready candidate, clean checkout, and recorded residual risks. The repository owner performs Cargo publication, not the agent.

During development, repeated multi-crate packaging at the same version can reuse
Cargo's cached local-registry source from an earlier archive. Use a fresh
`--target-dir target/package-check-<unique-name>` when rechecking changed archives;
CI uses its run identity. This does not require publishing or changing versions.

## Cargo distribution

Use Rust 1.100.1 or newer on Windows with MSVC and the Windows SDK. Check that
the packaged `rproj` source contains the Desktop modules, icon resources
and build script. The core archive must include the Cargo update helper.
Run `cargo install --locked --path . --root <empty-test-root>` and verify
both executables under its `bin` directory with `rproj.exe --version` and
`rproj-desktop.exe --self-check`. Test CLI-only builds with
`--no-default-features` on the same minimum Rust version as Desktop. Test
`rproj-core` separately on Rust 1.89. Run Desktop tests with
`cargo test --locked --features desktop-tests --bin rproj-desktop`.
Run `scripts/test-cargo-update.ps1` under Windows PowerShell for the isolated
handoff checks. See [native acceptance](windows-install-acceptance.md).

## Proportionate verification

During implementation, run focused tests for the changed behavior and its callers. Run the ordinary suite, formatting, and clippy before the runtime PR is ready. Capture summaries and failures rather than repeatedly loading successful test output. Wait for CI state changes instead of frequent unchanged polling.

Run external/live checks when the changed paths require them, not for unrelated configuration or documentation edits. Do not rerun the same successful local gate after a documentation-only correction; record the unchanged runtime/dependency identity instead. Reviewed-head and merged-main CI remain mandatory. A release candidate still requires the preparation checklist above, including locked packaging and applicable live evidence. Never count a skipped prerequisite as a pass.

## Local review

Run `cr review --agent --uncommitted` while changing a meaningful runtime, CI, or
release candidate. Before opening its PR, run `cr review --agent --base main` to
review the whole branch. Address valid critical or major findings; record why an
inapplicable finding was not changed. Use `--light` only for a narrow, repeated
follow-up, not for release or compatibility work.

If CodeRabbit reports a rate limit or quota exhaustion, immediately use
`codex review --uncommitted` during iteration or `codex review --base main`
for the final branch. Follow the [review rules](../AGENTS.md#code-review-rules)
and record the fallback and disposition of findings in the PR. Other errors
need diagnosis. A failed review does not satisfy this check.

On Windows, a nested Codex process can fail to launch Git and still exit
with code 0. Read its verdict. If it could not inspect the changes, generate
the complete diff in the parent shell and pipe the review instructions,
applicable path rules, supporting source and diff into `codex review -`.
Use `git diff --no-color main...HEAD` for the clean final branch. For
uncommitted work include staged, unstaged and relevant untracked files.
Check the scope for secrets before sending it. Record the reviewed SHA and
any input limitations. Rerun if the review missed part of the diff.

The repository configuration keeps GitHub PR reviews opt-in: add
`coderabbit:review` to a ready PR description only with explicit owner permission.
It disables incremental reviews, automatic request-change workflow, generated AI
prompts, web search, and chat replies. These limits keep the review signal focused
and do not replace required local checks or CI. Skip automated review for a
documentation-only correction unless the wording changes a technical guarantee.

## Cargo publication

The repository owner publishes from a clean `main` checkout after a coordinated
release candidate is prepared. The workspace's new shared library must be
available before the CLI that depends on it:

```powershell
cargo publish --locked -p rproj-core
# After crates.io confirms the matching core version:
cargo publish --locked -p rproj
```

`--locked` requires Cargo to use the exact dependency versions in `Cargo.lock`; publication fails instead of silently resolving a newer dependency graph than the one tested.

Do not create the version tag before crates.io accepts the package. A failed publication must leave no public tag claiming that the version shipped.

## Tag and GitHub release

Use [Verify release](../.github/workflows/verify-release.yml) on `main` after
the owner publishes both crates. The agent dispatches and monitors this
workflow. Only GitHub Actions creates tags and GitHub prereleases. This
workflow has no Cargo publishing step or registry credentials.

1. Record the full reviewed main SHA and successful push CI run. Use the
   exact Cargo version without a leading `v`, including any prerelease suffix.
   Keep the release notes in `docs/releases/release-notes-<version>.md` at
   that commit. Dispatch the read-only check first.

   ```powershell
   $version = '<published version>'
   $commit = '<40-character reviewed main SHA>'
   gh workflow run verify-release.yml --ref main -f version=$version -f commit=$commit
   ```

2. Check the run and its two SHA-256 values. The workflow requires the
   commit in main's first-parent history, successful main CI, aligned
   manifests and lockfile, a changelog heading and dedicated notes. Both
   packages must be the latest non-yanked publications in the crates.io
   index. Each archive must match its registry checksum, package name,
   version, clean Git SHA and workspace path. The CLI must pin that core.
   Wait for registry propagation if needed. Investigate any disagreement.
3. After verification, dispatch with finalization enabled and monitor the
   resulting run through completion.

   ```powershell
   gh workflow run verify-release.yml --ref main -f version=$version -f commit=$commit -F finalize=true
   ```

4. The write job repeats verification, creates the annotated tag at the
   published commit and checks the notes-only GitHub alpha prerelease.
   Confirm the tag target, notes and prerelease status. No ZIP or installer
   assets are attached. Record both checksums and the release URL.

If interrupted after tagging, rerun with the same inputs. A matching annotated
tag can be reused and a matching prerelease needs no changes. Stop on any
conflict. Never move a shipped tag, duplicate a historical `v` tag, or fall
back to manual release creation. Fix workflow failures before retrying.

Run `python -B scripts/test_verify_release.py` with Python 3.11+ for offline
regression checks. A read-only workflow dispatch can also rehearse the
archive checks against the current published pair without creating objects.
