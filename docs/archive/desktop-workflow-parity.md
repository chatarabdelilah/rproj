# Desktop workflow parity

**Status as of November 29, 2026.** This is a historical record. See the [current roadmap](../plan.md#current-state) for current status. The [November 23 decision](desktop-memory-investigation.md) lifted the Windows preview pause.

Current audit: November 10, 2026, main `c5c4f87`; tool setup status updated November 18.
Published version remains 0.22.0.
This inventory distinguishes a working desktop slice from replacement of the
whole terminal product. Ratatui remains available; direct commands remain permanent.

The [integration audit](desktop-integration-audit.md) maps every row to current
implementation, automated tests and verified delivery records, and ranks the
remaining gaps. Catalog #149 and Copy Source #152 are delivered with verified
head/main CI. Dated observations below retain their original scope; they do not
establish acceptance of later workflows.

## Inventory

“Present” describes an implemented surface, not complete workflow acceptance.
The evidence below keeps automated coverage separate from real-window observations.

On November 23 the owner lifted the October 17 pause. Windows real-window
checks may proceed for every workflow below. References to the pause in the
inventory describe the evidence available at the time of each audit.
[Owner decision](desktop-memory-investigation.md).

| Workflow / entry | CLI and Ratatui behavior | Desktop coverage / gap | Reusable boundary and next action |
| --- | --- | --- | --- |
| Bare `rproj` / Home | Interactive Home; redirected invocation prints plain help. Projects, New Project, Saved Setups, Edit Project Template, Machine Setup, Catalog. | All six destinations are reachable. Partial presentation parity: no aggregate machine-readiness/update-hint Home. Default CLI launch remains intentional. | CLI dispatch and hub action inventory. Preserve terminal behavior; assess the usefulness of an aggregate Home separately. |
| `rproj app [path]` | Explicitly launches matching desktop/CLI distribution. | Present: existing-project workbench and recent-project menu. | Core desktop preferences and explicit worker discovery. Keep portable launch coverage. |
| `rproj updates [path] [--json]` | Versioned on-demand report for direct Wally dependencies and project Rokit pins. | Dependencies and Tools open a shared Updates view. Source-specific failures retain timestamped observations for the session. | [Design and evidence](desktop-update-discovery-design.md). Live provider checks and headless UI tests are recorded separately. |
| Reviewed project update | Desktop-specific mutation through the matching private worker. | Select a release, prepare its effects and explicitly confirm Apply. Local package edits and collateral direct changes block execution. | [Released-tool and worker evidence](desktop-reviewed-update-design.md). Headless controls cover ownership, Watch and close behavior. Real-window acceptance is pending. |
| `rproj inspect [path] [--json]` | Read-only, versioned project snapshot. | Present: Overview, Dependencies, Tools; actual declarations/resolutions/presence remain distinct. | Core inspection and catalog. Keep unknown/malformed/offline cases visible. |
| Projects browser | Discovers configured-root projects and launch directory; ten terminal project actions. | Native Browse projects… in the switcher and empty view. Preview is read-only; explicit Open enters Overview. Recent-only folders stay in the switcher. | [Shared discovery and native acceptance](desktop-projects-browser-native.md). Real-window acceptance is paused. Project actions remain in their existing workbench sections. |
| `rproj new <name>` / New Project | Wally/None, guided/expert/saved composition, capabilities, files, named setup save, exclusive destination, execution. Direct command may provision; Home requires recorded machine setup. | Present: five-step native flow, retained draft, background review/creation and normal-close cancellation guard. Windows fixture success, recovery, failure, cancellation and basic layout/draft observations are confirmed; remaining gates are in the acceptance record. Missing setup offers native Machine Setup or the existing terminal command. | Core graph/catalog/draft/plan plus typed CLI preparation/execution; no terminal widgets in core. |
| `rproj setup` / Machine Setup | Review selections, explicit Apply, sequential installs, pending Stop and recovery; completed installations can remain. | Shared execution and private worker merged in PRs #132–133. Native Soft controls add all six categories, retained machine selections, exact queue review, typed results and cooperative Stop/close. Automated evidence only; real installers and windows remain unverified. | [Design](desktop-machine-setup-design.md) and [acceptance](desktop-machine-setup-acceptance.md): app-level entry, independent machine draft, any-Watch guard and acknowledged Stop-then-close. [Implementation](desktop-machine-setup-native.md) tracks the three approved PRs; native previews remain paused. |
| `rproj setup <tool>` | Shared checked plans/execution preserve existing pins/configuration and fail required tool additions, including failures after pin creation. Blender and guidance remain distinct. | Shared executor/worker delivered in #156–157. Soft Tool → Review → Results controls have headless evidence for captured ownership, explicit confirmation/refresh, Watch guards and noncancellable wait-for-completion closing. Machine Setup and Configure Tools remain distinct. | [Implementation/delivery evidence](desktop-project-tool-setup-native.md), [design](desktop-project-tool-setup-design.md) and [sample acceptance](desktop-project-tool-setup-acceptance.md). This addresses the implementation gap recorded in historical [audit F2](desktop-integration-audit.md#ranked-follow-ups); real-window/install acceptance remains paused/unverified. |
| `rproj configure [tool]` / Configure Tools | Shared typed drafts, reviewed single-file plans and guarded saves preserving unrelated content. | Present: Soft Settings → Review for four targets, captured drafts, wrapped diffs, explicit reload and wait-for-Save close protection. Automated/headless coverage is separate from paused real-window acceptance. | [Native implementation](desktop-tool-configuration-native.md) and [acceptance](desktop-tool-configuration-acceptance.md). Configuration does not install or enable tools. |
| Project Composition | Shared immutable-baseline draft and checked impact plan; terminal exclusions/provenance/pins preserved, new capability files generated, record committed last (PR #120). | Present: approved three-step Soft controls, retained draft, background preparation/Apply, Watch guard and close protection (PR #122). Automated/review delivery evidence is separate from deferred real-window acceptance. | [Composition acceptance](desktop-composition-acceptance.md) and [worker](desktop-composition-worker.md); native previews remain paused. |
| `rproj configure project` / Edit Project Template | Template Explorer, structured/JSON editing, validation, history, guarded save/reset. | Native Soft Explorer and Advanced JSON share a retained draft. Save/Reset use the checked matching worker after explicit review. Headless coverage is separate from paused real-window acceptance. See [implementation](desktop-project-template-native.md). | [Design](desktop-project-template-design.md) and [acceptance](desktop-project-template-acceptance.md): protected mounts, retained unknown fields, independent machine draft, explicit Save/Reset and wait-for-completion closing. No native launch; rendering unverified. |
| `rproj upgrade [--yes]` / Upgrade | Captured file-diff plan, explicit Apply-all, conflict checks; plain noninteractive execution with `--yes`. | Native controls use shared captured reviews and the checked private worker, with unified diffs, retained ownership, explicit refresh and Apply-all confirmation. Automated/headless coverage passes; real-window parity remains unverified while native previews are paused. | [Native behavior](desktop-upgrade-native.md), [worker](desktop-upgrade-worker.md) and [acceptance](desktop-upgrade-acceptance.md). Package/tool updating remains separate. |
| `rproj watch` / foreground Watch | Dependency preparation and foreground Rojo sourcemap loop. | No foreground equivalent; desktop uses persistent Watch deliberately. | Keep direct foreground CLI for scripts/terminal users. |
| `watch start/status/logs/stop` / project Watch actions | One Windows background owner, global status/logs, acknowledged Stop. | Present: global owner, output, Start/Stop and confirmed switching. | Core operation bridge + CLI supervisor. Preserve detached ownership and external Rojo. |
| Checks | Existing configured Lute check script; not a new public `rproj check` command. | Present: availability reasons, background execution, filtering and cancellation. | Worker Check operation; preserve project-owned script and external tools. |
| `rproj test [args...]` / Test | Direct CLI accepts argument passthrough. Ratatui invokes the default runner with no extra arguments. | Native Soft exact-value rows and invocation review use a separate captured-context worker. Default Test stays independent. Both Test paths protect closing with owned cancellation; retained drafts and Watch remain independent. Automated evidence only. | [Implementation/delivery](desktop-test-arguments-native.md) records the shared worker (#160) and native controls, addressing historical audit F3. [Design](desktop-test-arguments-design.md) and [sample acceptance](desktop-test-arguments-acceptance.md) remain separate; real Roblox/cloud prerequisites, native clipboard and real-window acceptance are unverified. |
| `rproj copy` / Copy Source | Copy bounded UTF-8 src snapshots with relative-path headers and explicit skipped-file reporting. | Native Soft retained review with explicit Refresh, labeled partial copies, complete virtualized preview and exact snapshot clipboard requests; no worker required. | [Native evidence](desktop-copy-source-native.md) separates shared collection/headless tests from unverified real-window and clipboard acceptance. Watch, mutations and retained drafts remain independent. |
| `rproj info [key]` / Catalog | Full package/tool/capability/file/settings/topic catalog and explanations. | Native Soft browser: six searchable bundled inventories, typed guides, related Back, canonical dependency links, selectable examples and explicit documentation/copy actions; no worker required. | [Implementation evidence](desktop-catalog-native.md) records exact terminal/worker fixtures and headless navigation/ownership checks. Real-window, clipboard and browser acceptance remain unverified. |
| Saved Setups | Browse/edit/rename/duplicate/delete with no-clobber and stale-source checks; creation can load/save a composition. | Native Soft manager implemented for automated validation: review-first editing, byte-preserving management, explicit New Project handoff, captured ownership and noncancellable close-after-operation. | [Implementation](desktop-saved-setups-native.md) records shared/worker delivery and native headless evidence. Unknown metadata is preserved; unknown choices/exclusions block reuse. Real-window acceptance remains paused. Earlier simulated [design acceptance](desktop-saved-setups-acceptance.md) is separate. |

## Historical evidence: October 16–17, 2026

The October 16 baseline had 566 passing CLI/core tests, 21 desktop tests and 24 ignored
prerequisite-dependent cases. These counts are historical, not current audit totals
(see the linked audit). Core tests cover snapshots; CLI creation,
hub, saved-setup and upgrade suites cover existing behavior; GPUI tests cover
navigation, focus, operation ownership, layouts and cancellation.

The owner confirmed Soft themes/System changes, 100%/125% scaling, keyboard/menu
focus, responsive checks, Activity clipping and retained resized height.
The replacement Watch preview passed native Start → Watching/Succeeded with Stop
enabled, confirmed Switch → destination Watching/Succeeded, and Stop → Stopped.
Native Close-project/Watch persistence and confirmation Escape were not part of
that final three-step observation; automated coverage is not manual acceptance.

[PR #111](https://github.com/chatarabdelilah/rproj/pull/111) is merged.
[Final-head CI](https://github.com/chatarabdelilah/rproj/actions/runs/38841289738)
and [merged-main CI](https://github.com/chatarabdelilah/rproj/actions/runs/38841859391)
passed all seven executed jobs. The badge job was skipped intentionally.
macOS/Linux core CI is not desktop-platform acceptance. Fresh-machine setup,
real Roblox runners, authenticated Open Cloud and public-distribution legacy
notice completeness remain separate checks.

## Historical creation plan and implementation checkpoints: October 16–17

The following approved sequence has since been delivered; it is retained as
history, not the next development task.

1. Move interface-independent graph/catalog choice and plan derivation behind
   core services, retaining existing generated-output fixtures as the oracle.
2. Share explicit-context preparation: configured root, machine/config/template
   state, saved composition validation and destination availability.
3. Keep confirmed execution behind the existing CLI/external-tool boundary;
   define its desktop request/result contract in a separate implementation plan.
4. Build desktop controls over that shared behavior. Ratatui keeps its own
   input/picker/focus state and continues using the same authoritative rules.

This inventory defines no worker wire schema. Extracted core types are shared
product interfaces, not a stable SDK. There is no whole-codebase rewrite,
configuration migration or replacement installer.
See [New Project design](desktop-new-project-design.md) for this review milestone.

October 16 implementation checkpoint: the owner approved the flow. Graph/catalog
types, workflow/name validation, companion/derived-package helpers and pure native
draft/plan types now live in core, with terminal re-exports. Strict native
validation rejects unsupported selected compositions without changing the CLI's
legacy loading behavior. Headless worker and native controls are next; this
extraction alone does not make desktop creation available. The subsequent
[headless worker](desktop-creation-worker.md) adds typed preparation/execution
and preserves origin/claim information. Native controls now use those services;
[creation acceptance](desktop-creation-acceptance.md) separates automated coverage,
fixture evidence, confirmed October 16–17 real-window observations and remaining
manual gates. Those observations use tool stubs; they do not establish actual
Watch/external-tool behavior or whole-product workflow parity.
