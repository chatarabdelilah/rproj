# Desktop Redesign Acceptance

On December 26, 2026, the M5.5 review covered the combined Windows workflows
from `2f767fa` and repeated affected checks with the integration fixes. The
published alpha remained `0.29.1`.

## Windows Checks

Real GPUI windows ran at `1120 × 780` and `800 × 580` with live resizing. Windows
used Dark and both displays reported 96 DPI. Disposable folders and separate
`desktop.json` files kept the review independent of personal projects. Launcher,
Saved Setups and Watch checks used a test build with redirected profile storage.
The final Saved Setups window used the regular Desktop binary with that worker.

1. **Home & Overview** → Checked empty and populated Home, `rproj app`, direct
   project launch, folder picker cancellation, missing folders, matching project
   names, diagnostics and configuration files. Reopening an ordinary Windows path
   kept one recent entry for the inspected folder and retained its namesake.
2. **Dependencies & Catalog** → Opened Promise, searched by free text, followed
   Wally and `wally.toml`, used Back and returned directly to the expanded package.
   The Windows clipboard contained the original four lines with `CRLF` endings.
   The browser opened the
   [Promise documentation](https://eryn.io/roblox-lua-promise/).
3. **Drafts & review** → Resumed a StyLua draft across navigation. Checked
   selection and confirmation in Machine Setup, New Project draft recovery,
   Saved Setups rename review, invalid Project Template JSON and Upgrade review.
   Dismissed confirmation dialogs without applying installations or upgrades.
4. **Operations** → Ran Check and a configured Lute test with explicit arguments.
   Verified TestEZ guidance, cancellation, failure opening Activity once and
   success with Activity collapsed. Watch kept its owner across a restart and
   a dismissed switch. Confirmed the switch and stopped the replacement.
   The installed tools included Lute `1.0.0` and Rojo `7.7.0`.
5. **Settings & navigation** → Checked fresh Dark, persisted System, Light, Dark
   and disabled notices, a read-only save failure and Retry. Checked notice
   timing, focus and attribution across projects. Resized Activity, traversed
   output by keyboard and returned focus with Escape. Opening Activity retained
   the workspace scroll position.

## Automated Checks

With Rust `1.100.1`, the workspace suite passed 776 tests and ignored 21. All
229 Desktop tests passed. GPUI simulated a 150% scale factor for Saved Setups
review in both themes and sizes with Activity open. The suite also checked
keyboard scrolling, focus return, project attribution and recent folder identity.

```powershell
cargo fmt --all --check
cargo +1.100.1 test --frozen --workspace
cargo +1.100.1 test --frozen --features desktop-tests --bin rproj-desktop
cargo +1.100.1 clippy --frozen --workspace --features desktop-tests --all-targets -- -D warnings
cargo +1.100.1 build --frozen -p rproj --bins
target/debug/rproj-desktop.exe --self-check
cargo +1.100.1 build --frozen --no-default-features --all-targets
```

## Unverified Checks

Actual high DPI, a fresh profile on Windows Light and live Windows theme switching
in System mode remain open. Studio execution, authenticated Open Cloud execution
and applying tool installations also remain unverified.
