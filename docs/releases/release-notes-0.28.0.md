# rproj 0.28.0

Desktop now checks whether Windows can build an update before asking you
to restart. It checks the Windows SDK and compiles a small offline program
with Cargo. If a check fails, Desktop stays open so you can fix the issue
and retry. The check leaves your Rust toolchain unchanged.

## Before upgrading

Use Rust 1.100.1 or newer with MSVC and the Windows SDK for Desktop.
The CLI alone still supports Rust 1.89 with `--no-default-features`.

If you're upgrading from 0.27.0, check your toolchain first. That upgrade
uses the older updater. The new checks, progress display and recovery
controls apply to updates started from 0.28.0.

## What happens during an update

Save drafts, finish active work and stop Watch before restarting.
The update window shows elapsed time and the latest Cargo activity.
A quiet interval can mean a large package is still compiling.

If compilation fails and the original Desktop and CLI still work, Desktop
reopens with **Open log** and **Retry update**. If the pair cannot be
verified, follow the repair instructions for the original installation root.

## For rproj-core users

The Windows `self_update` API changed. `discover` now returns an optional
`Release` on success. Pass that release and the SDK check script to
`prepare`. `take_result` now returns an optional `Notice` with a message
and flags for retry and log access.
