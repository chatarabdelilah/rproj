# Windows Cargo install and update acceptance

Record the Windows version, Cargo and Rust versions, both package versions,
and which checks actually ran. Use an isolated user profile and install root.

1. Install with `cargo install rproj --locked`. Confirm `cargo install --list`
   shows both binaries under rproj. Verify `rproj --version`, `rproj app`,
   direct Desktop launch and `rproj-desktop --self-check`.
2. Check that existing preferences and projects open. Check the update arrow
   against a newer published crates.io version. Confirm active work, drafts,
   uncertain teardown and Watch prevent restart.
3. Choose **Restart to update**. Observe build progress, relaunch, version and
   matching worker. Check Cargo tracking and verify preferences survived.
4. Force a compiler failure in a disposable profile. Check the failure message
   and log, then retry with a working compiler. Confirm a path install cannot
   replace a crates.io install through the update button.
5. In another empty root install with `--no-default-features` and verify
   CLI-only behavior. Confirm `rproj app` gives Cargo installation guidance.

The automated fixture runs real Cargo against two tiny offline packages.
Record live crates.io installation and real-window updates separately.

## Updater acceptance after 0.27.0

1. Run `scripts/test-cargo-update.ps1` under Windows PowerShell. It checks a
   custom root, registration and Watch refusal, split progress, failed
   compilation, diagnostics, the surviving pair, retry and repair guidance.
   Add `-Window` on an interactive Windows machine to exercise the update
   window and check that it relaunches the fixture Desktop after failure and
   success.
2. Check the readiness minimum against the Desktop CI toolchain whenever
   dependencies change. In an isolated candidate installation, simulate missing Cargo, an older
   compiler, a failed link and missing SDK tools using child environment
   overrides or fixtures. Confirm Desktop stays open with guidance. Restore
   the working environment, retry and repeat the restart safeguards above.
3. Check that progress names the latest activity and package when Cargo
   supplies one. Observe elapsed time during quiet periods. Confirm no
   percentage is shown. Check both versions after relaunch.
4. Fail compilation after readiness. Verify **Open log** works while offline,
   then restore connectivity and retry. Break pair verification separately.
   Expect a selectable repair command for the original root if ownership is
   clear. If launch alone fails, try **Reopen Desktop** without rebuilding.
5. When a newer release is available, start an isolated update from `0.29.1`
   with an older active compiler and a compatible MSVC toolchain installed.
   Verify that the update succeeds and the rustup default stays unchanged.

## Desktop Upgrade From `0.29.0` to `0.29.1`

On December 16, 2026, the owner confirmed that the built-in Desktop updater
successfully upgraded `0.29.0` to `0.29.1`. The update ran through the
`0.29.0` updater. Automatic toolchain selection first runs on updates
started from `0.29.1`.

During release preparation, the offline readiness test passed with Rust
`1.99.0` active and `1.100.1` installed. Separately, the Windows PowerShell
fixture `scripts/test-cargo-update.ps1 -Window` passed recovery and relaunch
checks with the toolchain override. Interactive failure recovery with a
published installation remains open.

## Published Upgrade From 0.28.0 to 0.29.0

On Windows build 26300 with PowerShell 7.7.0 and Rust and Cargo 1.100.1,
an isolated locked install of 0.28.0 from crates.io upgraded to 0.29.0.
The test used a disposable profile, install root, build directory and Watch
directory. It invoked `Invoke-RprojCargoUpdate` directly from the helper
whose contents matched the `0.28.0` tag.

The helper reported compilation, replacement and verification. Before and
after the upgrade, `rproj --version` reported the expected version, Desktop's
self-check confirmed the matching CLI and Cargo registered both executables.
Interactive progress, relaunch and recovery remain unverified.

## Published upgrade from 0.27.0 to 0.28.0

On Windows build 26300 with Windows PowerShell 5.1 and Cargo 1.100.1,
an isolated locked install of 0.27.0 from crates.io upgraded to 0.28.0
using `Invoke-RprojCargoUpdate` from the `v0.27.0` tag. The test used a
disposable install root, profile and Watch directory. Before and after the
upgrade, the CLI reported the expected version, Desktop's self-check verified
its version and matching worker, and Cargo registered both executables.

The test invoked the original helper directly. It did not exercise
interactive Desktop controls.
