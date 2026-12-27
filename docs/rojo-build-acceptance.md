# Rojo Build » Windows Acceptance

December 27, 2026. [Build](../README.md#build-a-place) is unreleased. The published
alpha remains `0.29.1`.

## Revision & Environment

Started at `c519372`. The first run exposed misleading Watch recovery guidance.
[The runtime correction](../src/background_watch/windows.rs) at `2700779` keeps
the same permission checks and tells Build users to check status and retry.
Repeated the CLI matrix, startup and recovery, native rebuilds, recognition failure
and automated checks with that revision. No dependency or version changes.

Windows `26H2` build `26300.10253`, NTFS, Rust and Cargo `1.100.1` (MSVC),
Clippy `0.1.100`, Rojo `7.7.0`, Lute `1.0.0` and Python `3.14.3`. Used installed
`rustfmt 1.8.0` from Rust `1.94.0` because the `1.100.1` toolchain lacked rustfmt.

Used disposable projects and process-local profile, temporary and application data
directories. Checked that both Windows known folders resolved inside the fixture
before starting rproj. Desktop and the CLI shared this isolated storage. Launched
the ordinary pair via `rproj app <project>` and checked the matching worker with
`rproj-desktop --self-check`. These native runs used no test worker bridge.

| Shared fixture | Evidence from both entry points |
| --- | --- |
| Plain Rojo with spaces and Japanese characters | Binary and XML in `build/`. Reopening retained recognition. |
| Recorded Wally project with a local dependency fixture | Inspection recognized the manifest, lock, alias and index. XML contained the dependency source. Removing the alias stopped both entry points without restoring it. |
| Separate `jest.project.json` | XML contained the main script and excluded the test-only marker. Missing or invalid `default.project.json` failed in the CLI even with a valid test project. |

## Direct Commands & File Safety

Ran from the project directory with standard input closed and the output streams
captured separately. Repeated both default formats with a CLI-only binary.

```powershell
rproj build --help
rproj build
rproj build --format rbxlx
rproj build -o ../artifacts/MyGame.rbxl
rproj build -o "../external place/名前 Game.rbxlx"
rproj build --overwrite
```

1. **Output** → Success returned `0`. Checked binary headers and end markers, parsed
   XML and checked source markers. Relative and absolute paths to the same external
   XML place worked across processes. Missing and unsafe names reported the folder
   fallback. The core test covered two unsafe names and explicit path recovery.
2. **Rejections** → An invalid format argument returned `2`. Conflicting format and
   extension, invalid paths, a source mount, a junction, a hard link, a locked
   destination, missing Rojo or mounts and Rojo rejection returned `1`. No success
   path was reported on failure. No tools or dependencies were installed.
3. **Consent** → Unfamiliar and modified files survived refusal with exit `1`.
   Reviewed retries with `--overwrite` worked. During real Rojo runs, creating,
   removing, editing or replacing the destination defeated earlier consent.
   A competing CLI could not claim the same place. Compared source and place bytes
   with the expected state after failures, cancellation, refusal and changes.
4. **Cleanup** → Holding a temporary file open during a conflict preserved the
   original cause and identified the remaining file. Interrupting the CLI during
   staging left the good place intact. A fresh process refused to replace a partial
   file without consent. Simulated interruption between moves by putting the old
   place at the observed `.previous` path. Even `--overwrite` stopped. Restoring it
   allowed a new build without consuming the stale temporary file.
5. **Recognition** → Fresh Desktop sessions rebuilt CLI output and the reverse
   worked after closing Desktop. Blocking the local records directory forced a
   warning after saving. CLI returned `0` with the warning on stderr. Desktop showed
   **Saved with a warning** and retained Explorer selection. Both saved binaries
   matched a direct `rojo build default.project.json -o reference.rbxl` byte for
   byte on the separate-test fixture. The next replacement required consent.

## Native Desktop & Watch

Sent targeted Windows mouse and keyboard events to real GPUI windows at
`1120 × 780` and `800 × 580` (96 DPI). Inspected the client area and output files.

1. **Overview** → Built binary, selected XML once, then built binary again.
   Both controls worked by mouse and keyboard at both sizes. Focus stayed visible
   through live resize. Success left collapsed Activity closed. Expanded Activity
   showed Rojo output, the result and the project.
2. **Review** → **Keep file** preserved the edited place. Changing it during the
   dialog defeated **Replace**. A fresh review allowed replacement. Failure opened
   Activity with retry guidance. Missing Rojo and a missing alias preserved files.
3. **Explorer** → Verified the selected XML and binary paths in Explorer only after
   choosing **Show in Explorer**. Moving a saved place first produced an explanation
   and the saved path. Switching projects retained the original Activity attribution
   and hid the reveal action.
4. **Cancellation** → Used real `Ctrl+C` in a private console during Rojo execution
   (exit `1`). For repeatable Desktop clicks, briefly suspended only the fixture's
   Rojo build child. Build was busy and **Cancel** worked with Activity collapsed
   and expanded. The child stopped, the temporary file disappeared and the previous
   place survived. Neither cancellation nor failure offered Explorer.
5. **Watch** → Ran `rproj watch start` on the plain project. Held the initial
   sourcemap process briefly to observe Preparing. Both entry points blocked
   Build and recovered when Watching. Checked the same live supervisor and session
   through success, failure and cancellation, including builds in another project.
   One status probe briefly showed Unresponsive. Build was disabled until the
   same owner responded again.
   Stopped only this fixture with `rproj watch stop` and verified Stopped with
   `rproj watch status`.

## Automated Checks & Limits

Ran the following locally. The CLI-only commands used a separate target directory.

```powershell
cargo fmt --all --check
cargo +1.100.1 build --frozen -p rproj --bins
cargo +1.100.1 build --frozen --no-default-features --all-targets
cargo +1.100.1 test --frozen --workspace
cargo +1.100.1 test --frozen --no-default-features
cargo +1.100.1 test --frozen --features desktop-tests --bin rproj-desktop
cargo +1.100.1 clippy --frozen --no-default-features --all-targets -- -D warnings
cargo +1.100.1 clippy --frozen --features desktop-tests --all-targets -- -D warnings
```

Formatting, builds and both Clippy checks passed. Workspace and CLI-only runs
each passed 791 tests with 22 ignored. Desktop passed 230. The ordinary suites
overlap. Four ignored tests passed separately with installed Rojo using
`cargo +1.100.1 test --frozen --bin rproj -- --ignored --test-threads=1` and
the following filters together...

- `real_rojo_places_and_restart_consent`
- `installed_rojo_keeps_updating_after_launcher_exit`
- `built_in_template_passes_every_real_rojo_validation_variant`
- `real_rojo_rejects_an_invalid_property_value`

These tests use isolated fixtures, including a test dispatcher for CLI execution.
Real Rojo checked all six template variants and rejected an invalid property.
Desktop Check ran a local Lute script. Test and `rproj test` gave TestEZ Studio
guidance. No Studio tests ran.

[Controlled file tests](../src/commands/build/files.rs) exercised missing output,
cancellation immediately before the save transition and rejection of cancellation
after it. [Executor tests](../src/commands/build/tests.rs) covered empty output and
cleanup after cancellation. [GPUI tests](../crates/rproj-desktop/src/workbench/ui_tests.rs)
checked disabled Cancel during saving and a late result after switching projects.
Exact instruction timing and power loss were not reproduced in a live window.
Other ignored tests, live package installation and opening places in Studio remain
unverified by this run.
