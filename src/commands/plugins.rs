//! Read-only Studio plugin scan. Only the explicit check queries GitHub.
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use rproj_core::plugins::{self, Folder, Inventory, LocalFile, Releases};
use sha2::{Digest, Sha256};

use crate::cli::PluginCommand;
use crate::steps::studio_plugin::studio_plugins_dir;

#[cfg(windows)]
const REPARSE_POINT: u32 = 0x400;
#[cfg(windows)]
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
#[cfg(windows)]
const SHARE_READ: u32 = 1;

fn checksum(path: &Path) -> io::Result<String> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Never follow a replacement link. Deny writes and replacement until
        // the digest and final metadata have both been checked.
        options
            .share_mode(SHARE_READ)
            .custom_flags(OPEN_REPARSE_POINT);
    }
    let mut file = options.open(path)?;
    let before = file.metadata()?;
    if !before.is_file() {
        return Err(io::Error::other("Expected a regular plugin file."));
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if before.file_attributes() & REPARSE_POINT != 0 {
            return Err(io::Error::other("Cannot verify a linked plugin file."));
        }
    }
    let mut hash = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut size = 0;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        size += count as u64;
        if size > before.len() {
            return Err(io::Error::other("File grew during verification."));
        }
    }
    let after = fs::symlink_metadata(path)?;
    if !after.is_file()
        || size != before.len()
        || size != after.len()
        || before.modified()? != after.modified()?
    {
        return Err(io::Error::other("File changed during verification."));
    }
    let mut digest = String::with_capacity(64);
    for byte in hash.finalize() {
        write!(digest, "{byte:02x}").unwrap();
    }
    Ok(digest)
}

#[cfg(windows)]
fn local_folder(path: &Path) -> Result<Vec<fs::File>, Folder> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::path::{Component, Prefix};
    use winsafe::co::DRIVE;

    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    // Reject UNC and device paths before querying the filesystem. Check
    // each component before traversing it, including redirected parents.
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(Folder::Nonlocal);
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return Err(Folder::Nonlocal);
    };
    let root = format!("{}:\\", char::from(letter));
    if parts.next() != Some(Component::RootDir)
        || !matches!(
            winsafe::GetDriveType(Some(&root)),
            DRIVE::FIXED | DRIVE::REMOVABLE | DRIVE::RAMDISK
        )
    {
        return Err(Folder::Nonlocal);
    }
    let mut current = std::path::PathBuf::from(prefix.as_os_str());
    current.push(r"\");
    // Keep every checked directory open without delete sharing through
    // enumeration and hashing. Validate the handle before descending.
    let mut guards = Vec::new();
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(Folder::Nonlocal);
        };
        current.push(name);
        let directory = fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
            .open(&current)
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => Folder::Missing,
                _ => Folder::Unreadable,
            })?;
        let meta = directory.metadata().map_err(|_| Folder::Unreadable)?;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return Err(Folder::Nonlocal);
        }
        if !meta.is_dir() {
            return Err(Folder::Unreadable);
        }
        guards.push(directory);
    }
    Ok(guards)
}

fn scan(path: &Path, check: bool) -> (Folder, Vec<LocalFile>) {
    let mut files = Vec::new();
    #[cfg(windows)]
    let _guards = match local_folder(path) {
        Ok(guards) => guards,
        Err(status) => return (status, files),
    };
    let directory = match fs::read_dir(path) {
        Ok(directory) => directory,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Folder::Missing, files),
        Err(_) => return (Folder::Unreadable, files),
    };
    let mut folder = Folder::Scanned;
    for item in directory {
        let Ok(item) = item else {
            folder = Folder::Incomplete;
            continue;
        };
        let Ok(name) = item.file_name().into_string() else {
            folder = Folder::Incomplete;
            continue;
        };
        if !plugins::plugin_file(&name) {
            continue;
        }
        let kind = item.file_type();
        if kind.as_ref().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let regular = kind.is_ok_and(|t| t.is_file());
        #[cfg(windows)]
        let regular = regular
            && item.metadata().is_ok_and(|meta| {
                use std::os::windows::fs::MetadataExt;
                meta.file_attributes() & REPARSE_POINT == 0
            });
        let sha256 = if regular && check {
            checksum(&item.path()).ok()
        } else {
            None
        };
        files.push(LocalFile {
            name,
            unreadable: !regular || (check && sha256.is_none()),
            sha256,
        });
    }
    (folder, files)
}

