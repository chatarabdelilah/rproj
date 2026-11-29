# Windows installer and update acceptance

Record both versions, their Git commits, the installer SHA-256 values, and the
Windows version. Use distinct signed builds on a clean Windows x64 VM.

1. Install A as a standard user. Open the installed desktop launcher directly
   and run `rproj --version` and `rproj app` from a fresh terminal. Confirm Desktop
   can inspect a disposable project with the matching worker.
2. Repeat with a Cargo-installed CLI already on the user PATH. Verify command
   resolution points to the managed bundle and the Cargo executable is intact.
3. Publish B on the alpha release channel. In A, confirm the update arrow offers
   B. Check that active work, dirty drafts, and running Watch prevent unintended
   restart. With the window ready to close, use **Restart to update**.
4. Confirm both launch paths open B, the CLI reports B, Desktop reports a
   matching worker, and preferences and projects are intact.
5. Repeat with a tampered download and with a signed build that fails its
   bundled self-check. Verify A is still launchable and a valid retry succeeds.

Record automated tests and reviewed-head and merged-main CI separately from
these native checks. The public installer requires a trusted publisher signature
and timestamp on the installer and packaged executables.
