//! Rojo session choices, live status and same-project compatibility.
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    num::NonZeroU16,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub project: PathBuf,
    pub port: Option<NonZeroU16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Status {
    pub project: PathBuf,
    pub address: SocketAddrV4,
    pub overridden_address: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Foreground,
    Background,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    Starting,
    Serving,
    Stopping,
    Stopped,
    Failed,
    Unresponsive,
}

/// A session may fail before the saved project yields an endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub mode: Mode,
    pub state: State,
    pub project: PathBuf,
    pub address: Option<SocketAddrV4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_port: Option<NonZeroU16>,
    pub message: String,
}

/// Desktop actions refer to the displayed owner, even across a project switch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub project: PathBuf,
}

impl Session {
    /// Retry the displayed endpoint, including records from earlier clients.
    pub fn port(&self) -> Option<NonZeroU16> {
        self.address.and_then(|a| NonZeroU16::new(a.port()))
    }

    pub fn identity(&self) -> Identity {
        Identity {
            id: self.id.clone(),
            project: self.project.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Status,
    Start {
        request: Request,
        previous: Option<Identity>,
    },
    Stop {
        owner: Identity,
        switch_to: Option<Request>,
    },
    Logs(Identity),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Report {
    Status(Option<Session>),
    Logs {
        owner: Identity,
        text: String,
    },
    SwitchBusy {
        owner: Identity,
        request: Request,
        port: u16,
        suggested: NonZeroU16,
    },
}

impl Request {
    pub fn resolve(&self, document: &Value) -> Result<Status> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Settings {
            serve_port: Option<u16>,
            serve_address: Option<String>,
        }
        let settings: Settings = Settings::deserialize(document)
            .context("Check \"servePort\" and \"serveAddress\" in the selected project.")?;
        let port = self
            .port
            .map(NonZeroU16::get)
            .or(settings.serve_port)
            .unwrap_or(34872);
        ensure!(
            port != 0,
            "Choose a port from 1 through 65535 with \"--port\"."
        );
        Ok(Status {
            project: self.project.clone(),
            address: SocketAddrV4::new(Ipv4Addr::LOCALHOST, port),
            overridden_address: settings.serve_address.filter(|s| s != "127.0.0.1"),
        })
    }
}

/// Use the filesystem's case and alias rules for saved project choices.
/// May open both paths, so call this away from the UI thread.
pub fn same_project(left: &Path, right: &Path) -> std::io::Result<bool> {
    if left == right {
        return Ok(true);
    }
    same_file::is_same_file(left, right)
}

/// Both paths must already have existing components and aliases resolved on Windows.
pub fn synced(output: &Path, source: &Path) -> bool {
    Path::new(&output.to_string_lossy().to_lowercase())
        .starts_with(source.to_string_lossy().to_lowercase())
}

/// Resolve the existing ancestor without creating the not-yet-owned suffix.
pub fn creation_identity(project: &Path) -> Result<PathBuf> {
    let mut ancestor = project;
    let mut suffix = Vec::new();
    loop {
        match ancestor.canonicalize() {
            Ok(mut resolved) => {
                for component in suffix.iter().rev() {
                    resolved.push(component);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                suffix.push(
                    ancestor
                        .file_name()
                        .context("Creation path has no existing ancestor")?
                        .to_owned(),
                );
                ancestor = ancestor.parent().context("Creation path has no parent")?;
            }
            Err(error) => return Err(error).context("Cannot resolve creation destination"),
        }
    }
}

fn overlaps_target(mounts: &[PathBuf], path: &Path) -> bool {
    let overlaps = |path: &Path| mounts.iter().any(|m| synced(path, m) || synced(m, path));
    overlaps(path) || creation_identity(path).is_ok_and(|target| overlaps(&target))
}

/// A separate project can still sync files restored by Watch or Test.
/// The caller supplies the canonical root. Each direct child may itself
/// be a junction, or may not have been created yet.
pub fn overlaps_preparation(mounts: &[PathBuf], project: &Path) -> bool {
    use crate::Realm;
    [Realm::Shared, Realm::Server, Realm::Dev]
        .iter()
        .map(|realm| project.join(realm.directory()))
        .chain(
            [
                "wally.lock",
                "sourcemap.json",
                "jest.project.json",
                "jest.config.json",
            ]
            .iter()
            .map(|name| project.join(name)),
        )
        .any(|path| overlaps_target(mounts, &path))
}

/// Configure and Upgrade can change files outside the dependency trees.
/// A custom project can mount an individual file or its parent directory.
pub fn overlaps_configuration(mounts: &[PathBuf], project: &Path) -> bool {
    [
        "rproj.toml",
        "wally.toml",
        "rokit.toml",
        "selene.toml",
        "stylua.toml",
        "default.project.json",
        ".gitignore",
        ".luaurc",
        "tests/.luaurc",
        ".vscode/settings.json",
        ".github/workflows/ci.yml",
        ".lute/check.luau",
        "testez.yml",
        "testez-companion.toml",
    ]
    .iter()
    .map(|name| project.join(name))
    .any(|path| overlaps_target(mounts, &path))
}

#[derive(Clone, Copy)]
pub enum Operation<'a> {
    Configure,
    Restore,
    Build(&'a Path),
}

pub fn check_operation(mounts: &[PathBuf], operation: Operation<'_>) -> Result<()> {
    let reason = match operation {
        Operation::Configure => "changing this project's configuration",
        Operation::Restore => "restoring this project's dependencies",
        Operation::Build(output) => {
            if !mounts.iter().any(|source| synced(output, source)) {
                return Ok(());
            }
            "building inside a synced path, or choose another output folder"
        }
    };
    anyhow::bail!(
        "Stop Serve before {reason}. Run \"rproj serve stop\" for background Serve or press Ctrl+C in the original Serve terminal."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn project_selection_uses_the_filesystems_case_rules() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("MainΣ.project.json");
        std::fs::File::create_new(&path).unwrap();
        assert!(same_project(&path, &path.canonicalize().unwrap()).unwrap());
        assert!(same_project(&path, &dir.path().join("missing.project.json")).is_err());
        for name in ["mainΣ.project.json", "Mainσ.project.json"] {
            let other = dir.path().join(name);
            match std::fs::File::create_new(&other) {
                Ok(_) => assert!(!same_project(&path, &other).unwrap()),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    assert!(same_project(&path, &other).unwrap());
                }
                Err(e) => panic!("{e}"),
            }
        }
    }

    #[test]
    fn previous_failed_session_retries_its_displayed_port() {
        let session: Session = serde_json::from_value(json!({
            "id": "previous", "mode": "Background", "state": "Failed",
            "project": "default.project.json", "address": "127.0.0.1:4002",
            "message": "Rojo exited."
        }))
        .unwrap();
        assert_eq!(session.port(), NonZeroU16::new(4002));
        assert!(session.suggested_port.is_none());
    }

    #[test]
    fn effective_endpoint_uses_only_the_session_override_or_saved_port() {
        let mut request = Request {
            project: "Lobby Room.project.json".into(),
            port: None,
        };
        assert_eq!(request.resolve(&json!({})).unwrap().address.port(), 34872);
        assert!(request.resolve(&json!({"servePort": 0})).is_err());
        assert!(request.resolve(&json!({"servePort": "other"})).is_err());
        let saved = json!({"servePort": 4001,"serveAddress":"0.0.0.0"});
        assert_eq!(request.resolve(&saved).unwrap().address.port(), 4001);
        request.port = NonZeroU16::new(4002);
        let status = request.resolve(&saved).unwrap();
        assert_eq!(status.address.to_string(), "127.0.0.1:4002");
        assert_eq!(status.overridden_address.as_deref(), Some("0.0.0.0"));
        assert_eq!(status.project, request.project);
    }
}
