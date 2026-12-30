# Rojo Serve » Windows Acceptance

December 30, 2026. [Serve](../README.md#serve-a-project-in-studio) is available
in Windows source builds. The published alpha remains `0.29.1`.

## Result & Limits

**Serving** confirms that the owned Rojo process is listening. On December 29,
the status appeared with Studio closed and the Rojo API reflected saved edits.
The [Studio plugin check](#studio-plugin-check) separately confirmed that a
saved edit reached the intended place.

Sign-out and reboot remain unverified. The expected result after each is a
stopped session until the user starts Serve. Independent listeners stood in
for servers owned by other tools. The VS Code extension itself was not tested.

## Studio Plugin Check

On December 30, 2026, we built the Windows CLI from `9ece346` with
`cargo +1.100.1 build --frozen --no-default-features --bin rproj` and ran
`rproj serve start` in a disposable project. Its `default.project.json` mapped
`S4Probe.luau` to `ReplicatedStorage.S4Probe`. Rojo `7.7.0` ran through Rokit.

1. **Connect** → The operator connected the Rojo plugin in a new unsaved
   Baseplate to `127.0.0.1:34872`. The module showed `return "READY-482"`.
2. **Save** → After the source file changed on disk, the operator read back
   `return "SYNCED-739"` in the same module without reconnecting. Windows showed
   Roblox Studio `0.751.0.7511605` connected to the same Rojo listener.
3. **Stop** → We confirmed the project and listener owner, then ran
   `rproj serve stop`. The `rproj serve status` command reported the session
   stopped and Windows confirmed the listener had released the port.

## Revisions & Isolation

The December 29 checks started at `3bde5e0` after foreground CLI `1e7c065` and
background control `e609993`. The acceptance changes at `41d622b` fix clipped log text and
clarify connection and Watch guidance. Rechecked affected behavior in native
windows and ran the repository checks on the corrected source.

Used Windows `26H2` build `26300.10253`, Rust and Cargo `1.100.1` (MSVC),
Clippy `0.1.100`, rustfmt `1.8.0` from Rust `1.94.0`, Lute `1.0.0` and
Python `3.14.3`. Tested Rojo `7.7.0` through Rokit and `7.7.1` directly.

All projects were disposable. The interactive runs used a temporary Desktop
preferences file and a matching CLI worker with the rproj and Watch storage
roots redirected to disposable directories in a local test build. This kept
Windows known folders out of the fixtures. The redirection was removed before
the standard builds, self-check and automated tests. The native runs did not
exercise normal profile discovery.

## Real Rojo & Direct Commands

Ran these commands separately with the saved default and custom projects.
Held the requested port and then the first suggested port with independent
listeners. Repeated the launches using the printed PowerShell retries...

```powershell
rproj serve
rproj serve --project "Lobby's Room.project.json"
rproj serve start --project "Lobby's Room.project.json"
rproj serve status
rproj serve logs
rproj serve stop
```

| Check | Observation |
| --- | --- |
| Redirected input and output | Both modes exited nonzero on conflict with no prompt. Executing the quoted retry kept the mode and file, including the space and apostrophe. |
| Binding | The default used `34872`. The custom project used its `servePort`. An explicit `--port` won for one session. The actual socket listened only on `127.0.0.1`. The network address override was explained and the file stayed unchanged. |
| Saved edits | Read the initial and changed module source through `/api/rojo` and `/api/read/<root>` in both modes. Both Rojo versions passed the installed-tool tests. |
| Control | A second start and `rproj serve stop` could not interrupt the foreground session. A Windows console `Ctrl+C` released the port for immediate background reuse. Checked status, logs and Stop from another folder. |
| Isolation | Independent listeners survived retries and shutdown. A fresh start returned to the saved port. Concurrent starts produced one owner. |

## Native Windows Desktop

Exercised real GPUI windows with Rojo `7.7.1` at `1120 × 780` and `800 × 580`
at 96 DPI, including resize, mouse clicks, keyboard navigation, focus and
dismissal. Reopening Desktop preserved the same background session.

| Interaction | Observation |
| --- | --- |
| Overview | Started the default and selected a custom file from the dropdown. Foreground details directed the user back to the terminal. Stop and switching were unavailable. |
| Connect | Checked **How to connect** with a custom port. **Copy address** matched the endpoint. Preserved all four existing clipboard text formats in memory and verified restoration byte for byte. |
| Conflict | **Retry** still reported the busy port. Taking the suggested port first repeated the conflict. Both a new suggestion and manual input worked. The original listeners survived. |
| Switch | Opening the second project and cancelling left the first session intact. Confirming by keyboard shut down the old process and released its listener before the replacement started. Activity retained the project names and ordered transitions. |
| Failure | Routine starts and stops left collapsed Activity closed. An induced Rojo exit expanded it. **View logs** matched `rproj serve logs` after trimming. The server stayed down until **Retry** created a new session. |

The original fixed height clipped the last line of the twelve-row log viewer.
The [layout regression](../crates/rproj-desktop/src/workbench/serve/tests.rs)
failed with that height and passed after the viewer sized itself to its rows.
Rechecked the final line with scrolling and `Ctrl+End` at both sizes.

## Compatibility & Controlled Failures

| Scenario | Direct commands | Desktop & matching worker |
| --- | --- | --- |
| Missing inputs | Missing Rojo, a source path and a Wally alias produced recovery guidance. Snapshots showed no repair or pin changes. Restored fixture inputs separately and started again. | A missing source failed. Restoring it and choosing **Retry** succeeded. |
| Watch | Started `rproj watch start` with prepared inputs. Stopped each service in turn while the other stayed active. Both `rproj watch` and `rproj watch start` refused required recovery during Serve. | Started Watch and stopped Serve independently. Missing lock data blocked Watch during Serve. Preparation now says it is preparing the sourcemap even when it reuses inputs. |
| Build | `rproj build` succeeded outside synced folders. `-o` into a custom mount failed even from another project. | A custom project synced `build` while the default synced `src`. Build refused that destination. An unrelated project built normally. |
| Check & Test | `lute run check` and `rproj test -- tests` passed with prepared inputs, including in an unrelated project. A missing lock blocked Test before restoration. | Check and Test with explicit arguments ran. Test requiring recovery explained the conflict. |
| Configuration & dependencies | `rproj configure stylua`, `rproj setup stylua` and `rproj upgrade --yes` refused changes during Serve. | Confirmed Upgrade and a package addition separately. Both stopped before writes. All 11 and 8 fixture files respectively retained their original hashes. The server stayed active. |

Paused the disposable background owner. Both interfaces reported it unresponsive.
Stop and duplicate startup were refused. Resuming recovered the same session.
After a forced Rojo exit, a replacement listener on the old port survived failed
Stop. [Controlled tests](../src/commands/serve/tests.rs) also covered stale
records, interrupted startup, unrelated listeners and launcher ancestry.
A vanished intermediate launcher can prevent ownership verification. Use
a directly verifiable Rojo executable in that case.

The real remap test protected the initial and observed nested mappings through
malformed saves. Earlier background testing at `e609993` observed Rojo `7.7.1`
retaining a nested remap while `7.7.0` kept the initial mapping. A valid mapping
replaced between 100 ms observations can be missed. Stop Serve before making
rapid mapping changes.

## Repository Checks

Ran Cargo `1.100.1` with `--frozen` for builds, tests, dependency inspection
and Clippy. Formatting used the installed rustfmt.

| Command or selection | Result |
| --- | --- |
| `cargo fmt --all --check` and `git diff --check` | Passed. |
| `cargo build -p rproj --bins` and `rproj-desktop --self-check` | Passed with a matching CLI. Inspected `rproj serve --help` and `rproj serve start --help`. |
| `cargo build --no-default-features --all-targets` and `cargo tree -p rproj --no-default-features -e normal,build` | Passed. No GPUI in the CLI dependency tree. |
| `cargo test --workspace` with and without `--no-default-features` | Each run passed 814 tests and ignored 25, excluding nested driver output. |
| `cargo test --features desktop-tests --bin rproj-desktop` | 237 passed. |
| `cargo clippy --no-default-features --all-targets -- -D warnings` and `cargo clippy --features desktop-tests --all-targets -- -D warnings` | Both passed. |

Separately ran `cargo test -p rproj --bin rproj commands::serve::tests::real_ -- --ignored --test-threads=1`.
All three selected tests passed on each Rojo version. The same command with
`commands::build::tests::real_rojo` passed on `7.7.1`. These seven executions
cover four distinct ignored cases. Other ignored tests remain unverified.
