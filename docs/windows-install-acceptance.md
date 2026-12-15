# Windows installer and update acceptance

Record both versions, their Git commits, the installer SHA-256 values, and the
Windows version. Use distinct builds on a clean Windows x64 VM. Test each
channel separately. For community builds record both pinned public keys,
verify the initial installer hash independently, and record Windows warnings.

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
these native checks. The Authenticode channel requires a trusted publisher signature
and timestamp on the installer and packaged executables. Community acceptance
also requires testing a missing manifest, a wrong key, a manifest replayed
from another version, replacement after download, and a successful upgrade
signed by the second pinned key. Verify neither channel accepts the other's assets.
