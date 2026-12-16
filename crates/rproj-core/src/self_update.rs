//! Windows Desktop updates use the same crates.io package as the initial install.
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Deserialize;
use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const INDEX: &str = "https://index.crates.io/rp/ro/rproj";

mod readiness;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub version: Version,
    minimum_rust: Version,
}

impl std::fmt::Display for Release {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.version.fmt(f)
    }
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    vers: String,
    yanked: bool,
    rust_version: Option<String>,
}

fn latest(index: &str, current: &Version) -> Result<Option<Release>> {
    let mut newest = None;
    for line in index.lines().filter(|line| !line.is_empty()) {
        let entry: Entry = serde_json::from_str(line).context("Invalid crates.io index entry")?;
        ensure!(
            entry.name == "rproj",
            "Unexpected package in the rproj index"
        );
        let version = Version::parse(&entry.vers)?;
        if !entry.yanked
            && version.pre.is_empty()
            && version.build.is_empty()
            && &version > current
            && newest.as_ref().is_none_or(|(old, _)| &version > old)
        {
            newest = Some((version, entry.rust_version));
        }
    }
    let Some((version, declared)) = newest else {
        return Ok(None);
    };
    // Older releases declared only the CLI minimum in the crates.io index.
    let mut minimum_rust = Version::new(1, 100, 1);
    if let Some(mut value) = declared {
        if value.matches('.').count() == 1 {
            value.push_str(".0");
        }
        minimum_rust =
            minimum_rust.max(Version::parse(&value).context("Invalid Rust requirement")?);
    }
    Ok(Some(Release {
        version,
        minimum_rust,
    }))
}

pub fn discover() -> Result<Option<Release>> {
    let mut response = crate::release_http::get(INDEX, Duration::from_secs(10), 0)?;
    ensure!(
        response.status().is_success(),
        "crates.io returned {}",
        response.status()
    );
    let body = response
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_string()?;
    ensure!(!body.trim().is_empty(), "Empty crates.io index response");
    latest(&body, &Version::parse(env!("CARGO_PKG_VERSION"))?)
}

// Only Cargo's tracked crates.io pair may be updated. Source checkouts, path
// installs and copied executables must never redirect an update to another root.
fn install_root(exe: &Path) -> Result<PathBuf> {
    let bin = exe.parent().context("Missing executable directory")?;
    let root = bin.parent().context("Missing Cargo installation root")?;
    ensure!(
        bin.ends_with("bin")
            && exe.ends_with("rproj-desktop.exe")
            && bin.join("rproj.exe").is_file(),
        "Expected the Cargo-installed rproj pair"
    );
    let tracking: serde_json::Value =
        serde_json::from_reader(fs::File::open(root.join(".crates2.json"))?)?;
    let key = format!(
        "rproj {} (registry+https://github.com/rust-lang/crates.io-index)",
        env!("CARGO_PKG_VERSION")
    );
    let bins = tracking["installs"][&key]["bins"]
        .as_array()
        .context("This copy was not installed from crates.io")?;
    ensure!(
        ["rproj.exe", "rproj-desktop.exe"]
            .iter()
            .all(|name| bins.iter().any(|bin| bin.as_str() == Some(name))),
        "Cargo must own both rproj executables"
    );
    Ok(root.to_owned())
}

fn cargo() -> Result<PathBuf> {
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".cargo")));
    locate_cargo(&env::var_os("PATH").unwrap_or_default(), home.as_deref())
        .context("Cannot find cargo.exe. Install Rust and restart Desktop.")
}

fn locate_cargo(path: &std::ffi::OsStr, home: Option<&Path>) -> Option<PathBuf> {
    crate::inspection::find_on_path(path, "cargo", &[".exe"]).or_else(|| {
        home.map(|dir| dir.join("bin/cargo.exe"))
            .filter(|file| file.is_absolute() && file.is_file())
    })
}

pub fn installation_available() -> bool {
    env::current_exe()
        .ok()
        .and_then(|path| install_root(&path).ok())
        .is_some()
}

#[derive(Deserialize)]
pub struct Notice {
    pub message: String,
    pub retry: bool,
    pub log: bool,
}

pub fn take_result() -> Option<Notice> {
    let root = install_root(&env::current_exe().ok()?).ok()?;
    read_result(&root)
}

fn read_result(root: &Path) -> Option<Notice> {
    use std::io::Read;
    let read = |file: &Path| {
        let mut bytes = Vec::new();
        fs::File::open(file)?.take(8192).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    };
    let result = root.join("rproj-update-result.json");
    if result.is_file() {
        let bytes = read(&result).ok()?;
        let _ = fs::remove_file(result);
        return Some(serde_json::from_slice(&bytes).unwrap_or_else(|_| Notice {
            message:
                "Could not read the update result. Check the installed version and retry.".into(),
            retry: true,
            log: false,
        }));
    }
    // The updater embedded in 0.27.0 writes a plain text result.
    let file = root.join("rproj-update-result.txt");
    let message = String::from_utf8_lossy(&read(&file).ok()?).into_owned();
    fs::remove_file(file).ok()?;
    Some(Notice {
        message,
        retry: false,
        log: false,
    })
}

pub fn open_log() -> Result<()> {
    let log = install_root(&env::current_exe()?)?.join("rproj-update.log");
    ensure!(log.is_file(), "Update log is unavailable.");
    let windows = env::var_os("SystemRoot").context("Missing Windows directory")?;
    Command::new(Path::new(&windows).join("System32/notepad.exe"))
        .arg(log)
        .spawn()?;
    Ok(())
}

