# Package Manager

This design targets Windows Desktop and existing rproj projects configured for
the public Wally registry. See the [roadmap](plan.md)
for delivery status. Existing direct commands and their output stay compatible.

## Discovery & Installation

Catalog opens with bundled results. Typing filters those locally. Only an explicit
**Search Wally** sends the query to the [public registry](https://github.com/UpliftGames/wally#registry-api).
Label the source and match guides by full package identity. Keep input, selection
and scroll position when returning from details. Example data follows.

```text
Catalog                                 [Back to Dependencies]
[ promise                         ]     [Search Wally]
[Bundled guides]  [Wally results]

evaera/promise        Curated guide     Promise for Luau
example/promise       Wally             A different package
```

Show loading, cancellation, no matches and failure separately. Keep bundled guides
available offline. Ignore stale responses after a new search or navigation.
Opening a result shows its description, full name, available stable versions,
curated guide when present and matching project declarations.

```text
[Back to results]   evaera/promise                   [Guide]
Promise for Luau
Example project     No direct dependency             [Install...]

Install evaera/promise
Version  [4.0.0 v]  Alias [promise        ]  Realm [Shared v]
Declaration         promise = "evaera/promise@=4.0.0"
Destination         Packages/
[Cancel]                                        [Prepare review]
```

Without a compatible project, explain how to open one. For an existing declaration,
offer **Manage dependency**. Suggest the catalog alias or a valid name derived from
the registry entry. Reject invalid aliases, Windows path conflicts and collisions
across realms. Reserve catalog aliases case-insensitively for their matching
package identities on new installations. Preserve existing forks. Route packages
owned by capabilities to the grouped editor. Validate placement for the
selected release. Require an existing
compatible mount for development packages. Never expose a development folder to
clients by adding a mount during installation.

## Dependencies & Review

```text
Dependencies           [Add package]  [View updates...]  [Restore...]
promise    evaera/promise    Shared
Declared   =4.0.0            Locked 4.0.0           Files present
[View in Catalog]  [Change version...]  [Update...]  [Remove...]

Review removal                                     Example project
Remove promise from shared dependencies
  wally.toml      Remove the direct declaration
  rproj.toml      Remove the saved selection
  wally.lock      Show each affected resolution
  Packages/       Remove the alias and show generated file changes
[Cancel]                                            [Remove...]

Confirm removal of promise from Example project?
[Keep]                                              [Remove]
```

Identify a dependency by project, realm and alias. Keep recorded choices,
declarations, resolutions and disk evidence distinct. Return focus to the
affected row or its nearest survivor. Keep the keyboard default on **Keep**.
The existing grouped editor continues to manage packages and capabilities.

| Operation | Review contract |
| --- | --- |
| Add | Verify the selected public release and pin it exactly. |
| Change version | Allow any stable version. Show an explicit downgrade warning and the exact pin. |
| Update | Reuse the current compatible and latest stable choices and requirement rules. |
| Remove | Remove one direct alias. Show retained transitive dependencies and protect feature requirements. |
| Restore | Repair missing generated files from a reproducible lock without changing declarations or resolutions. |

## Safety & Implementation

1. **Inspect** → Keep shared validation and planning in `rproj-core`. Use a matching
   private worker for bounded network and process work. Reject unsupported registries,
   unsafe layouts and ambiguous mappings with actionable explanations.
2. **Stage** → Reconstruct the baseline in temporary storage. Resolve the proposed
   manifest with Wally, recreate required empty directories, generate the Rojo
   sourcemap and run wally-package-types. Verify by replay. A missing or inconsistent
   lock cannot authorize restoration.
3. **Review** → Show blockers first. Preserve local edits, comments, unknown files
   and unrelated direct resolutions. Reconcile catalog selections by identity,
   including custom aliases. Keep registry-only dependencies in Wally. Preview
   necessary managed mount and CI changes. Protect enabled features such as Jest.
4. **Apply** → After confirmation, recheck inputs, tools, project ownership and
   proposed outputs under the mutation guard. Refuse stale plans and conflicting
   Watch or Serve activity. Preserve displaced originals and recovery information
   across interruption. Report incomplete work on restart.
5. **Verify** → Inspect again before reporting success. Ensure later grouped edits,
   Upgrade and Watch respect aliases and removals. Never rewrite user source.

## Delivery & Acceptance

| Milestone | Required evidence |
| --- | --- |
| M1. Design | Review these flows against current project inspection, composition and update behavior. |
| M2. Discovery | Exercise same-name results, registry-only entries, version filtering, offline use, cancellation, navigation and a live query. |
| M3. Installation | Verify aliases, valid and invalid realms, first installation, generated types, configuration and reproducible locks with real tools. |
| M4. Management | Check upgrades, downgrades, protected and last-alias removal, restore, stale plans, local edits, missing tools and interrupted operations. |
| M5. Acceptance | Record Windows window checks, keyboard focus, Unicode paths, restart, CLI compatibility, grouped editing, Upgrade, Watch and Serve conflicts, merged revisions and CI. |

Use disposable projects. Distinguish real tool runs and real windows from automated
fixtures. Record failures and unverified checks explicitly. Publishing, provider
migration, private registries and new public commands are outside this work.

## Discovery Evidence

On December 30, 2026, a Windows source build based on `da4ee86` ran in a real
`1120 × 780` GPUI window with separate preferences. Typing `promise` found one
bundled guide. **Search Wally** returned 84 packages at the time of the check.
The first run exposed details below the visible list. After the fix, expanding
a lower result brought its stable version into view. The curated
`evaera/promise` appeared first among same-name results. Paging forward and
back, opening its guide and pressing `Esc` preserved the query and expanded row.

The core test contacted the public registry separately. Desktop tests simulated
an offline response and cancellation. The existing Windows update worker
rejected a stale review and applied `Signals` version `2.0.3` in a disposable
project. This covered the existing update path.

## Installation Evidence

On December 30, 2026, a Windows source build based on `95cd0c9` opened a
disposable project in a real GPUI window with separate preferences. From
Catalog, **Search Wally** found `evaera/promise`. Choosing version `4.0.0`
and **Prepare review** opened the review. **Keep reviewing** left the
lockfile and package tree absent. Confirming the installation opened
Dependencies with `promise` expanded. The lock resolution and generated
alias matched the review. A later Windows check found that opening Jest
capabilities for the first time left Catalog covering the editor. The first
load now uses the same navigation as resuming the editor.

The [worker proof](../scripts/prove-reviewed-update-worker.py) used Wally
`0.3.2`, Rojo `7.7.0` and wally-package-types `1.6.2` on Windows. The
`install`, `first`, `server` and `dev` cases exercised custom alias `Async`,
generated type exports for Charm, an existing unrelated pin, first installation without a lock, server placement
and development placement. The worker refused a missing development mount
and an intervening edit to `rproj.toml`. These placement checks ran through
the private worker. Only the shared installation used the native window.
Controlled tests covered duplicate mounts, reserved aliases, catalog
records, registry-only records and grouped edits.

## Management Evidence

On December 30, 2026, a Windows source build based on `299adcb` ran in a
real `1120 × 780` GPUI window. **Change version** listed four stable Promise
releases. The downgrade review showed the exact pin. Pressing `Esc` left
`4.0.0` on disk. Confirming the downgrade installed `3.2.1` and preserved
the declaration comment. After moving the generated alias out of the
disposable project, Refresh showed missing files. **Restore files** recreated
the original bytes. Enter kept the removal review open without applying it.
Confirming removal preserved both TOML comments, the empty shared mount and
the root lock entry. After restart the grouped editor showed Promise unchecked.

A second project declared `Lib` and `Renderer`. Removing `Lib` kept
`jsdotlua/react@17.2.1` in the index as the review predicted. The remaining
`Renderer` alias still referenced `jsdotlua/react-roblox@=17.2.1`. A refresh
during Apply initially lost the surviving row. After the fix, the same
removal expanded `Renderer` and pressing Enter collapsed it. Running
`rproj upgrade --yes` after removal preserved both projects' manifests,
locks, project records and default Rojo files, plus the surviving alias.

The Windows [worker proof](../scripts/prove-reviewed-update-worker.py)
used a Unicode project path. It upgraded Signal from `1.5.0` to `2.0.3`,
downgraded it, restored an alias without changing the lock or either
manifest, and removed the last alias. A missing Wally executable, absent
lock, extra local file and simulated interrupted operation each prevented
the affected action. The installation cases also removed the custom
alias in each realm and regenerated a Rojo sourcemap. Automated tests
checked Jest and TestEZ protection, optional mounts, stale project selection,
server placement and recovery detection. No process was forcibly interrupted.

## Windows Acceptance

The first four milestones landed on `main` through the following PRs.
The table identifies each merged revision and its main CI run.

| Milestone | PR | Merge | Main CI run |
| --- | --- | --- | --- |
| Design | #300 | `da4ee86` | `52673308871` |
| Discovery | #301 | `95cd0c9` | `52729350009` |
| Installation | #302 | `299adcb` | `52843867325` |
| Management | #303 | `e850778` | `52887780432` |

The Windows checks above used separate preferences and disposable projects.
The CLI checks included `rproj info promise`, `rproj updates --json` and
`rproj upgrade --yes`. The update report returned no entries after the
last removal. The private reviewed worker uses protocol `3`. Install Desktop
and its matching CLI together.

The `dev` case uses a disposable Jest configuration with a separate
development mount. A modified production sourcemap blocked restoration.
The reproducible older production map was accepted for migration. The
restored alias matched its original bytes. The new map matched an independent
Rojo run against `jest.project.json`. The production tree stayed unchanged.
This checks package placement and generated files without executing Jest.

The [worker test](../src/workbench/reviewed_update/tests.rs) submits Apply
for a Unicode project path. It uses a controlled Watch session and an active
Serve reservation. Both refused the change before staging, identified the
conflicting operation and left the project unchanged. These checks use
Windows ownership locks without launching a live Watch or Studio session.
The interruption check simulates a retained recovery directory on reopen.
Network cancellation discards results immediately. A bounded HTTP read
already in progress can finish before another lookup starts.

Run the live worker checks from a Windows checkout with Python 3.11 or
newer and the project tools on PATH. Pass the built CLI and one case to
[the proof script](../scripts/prove-reviewed-update-worker.py). The cases
are `install`, `first`, `server`, `dev`, `manage` and `wally`.

```powershell
cargo build --locked --bin rproj
python -B scripts/prove-reviewed-update-worker.py target/debug/rproj.exe manage
```
