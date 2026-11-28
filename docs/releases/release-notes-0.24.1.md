# rproj 0.24.1

Public alpha patch for the CLI and core library. The matching Windows desktop
build is available as a CI artifact.

- Project Tool Setup uses qualified Rokit repository sources for Rojo, Wally,
  Wally Package Types, and Selene. Existing executable pin names are preserved.
  [PR #239](https://github.com/chatarabdelilah/rproj/pull/239)
- Desktop Activity shows plain text from workers. Lute test summaries remain
  readable when terminal formatting sequences cross output reads.
  [PR #240](https://github.com/chatarabdelilah/rproj/pull/240)

Windows acceptance covered reviewed Wally and Rokit updates, scoped Custom Test,
plain-text Activity output, Watch persistence and stop after reopening the desktop,
Copy Source through the Windows clipboard, and Catalog opening the default browser.

Lute 1.0.0 can discover bundled dependency tests when run from the project root.
For project tests under `tests/`, pass `tests` as a separate argument in Custom
Test, or run `rproj test -- tests` from the terminal.

The workspace RustSec audit found zero vulnerabilities and the same nine
dependency maintenance warnings recorded for 0.24.0.
