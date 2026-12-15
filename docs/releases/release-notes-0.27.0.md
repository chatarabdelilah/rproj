# rproj 0.27.0

Cargo now installs Desktop and the CLI together on Windows. The two
executables sit side by side and include the matching core library.

```powershell
cargo install rproj
rproj app
```

Use Rust 1.99 or newer with MSVC and the Windows SDK. To build only the
CLI, run `cargo install rproj --locked --no-default-features` with Rust 1.89
or newer. Close any running copies before switching from an older version.
If an older launcher opens, check `where.exe rproj` and put Cargo's bin
directory first on your user PATH.

Desktop checks crates.io for new versions. Select **Update rproj**, save
drafts, finish active work, stop Watch and choose **Restart to update**.
Cargo compiles the chosen release before Desktop reopens. A live upgrade
between published versions remains unverified.

This release has no Windows installer or ZIP. The previous 0.26.0 ZIP
does not update itself. Install through Cargo once to switch.

The workspace uses `serde_json` 1.0.157 and replaces four yanked dependency versions.
