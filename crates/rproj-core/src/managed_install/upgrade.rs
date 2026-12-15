use anyhow::{Context, Result, ensure};
use semver::Version;
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

const REPOSITORY: &str = "https://github.com/chatarabdelilah/rproj";
const RELEASES_API: &str = "https://api.github.com/repos/chatarabdelilah/rproj/releases";
const MAX_INSTALLER_BYTES: u64 = 128 * 1024 * 1024;
#[path = "manifest.rs"]
mod manifest;

const UPDATE_KEYS: &str = match option_env!("RPROJ_WINDOWS_UPDATE_KEYS") {
    Some(keys) => keys,
    None => "",
};
const PUBLISHER_PINS: &str = match option_env!("RPROJ_WINDOWS_PUBLISHER_PINS") {
    Some(pins) => pins,
    None => "",
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Channel {
    Authenticode,
    Community,
}

fn channel() -> Option<Channel> {
    if !PUBLISHER_PINS.is_empty() {
        Some(Channel::Authenticode)
    } else if !UPDATE_KEYS.is_empty() {
        Some(Channel::Community)
    } else {
        None
    }
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    channel: Channel,
}

impl Release {
    pub fn page(&self) -> String {
        format!("{REPOSITORY}/releases/tag/v{}", self.version)
    }

    fn filename(&self) -> String {
        let suffix = match self.channel {
            Channel::Authenticode => "setup",
            Channel::Community => "community-setup",
        };
        format!("rproj-{}-windows-x86_64-{suffix}.exe", self.version)
    }

    fn installer_url(&self) -> String {
        format!(
            "{REPOSITORY}/releases/download/v{}/{}",
            self.version,
            self.filename()
        )
    }

    fn verified_digest(&self) -> Result<Option<String>> {
        if self.channel == Channel::Authenticode {
            return Ok(None);
        }
        let mut response = crate::release_http::get(
            &format!("{}.manifest.json", self.installer_url()),
            Duration::from_secs(15),
            4,
        )?;
        ensure!(
            response.status().is_success(),
            "Update manifest download returned {}",
            response.status()
        );
        let body = response
            .body_mut()
            .with_config()
            .limit(4096)
            .read_to_string()?;
        manifest::verify(&body, &self.filename(), UPDATE_KEYS).map(Some)
    }
}

fn candidate(
    record: &Value,
    current: &Version,
    required: Option<Channel>,
) -> Result<Option<Release>> {
    if record["draft"].as_bool() != Some(false) || record["prerelease"].as_bool() != Some(true) {
        return Ok(None);
    }
    let Some(version) = record["tag_name"]
        .as_str()
        .and_then(|tag| tag.strip_prefix('v'))
        .and_then(|tag| Version::parse(tag).ok())
    else {
        return Ok(None);
    };
    if &version <= current || !version.pre.is_empty() || !version.build.is_empty() {
        return Ok(None);
    }
    let assets = record["assets"]
        .as_array()
        .with_context(|| format!("Release v{version} has an invalid asset list"))?;
    let uploaded = |name: &str| {
        assets.iter().any(|asset| {
            asset["name"].as_str() == Some(name) && asset["state"].as_str() == Some("uploaded")
        })
    };
    for channel in [Channel::Authenticode, Channel::Community] {
        if required.is_some_and(|expected| expected != channel) {
            continue;
        }
        let release = Release {
            version: version.clone(),
            channel,
        };
        let name = release.filename();
        if uploaded(&name)
            && (channel == Channel::Authenticode || uploaded(&format!("{name}.manifest.json")))
        {
            return Ok(Some(release));
        }
    }
    Ok(None)
}

pub fn discover(current: &str) -> Result<Option<Release>> {
    let current = Version::parse(current)?;
    let mut latest: Option<Release> = None;
    let mut invalid_release = None;
    for page in 1..=5 {
        let mut response = crate::release_http::get(
            &format!("{RELEASES_API}?per_page=100&page={page}"),
            Duration::from_secs(5),
            0,
        )?;
        ensure!(
            response.status().is_success(),
            "GitHub returned {}",
            response.status()
        );
        let body = response
            .body_mut()
            .with_config()
            .limit(8 * 1024 * 1024)
            .read_to_string()?;
        let records: Vec<Value> = serde_json::from_str(&body)?;
        for record in &records {
            match candidate(record, &current, channel()) {
                Ok(Some(release))
                    if latest
                        .as_ref()
                        .is_none_or(|previous| release.version > previous.version) =>
                {
                    latest = Some(release);
                }
                Ok(_) => {}
                Err(error) => invalid_release = Some(error),
            }
        }
        if records.len() < 100 {
            if latest.is_none()
                && let Some(error) = invalid_release
            {
                return Err(error);
            }
            return Ok(latest);
        }
    }
    anyhow::bail!("GitHub release history exceeds the discovery limit")
}

pub fn managed_root() -> Option<PathBuf> {
    let root = crate::managed_install::root()?;
    let active = crate::managed_install::active_bundle(&root).ok()?;
    let running = std::env::current_exe().ok()?;
    same_file::is_same_file(active.join("rproj-desktop.exe"), running)
        .unwrap_or(false)
        .then_some(root)
}

pub fn installation_available() -> bool {
    channel().is_some() && managed_root().is_some()
}

pub fn take_result() -> Option<String> {
    let file = managed_root()?.join("update-result.txt");
    let message = std::fs::read_to_string(&file).ok()?;
    std::fs::remove_file(file).ok()?;
    Some(message)
}

pub struct Prepared {
    digest: Option<String>,
    installer: tempfile::TempPath,
    version: Version,
    root: PathBuf,
}

impl Prepared {
    fn powershell(&self) -> Result<Command> {
        let windows = std::env::var_os("SystemRoot").context("Windows directory unavailable")?;
        let mut command = Command::new(
            Path::new(&windows).join("System32/WindowsPowerShell/v1.0/powershell.exe"),
        );
        command
            .creation_flags(0x08000000)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("upgrade.ps1"),
            ])
            // Windows PowerShell must load its own built-ins even when launched from pwsh.
            .env_remove("PSModulePath")
            .env_remove("RPROJ_SETUP_PARENT")
            .env_remove("RPROJ_SETUP_SHA256")
            .env("RPROJ_SETUP", &self.installer)
            .env("RPROJ_SETUP_VERSION", self.version.to_string())
            .env("RPROJ_SETUP_ROOT", &self.root)
            .env("RPROJ_SETUP_PINS", PUBLISHER_PINS);
        if let Some(digest) = &self.digest {
            command.env("RPROJ_SETUP_SHA256", digest);
        }
        Ok(command)
    }

    pub fn restart(self) -> Result<()> {
        ensure!(
            managed_root().as_ref() == Some(&self.root),
            "The active rproj installation changed. Reopen Desktop."
        );
        let mut command = self.powershell()?;
        let path = self.installer.keep()?;
        let result = command
            .env("RPROJ_SETUP_PARENT", std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Err(error) = result {
            let _ = std::fs::remove_file(path);
            return Err(error).context("Could not start the update installer");
        }
        Ok(())
    }
}

