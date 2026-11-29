# rproj 0.25.0

Public alpha for the CLI and core library. The matching Windows desktop
build is available as a CI artifact.

- Run TestEZ specs in Roblox Studio with TestEZ Companion. The default
  CLI and desktop test actions provide Studio guidance and exit with a
  nonzero status, avoiding Lute's successful zero-case result.
- For Lute-native tests, use **Run with arguments…** in the desktop or
  pass explicit arguments to the CLI, for example `rproj test -- tests`.
  The `tests` path scopes discovery to that directory.
- Generated TestEZ CI runs the quality gate. If an existing workflow
  intentionally runs Lute-native tests, retain an explicit Lute step
  when reviewing an upgrade. Jest runner behavior is unchanged.

Windows acceptance covered all three generated starter specs in TestEZ
Companion, default desktop Studio guidance, and a successful scoped
Lute-native case with readable Activity output. [PR #243](https://github.com/chatarabdelilah/rproj/pull/243)

The workspace RustSec audit found zero vulnerabilities and the same nine
dependency maintenance warnings recorded for 0.24.1.
