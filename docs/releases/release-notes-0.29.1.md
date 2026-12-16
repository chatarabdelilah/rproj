# rproj 0.29.1

Desktop can now update when your active Rust compiler is too old and you already
have a compatible toolchain installed. It keeps your rustup default unchanged.

## Upgrading From `0.29.0`

The version you open runs the updater. For this upgrade, make sure Desktop
can use Rust `1.100.1` or newer. Choose **Check for updates**, then **Update
rproj**. Save your work and stop Watch before choosing **Restart to update**.

## Updates Started From `0.29.1`

Desktop checks the active compiler first. If it is too old, Desktop tries
installed MSVC toolchains for its Windows architecture through rustup. It checks
compatible numbered releases from newest to oldest, then the stable channel.
The first toolchain that passes the offline build is used for this update only.

Desktop does not download a Rust toolchain. If none passes, check the error
message and retry after correcting the build environment.
