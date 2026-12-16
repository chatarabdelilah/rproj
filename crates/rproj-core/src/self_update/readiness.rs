use super::*;
use anyhow::bail;
use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
use tokio::io::AsyncReadExt;

fn incompatible(output: &str) -> bool {
    output.contains("requires rustc")
        || output.contains("edition2024")
        || output.contains("older than the `2024` edition")
        || (output.contains("rustc ") && output.contains("is not supported"))
}

fn candidates(list: &str, minimum: &Version) -> Vec<String> {
    let arch = match env::consts::ARCH {
        "x86" => "i686",
        arch => arch,
    };
    let host = format!("-{arch}-pc-windows-msvc");
    let mut versions = list
        .lines()
        .filter_map(|line| line.split_whitespace().next()?.strip_suffix(&host))
        .filter_map(|name| Version::parse(name).ok())
        .filter(|v| v >= minimum && v.pre.is_empty() && v.build.is_empty())
        .collect::<Vec<_>>();
    versions.sort_unstable_by(|a, b| b.cmp(a));
    let mut names: Vec<_> = versions.iter().map(|v| format!("{v}{host}")).collect();
    let stable = format!("stable{host}");
    if list.split_whitespace().any(|name| name == stable) {
        names.push(stable);
    }
    names
}

pub(super) fn check(
    root: &Path,
    cargo: &Path,
    minimum: &Version,
    sdk_check: &str,
) -> Result<Option<String>> {
    let dir = tempfile::tempdir()
        .context("Cannot create a temporary build directory. Check TEMP and free space.")?;
    let manifest = dir.path().join("Cargo.toml");
    // Cargo checks the effective compiler, including configured RUSTC and rustup overrides.
    fs::write(
        &manifest,
        format!(
            "[workspace]\n[package]\nname = 'rproj-readiness'\nversion = '0.0.0'\nedition = '2024'\nrust-version = '{minimum}'\n[[bin]]\nname = 'probe'\npath = 'probe.rs'\n"
        ),
    )?;
    fs::write(
        dir.path().join("probe.rs"),
        r#"
        #[cfg(not(all(windows, target_env = "msvc")))]
        compile_error!("rproj requires a Windows MSVC target");
        fn main() { println!("ready"); }
    "#,
    )?;
    let shell = powershell()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let probe = |toolchain: Option<String>| {
        let manifest = &manifest;
        let dir = &dir;
        run(root, cargo, false, move |cmd| {
            if let Some(name) = toolchain {
                cmd.env("RUSTUP_TOOLCHAIN", name);
            }
            cmd.args([
                "build",
                "--release",
                "--offline",
                "--color",
                "never",
                "--manifest-path",
            ])
            .arg(manifest)
            .arg("--target-dir")
            .arg(dir.path().join("target"));
        })
    };
    runtime.block_on(async {
        let mut selected = None;
        let (ok, output) = probe(None).await.context("Cannot run Cargo. Check Rust and Cargo, then retry.")?;
        if !ok {
            let rustup = cargo.with_file_name("rustup.exe");
            let mut reason = guidance(&output, minimum);
            if incompatible(&output) && rustup.is_file()
                && let Ok((true, list)) = run(root, &rustup, true, |cmd| {
                    cmd.args(["toolchain", "list"]);
                }).await
            {
                for name in candidates(&list, minimum) {
                    let (ok, diagnostics) = probe(Some(name.clone())).await?;
                    if ok {
                        selected = Some(name);
                        break;
                    }
                    if !incompatible(&diagnostics) {
                        reason = guidance(&diagnostics, minimum);
                    }
                }
            }
            if selected.is_none() {
                bail!("{reason}");
            }
        }
        let (ok, _) = run(root, &shell, false, |cmd| {
            cmd.env_remove("PSModulePath").args(["-NoProfile", "-NonInteractive", "-Command", sdk_check]);
        }).await.context("Cannot start Windows PowerShell to check the Windows SDK.")?;
        if !ok {
            bail!("Cannot find the Windows SDK resource compiler. Install the Windows SDK with MSVC, then retry.");
        }
        Ok(selected)
    })
}

fn guidance(stderr: &str, minimum: &Version) -> String {
    if stderr.contains("linking with")
        || stderr.contains("linker ")
        || stderr.contains("MSVC target")
        || stderr.contains("LNK")
    {
        return "Cannot link a Windows program. Check the Rust MSVC target, Visual C++ build tools and Windows SDK, then retry.".into();
    }
    let reason = stderr
        .lines()
        .find(|line| {
            line.starts_with("error:") || line.contains("rustc ") || line.contains("toolchain")
        })
        .unwrap_or("Cargo could not build the test program.")
        .chars()
        .take(180)
        .collect::<String>();
    format!("Check Rust {minimum} or newer and Cargo, then retry. {reason}")
}

