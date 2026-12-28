use std::{
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use rproj_core::build::PROJECT_FILE;
use serde_json::Value;

use crate::path_identity::identity;

const DIRECTORY_FLAGS: u32 = 0x0200_0000 | 0x0020_0000; // BACKUP_SEMANTICS | OPEN_REPARSE_POINT

// Walk from the volume down. Keep each directory open without delete sharing
// so another process cannot redirect a checked path while Rojo runs.
pub(super) fn directories(path: &Path, create: bool) -> Result<Vec<File>> {
    let mut pins = Vec::new();
    let mut dir = PathBuf::new();
    for component in path.components() {
        dir.push(component);
        if !matches!(component, Component::Normal(_)) {
            continue;
        }
        if identity(&dir, true)?.is_none() {
            ensure!(create, "Missing folder \"{}\".", dir.display());
            match fs::create_dir(&dir) {
                Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e.into()),
                _ => {}
            }
        }
        let pin = OpenOptions::new()
            .access_mode(1)
            .share_mode(3)
            .custom_flags(DIRECTORY_FLAGS)
            .open(&dir)
            .with_context(|| format!("Cannot protect folder \"{}\".", dir.display()))?;
        ensure!(
            pin.metadata()?.file_attributes() & 0x400 == 0,
            "Choose a folder without links or junctions. Check \"{}\".",
            dir.display()
        );
        pins.push(pin);
    }
    Ok(pins)
}

pub(super) fn project(root: &Path) -> Result<(File, Value)> {
    let path = root.join(PROJECT_FILE);
    ensure!(
        identity(&path, false)?.is_some(),
        "Run Build in a project containing \"default.project.json\"."
    );
    document(&path)
}

pub(crate) fn document(path: &Path) -> Result<(File, Value)> {
    let file = open_document(path, true)?;
    let value = parse_document(path, &file)?;
    Ok((file, value))
}

// Keep even a malformed mapping stable if the caller needs to fall back
// to the last verified paths while a conflicting operation runs.
pub(crate) fn serve_document(path: &Path, pins: Option<&mut Vec<File>>) -> Result<Value> {
    let file = open_document(path, pins.is_some())?;
    let result = parse_document(path, &file);
    if let Some(pins) = pins {
        pins.push(file);
    }
    result
}

fn open_document(path: &Path, pin: bool) -> Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode(if pin { 1 } else { 7 })
        .custom_flags(0x0020_0000)
        .open(path)
        .with_context(|| {
            format!(
                "Check \"{}\" and close any writer before retrying.",
                path.display()
            )
        })
}

fn parse_document(path: &Path, file: &File) -> Result<Value> {
    let document: Value = serde_json::from_reader(file)
        .with_context(|| format!("Fix the JSON in \"{}\" and retry.", path.display()))?;
    if !document["tree"].is_object() {
        return Err(<serde_json::Error as serde::de::Error>::custom(format!(
            "Add a valid \"tree\" to \"{}\".",
            path.display()
        ))
        .into());
    }
    Ok(document)
}

#[test]
fn passive_observation_allows_editor_writes_and_replacements() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(PROJECT_FILE);
    fs::write(&path, "{}").unwrap();
    let _observing = open_document(&path, false).unwrap();
    fs::write(&path, r#"{"tree":{}}"#).unwrap();
    fs::rename(&path, temp.path().join("old.project.json")).unwrap();
    fs::write(&path, r#"{"tree":{}}"#).unwrap();
    let _guarded = open_document(&path, true).unwrap();
    assert!(fs::write(&path, "{}").is_err());
}

// Resolve existing spellings (including DOS short names) before comparing the
// output with source mounts. Missing tails must also be protected for optional mounts.
pub(crate) fn resolved(path: &Path) -> Result<PathBuf> {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => ensure!(result.pop(), "Path goes above the volume root."),
            Component::Normal(name) => {
                result.push(name);
                match fs::symlink_metadata(&result) {
                    Ok(meta) => {
                        ensure!(
                            meta.file_attributes() & 0x400 == 0,
                            "Choose a path without links or junctions. Check \"{}\".",
                            result.display()
                        );
                        result = result.canonicalize()?;
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(e) => return Err(e.into()),
                }
            }
            _ => result.push(part),
        }
    }
    Ok(result)
}

