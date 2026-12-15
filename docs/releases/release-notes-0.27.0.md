# rproj 0.27.0

This alpha adds a Windows x64 community installer for Desktop and its matching CLI. Both include the updated core library.

## Install on Windows

1. Download `rproj-0.27.0-windows-x86_64-community-setup.exe`. Windows may show **Unknown publisher** because this installer has no Authenticode signature. Verify its SHA-256 against an independently trusted copy before running it.
2. Open the installer once, including if you previously used the portable ZIP. It adds the launchers to the front of your user PATH. Existing Cargo files stay in place.
3. Open `%LOCALAPPDATA%\rproj\bin\rproj-desktop.exe` or run `rproj app` in a new terminal.

For future releases, use **Check for updates** and select **Update rproj** when a newer version appears. Desktop verifies the project signature and installer hash. Save drafts, finish active work and stop Watch before choosing **Restart to update**.

**Experimental update support.** The full Windows A-to-B upgrade was skipped for this alpha. The first release trusts one project key. Losing that key would require a manual reinstall. There is no automatic uninstaller.

## Other options

For portable use, extract `rproj-0.27.0-windows-x86_64.zip` and keep both executables together. Portable copies open the release page for updates. `cargo install rproj` installs the CLI only.

The release updates `serde_json` to 1.0.157 and replaces four yanked dependency versions. The workspace audit found zero vulnerabilities and nine maintenance warnings.
