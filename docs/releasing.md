# Releasing rproj

The [0.27.0 candidate](releases/release-notes-0.27.0.md) uses the community
installer and a portable ZIP. The owner skipped the real-window Windows A-to-B
test for this alpha. Record it as unverified. Use the primary key alone with
`./scripts/package-desktop.ps1 -CommunityKeyName alpha1`. Its public key
fingerprint (SHA-256 of the uncompressed 65-byte point) is
`50bfa89c5321d98fe194333ff8384224780007613bc4db563ab3078361e36f83`.
Check it against the one key in the packaged `build.json`. Do not regenerate
the key for subsequent releases.

The published baseline is **0.26.0, public alpha**. Both crates.io archives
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
2. Update the version and current-state documentation on a release branch when preparing an actual package release.
3. Run `cargo fmt --all --check`, `cargo test --locked`, and `cargo clippy --locked --all-targets -- -D warnings`.
   Run `cargo audit` from the workspace root to check the release candidate's
   `Cargo.lock` against the RustSec advisory database. Resolve reported
   vulnerabilities before requesting publication and record remaining warnings
   with the candidate's residual risks.
4. Run applicable ignored/live tests serially on a deliberately provisioned environment. Record commands, tool versions, outcomes, and missing prerequisites. Skipped tests are not passes; follow [the roadmap's workflow coverage](plan.md).
5. Run `cargo package --locked -p rproj-core -p rproj` and inspect both packaged file lists. Cargo verifies the interdependent archives using its local registry overlay; no publication is needed for this check.
6. Push a pull request, inspect review findings, and verify Windows stable, Rust 1.89, and package CI. Address findings or document why they do not apply.
7. Merge into `main`, push, and verify main CI. Remove merged local and remote branches only after checking their work is preserved. Do not delete unmerged experiments as if they were merged.
8. Request publication only with a ready candidate, clean checkout, and recorded residual risks. The repository owner performs Cargo publication, not the agent.

During development, repeated multi-crate packaging at the same version can reuse
Cargo's cached local-registry source from an earlier archive. Use a fresh
`--target-dir target/package-check-<unique-name>` when rechecking changed archives;
CI uses its run identity. This does not require publishing or changing versions.

## Community Windows updates

The community channel uses a project key at no certificate cost. Windows can
show an unknown publisher warning. The first installer is a trust decision.
Download it from the official release and check its SHA-256 against a value
obtained independently. A checksum on the same release detects corruption
but cannot authenticate a compromised release. Existing portable and unpinned
installs require a one-time manual installation. Cargo remains CLI-only.

1. On a protected Windows signing account with PowerShell 7.2 or newer, run
   `./scripts/new-windows-update-key.ps1 -Name alpha1` once. Record the printed
   public key. The private P-256 key stays in the user's Windows CNG store.
   Code running as that user can sign releases. Keep untrusted builds off
   that account. Use a second protected account or machine to create a
   recovery key and transfer only its public value.
2. From a clean, reviewed release commit with Inno Setup 6 installed, use
   the single-key command at the top of this file for 0.27.0. For a later
   release adding a recovery key, run
   `./scripts/package-desktop.ps1 -CommunityKeyName alpha1 -AdditionalUpdateKey <recovery-public-key>`.
   Check the public keys in the bundle's `build.json` against the recorded
   values. Never mix Authenticode pins with this build. For planned rotation,
   ship both keys before switching signers. Losing all authorized keys requires
   a new manual install. A compromised key can authorize malicious updates.
3. Unless a release-specific exception is recorded above, complete [Windows acceptance](windows-install-acceptance.md)
   using disposable signing keys and an isolated test release feed. After
   verifying both Cargo archives and the matching tag, attach
   `rproj-<version>-windows-x86_64-community-setup.exe`, its `.sha256` and
   `.manifest.json` sidecars from `target/desktop-dist` to the alpha prerelease.
   Retain the portable ZIP. Label the community download as unsigned by Windows.

Desktop verifies the manifest's fixed-width ECDSA P-256/SHA-256 signature
over UTF-8 `rproj-community-alpha-v1\n<exact installer filename>\n<lowercase SHA-256>\n`
with LF line endings. The filename comes from the selected newer release.
The installer digest and product/version are checked before restart and again
under a read lock before execution. Release metadata can hide updates or
advertise a broken download. It cannot provide new trusted keys.

## Proportionate verification

Run the **Windows release candidate** workflow on `main` with the full SHA of
a commit that includes the workflow to prepare an unsigned installer for
testing. The workflow verifies the portable artifact from a successful push CI
run for that commit and uses the
installer source from the same commit. Download the portable ZIP, unsigned
installer, and their checksums from the workflow run. These artifacts expire
after 14 days. Treat artifacts in the public repository as shareable downloads.
The workflow has read-only repository permissions and does not publish a release.

Build the signed Windows installer from a clean release checkout by running
`./scripts/package-desktop.ps1 -SignedInstaller -SigningCertificateThumbprint
<certificate-thumbprint>` on Windows. Install Inno Setup 6 and the Windows SDK
SignTool on the signing host. Supply the comma-separated SHA-256 hashes of the
authorized publisher certificates in `RPROJ_WINDOWS_PUBLISHER_PINS` before
building. Include both certificates in a release that precedes a signing
certificate rotation. Keep the private signing key outside the repository.

After verifying Cargo publication and the matching tag, attach the signed
`rproj-<version>-windows-x86_64-setup.exe` and its `.sha256` to the matching
GitHub prerelease. Attach release assets to a test prerelease for the
[Windows A-to-B acceptance](windows-install-acceptance.md) before making the
installer the public Windows download. The portable package remains available
for development and VM testing.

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
`coderabbit:review` to a ready PR description when a remote review is wanted.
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

Do not run these commands on the transition branch at the published 0.22.0
baseline. Prepare the next coordinated version first. Desktop ZIP distribution
is separate from Cargo CLI installation; the owner still performs publication.

Do not create the version tag before crates.io accepts the package. A failed publication must leave no public tag claiming that the version shipped.

## Tag and GitHub release

After the matching version is visible on crates.io:

Download the published crate archive and inspect `.cargo_vcs_info.json`. Verify its
Git SHA against the clean, reviewed release commit and manifest version. Create
the annotated tag at that exact commit, not whichever commit happens to be HEAD.
If publication and repository identity disagree, stop and investigate; never move
a shipped tag. Use the selected candidate's dedicated release-notes file as the GitHub release body.

```powershell
$version = '<published version>'
$publishedCommit = '<verified Git SHA from the published archive>'
$notes = '<dedicated release-notes path>'
git tag -a "v$version" $publishedCommit -m "rproj v$version"
git push origin "v$version"
gh release create "v$version" --verify-tag --notes-file $notes --prerelease --title "rproj v$version"
```

For a portable-only Windows release, use the portable artifact from successful
push CI for the verified release commit. Check the ZIP's SHA-256 and the
embedded `build.json` source commit, version, and clean status. Stage the same
ZIP bytes as `rproj-<version>-windows-x86_64.zip` and write a SHA-256 sidecar
with the staged filename. Upload both files to the prerelease created above.
Keep the unsigned installer candidate for testing.

Verify that the GitHub release points to the same commit as the tag, remains marked as a prerelease throughout the alpha phase, and that crates.io reports the selected version as current.