pub(super) fn destination(root: &Path, output: &Path, tree: &Value) -> Result<PathBuf> {
    let resolved_output = resolved(output)?;
    for source in mounts(root, tree, true, &mut false)? {
        ensure!(
            !rproj_core::serve::synced(&resolved_output, &source),
            "Choose a place outside the Rojo source path \"{}\".",
            source.display()
        );
    }
    if root.join("wally.toml").try_exists()? {
        for package in rproj_core::inspect(root)?.packages {
            if package.realm != rproj_core::Realm::Dev {
                ensure!(
                    package.presence.state == rproj_core::PresenceState::Present,
                    "Restore the Wally dependency \"{}\" and retry the build.",
                    package.alias
                );
            }
        }
    }
    // Keep the ordinary drive path for Rojo and for display.
    let text = resolved_output
        .to_str()
        .context("Use a Unicode output path.")?;
    let drive = text.strip_prefix(r"\\?\").unwrap_or(text);
    ensure!(
        drive.as_bytes().get(1) == Some(&b':'),
        "Choose a place on a local drive."
    );
    Ok(PathBuf::from(drive))
}

fn mounts(
    root: &Path,
    tree: &Value,
    require_sources: bool,
    incomplete: &mut bool,
) -> Result<Vec<PathBuf>> {
    let mut sources = Vec::new();
    collect_mounts(root, &mut sources, tree, require_sources, incomplete)?;
    Ok(sources)
}

// A mounted project can map sources outside its own folder. Traverse its
// mappings once, including directory mounts with a default project. Rojo
// diagnoses recursive projects; a cycle must never recurse in rproj.
pub(crate) fn serve_mounts(
    project: &Path,
    tree: &Value,
    mut pins: Option<&mut Vec<File>>,
    require_sources: bool,
    projects: &mut Vec<PathBuf>,
) -> Result<(Vec<PathBuf>, bool)> {
    let mut incomplete = false;
    let mut seen = std::collections::HashSet::from([project.canonicalize()?]);
    let mut sources = mounts(
        project.parent().context("Missing Serve project folder.")?,
        tree,
        require_sources,
        &mut incomplete,
    )?;
    let mut pending = sources.clone();
    while let Some(path) = pending.pop() {
        crate::interrupt::check()?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let is_project = path
            .file_name()
            .is_some_and(|s| s.to_string_lossy().ends_with(".project.json"));
        if !path.try_exists()? {
            // Editors can replace a document in separate delete and
            // create operations. Keep watching the referenced pathname.
            if is_project {
                projects.push(path);
                incomplete = true;
            }
            continue;
        }
        if path.is_dir() {
            let default = path.join(PROJECT_FILE);
            if default.try_exists()? {
                pending.push(resolved(&default)?);
            } else {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    if entry.file_type()?.is_dir()
                        && entry.metadata()?.file_attributes() & 0x400 == 0
                    {
                        pending.push(entry.path());
                    }
                }
            }
            continue;
        }
        if !is_project {
            continue;
        }
        projects.push(path.clone());
        let doc = match serve_document(&path, pins.as_deref_mut()) {
            Ok(doc) => doc,
            // A malformed child must not hide valid edits in its parent or
            // siblings. Rechecks union these sources with the prior mapping.
            Err(error) if !require_sources && malformed(&error) => {
                incomplete = true;
                continue;
            }
            Err(error) => return Err(error),
        };
        let nested = mounts(
            path.parent().context("Missing nested project folder.")?,
            &doc["tree"],
            require_sources,
            &mut incomplete,
        )?;
        pending.extend(nested.iter().cloned());
        sources.extend(nested);
    }
    Ok((sources, incomplete))
}

pub(crate) fn malformed(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<serde_json::Error>()
        .is_some_and(|e| !e.is_io())
}

fn collect_mounts(
    root: &Path,
    sources: &mut Vec<PathBuf>,
    node: &Value,
    require_sources: bool,
    incomplete: &mut bool,
) -> Result<()> {
    let Some(node) = node.as_object() else {
        return Ok(());
    };
    for (name, value) in node {
        if name == "$path" {
            let optional = value.get("optional");
            let Some(mount) = optional.unwrap_or(value).as_str() else {
                ensure!(
                    !require_sources,
                    "Fix \"$path\" in the selected Rojo project."
                );
                *incomplete = true;
                continue;
            };
            let source = resolved(&root.join(mount))?;
            ensure!(
                !require_sources || optional.is_some() || source.try_exists()?,
                "Restore the missing Rojo source or dependency \"{mount}\" and retry."
            );
            sources.push(source);
        } else if !name.starts_with('$') {
            collect_mounts(root, sources, value, require_sources, incomplete)?;
        }
    }
    Ok(())
}
