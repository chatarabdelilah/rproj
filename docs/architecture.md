# rproj — Architecture

rproj provides a Windows desktop workbench and direct terminal commands for
setting up Roblox development tools and creating and maintaining Luau projects.
The [roadmap](plan.md#current-state) tracks the published baseline and release candidates.
Earlier module maps, design rationale, and test records are in the
[architecture archive](archive/architecture-history.md).

## 1. System overview

| Component | Responsibility | Source |
| --- | --- | --- |
| `rproj` | Dispatches direct commands, prompts in the terminal, executes checked filesystem plans, and runs external tools. It also implements the private desktop worker entry points. | [Dispatch](../src/main.rs), [commands](../src/commands), [worker](../src/workbench.rs) |
| `rproj-core` | Owns shared catalogs, project graph and planning, inspection, project discovery, protocol types, and the desktop's worker client. | [Core modules](../crates/rproj-core/src/lib.rs), [operations](../crates/rproj-core/src/operations.rs) |
| `rproj-desktop` | Owns GPUI windows, navigation, drafts, review, progress, Activity, and native interaction. Uses core for shared behavior and the matching CLI for checked execution. | [Desktop entry](../crates/rproj-desktop/src/main.rs), [workbench](../crates/rproj-desktop/src/workbench.rs) |

Rojo owns project mapping, sourcemaps and builds. Rokit owns tool pins and
installation. Wally owns package resolution and installation. Git initializes
repositories. Lute runs the quality gate with Selene, StyLua, and luau-lsp.
Roblox Studio and the selected external runner own test execution. Generated
projects can be maintained with these tools independently of rproj.

## 2. Entry points and workflows

Bare `rproj` prints usage. `rproj app [path]` opens the Windows desktop workbench,
and `rproj configure project` opens its Project Template editor.
`rproj info [key]` prints the catalog or one named entry. The
[app launcher](../src/commands/app.rs) starts the Desktop binary beside
the CLI. Both targets belong to the same Cargo package. The `desktop`
feature is enabled by default. CLI-only builds opt out of GPUI with
`--no-default-features`.

[Core](../crates/rproj-core/src/self_update.rs) checks the crates.io index
and verifies that Cargo tracks both binaries at the current version. The
[readiness check](../crates/rproj-core/src/self_update/readiness.rs) runs
from the installation root with the selected Cargo executable. A temporary
offline build checks the higher of Desktop's Rust 1.100.1 requirement and the
release's declared minimum. Desktop supplies its build script's SDK lookup.
When the active compiler is too old, Desktop asks the rustup proxy beside
Cargo for installed native MSVC releases and repeats the offline build.
Only the probe and Cargo install receive the selected `RUSTUP_TOOLCHAIN`.
The probe cannot guarantee that every release dependency will compile.

Desktop checks drafts, active work, teardown and Watch before exit. The
Windows helper holds the Watch locks during Cargo installation. It drains
Cargo diagnostics, reports the latest recognizable activity, and saves the
first error and a bounded tail in `rproj-update.log` under the install root.
Cargo controls replacement and tracking. After a failure, the helper only
reopens the original pair if registration and the matching worker check pass.
Desktop reads the local result before network discovery. A failed self-check
leaves manual recovery in the helper. It never forces a reinstall.

### Studio Plugin Inventory

The [CLI and worker](../src/commands/plugins.rs) scan the Windows Studio plugin
directory without creating it. The [Desktop page](../crates/rproj-desktop/src/workbench/plugins.rs)
requests `plugins-v1` on entry. Only `plugins-check-v1` and `rproj plugins check`
hash the files and request bounded public release metadata. The
[shared evidence rules](../crates/rproj-core/src/plugins.rs) use the Studio catalog
and report ambiguous matches, incomplete scans and missing checksums. Neither
operation writes setup selections, ownership or installation confirmations.

### Machine Setup and project creation

Machine Setup loads saved selections, derives an ordered queue, and asks for
confirmation before execution. The CLI and desktop share the checked setup
executor. The desktop requests cooperative Stop so the current installer can
finish. Completed runs with warnings can save selections. Cancelled or fatal
runs leave the selections unsaved. See [setup orchestration](../src/commands/machine_setup)
and the [setup protocol](../crates/rproj-core/src/machine_setup/protocol.rs).

New Project derives an artifact plan from dependencies, capabilities, and
exclusions. Shared execution checks prerequisites before claiming the
destination and refuses to overwrite an existing project. Saved Setups retain
compositions for later reuse. The desktop Project Template edits the global
Rojo template for future projects. See [creation planning](../crates/rproj-core/src/creation),
[creation execution](../src/workbench/creation.rs),
[saved setups](../crates/rproj-core/src/saved_setups.rs), and
[template editing](../crates/rproj-core/src/project_template).

### Existing-project maintenance

Opening or inspecting a project produces a read-only snapshot. Recorded
selections, actual dependency declarations, lockfile resolutions, installed
files, and tool pins are separate fields. `rproj inspect [path] --json` exposes
the versioned snapshot. Project discovery and the desktop folder preview are
also read-only. See [inspection](../crates/rproj-core/src/inspection.rs) and
[discovery](../crates/rproj-core/src/project_discovery.rs).

Composition adds choices to an existing recorded project. Configure Tools
edits individual settings, and Project Tool Setup plans one tool's pin and
configuration. Upgrade refreshes managed files from existing project
decisions. The terminal prints proposed diffs and confirms before applying.
`rproj upgrade --yes` skips the prompt. See [composition](../src/workbench/composition.rs),
[settings](../src/workbench/settings.rs), [tool setup](../src/workbench/project_tool.rs),
and [Upgrade](../src/commands/upgrade.rs).

`rproj updates [path]` checks public releases for direct Wally packages and
project Rokit pins. The desktop can prepare and explicitly apply one reviewed
dependency or tool update. See [update discovery](../src/commands/updates.rs)
and [reviewed Apply](../crates/rproj-desktop/src/workbench/updates/apply.rs).

### Rojo Place Builds

On Windows, **Overview → Build** and `rproj build` use the same
[request and cancellation state](../crates/rproj-core/src/build.rs).
The [executor](../src/commands/build.rs) runs external Rojo against the saved
`default.project.json`. It checks source mounts and declared runtime package
presence without restoring dependencies. Template validation remains separate in
[`src/steps/rojo.rs`](../src/steps/rojo.rs).

Desktop uses the [matching CLI worker](../src/commands/build/worker.rs).
It streams tool output to Activity separately from review, saving and outcome
reports. The worker keeps the destination claim during confirmation. Only a
confirmed save for the current project enables **Show in Explorer**.

The [Windows file checks](../src/commands/build/files.rs) pin directories and
reserve the destination. Rojo writes to a unique sibling with the requested
extension. After the process tree stops, the executor checks the output and
rechecks the destination. The same process handles cancellation and commits to
finishing the save. Replacement uses two moves that each refuse to overwrite.
An interruption between them can leave the destination absent. A remaining
`.previous` sibling blocks retries until inspected and recovered or moved.

Per-user records under `builds/` in local rproj data bind the project and output
paths to file and directory identities, timestamps and a content hash. The record
uses the creation time after the move because NTFS can reuse a timestamp. A failed
record write leaves the saved place available with a warning. See the
[Windows acceptance record](rojo-build-acceptance.md).

### Rojo Serve

On Windows, [Serve](../README.md#serve-a-project-in-studio) shares
[requests, status and conflict rules](../crates/rproj-core/src/serve.rs).
[Overview](../crates/rproj-desktop/src/workbench/serve.rs) polls the matching
CLI worker off the UI thread. The [executor](../src/commands/serve.rs) runs
external Rojo from the selected saved project's directory. It checks sources
and package presence without installation. A session port overrides `servePort`
and the default `34872`. Binding always uses `127.0.0.1`.

The foreground CLI or [detached owner](../src/commands/serve/background.rs)
holds the same per-user owner lock. Serve has its own local data directory,
authenticated named pipe, session record and
[bounded output](../src/commands/serve/output.rs). The Windows job owns the
launched process tree. The [listener check](../src/commands/serve/listener.rs)
matches the loopback socket to that tree using system `netstat`, process creation
times and live handles. If a launcher's ancestry cannot be verified, retry with
Rojo directly on `PATH`. **Serving** confirms this listener. Studio verifies
its own connection.

[Control requests](../src/commands/serve/session.rs) verify the live owner.
A cached process ID or busy port cannot authorize Stop. Desktop validates a
switch target before Stop and waits for the matching shutdown result before
starting it. A changed project or stale reply cancels the continuation.
Activity summarizes transitions. The latest background attempt retains up to
64 KiB of tool output plus session details. A new attempt replaces access to the
previous tail. Foreground output stays in its terminal.

[Reservations](../src/commands/serve/compatibility.rs) coordinate Serve startup,
Build destinations and project preparation across processes. Build checks the
selected Serve mounts before writing and again before saving. Checks use the
initial mapping and inspect the saved documents, including nested projects.
An observer checks for edits every 100 ms and retains previously observed paths
through malformed saves. A transient mapping between observations can escape
detection. See [Windows acceptance](rojo-serve-acceptance.md).

### Watch, checks, and tests

Foreground `rproj watch` restores dependencies and runs Rojo's sourcemap
watcher. Persistent Windows Watch supports one project per user and can
continue after the CLI or desktop closes. Its supervisor owns the process
tree. The CLI exposes Start, Status, Logs, and Stop. The desktop can request
an explicit switch to another project. See [foreground Watch](../src/commands/watch.rs)
and [the background supervisor](../src/background_watch).

While Serve is active, Watch and Test reuse prepared inputs for that project.
If they need dependency restoration or a Jest configuration refresh, the user
must stop Serve first. Configuration and dependency writes also require stopping
Serve. Check can run independently. Watch and Serve have separate owners, control
channels and logs.

Default TestEZ returns a nonzero result with Roblox Studio and TestEZ
Companion guidance. In a TestEZ-configured project, explicit arguments such
as `rproj test -- tests` select Lute-native tests. Jest Roblox uses the selected
Local Studio or Open Cloud backend and forwards runner arguments. Local
Studio requires the runner plugin. Open Cloud requires credentials.

Generated TestEZ and Local Studio Jest CI run the quality gate. Generated
Open Cloud Jest CI also validates credentials and runs the configured tests.
See [test execution](../src/commands/test.rs),
[desktop test worker](../src/workbench/test_execution.rs), and
[quality and CI generation](../src/catalog/quality_checks.rs).

## 3. State and execution boundaries

- Machine configuration stores setup selections and the projects root. Saved
  setups and the global template live under the rproj configuration directory.
- Project decisions live in `rproj.toml`. Rojo, Rokit, Wally, and test-runner
  files describe the working project. Inspection can report differences
  between these files and the recorded decisions.
- Desktop preferences use a separate per-user `desktop.json`. Captured drafts
  and reviews stay in the desktop workflow sessions.
- Desktop operations use a matching private CLI worker. Structured requests and
  reports carry operation context and outcome. Activity text is for display.
  See [configuration](../src/config.rs), [desktop state](../crates/rproj-core/src/desktop_state.rs),
  and [worker operations](../crates/rproj-core/src/operations.rs).

~~~mermaid
flowchart LR
    Terminal --> CLI["rproj commands"]
    Desktop["GPUI workbench"] --> Core["rproj-core"]
    CLI --> Core
    Core --> Worker["Matching rproj worker"]
    CLI --> Executor["Checked executors"]
    Worker --> Executor
    Executor --> Files["Project and machine files"]
    Executor --> Tools["External tools"]
~~~

The [creation graph](../crates/rproj-core/src/creation/graph.rs) links package
workflow, dependencies, capabilities, and artifacts. Catalog entries own
requirements and compatibility. Wally and None are the supported workflows.

Where a workflow shows a captured review, the executor checks relevant file
identities and contents before writing. Checked replacements stage output.
Multi-file operations can report partial effects if an external tool or
write fails. See [file replacement](../src/file_replace.rs) and
[Upgrade planning](../src/commands/upgrade.rs).

## 4. Verification

[Repository CI](../.github/workflows/ci.yml) starts pull requests, pushes to
`main` and manual runs with `validate`. It tests routing and release recovery,
checks workflows with actionlint and checks local Markdown links and fragments
with lychee offline.

On pull requests and pushes, [routing](../scripts/ci_route.py) skips builds
only for edits to existing documents on the allowlist. These include
`AGENTS.md` and this file. Cargo excludes them from the package. Changes to
`README.md`, `CHANGELOG.md`, release notes or any unlisted file run full CI.
Renames, mixed changes and uncertain comparisons also run full CI.

Full CI tests the Windows CLI and core on stable and Rust `1.100.1`, tests core
on Windows with Rust `1.89` and runs core tests and Clippy on Linux. Windows
builds both Cargo archives in a fresh target directory. The Desktop job checks
the compiler against the `rproj` manifest minimum before installing both binaries
in isolation. Full pull request and push runs also check the official Wally
Package Types binary on Linux.

Full Desktop runs try to restore compiled dependencies. Only pushes to
`main` save new Desktop caches. A [PR cache](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#restrictions-for-accessing-a-cache)
would benefit only that PR. Repeated pushes after dependency changes may
rebuild dependencies until the merge.

On pull requests, `pr-checks` runs even if validation fails. It requires successful
validation and checks the results of the core, test, Wally, package and Desktop jobs.
All five groups must succeed for full CI or be skipped for documentation. Skipped
matrices report different names, so [branch protection](contributing.md#workflow-names)
uses the same two checks for both routes. Release verification still requires a
successful `package` job on the exact `main` push.

The weekly CI schedule checks only badge freshness. Manual CI runs include badges
and full Rust checks. Select the macOS option in **Run workflow** to include
macOS core tests and Clippy.

The separate [Dependency health workflow](../.github/workflows/dependency-health.yml)
checks the locked workspace weekly and on demand across all targets and features.
Its [configuration](../.github/deny.toml) includes transitive advisories.
Vulnerabilities, unsoundness and unknown Git or registry sources fail the audit.
Unmaintained crates appear as warnings in the log and successful run summary.
Manual runs also report duplicate versions. Review [maintenance warnings and
missing notices](../third-party/README.md#pending-notices) separately. The audit
sets no license policy. Keep the [release checks](releasing.md#maintainer-preparation).

Source tests cover command behavior and worker and filesystem boundaries.
Desktop tests cover workflow state and headless interaction. Real Windows
focus, clipboard delivery, browser handoff, and update interactions need
real-window evidence. The default test matrix leaves ignored installed-tool
cases out. See the [release audit](archive/release-audit.md) for dated evidence
and the [roadmap](plan.md#current-state) for the acceptance cadence.
