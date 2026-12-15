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