fn powershell() -> Result<PathBuf> {
    let windows = env::var_os("SystemRoot").context("Missing Windows directory")?;
    Ok(Path::new(&windows).join("System32/WindowsPowerShell/v1.0/powershell.exe"))
}

pub struct Prepared {
    root: PathBuf,
    cargo: PathBuf,
    toolchain: Option<String>,
    version: Version,
}

pub fn prepare(release: Release, sdk_check: &str) -> Result<Prepared> {
    let root = install_root(&env::current_exe()?)?;
    let cargo = cargo()?;
    let version = release.version;
    ensure!(
        version.pre.is_empty()
            && version.build.is_empty()
            && version > Version::parse(env!("CARGO_PKG_VERSION"))?,
        "Expected a newer published rproj version"
    );
    let toolchain = readiness::check(&root, &cargo, &release.minimum_rust, sdk_check)?;
    Ok(Prepared {
        root,
        cargo,
        toolchain,
        version,
    })
}

impl Prepared {
    pub fn restart(self, desktop_script: &'static str) -> Result<()> {
        ensure!(
            install_root(&env::current_exe()?)? == self.root,
            "The Cargo installation changed. Reopen Desktop."
        );
        let watch = directories::ProjectDirs::from("", "", "rproj")
            .context("Missing rproj data directory")?
            .data_local_dir()
            .join("watch");
        Command::new(powershell()?)
            .creation_flags(0x08000000)
            .current_dir(&self.root)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("{}\n{desktop_script}", include_str!("self_update.ps1")),
            ])
            .env_remove("PSModulePath")
            .env("RUSTUP_AUTO_INSTALL", "0")
            .env("RPROJ_UPDATE_CARGO", self.cargo)
            .env("RPROJ_UPDATE_TOOLCHAIN", self.toolchain.unwrap_or_default())
            .env("RPROJ_UPDATE_ROOT", &self.root)
            .env("RPROJ_UPDATE_WATCH", watch)
            .env("RPROJ_UPDATE_PARENT", std::process::id().to_string())
            .env("RPROJ_UPDATE_FROM", env!("CARGO_PKG_VERSION"))
            .env("RPROJ_UPDATE_TO", self.version.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Could not start the Cargo updater")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn consumes_failures_once_and_still_handles_the_legacy_updater() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("rproj-update-result.json");
        fs::write(&file, "{").unwrap();
        let broken = read_result(root).unwrap();
        assert!(broken.retry && !broken.log && !file.exists());
        fs::write(
            &file,
            r#"{"message":"Build failed","log":true,"retry":true}"#,
        )
        .unwrap();
        let notice = read_result(root).unwrap();
        assert!(notice.retry && notice.log);
        assert_eq!(notice.message, "Build failed");
        assert!(read_result(root).is_none());
        fs::write(root.join("rproj-update-result.txt"), "Installed").unwrap();
        assert_eq!(read_result(root).unwrap().message, "Installed");
        assert!(read_result(root).is_none());
    }

    #[test]
    fn cargo_can_be_on_path_with_a_separate_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let exe = dir.path().join("cargo.exe");
        fs::write(&exe, []).unwrap();
        let path = env::join_paths([Path::new("."), dir.path()]).unwrap();
        assert_eq!(locate_cargo(&path, Some(&cache)), Some(exe));
        assert_eq!(locate_cargo(".".as_ref(), Some(&cache)), None);
    }

    #[test]
    fn index_ignores_yanks_and_prereleases_and_never_downgrades() {
        let data = [
            ("0.29.0", false),
            ("0.31.0", true),
            ("0.30.0-beta.1", false),
            ("0.28.0", false),
        ]
        .map(|(vers, yanked)| json!({"name":"rproj","vers":vers,"yanked":yanked}).to_string())
        .join("\n");
        let newest = Version::new(0, 29, 0);
        assert_eq!(
            latest(&data, &Version::new(0, 27, 0)).unwrap(),
            Some(Release {
                version: newest.clone(),
                minimum_rust: Version::new(1, 100, 1)
            })
        );
        assert_eq!(latest(&data, &newest).unwrap(), None);
        assert!(latest("bad", &newest).is_err());
        let entry = json!({"name":"rproj","vers":"0.32.0","yanked":false,"rust_version":"1.101"});
        assert_eq!(
            latest(&entry.to_string(), &newest)
                .unwrap()
                .unwrap()
                .minimum_rust,
            Version::new(1, 101, 0)
        );
    }

    #[test]
    fn only_a_tracked_crates_io_pair_qualifies() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let desktop = bin.join("rproj-desktop.exe");
        fs::write(&desktop, []).unwrap();
        fs::write(bin.join("rproj.exe"), []).unwrap();
        assert!(install_root(&desktop).is_err());
        let tracking = dir.path().join(".crates2.json");
        for (source, bins, ok) in [
            (
                "path+file:///fixture",
                vec!["rproj.exe", "rproj-desktop.exe"],
                false,
            ),
            (
                "registry+https://github.com/rust-lang/crates.io-index",
                vec!["rproj.exe"],
                false,
            ),
            (
                "registry+https://github.com/rust-lang/crates.io-index",
                vec!["rproj.exe", "rproj-desktop.exe"],
                true,
            ),
        ] {
            let key = format!("rproj {} ({source})", env!("CARGO_PKG_VERSION"));
            fs::write(
                &tracking,
                json!({"installs":{key:{"bins":bins}}}).to_string(),
            )
            .unwrap();
            assert_eq!(install_root(&desktop).is_ok(), ok);
        }
    }
}
