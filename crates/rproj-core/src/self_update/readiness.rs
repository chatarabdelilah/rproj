use super::*;
use anyhow::bail;
use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
use tokio::io::AsyncReadExt;

pub(super) fn check(root: &Path, cargo: &Path, minimum: &Version, sdk_check: &str) -> Result<()> {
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
    tokio::runtime::Builder::new_current_thread().enable_all().build()?.block_on(async {
        let diagnostics = run(root, cargo, |cmd| {
            cmd.args(["build", "--release", "--offline", "--color", "never", "--manifest-path"])
                .arg(&manifest).arg("--target-dir").arg(dir.path().join("target"));
        }).await.context("Cannot run Cargo. Check Rust and Cargo, then retry.")?;
        if let Some(output) = diagnostics {
            bail!("{}", guidance(&output, minimum));
        }
        let diagnostics = run(root, &shell, |cmd| {
            cmd.env_remove("PSModulePath").args(["-NoProfile", "-NonInteractive", "-Command", sdk_check]);
        }).await.context("Cannot start Windows PowerShell to check the Windows SDK.")?;
        if diagnostics.is_some() {
            bail!("Cannot find the Windows SDK resource compiler. Install the Windows SDK with MSVC, then retry.");
        }
        Ok(())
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
    configure: impl FnOnce(&mut tokio::process::Command),
) -> Result<Option<String>> {
    let mut command = CommandWrap::with_new(exe, |cmd| {
        cmd.current_dir(root)
            .env("RUSTUP_AUTO_INSTALL", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        configure(cmd);
    });
    command.wrap(KillOnDrop).wrap(JobObject).wrap(CreationFlags(
        windows::Win32::System::Threading::CREATE_NO_WINDOW.0,
    ));
    let mut child = command.spawn()?;
    let mut pipe = child
        .stderr()
        .take()
        .context("Missing readiness diagnostics")?;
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
    if status.success() {
        Ok(None)
    } else {
        Ok(Some(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_old_rust_from_linker_failures() {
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
