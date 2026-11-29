# Upgrade proposal acceptance

**Status as of November 29, 2026.** This is a historical record. See the [current roadmap](../plan.md#current-state) for current status. The [November 23 decision](desktop-memory-investigation.md) lifted the Windows preview pause.

Updated October 19, 2026. This records conversation-prototype validation and
automated worker/native checkpoints, without claiming real-window acceptance.
The owner selected native Upgrade as the next parity gap,
wireframe-first delivery and unified diffs. The [design](desktop-upgrade-design.md)
records the behavior approved by the owner for native implementation.

## Shared implementation checkpoint

The first implementation PR extracts the existing bounded diff into core with
old/new line positions and captured review data. Six focused core checks and
twelve CLI Upgrade unit/terminal checks pass, including six executor regression
fixtures. All 34 Upgrade integration cases and the full CLI/core suite pass;
strict CLI/core Clippy passes. Fixtures use disposable projects and no network
tools. The junction fixture confirms that linked parents are refused; cloud
storage placeholders are not rejected merely for being reparse points.

Native controls/worker coverage and real-window acceptance remain separate.
Native previews stay paused; no memory-stability pass is claimed.

## Worker implementation checkpoint

The [private worker](desktop-upgrade-worker.md) adds nine Windows behavior fixtures
and their subprocess driver, plus two core protocol tests. These exercise real
process ownership with disposable data and test-only workers; they do not run a
native window or claim acceptance of external tools. Preparation remains read-only,
including oversized/malformed source failures. Report and teardown uncertainty
remain distinct. A replacement fault fixture verifies actual partial-write
reporting and explicit retry planning. Delivery/CI evidence belongs to each PR.

## Confirmed automated evidence

### Native implementation

The [native controls](desktop-upgrade-native.md) pass all 64 desktop tests,
including four new pure checks and ten new headless GPUI interactions. These
exercise actual Kit controls and viewport layout, not native preview launches.
The captured path stays fixed while scrolling, minimum-size Activity and both
themes remain usable in the headless layout, and keyboard End reaches the last
row of a 2,203-row wrapped diff. The FileText action icon is bundled. An actual
bundled-CLI test passes support/context/preparation without changing its project;
the complete workbench integration suite has four passing cases.

Real-window/memory-stability acceptance remains deferred. The following earlier
evidence describes the separate conversation proposal, not these native tests.

### Conversation proposal

The local deterministic suite passes **30 checks**, with **28 numeric palette
comparisons** across Soft Light/Dark text, disabled labels, selection, diff rows,
errors and focus colors. Primary text checks use a minimum 4.5:1 ratio; focus
checks use 3:1. These compare declared color pairs, not rendered screenshots.

- Fragment/JavaScript syntax, a useful static initial review, initial runtime
  content without optional helpers/icons, text-safe diff rendering and unique
  element/accessibility references pass. Saved state cannot replay Apply, and
  incompatible project keys fall back to the initial review.
- Diff checks cover creation/removal, old/new line numbers, three-line context,
  separated hunks, tabs/control characters, CRLF/missing final newline and the
  existing bounded large-region fallback. Sample policies cover Wally/None,
  custom settings, excluded CI, Jest mounts/configuration, skipped-only plans
  and blocking preparation errors. They are source-derived samples, not Rust
  planner/executor tests.
- Captured review retention, default-Keep replacement/refresh, stale inputs and
  confirmations, acknowledged same-project Stop, unchanged other-project Watch,
  late events and cancellation racing confirmed completion pass. Successful or
  partially applied samples leave only remaining changes on explicit refresh.
- Captured Activity output, bounded eviction, filtering, empty/waiting/no-match
  states, manual collapse and retained height pass. Cancellation stays pending;
  closing waits for teardown, unconfirmed teardown refuses close, and other dirty
  drafts still require explicit discard after cancellation.
- DOM focus/default-Keep behavior, Escape/picker cancellation, long paths,
  appearance/wrap/width state and presence throughout scenario changes pass.
  Source checks confirm stacked/adjacent responsive rules and semantic native
  controls. They do not establish browser Tab/Enter/Space activation or geometry.

The validation command is `node target/upgrade-design/validate.cjs`. Its local
artifacts include `baseline.json`, `controller.js`, `validation.log` and
`validation.json`. The baseline captures source hashes and both earlier working
wireframes; validation confirms those files remain unchanged. Prototype and
validation artifacts are thread-local response content, not shipped product files.

## Unverified and deferred

No supported inline inspection route is exposed by the available tools, so actual
rendering remains unverified. No retired browser/native automation route was
retried. Pixel geometry, real keyboard activation, native modal/assistive behavior,
host Lucide rendering, System appearance changes and scaling are not passes.

Native preview launches remain paused. The existing memory-stability problem is
unresolved; no OS troubleshooting or VM setup belongs to this milestone. Real
project mutation, external-tool behavior, process-tree teardown and other-platform
desktop acceptance are not established by the conversation simulation. The
prototype pass changed no Rust, public API, protocol, persisted format,
preference schema, version or publication; native runtime changes are recorded
in the implementation checkpoints above.

## One-minute design review

1. Select `.luaurc` and `selene.toml`; check file reasons and unified diffs
   (20 seconds).
2. Open Apply all proposed changes, read the project/counts and use Keep reviewing
   or Escape (20 seconds).
3. Choose Changes and a skipped file, then select `.luaurc`; check that it shows
   an explanation and stays separate from proposed writes (20 seconds).

The owner approved the design and native implementation plan. The
[design documentation PR #123](https://github.com/chatarabdelilah/rproj/pull/123)
records prototype delivery. Implementation delivery evidence, including exact
head/main CI and merged-branch cleanup, belongs to the shared review/executor
[PR #124](https://github.com/chatarabdelilah/rproj/pull/124), private worker
[PR #125](https://github.com/chatarabdelilah/rproj/pull/125) and subsequent native
controls PR. These automated checkpoints do not establish real-window acceptance.
