# Roadmap status history

**Status as of November 29, 2026.** This log preserves earlier roadmap entries. See the [current roadmap](../plan.md#current-state) for the published version, development priorities, and Windows acceptance policy.

## Current State

**0.25.0 is the published CLI and core alpha.** Default TestEZ runs give Studio guidance.
Generated TestEZ CI runs the quality gate. On Windows, TestEZ Companion
passed all three starter specs in Studio, and the desktop passed a
separate explicit Lute-native case. [Release notes](../releases/release-notes-0.25.0.md).

**0.24.1 shipped as a CLI and core alpha.** The patch collects the Rokit tool setup and
desktop Activity fixes. Windows acceptance covered reviewed updates, scoped
Custom Test and plain-text Activity output, Watch restart and stop, Copy Source
through the clipboard, and Catalog browser handoff.
[Release notes](../releases/release-notes-0.24.1.md).

**November 28 — 0.24.0 shipped as a CLI and core alpha.** The Windows
desktop workbench replaces Ratatui, and direct CLI commands remain available.
[Release notes](../releases/release-notes-0.24.0.md).

**Ratatui retirement.** The owner tested the Windows x64 portable build from
`606c1a0`. Configure Tools preserved review edits and saved settings. New Project
created a named setup, and Saved Setups passed edit, save, and reuse. Project
Template refused malformed JSON, recovered on reload, and persisted a reviewed
change. Composition retained its draft when the owner declined reload, then
applied Selene and saved the composition record. This complements the earlier
Windows first-run Machine Setup and project-creation acceptance.

Bare `rproj` prints usage. `rproj app` opens the desktop workbench. Direct
Machine Setup and Upgrade use line-oriented prompts and the checked executors.
`rproj configure project` opens the desktop template editor.

**November 28 — 0.23.2 was published for CLI and core.** New Project
checks prerequisites before claiming the destination, and Wally composition
restores empty mounts before generating the Rojo sourcemap. The release also
includes the RustSec dependency updates. [Release notes](../releases/release-notes-0.23.2.md).

**November 23 — resume Windows desktop acceptance.** The owner closed the
[memory/display investigation](desktop-memory-investigation.md) and asked to
reopen it only if the symptoms recur. This supersedes the pause in earlier
entries. Real-window workflows still need ordinary acceptance checks.

**November 23 — 0.23.1 is the published CLI and core alpha.** Windows x64
Machine Setup now installs a verified prebuilt Rokit and gives a recovery
command when the Visual C++ runtime is missing. The first-install guest
completed setup after the owner installed that runtime. A fixture covers
the diagnostic. [Release notes](../releases/release-notes-0.23.1.md) and
[publication record](../releasing.md).

**Desktop delivery.** Native custom Test merged in
[PR #161](https://github.com/chatarabdelilah/rproj/pull/161). On-demand update
discovery and reviewed Apply for one project package or tool merged through
[PR #169](https://github.com/chatarabdelilah/rproj/pull/169). The desktop ZIP
is a CI artifact.

**First-run readiness.** All six Ratatui Home destinations are reachable on
desktop. New Project already points users with missing setup to a Machine
Setup button, retains their draft across navigation and offers Recheck.
A headless check follows a named draft through simulated setup success,
then uses Overview → Resume project creation to continue to Dependencies.
A separate Home summary is optional for this workflow. The
[parity audit](desktop-integration-audit.md#first-run-readiness-follow-up)
records the successful November 23 Windows first-run check. Machine Setup
created the missing projects folder, and the resumed draft retained its name
and reached Dependencies. On the subsequent Guided Wally run, Review listed
the missing tools before creating a folder. After setup, the owner created
the project at the same destination and opened it in Overview.

**November 19: native custom test controls.** Shared invocation/context and worker
delivery is verified through #160. Native exact-value rows, captured invocation
review and default/custom Test close protection pass headless tests. The
[implementation ledger](desktop-test-arguments-native.md) tracks PR 2 review,
packaging and CI separately from paused real-window acceptance. Default Test,
Checks and Watch ownership retain their existing execution boundaries.

**November 18: custom test arguments implementation approved.** The owner approved
two reviewed PRs: shared invocation/context and private worker, then native Soft
controls. Both default and custom Test will receive cancellation-and-close
protection; Checks remains unchanged. The [implementation record](desktop-test-arguments-native.md)
tracks validation and delivery. Native previews remain paused.

**November 18: custom test arguments design.** Audit F3's optional argument
gap is selected for a separate [Soft proposal](desktop-test-arguments-design.md).
Exact rows and invocation preview retain a captured session draft; default Test
stays unchanged. Steady Watch remains compatible with testing. [Acceptance](desktop-test-arguments-acceptance.md)
separates deterministic sample checks from unverified rendering. Native
implementation follows owner design approval; previews remain paused.

**November 18: native Project Tool Setup controls.** Shared checked execution
and private worker delivery are verified through #156 and #157. The Soft
Tool → Review → Results flow passes headless checks for captured ownership,
Watch protection, retained Activity and wait-for-completion closing. The
[implementation record](desktop-project-tool-setup-native.md) tracks native
review/packaging/CI delivery separately from paused real-window acceptance.

**November 17: native Project Tool Setup approved.** Implementation proceeds
through shared checked execution, private worker, then Soft controls. The
[implementation record](desktop-project-tool-setup-native.md) separates current
evidence from pending delivery. Existing pins/files stay intact; required tool
failures must fail the single-tool command. Native previews remain paused.

**November 16: Project Tool Setup design.** The separate Soft
[proposal](desktop-project-tool-setup-design.md) reviews one captured project's
tool setup at a time, with preserved pins/files, explicit partial results and
wait-for-completion closing. [Acceptance](desktop-project-tool-setup-acceptance.md)
records sample checks separately from unverified rendering. Owner design review
precedes native planning. The CLI helper's warning-only failed-add handling must
be addressed before native execution; no runtime behavior changes in this pass.
Native previews remain paused; published version stays 0.22.0.

**November 10: desktop parity and integration audit.** The
[evidence matrix](desktop-integration-audit.md) reconciles all 18 inventory rows
against `c5c4f87` and adds three headless cross-workflow checks. All six Home
destinations are available; a separate Home status summary is not implemented.
Project-specific `setup <tool>` remains a native feature gap, distinct from
global Machine Setup and four-target Configure Tools. Extra test arguments
remain CLI-only; native Test matches Ratatui's default invocation. No new runtime
defect was reproduced by this audit. Its recommended next proposal was a design
for project tool setup, now recorded above, not an implementation authorization. Native memory
stability and real-window acceptance remain unresolved/paused; version 0.22.0
is unchanged. Older entries below describe dated milestones, not open tasks.

**November 9: native Copy Source.** Shared bounded collection and accurate CLI
reporting merged through #151 at `ca0a783`. The retained Soft review now has
headless evidence; [PR #152](https://github.com/chatarabdelilah/rproj/pull/152)
tracks delivery verification. The
[implementation record](desktop-copy-source-native.md) tracks both reviewed PRs.
Native previews stay paused; published version remains 0.22.0.

**November 8: Copy Source review design.** The separate Soft
[Copy Source proposal](desktop-copy-source-design.md) reviews a captured `src`
snapshot before requesting a simulated copy. Partial copies explicitly list
skips; Refresh is explicit and Watch stays independent. [Acceptance](desktop-copy-source-acceptance.md)
separates sample checks from unverified rendering. Native implementation awaits
owner design review; previews remain paused and version 0.22.0 is unchanged.

**November 8: native Catalog implementation.** Shared bundled guidance merged
through #148 with reviewed-head/main CI passing. The Soft native browser now
uses all six core inventories without a worker query; headless checks cover
typed identity, search, related Back, dependency links and retained ownership.
See the [implementation record](desktop-catalog-native.md). No native previews.

**November 7: Catalog browser design.** The separate Soft [Catalog proposal](desktop-catalog-browser-design.md)
uses a searchable library with six sections, kind-specific guides, related-entry
navigation and read-only examples/documentation. [Acceptance](desktop-catalog-browser-acceptance.md)
records deterministic sample checks separately from unverified rendering.
The owner approved this flow for native implementation; native previews stay paused.

**Native Projects browser.** Ratatui and the Soft workbench share shallow
discovery. Preview and explicit Open are separate. A missing or redirected
previewed folder leaves the active workspace and Watch intact. See the
[native implementation record](desktop-projects-browser-native.md) for
automated evidence and the limits of acceptance.

**November 1: Projects browser design review.** The separate [Projects
proposal](desktop-projects-browser-design.md) puts Browse projects… in the
switcher and empty view. Selecting a row previews it; opening changes the
workspace and keeps Watch on its original project. [Acceptance](desktop-projects-browser-acceptance.md)
records simulated checks and rendering limitations. Owner review precedes
native implementation planning.

**Native Project Template, October 31.** Explorer and Advanced JSON share a
machine-wide draft. Changed saves validate all eight generation variants with
global Rojo, then require review and confirmation. The shared editor merged
in #140, the Machine Setup Stop correction in #141, and the private worker in
#142. The native controls passed local headless and packaging checks.
[Implementation and verification](desktop-project-template-native.md) records
the evidence. Real-window acceptance remains paused. Published version is 0.22.0.

**Completed native Saved Setups delivery:**
The owner approved the review-first flow and three sequential reviewed PRs against
clean main `58d08e0`: shared planning/execution, private worker, then native Soft
controls. Extra metadata may remain in a saved document while New Project reuses
its validated composition; unknown choices/exclusions still block reuse.
[Implementation](desktop-saved-setups-native.md) records progress and evidence.
Native previews remain paused; version 0.22.0 is unchanged.

Shared PR #136 merged at `5c3c72e`; reviewed head `592ffa8` and merged main
passed all seven executed CI jobs on first attempts and merged branches are
removed. Worker PR #137 merged at `b683ffb`; reviewed head `d79b742` (CI
`40548779626`) and main (CI `40550000483`) passed all seven executed jobs on
first attempts. Its merged branches are removed. Native Soft controls PR #138
merged at `f70da78`; reviewed head `647efe2` (CI `40646615845`) and merged main
(CI `40647112205`) passed all seven executed jobs on first attempts. Their trees
match and merged branches are removed. Headless validation remains separate from
paused real-window and memory-stability acceptance.

**Completed Saved Setups design:**
The owner approved a separate Soft [Saved Setups proposal](desktop-saved-setups-design.md)
against clean main `d035610`: review-first composition editing, byte-preserving
management, explicit reuse in New Project, and wait-for-completion closing.
[Acceptance](desktop-saved-setups-acceptance.md) records 47 passing local checks
and 34 contrast comparisons. Rendering remains unverified. Owner flow review
precedes native implementation; previews remain paused and 0.22.0 is unchanged.

**Completed native Machine Setup delivery:**
The owner approved the design and three sequential reviewed PRs against clean
main `a56533a`: shared planning/execution, cooperative-Stop worker, then native
Soft controls. The [implementation record](desktop-machine-setup-native.md)
tracks progress and evidence. Native previews and real installations stay paused.
Shared PR #132 merged at `921f0ca`; reviewed-head and merged-main CI passed all
seven executed jobs, and its branches are removed. Private cooperative-Stop worker
PR #133 merged at `a26b916`; reviewed-head CI `40226382180` and merged-main CI
`40226736261` passed all seven executed jobs on first attempts; its branches are
removed. Native controls PR #134 merged at `d035610`. Reviewed head `5a4c01d`
(CI `40260152745`) and main (CI `40260585799`) passed all seven executed jobs;
merged branches are removed. An initial Windows test-cleanup failure was corrected
before final review; the implementation record retains that evidence. Automated
coverage is separate from paused native acceptance.

**Completed Machine Setup design:**
Configure Tools delivery completed in PR #130 at `3519bab`; actual reviewed head
`ad3b2cd` (CI `39509474778`) and main (CI `39710977499`) passed all seven executed
jobs, and merged branches were removed. The next milestone is the separate Soft
[Machine Setup proposal](desktop-machine-setup-design.md): Selections → Review →
Results, machine-owned choices, acknowledged Watch stopping and Stop-then-close.
All actions are simulated; [acceptance](desktop-machine-setup-acceptance.md)
records 41 local checks and 24 contrast comparisons. Owner design review precedes
native implementation. Native previews remain paused; published 0.22.0 is unchanged.

**Completed Configure Tools implementation:**
The owner approved the Soft design against clean main `3ccade4` and three
sequential reviewed PRs: shared settings planning/checked saving, private worker,
then native controls. Shared execution merged in PR #128 at `95bf7b2`, with all
seven executed reviewed-head/main CI jobs passing and merged branches removed.
Private worker PR #129 merged at `e680b77`, with reviewed-head CI `39388513452`
and main CI `39443772804` passing all seven executed jobs on their first attempts;
merged branches are removed. The native controls implement Settings → Review
for all four targets, retained drafts, wrapped diffs and wait-for-Save closing.
Ineffective legacy edits are refused; catalog modernization is deferred. Native
previews remain paused. Automated evidence and delivery are recorded in
[the native implementation record](desktop-tool-configuration-native.md).

**Completed Configure Tools design:**
Native Upgrade PR #126 merged at `820dae7`; reviewed head `b7f35fb` (CI
`39192608337`) and merged main (CI `39192967246`) passed all seven executed jobs
on their first attempts, with merged branches removed. The owner selected a
separate Soft [Configure Tools proposal](desktop-tool-configuration-design.md):
four existing targets, one captured draft, Settings → Review, and wait-for-Save
close behavior. All 38 local simulation/DOM checks and 28 numeric contrast
comparisons pass. [Acceptance](desktop-tool-configuration-acceptance.md) keeps
rendering unverified and native controls out of the design pass. PR #127 merged
at `3ccade4`; reviewed-head and merged-main CI passed. Native previews remain paused.

**Completed native Upgrade implementation:**
Existing-project composition delivery is complete through PR #122 at `490e2ee`;
all seven executed reviewed-head and merged-main CI jobs passed, and its merged
branches are removed. The owner selected native Upgrade next, with a separate
Soft wireframe and unified diffs before native implementation. The
[Upgrade design](desktop-upgrade-design.md) retains Apply-all, captured review
ownership, explicit stale refresh and independent Watch controls. Thirty local
simulation/DOM checks and 28 numeric contrast comparisons pass; the
[acceptance record](desktop-upgrade-acceptance.md) keeps rendering unverified and
native previews paused. The owner approved the design and three sequential PRs:
shared review/execution, private worker, then native controls. The first PR adds
captured review data and shared structured diffs, retaining the authoritative
CLI planner/executor. Shared work merged in PR #124 (`7512771`), followed by the
private worker in PR #125 (`2439696`); all seven executed head/main CI jobs passed
for each, and their merged branches are removed. The [native controls](desktop-upgrade-native.md)
now pass 64 desktop tests and the actual bundled-CLI read-only preparation test.
Automated native checks and local review pass; exact delivery evidence belongs
to the implementation PR. Real-window acceptance remains unverified; the
memory-stability pause stays in force.

**Completed existing-project composition implementation:**
The owner selected additions-only editing with an impact review and a wireframe
review before native implementation. The owner has now approved that flow and
three sequential implementation PRs: shared additive planning/execution,
private worker, then native controls. Shared corrections also apply to the
terminal editor. PR #120 merged at `bf29098` after local CodeRabbit review and
all seven executed reviewed-head CI jobs passed (the existing terminal-resize
screen test needed one unchanged-head rerun). Shared planning/execution now
preserves existing choices, metadata and exclusions, and commits the record last.
The [private composition worker](desktop-composition-worker.md) merged in
PR #121 at `661ffb3`; all seven executed reviewed-head jobs passed. PR #120
merged-main CI passed all seven executed jobs at `bf29098`, and its merged branch
is cleaned up. Final worker CodeRabbit review found only an evidence-count
correction, now fixed. Worker merged-main CI passed all seven executed jobs at
`661ffb3`, and its local/remote merged branches are removed.
Native controls are implemented in [PR #122](https://github.com/chatarabdelilah/rproj/pull/122),
with 50 headless tests, strict Clippy, crate archives and portable smoke checks
passing. Final local CodeRabbit review reports zero findings; the PR records
exact reviewed-head and merged-main delivery evidence. [Composition acceptance](desktop-composition-acceptance.md)
keeps all real-window and memory-stability checks deferred.
The [composition design](desktop-composition-design.md)
defines the Soft flow and preservation rules. Continue product development without
Windows troubleshooting, VM setup or native preview launches. The
[memory investigation](desktop-memory-investigation.md) remains unresolved and
further native acceptance stays paused; earlier functional observations are not
memory-stability evidence. Detailed host diagnostics remain local.

**Native guided New Project acceptance:**
The native Soft workbench is merged. The owner confirmed Activity containment and
retained height, themes/System changes, scaling, and real Watch Start/Switch/Stop.
[PR #111](https://github.com/chatarabdelilah/rproj/pull/111), merged at `9910df1`,
fixed inherited launcher pipes and transient Stop-status failures. All seven
executed jobs passed on its reviewed head and merged main. [Soft acceptance](soft-workbench-acceptance.md)
keeps native Close-project/Watch persistence and confirmation Escape unverified.

The owner chose guided New Project first, with explanation and handoff to existing
`rproj setup` when machine setup is missing. The [workflow parity inventory](desktop-workflow-parity.md)
records current terminal/desktop gaps; the [creation design](desktop-new-project-design.md)
defines the approved five-step flow. The owner approved it and a default-Keep
close confirmation, then authorized three sequential reviewed PRs: shared
composition, headless creation worker, then native controls. Shared composition
merged in PR #113 with reviewed-head/main CI passing. The
[headless worker](desktop-creation-worker.md) adds captured plans, source
revalidation, structured claim/outcome reports and owned cancellation, merged in
PR #114 with reviewed-head/main CI passing. Native five-step controls merged in
PR #115 with reviewed-head/main CI passing and use that worker, with session
drafts, explicit review and normal-close cancellation. The owner confirmed
successful fixture creation, responsiveness and Open project in the preview,
then unsupported saved-setup rejection, explicit recovery to prepared Review and
Keep open / Cancel creation and close during fixture creation. Intentional
tool-stub failure is reported clearly and leaves navigation responsive. On October
17, the owner also confirmed Activity cancellation, retained panel height,
Light/Dark readability after window resizing and dirty-draft preservation on Escape.
[Creation acceptance](desktop-creation-acceptance.md) records the scoped observations;
full keyboard traversal, new-flow System/scaling, actual draft discard, real
Watch ownership and external-tool behavior remain unverified. Full workflow parity,
installers and macOS/Linux desktop acceptance remain later gates. No version
bump or publication is included.

**Historical foundation, October 14:**
The owner confirmed continuation and emphasized that the current UI is not the
intended release design. Preserve the shared-core work and validate the existing
prototype. Wireframes and visual mockups still need a separate review; technical
acceptance does not approve the prototype's navigation, layout, or styling for
release. Opening, resizing, and visible text/buttons are confirmed. On October 13,
the owner confirmed readable text/buttons and the Open project folder icon in both
Light and Dark themes, plus visible focus and keyboard activation between Overview
and Dependencies. The folder picker opens with Enter and cancels with Esc while
preserving the selected project and restoring Tab navigation. The owner also
confirmed readable, unclipped controls and correct clicks at 125% Windows Scale
and after restoring 100%. A disposable five-second Check passed through the
shipped CLI with installed Lute and preserved existing Watch state/storage.
On October 14, the owner confirmed that this Check stays responsive during theme
changes, finishes, and supports filtering and restoring its output. The initial
Windows GPUI feasibility gate is complete. Finish reviewed PR delivery, then
prepare wireframes and visual mockups before expanding the native interface.

The approved [desktop transition](desktop-transition.md) is under implementation:
shared read-only inspection, manifest-based Watch summaries, Blender repair,
and a native Windows workbench backed by the existing CLI. All seven executed
CI jobs passed for [PR #106](https://github.com/chatarabdelilah/rproj/pull/106).
Isolated worker tests now verify Check/Test dispatch and Watch-lock recovery using
disposable tools and storage. The initial native feasibility pass does not make
this a released desktop product or establish workflow parity. The
[audit](release-audit.md) records completed checks and remaining gates.

The previous published baseline was **v0.22.0, public alpha**. Interactive Upgrade
shows actual file diffs in Ratatui and uses default-No Apply-all confirmation;
`--yes` remains plain. Both Selene merge passes refuse unsafe semantic changes
before confirmation or writes, preserving unrelated multiline TOML values.
The release retains complete upgrade review, one-run recreated-Selene
idempotence, Wally-or-None workflows, the official Wally tool requirement,
missing-prerequisite recovery, persistent Watch, Template Explorer file
protection, UI Labs 2.4.2 and shared creation/configuration behavior.

Owner publication, official archive checksum and clean Git identity,
annotated tag and GitHub alpha release match
`9dfc1a4cc7f13ac94839b84d601adc72bf00c927`. The workspace manifests and
lockfile now track the published [0.23.1 alpha](../releases/release-notes-0.23.1.md). It
covers the Cargo CLI and core library. The desktop ZIP remains a CI artifact
while native host acceptance is paused. See [0.22.0 notes](../releases/release-notes-0.22.0.md),
[release rules](../releasing.md) and [audit evidence](release-audit.md).

**Shipped in 0.22.0:** the shared semantic TOML guard and Ratatui Upgrade
review from [PR #102](https://github.com/chatarabdelilah/rproj/pull/102) and
[PR #103](https://github.com/chatarabdelilah/rproj/pull/103). Home borrows its
terminal for review and restores ordinary output before execution. Selection
and diff scrolling survive resize and Help; undersized terminals block Apply.
The planner, preservation guard, snapshots and staged writer remain
authoritative. [Release PR #104](https://github.com/chatarabdelilah/rproj/pull/104)
passed both local reviews and all four final-head/merged-main CI jobs.
No dependency or host provisioning was added. Published 0.21.2 remains
immutable and retains its confirmed multiline TOML preservation defect.

**Shipped in 0.21.0: fully retire Git-submodule dependencies.**
New projects and saved compositions support only Wally and None. Old
`git-submodules` records are intentionally rejected through configuration errors,
without aliases, automatic conversion or migration tooling. The owner retains
responsibility for older alpha projects. Ordinary Git initialization and missing-Git
recovery remain; existing projects, templates, `.gitmodules` files and dependency
directories are not deleted or rewritten. Previous shipped tags stay unchanged.
Implementation and delivery evidence are tracked in
[PR #93](https://github.com/chatarabdelilah/rproj/pull/93). Serial installed-tool
checks passed for all eight Rojo variants, Wally and None creation, gates and
saved Wally replay. The complete ordinary inventory is now 479 passed/23 ignored;
fresh-machine and authenticated Open Cloud acceptance remain separate gaps.

**Shipped in 0.20.4: retire the Wally source-build workaround.** Official wally-package-types 1.7.0 contains the generic-default and `const` parser fixes previously supplied by a patched build. Generated CI uses the Rokit-installed release. Upgrade refuses managed Wally CI when the official stable project pin is older than 1.7.0, absent or unverifiable; it explains an explicit update and leaves every file unchanged. Tool pins remain owner-controlled, and changes during confirmation refuse the upgrade. Isolated official-binary compatibility checks passed on Windows and a focused Ubuntu CI runner, separately from fresh-machine/project acceptance. Historical machine caches remain untouched. [PR #90](https://github.com/chatarabdelilah/rproj/pull/90) implements the change; [PR #91](https://github.com/chatarabdelilah/rproj/pull/91) prepared that release. Previous shipped tags remain immutable.

The automated live Jest regression is merged on main in [PR #7](https://github.com/chatarabdelilah/rproj/pull/7), after the 0.12.2 publication. It verifies three passing generated starter specs and a deliberate assertion failure through `rproj test`. Review and post-merge CI passed; this test-only change requires no package release.

The existing product includes machine setup, configurable project generation, saved compositions, upgrades, tool configuration, the global Template Explorer, workspace hub and Catalog, watching, source copying, and optional TestEZ/Jest Roblox testing.

The unfinished model-import experiment is **permanently dropped** by the owner's September 9, 2026 decision. Its unmerged local branch and importer-specific build artifacts were removed; no importer implementation or DOM/serializer dependencies entered main. It is not a future milestone.

The October 6 MSRV CI failure exposed a Projects assertion that compared
soft-wrap serialization instead of physical rows. Projects and Catalog now
share a complete physical-row snapshot wait; a deterministic regression
accepts wrap-metadata changes while rejecting text moved between rows. This
repairs the test harness without changing Projects behavior or the release.