// Drain diagnostic output even past the limit so a noisy compiler cannot block the probe.
async fn run(
    root: &Path,
    exe: &Path,
    stdout: bool,
    configure: impl FnOnce(&mut tokio::process::Command),
) -> Result<(bool, String)> {
    let mut command = CommandWrap::with_new(exe, |cmd| {
        cmd.current_dir(root)
            .env("RUSTUP_AUTO_INSTALL", "0")
            .stdin(Stdio::null())
            .stdout(if stdout {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(if stdout {
                Stdio::null()
            } else {
                Stdio::piped()
            });
        configure(cmd);
    });
    command.wrap(KillOnDrop).wrap(JobObject).wrap(CreationFlags(
        windows::Win32::System::Threading::CREATE_NO_WINDOW.0,
    ));
    let mut child = command.spawn()?;
    let mut pipe: Box<dyn tokio::io::AsyncRead + Unpin + Send> = if stdout {
        Box::new(child.stdout().take().context("Missing toolchain list")?)
    } else {
        Box::new(
            child
                .stderr()
                .take()
                .context("Missing readiness diagnostics")?,
        )
    };
    let reader = tokio::spawn(async move {
        let mut bytes = Vec::new();
        (&mut pipe).take(65536).read_to_end(&mut bytes).await?;
        tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await?;
        Ok::<_, std::io::Error>(String::from_utf8_lossy(&bytes).into_owned())
    });
    let status = match tokio::time::timeout(Duration::from_secs(45), child.wait()).await {
        Ok(status) => status?,
        Err(_) => {
            child.start_kill()?;
            child.wait().await?;
            bail!("Readiness check timed out. Check for busy build tools and retry.");
        }
    };
    drop(child);
    let output = reader.await??;
    Ok((status.success(), output))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_newest_compatible_native_release_then_stable() {
        let host = match env::consts::ARCH {
            "x86" => "i686",
            arch => arch,
        };
        let suffix = format!("{host}-pc-windows-msvc");
        let list = format!(
            "stable-{suffix}\n1.99.0-{suffix} (active, default)\n1.100.1-{suffix}\n1.102.0-{suffix}\nnightly-{suffix}\n1.104.0-x86_64-pc-windows-gnu"
        );
        assert_eq!(
            candidates(&list, &Version::new(1, 100, 1)),
            [
                format!("1.102.0-{suffix}"),
                format!("1.100.1-{suffix}"),
                format!("stable-{suffix}")
            ]
        );
    }

    #[test]
    #[ignore = "Requires Rust 1.99 as default and Rust 1.100.1 installed via rustup"]
    fn retries_old_default_with_installed_rust() {
        let root = tempfile::tempdir().unwrap();
        let selected = check(
            root.path(),
            &cargo().unwrap(),
            &Version::new(1, 100, 1),
            "exit 0",
        )
        .unwrap();
        assert!(selected.is_some());
    }
    #[test]
    fn distinguishes_old_rust_from_linker_failures() {
        assert!(incompatible("feature `edition2024` is required"));
        assert!(incompatible("rproj-readiness requires rustc 1.100.1"));
        assert!(!incompatible("error: linker `link.exe` not found"));
        let minimum = Version::new(1, 100, 1);
        let message = guidance("error: rustc 1.99.0 is not supported", &minimum);
        assert!(message.contains("1.100.1") && message.contains("1.99.0"));
        assert!(guidance("error: linker `link.exe` not found", &minimum).contains("Windows SDK"));
    }
    #[test]
    fn offline_build_rejects_missing_cargo_old_rust_and_failed_sdk_check() {
        let root = tempfile::tempdir().unwrap();
        let floor = Version::new(1, 89, 0);
        assert!(
            check(
                root.path(),
                &root.path().join("missing.exe"),
                &floor,
                "exit 0"
            )
            .is_err()
        );
        let sdk = check(root.path(), &cargo().unwrap(), &floor, "exit 1").unwrap_err();
        assert!(sdk.to_string().contains("Windows SDK"));
        check(
            root.path(),
            &cargo().unwrap(),
            &Version::new(1, 89, 0),
            "exit 0",
        )
        .unwrap();
        let err = check(
            root.path(),
            &cargo().unwrap(),
            &Version::new(999, 0, 0),
            "exit 0",
        )
        .unwrap_err();
        assert!(err.to_string().contains("999.0.0"));
    }
}