pub fn prepare(release: Release) -> Result<Prepared> {
    ensure!(
        channel() == Some(release.channel),
        "This build cannot install managed updates"
    );
    ensure!(
        release.version > Version::parse(env!("CARGO_PKG_VERSION"))?
            && release.version.pre.is_empty()
            && release.version.build.is_empty(),
        "Expected a newer rproj alpha release"
    );
    let root = managed_root().context("The active rproj installation changed")?;
    let digest = release.verified_digest()?;
    let directory = root.join("downloads");
    std::fs::create_dir_all(&directory)?;
    let mut installer = tempfile::Builder::new()
        .suffix(".exe")
        .tempfile_in(directory)?;
    let mut response =
        crate::release_http::get(&release.installer_url(), Duration::from_secs(180), 4)?;
    ensure!(
        response.status().is_success(),
        "Installer download returned {}",
        response.status()
    );
    copy_installer(response.body_mut().as_reader(), &mut installer)?;
    installer.as_file().sync_all()?;
    let prepared = Prepared {
        digest,
        installer: installer.into_temp_path(),
        version: release.version,
        root,
    };
    let output = prepared.powershell()?.output()?;
    ensure!(
        output.status.success(),
        "Installer verification failed. {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(prepared)
}

fn copy_installer(body: impl Read, destination: &mut impl Write) -> Result<()> {
    let written = io::copy(&mut body.take(MAX_INSTALLER_BYTES + 1), destination)
        .context("Installer download was interrupted")?;
    ensure!(
        written > 0 && written <= MAX_INSTALLER_BYTES,
        "Installer download has an invalid size"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_interrupted_body_cannot_be_prepared() {
        struct Disconnected;
        impl Read for Disconnected {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::ConnectionReset.into())
            }
        }
        let mut partial = Vec::new();
        let body = b"MZ".as_slice().chain(Disconnected);
        assert!(copy_installer(body, &mut partial).is_err());
        assert_eq!(partial, b"MZ");
        assert!(copy_installer(io::empty(), &mut partial).is_err());
    }

    #[test]
    fn selects_only_newer_published_alpha_installers() {
        let current = Version::parse("0.25.0").unwrap();
        let record = json!({
            "draft": false,
            "prerelease": true,
            "tag_name": "v0.26.0",
            "assets": [{"name": "rproj-0.26.0-windows-x86_64-setup.exe", "state": "uploaded"}],
        });
        assert!(
            candidate(&record, &current, None)
                .unwrap()
                .unwrap()
                .installer_url()
                .ends_with("/v0.26.0/rproj-0.26.0-windows-x86_64-setup.exe")
        );
        for (key, value) in [
            ("draft", json!(true)),
            ("prerelease", json!(false)),
            ("tag_name", json!("bad")),
            ("assets", json!([])),
        ] {
            let mut invalid = record.clone();
            invalid[key] = value;
            assert!(candidate(&invalid, &current, None).unwrap().is_none());
        }
        assert!(
            candidate(&record, &Version::parse("0.26.0").unwrap(), None)
                .unwrap()
                .is_none()
        );
        let mut malformed = record;
        malformed["assets"] = json!({});
        assert!(candidate(&malformed, &current, None).is_err());
    }

    #[test]
    fn community_requires_both_assets_and_never_replaces_authenticode() {
        let current = Version::parse("0.26.0").unwrap();
        let name = "rproj-0.27.0-windows-x86_64-community-setup.exe";
        let mut record = json!({
            "draft": false, "prerelease": true, "tag_name": "v0.27.0",
            "assets": [{"name": name, "state": "uploaded"}],
        });
        let select =
            |record: &Value| candidate(record, &current, Some(Channel::Community)).unwrap();
        assert!(select(&record).is_none());
        record["assets"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": format!("{name}.manifest.json"), "state": "uploaded"}));
        assert_eq!(select(&record).unwrap().filename(), name);
        assert!(
            candidate(&record, &current, Some(Channel::Authenticode))
                .unwrap()
                .is_none()
        );
        record["assets"][0]["name"] = json!("rproj-0.27.0-windows-x86_64-setup.exe");
        assert!(select(&record).is_none());
    }
}