fn collect(check: bool) -> Result<Inventory> {
    let path = studio_plugins_dir()?;
    ensure!(
        path.is_absolute(),
        "LOCALAPPDATA must specify an absolute path."
    );
    let (folder, files) = scan(&path, check);
    let mut get = crate::commands::updates::metadata_reader();
    Ok(plugins::inventory(folder, files, check, |repo| {
        let base = format!("https://api.github.com/repos/{repo}/releases");
        let mut read =
            |tail: &str| get("GitHub", &format!("{base}{tail}")).map_err(|error| error.to_string());
        let invalid = |_| "Invalid GitHub release metadata.".to_owned();
        Ok(Releases {
            latest: serde_json::from_str(&read("/latest")?).map_err(invalid)?,
            recent: read("?per_page=10")
                .and_then(|json| serde_json::from_str(&json).map_err(invalid)),
        })
    }))
}

pub fn run(action: PluginCommand) -> Result<()> {
    let inventory = collect(matches!(action, PluginCommand::Check))?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", inventory.summary())?;
    if let PluginCommand::Inspect { id } = action {
        let entry = inventory
            .entries
            .iter()
            .find(|e| e.id == id)
            .with_context(|| format!("Unknown plugin ID {id:?}. Run \"rproj plugins list\"."))?;
        writeln!(out, "{} ({})", entry.name, entry.id)?;
        writeln!(out, "{}", entry.description)?;
        writeln!(
            out,
            "File » {}",
            entry.file.as_deref().unwrap_or("No local match")
        )?;
        writeln!(
            out,
            "Version » {}",
            entry.version.as_deref().unwrap_or("Unknown")
        )?;
        writeln!(out, "Management » {}", entry.management())?;
        writeln!(
            out,
            "{} · {}",
            entry.evidence.label(),
            entry.evidence.explanation()
        )?;
    } else {
        for entry in &inventory.entries {
            write!(
                out,
                "{} · {} · {}",
                entry.id,
                entry.name,
                entry.evidence.label()
            )?;
            if let Some(file) = &entry.file {
                write!(
                    out,
                    " · {file:?} · {} · version {}",
                    entry.management(),
                    entry.version.as_deref().unwrap_or("unknown")
                )?;
            }
            if let Some(tag) = &entry.latest {
                write!(out, " · latest {tag}")?;
            }
            writeln!(out)?;
            if inventory.checked && entry.file.is_some() {
                writeln!(out, "  {}", entry.evidence.explanation())?;
            }
            if let Some(note) = &entry.note {
                writeln!(out, "  {note}")?;
            }
        }
        writeln!(out, "Local files do not confirm loading in Studio.")?;
    }
    Ok(())
}

pub(crate) fn worker(check: bool) -> Result<()> {
    let mut report = collect(check)?;
    report.limit_for_worker()?;
    serde_json::to_writer(io::stdout().lock(), &report)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn unc_paths_are_rejected_before_directory_enumeration() {
        for path in [
            r"\\example.invalid\share\Plugins",
            r"\\?\UNC\example.invalid\share\Plugins",
        ] {
            assert_eq!(local_folder(Path::new(path)).unwrap_err(), Folder::Nonlocal);
        }
    }

    #[cfg(windows)]
    #[test]
    fn scan_guards_keep_the_parent_and_plugin_directory_in_place() {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path().join("Roblox");
        let plugins = parent.join("Plugins");
        let moved = temp.path().join("moved");
        fs::create_dir_all(&plugins).unwrap();
        let guards = local_folder(&plugins).unwrap();
        assert!(fs::rename(&plugins, &moved).is_err());
        assert!(fs::rename(&parent, &moved).is_err());
        drop(guards);
        fs::rename(&parent, &moved).unwrap();
    }

    #[test]
    fn scan_hashes_regular_plugin_files_only_on_explicit_check() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir(root.join("folder.lua")).unwrap();
        fs::write(root.join("試験.RBXMX"), b"abc").unwrap();
        let (_, offline) = scan(root, false);
        assert_eq!(offline.len(), 1);
        assert!(offline[0].sha256.is_none());
        let (folder, checked) = scan(root, true);
        assert_eq!(folder, Folder::Scanned);
        assert_eq!(checked.len(), 1);
        assert_eq!(
            checked[0].sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }

    #[cfg(windows)]
    #[test]
    fn verification_refuses_a_file_with_an_active_writer() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("busy.lua");
        let writer = fs::File::create(&path).unwrap();
        let (_, files) = scan(temp.path(), true);
        assert!(files[0].unreadable && files[0].sha256.is_none());
        drop(writer);
        assert!(checksum(&path).is_ok());
    }
}
