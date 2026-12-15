# rproj 0.29.0

Cargo now checks that you have Rust 1.100.1 or newer before it builds
rproj. This prevents a build failure deep in GPUI on older compilers.
The same minimum applies to CLI-only installs with `--no-default-features`.

## Upgrade on Windows

Check your active compiler with `rustc --version`. If you use rustup and
your compiler is older, run these commands to install both programs
without changing your default toolchain.

```powershell
rustup toolchain install 1.100.1
cargo +1.100.1 install rproj --locked
```

Desktop also requires the MSVC build tools and Windows SDK. If you update
from within Desktop, its Cargo process needs a compatible active compiler.

## CLI and library compatibility

If you need to stay on Rust 1.89, you can still install the previous CLI
with `cargo install rproj --version 0.28.0 --locked --no-default-features`.
The `rproj-core` library continues to support Rust 1.89.
