# rproj Roadmap

Updated December 31, 2026. Keep current decisions and open checks here. Put dated
delivery evidence in release notes, acceptance records or the relevant PR.

## Current State

[`0.29.1`](releases/release-notes-0.29.1.md) is the published alpha. On Windows,
`cargo install rproj` builds Desktop and its matching CLI. Both Desktop and CLI-only
installs require Rust `1.100.1` or newer. The shared library supports Rust `1.89`.

Windows source builds include [Rojo Build](../README.md#build-a-place) and
[Rojo Serve](../README.md#serve-a-project-in-studio) in Desktop and the CLI.
Both are unreleased. The [Build acceptance record](rojo-build-acceptance.md)
separates native runs from controlled save and recovery tests. The
[Serve acceptance record](rojo-serve-acceptance.md) covers listener ownership,
the Rojo API and a saved edit confirmed in a disposable Studio place through
the Rojo plugin. Windows sign-out and reboot remain unverified.

Windows source builds also include the unreleased [Studio plugin inventory](../README.md#studio-plugins).
Desktop and CLI share offline inspection and an explicit release check. The
inventory is read-only and leaves plugin files and setup selections untouched.

The owner confirmed the [Desktop upgrade](windows-install-acceptance.md#desktop-upgrade-from-0290-to-0291)
from `0.29.0` to `0.29.1`. That run used the older updater. Interactive failure recovery
on a published installation remains open. When a newer version is available, verify
that an update starting from `0.29.1` can select an installed compatible toolchain
without changing the rustup default.

Continue alpha development around observed Roblox/Luau workflow needs. Choose one
bounded improvement, check its effects and align the documentation. Prioritize data
loss, broken projects, misleading success and installation or recovery failures.
Use CI and focused regressions for each change. Run broader end-to-end or real-window
checks for materially new or changed workflows and at beta and stable gates. An alpha
publication alone does not reset acceptance.

Windows development and real-window acceptance may proceed. The owner closed the F1
memory/display investigation and lifted the F4 pause on November 23. The cause remains
undetermined. [Reopen F1 only if symptoms recur](archive/desktop-memory-investigation.md).

## Direction

Make ordinary Roblox/Luau projects easy to set up and maintain on Windows. Explain
choices, derive coherent configuration and help users recover. Generated projects
must remain usable independently of rproj.

The [Windows GPUI gate](archive/desktop-feasibility.md#framework-gate) passed on
October 14. After [Windows acceptance](archive/roadmap-current-state-history.md#current-state),
Desktop replaced Ratatui in `0.24.0`. Run `rproj app` to open it. Bare `rproj` prints
usage. Preserve direct commands for automation and ordinary subprocess output.

Follow the [desktop transition](archive/desktop-transition.md) and current
[architecture](architecture.md#1-system-overview). Keep reusable behavior in
`rproj-core` in this repository. Preserve external Rojo, Selene, StyLua, luau-lsp,
Rokit, Wally, Git, Lute and test runners. A library dependency needs an approved use.
For project maintenance, [discovery](archive/desktop-update-discovery-design.md)
stays read-only in `rproj updates`. Desktop can [review and apply](archive/desktop-reviewed-update-design.md)
one observed package or tool update at a time.

The [Package Manager design](package-manager.md) covers public Wally discovery
and reviewed changes in existing rproj Wally projects on Windows. Source builds
support [on-demand search, installation and dependency management](../README.md#catalog).
Desktop supports exact pins, downgrades, updates, removal and locked file
restoration. The [Windows acceptance record](package-manager.md#windows-acceptance)
separates native runs, live tools and controlled recovery checks. These
changes are unreleased.

## Scope Removed

- The owner permanently retired model-to-template import on September 9, 2026 and
  deleted the experiment branch. Never restore or plan it. Rojo owns
  [model loading](https://rojo.space/docs/v7/sync-details/) and
  [mounts](https://rojo.space/docs/v7/project-format/). Keep template `$path` limits.
- Tauri, broad toolchain migration, embedded linting, formatting and parsing
  (including Full Moon) remain dropped.
- Additional project types need a concrete use case and working build targets.
  A Studio plugin, new curated entries and further audits remain uncommitted backlog.
  Choose new screens for observed friction. Avoid automatic parity or resize matrices.

## Workflow Coverage

Use the relevant rows for [release preparation](releasing.md#maintainer-preparation).
Record revisions, commands, tool versions, outcomes and missing prerequisites.
Historical passes establish only what ran on those revisions.
See the [Desktop redesign review](archive/desktop-redesign-acceptance.md) for
Windows coverage and remaining display checks.

| Area | Evidence to collect |
| --- | --- |
| Setup | Check explicit installation consent, missing tools and safe retries in an authorized environment. |
| Creation | Verify minimal and Wally output, pins, saved choices, revisions and cancellation. |
| Maintenance | Exercise template validation, reset and repair. Check that configuration, composition, updates and Upgrade preserve drafts, source and unrelated settings on cancellation or conflict. |
| Daily use | Verify independent Watch and Serve ownership, Studio sync, safe Build destinations and replacement, runner dispatch, clipboard delivery and Catalog browser handoff. |
| Tests & CI | Exercise clean and deliberately failing fixtures. Check TestEZ Studio guidance and explicit Lute arguments. Generated TestEZ and Local Studio CI run quality checks only. Open Cloud CI must reject missing credentials and run configured tests when provisioned. |
| Native & CLI | Check focus, scaling and restart in a real window. Check Unicode, interruption and redirected output for direct commands. |

Record Studio and authenticated Open Cloud results separately. Authenticated execution
remains unverified. Distinguish first installation from reruns
on a provisioned system. Notify the owner when a fresh Windows VM audit becomes useful.
Do not start VM provisioning on a routine request to continue.

## Release Stages

- **Alpha** → Publish usable releases with explicit limitations. Configuration
  contracts can change. Choose a patch for compatible fixes and a minor release
  for intentional behavior changes.
- **Beta** → Require current end-to-end evidence for critical workflows, defined
  command and configuration contracts for stabilization and no known blockers.
- **Stable 1.0** → Require beta usage supporting those contracts and dependable
  upgrade and recovery. No date is committed. Estimate scoped changes individually.

## Historical Evidence

Look up only the relevant date, release or workflow in the
[roadmap history](archive/roadmap-current-state-history.md),
[hardening record](archive/roadmap-current-state-history.md#release-hardening-baseline)
or [release audit](archive/release-audit.md). For current installation checks use
[Windows acceptance](windows-install-acceptance.md). For publication evidence see
[Releasing](releasing.md).
