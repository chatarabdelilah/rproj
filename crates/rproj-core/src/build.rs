//! Place build requests shared by direct commands and the matching worker.
use std::{
    path::{Component, Path, PathBuf},
    str::FromStr,
    sync::atomic::{AtomicU8, Ordering},
};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

pub const PROJECT_FILE: &str = "default.project.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Rbxl,
    Rbxlx,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Rbxl => "rbxl",
            Self::Rbxlx => "rbxlx",
        }
    }
}

impl FromStr for Format {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        match value {
            "rbxl" => Ok(Self::Rbxl),
            "rbxlx" => Ok(Self::Rbxlx),
            _ => bail!("Choose \"rbxl\" or \"rbxlx\"."),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Consent {
    RecognizedOnly,
    Overwrite,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub project: PathBuf,
    pub output: Option<PathBuf>,
    pub format: Option<Format>,
    pub consent: Consent,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Destination {
    pub path: PathBuf,
    pub format: Format,
    pub used_folder_name: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedPlace {
    pub path: PathBuf,
    pub warning: Option<String>,
}

/// Private worker stdout. Rojo's output travels on a separate pipe.
#[doc(hidden)]
#[derive(Debug, Serialize, Deserialize)]
pub enum Report {
    Review(PathBuf),
    Saving,
    Saved(SavedPlace),
    Cancelled(String),
    Failed { message: String, uncertain: bool },
}

impl Request {
    pub fn destination(&self, name: Option<&str>) -> Result<Destination> {
        ensure!(
            self.project.is_absolute(),
            "Choose an absolute project folder."
        );
        if let Some(output) = &self.output {
            let format = output
                .extension()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse().ok())
                .context("Use a place path ending in \".rbxl\" or \".rbxlx\" for \"-o\".")?;
            ensure!(
                self.format.is_none_or(|f| f == format),
                "The \"--format\" value must match the extension of \"-o\"."
            );
            check_output(output)?;
            return Ok(Destination {
                path: self.project.join(output),
                format,
                used_folder_name: false,
            });
        }
        let format = self.format.unwrap_or_default();
        let extension = format.extension();
        let safe_name =
            |name: &&str| safe_component(name) && safe_component(&format!("{name}.{extension}"));
        let project_name = name.filter(safe_name);
        let stem = project_name.or_else(|| self.project.file_name()?.to_str().filter(safe_name))
            .context("Neither project nor folder name is safe for a place. Supply \"-o build/Game.rbxl\".")?;
        Ok(Destination {
            path: self
                .project
                .join("build")
                .join(format!("{stem}.{extension}")),
            format,
            used_folder_name: project_name.is_none(),
        })
    }
}

fn check_output(output: &Path) -> Result<()> {
    let invalid = "Choose a regular file path such as \"-o build/Game.rbxl\".";
    let text = output.to_str().context(invalid)?;
    ensure!(
        !text.ends_with(['/', '\\']) && !text.ends_with("/.") && !text.ends_with("\\."),
        invalid
    );
    for part in output.components() {
        match part {
            Component::Normal(name) => {
                ensure!(safe_component(name.to_str().context(invalid)?), invalid)
            }
            #[cfg(windows)]
            Component::Prefix(prefix) => ensure!(
                output.is_absolute() && matches!(prefix.kind(), std::path::Prefix::Disk(_)),
                invalid
            ),
            Component::RootDir => ensure!(output.is_absolute(), invalid),
            _ => {}
        }
    }
    Ok(())
}

// Reject device names even with an extension, and aliases Windows silently trims.
fn safe_component(name: &str) -> bool {
    if name.trim().is_empty()
        || name.ends_with(['.', ' '])
        || name.encode_utf16().count() > 255
        || name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return false;
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"))
        .is_some_and(|s| {
            matches!(
                s,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

/// One control per run. Cancellation and the final save compete for a single
/// transition so a late signal cannot change a successful result.
#[derive(Default)]
pub struct Control(AtomicU8);

impl Control {
    const RUNNING: u8 = 0;
    const CANCELLED: u8 = 1;
    const SAVING: u8 = 2;

    pub fn cancel(&self) -> bool {
        self.transition(Self::CANCELLED)
    }

    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == Self::CANCELLED
    }

    pub fn begin_save(&self) -> bool {
        self.transition(Self::SAVING)
    }

    fn transition(&self, state: u8) -> bool {
        self.0
            .compare_exchange(Self::RUNNING, state, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_safe_name_can_select_a_default() {
        let root = tempfile::tempdir().unwrap();
        let mut request = Request {
            project: root.path().join("Folder"),
            format: None,
            output: None,
            consent: Consent::RecognizedOnly,
        };
        for name in [
            None,
            Some(".."),
            Some("../escape"),
            Some("a\\b"),
            Some("NUL.txt"),
            Some("COM¹"),
            Some("bad."),
            Some(""),
            Some("a:b"),
        ] {
            let destination = request.destination(name).unwrap();
            assert!(destination.used_folder_name);
            assert_eq!(destination.path, request.project.join("build/Folder.rbxl"));
        }
        request.project = root.path().join("aux");
        assert!(request.destination(None).is_err());
        request.output = Some("../dist/World.rbxlx".into());
        assert_eq!(request.destination(None).unwrap().format, Format::Rbxlx);
        request.format = Some(Format::Rbxl);
        assert!(request.destination(None).is_err());
        for path in [
            "Game.txt",
            "a.rbxl/",
            "aux.rbxl",
            "a.rbxl:stream.rbxl",
            "file./a.rbxl",
        ] {
            request.output = Some(path.into());
            assert!(request.destination(None).is_err(), "{path}");
        }
    }
}
