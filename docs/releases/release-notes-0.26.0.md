# rproj 0.26.0

Public alpha for the CLI, core library, and the portable Windows x64 desktop
bundle. Download the ZIP and its SHA-256 checksum from the release assets.
Extract the ZIP and open `rproj-desktop.exe`, or run `./rproj.exe app` from
the extracted folder. Keep the two executables together so Desktop can use
its matching CLI worker. Cargo remains available for CLI installation.

- The RP monogram appears in the Desktop sidebar and Windows app icon.
- **Copy output** in Desktop Activity copies the retained lines that match
  the current search, including source and stderr labels.
- Background Watch and managed workers use `process-wrap` 11.0.0.

This portable build is unsigned. To update, download and extract the next
release into a new folder. The public installer and one-click updates are
pending trusted Windows signing and a signed upgrade test.

Windows checks covered live Rojo Watch, Wally and Jest background recovery,
and managed activation in disposable fixtures. The workspace RustSec audit
found zero vulnerabilities and nine dependency maintenance warnings.
