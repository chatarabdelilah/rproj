//! Windows place publication. Never give Rojo the destination or reuse a
//! temporary name left by an interrupted build.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use rproj_core::build::{Consent, Control, Format, SavedPlace};

use crate::path_identity::{identity, identity_with_links};

const READ_DELETE: u32 = 1 | 4;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const DELETE_ON_CLOSE: u32 = 0x0400_0000;

fn regular(path: &Path) -> Result<Option<String>> {
    let Some((id, links)) = identity_with_links(path, false)? else {
        return Ok(None);
    };
    ensure!(
        links == 1 && !id.ends_with(":0"),
        "Cannot verify a single regular file at \"{}\". Choose another path.",
        path.display()
    );
    Ok(Some(id))
}

#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    id: String,
    created: u64,
    modified: u64,
    hash: blake3::Hash,
}

impl Stamp {
    // Hold off writers during hashing and through the final moves. Windows
    // requires delete sharing for a rename, so also verify the displaced file.
    fn read(path: &Path) -> Result<Option<(Self, File)>> {
        let Some(id) = regular(path)? else {
            return Ok(None);
        };
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(READ_DELETE)
            .custom_flags(OPEN_REPARSE_POINT)
            .open(path)
            .with_context(|| format!("Close any writer using \"{}\" and retry.", path.display()))?;
        let meta = file.metadata()?;
        ensure!(
            !meta.permissions().readonly(),
            "\"{}\" is read-only.",
            path.display()
        );
        let mut hash = blake3::Hasher::new();
        io::copy(&mut file, &mut hash)?;
        ensure!(
            regular(path)?.as_ref() == Some(&id),
            "The place changed. Retry the build."
        );
        Ok(Some((
            Self {
                id,
                created: meta.creation_time(),
                modified: meta.last_write_time(),
                hash: hash.finalize(),
            },
            file,
        )))
    }

    fn evidence(&self, project: &Path, path: &Path, parent: &str) -> Result<String> {
        ensure!(
            self.created != 0 && self.modified != 0,
            "Missing file timestamps."
        );
        let project_id = identity(project, true)?.context("Missing project folder.")?;
        let mut digest = blake3::Hasher::new();
        for field in [
            project.canonicalize()?.as_os_str().as_encoded_bytes(),
            project_id.as_bytes(),
            path.as_os_str().as_encoded_bytes(),
            parent.as_bytes(),
            self.id.as_bytes(),
            &self.created.to_le_bytes(),
            &self.modified.to_le_bytes(),
            self.hash.as_bytes(),
        ] {
            digest.update(field);
            digest.update(&[0]);
        }
        Ok(digest.finalize().to_string())
    }
}

pub(super) struct Target {
    path: PathBuf,
    parent: String,
    previous: PathBuf,
    before: Option<Stamp>,
    record: Option<PathBuf>,
    _lock: File,
}

impl Target {
    pub fn claim(
        project: &Path,
        path: PathBuf,
        consent: Consent,
        records: Option<&Path>,
        desktop: Option<&super::worker::Session>,
    ) -> Result<Self> {
        let dir = path.parent().context("Missing output folder.")?;
        let parent = identity(dir, true)?.context("Missing output folder.")?;
        let key = blake3::hash(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .to_lowercase()
                .as_bytes(),
        );
        let base = format!(".rproj-{key}");
        // Creation is exclusive across processes. Windows removes only this
        // open file object, including if the owning process crashes.
        let lock = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .custom_flags(DELETE_ON_CLOSE)
            .open(dir.join(format!("{base}.lock")))
            .context(
                "Cannot reserve this place. Wait for any other build and check folder access.",
            )?;
        let previous = dir.join(format!("{base}.previous"));
        ensure!(
            absent(&previous)?,
            "An interrupted save may remain at \"{}\". Inspect it and recover or move it before retrying.",
            previous.display()
        );
        let record = records.map(|root| {
            let key = blake3::hash(path.as_os_str().as_encoded_bytes());
            root.join(format!("{key}.txt"))
        });
        let before = Stamp::read(&path)?.map(|(stamp, _)| stamp);
        if let Some(stamp) = &before
            && consent == Consent::RecognizedOnly
        {
            let known = record.as_ref().and_then(|p| read_record(p).ok());
            if known.is_none() || known != stamp.evidence(project, &path, &parent).ok() {
                let Some(session) = desktop else {
                    anyhow::bail!(
                        "The place at \"{}\" is unfamiliar or modified. Review it and retry with \"--overwrite\" or choose another \"-o\" path.",
                        path.display()
                    );
                };
                // Keep the claim, directory pins and saved project open across the
                // dialog. Consent never changes the stamp required by save().
                session.review(&path)?;
                ensure!(
                    Stamp::read(&path)?.as_ref().map(|(s, _)| s) == Some(stamp),
                    "The destination changed during review. Inspect \"{}\" and retry.",
                    path.display()
                );
            }
        }
        Ok(Self {
            path,
            parent,
            previous,
            before,
            record,
            _lock: lock,
        })
    }

    pub fn build(
        &self,
        project: &Path,
        format: Format,
        control: &Control,
        desktop: Option<&super::worker::Session>,
        run: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<SavedPlace> {
        let temp = tempfile::Builder::new()
            .prefix(".rproj-")
            .suffix(&format!(".{}", format.extension()))
            .rand_bytes(16)
            .disable_cleanup(true)
            .make_in(self.path.parent().unwrap(), |p| {
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .share_mode(3)
                    .open(p)
            })
            .context("Cannot create a temporary place beside the destination.")?;
        let stage = temp.path().to_owned();
        let owned = regular(&stage).with_context(|| format!(
            "Cannot verify temporary place \"{}\". Inspect it before removing any partial output.", stage.display()
        ))?.context("Missing temporary place.")?;
        let result = (|| {
            if self.before.is_some() {
                crate::file_replace::permissions::preserve(&self.path, &temp)?;
            }
            run(&stage)?;
            super::check(control)?;
            temp.as_file().sync_all()?;
            ensure!(
                temp.as_file().metadata()?.len() > 0,
                "Rojo produced an empty place. Check its output and retry."
            );
            Ok(())
        })();
        drop(temp);
        let result = result.and_then(|()| {
            self.save(project, &stage, &owned, || {
                if !control.begin_save() {
                    return false;
                }
                if let Some(session) = desktop {
                    session.saving();
                }
                true
            })
        });
        result.map_err(|error| {
            let recovery = || format!("Inspect \"{}\" after Rojo stops and remove it only if it is the partial build.", stage.display());
            if error.is::<super::UnconfirmedStop>() {
                return error.context(recovery());
            }
            match self.cleanup(&stage, &owned) {
                Ok(()) => error,
                Err(cleanup) => error.context(format!("Cleanup failed. {} {cleanup:#}", recovery())),
            }
        })
    }

    fn cleanup(&self, path: &Path, owned: &str) -> Result<()> {
        self.check_parent()?;
        if let Some(id) = regular(path)? {
            ensure!(id == owned, "File identity changed.");
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn check_parent(&self) -> Result<()> {
        ensure!(
            identity(self.path.parent().unwrap(), true)?.as_ref() == Some(&self.parent),
            "The output folder changed. Inspect it and retry."
        );
        Ok(())
    }

    fn save(
        &self,
        project: &Path,
        stage: &Path,
        owned: &str,
        begin_save: impl FnOnce() -> bool,
    ) -> Result<SavedPlace> {
        self.check_parent()?;
        let (output, file) = Stamp::read(stage)?.context("Rojo's temporary place is missing.")?;
        ensure!(
            output.id == owned && file.metadata()?.len() != 0,
            "The temporary place changed or is empty. Retry the build."
        );
        let current = Stamp::read(&self.path)?;
        ensure!(
            current.as_ref().map(|(s, _)| s) == self.before.as_ref(),
            "The destination changed during the build. Inspect \"{}\" and retry.",
            self.path.display()
        );
        self.check_parent()?;
        ensure!(
            regular(stage)?.as_deref() == Some(owned),
            "The temporary place changed."
        );
        if !begin_save() {
            return Err(crate::interrupt::Cancelled.into());
        }
        let mut warnings = Vec::new();
        if let Some(before) = &self.before {
            move_new(&self.path, &self.previous)
                .context("Cannot set aside the old place. Check for changes or locks and retry.")?;
            let result = (|| {
                ensure!(
                    regular(&self.previous)?.as_ref() == Some(&before.id),
                    "The destination changed just before saving. Inspect it and retry."
                );
                move_new(stage, &self.path)
            })();
            if let Err(error) = result {
                if let Err(restore) = move_new(&self.previous, &self.path) {
                    return Err(error.context(format!(
                        "Restore failed. Inspect \"{}\" and recover it manually. {restore:#}",
                        self.previous.display()
                    )));
                }
                return Err(error);
            }
            self.verify_saved(owned).with_context(|| {
                format!(
                    "The saved path changed. Inspect the previous place at \"{}\" before retrying.",
                    self.previous.display()
                )
            })?;
            if let Err(error) = self.cleanup(&self.previous, &before.id) {
                warnings.push(format!("Inspect \"{}\" and remove it only after confirming the old place is no longer needed. {error:#}", self.previous.display()));
            }
        } else {
            move_new(stage, &self.path)?;
            self.verify_saved(owned)?;
        }
        let remember = || -> Result<()> {
            let record = self
                .record
                .as_deref()
                .context("Local data folder unavailable.")?;
            // NTFS can carry the old name's creation time over to the new place.
            // Read the published timestamp from the same write-protected handle.
            let mut output = output;
            output.created = file.metadata()?.creation_time();
            write_record(record, &output.evidence(project, &self.path, &self.parent)?)
        };
        if let Err(error) = remember() {
            warnings.push(format!(
                "Could not record this build. The next replacement needs consent. {error:#}"
            ));
        }
        Ok(SavedPlace {
            path: self.path.clone(),
            warning: (!warnings.is_empty()).then(|| warnings.join(" ")),
        })
    }

    fn verify_saved(&self, owned: &str) -> Result<()> {
        ensure!(
            regular(&self.path)?.as_deref() == Some(owned),
            "The saved place changed. Inspect \"{}\" before retrying.",
            self.path.display()
        );
        Ok(())
    }
}

fn move_new(from: &Path, to: &Path) -> Result<()> {
    // No REPLACE_EXISTING or cross-volume copy, even with overwrite consent.
    winsafe::MoveFileEx(
        from.to_str().context("Invalid source path.")?,
        Some(to.to_str().context("Invalid destination path.")?),
        winsafe::co::MOVEFILE::WRITE_THROUGH,
    )
    .context("Cannot save the place. Check for a changed destination or locked file and retry.")
}

fn absent(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

fn read_record(path: &Path) -> Result<String> {
    let _pins = super::paths::directories(path.parent().unwrap(), false)?;
    ensure!(
        regular(path)?.is_some() && fs::metadata(path)?.len() == 64,
        "Invalid build record."
    );
    let mut record = String::new();
    File::open(path)?.take(65).read_to_string(&mut record)?;
    Ok(record)
}

fn write_record(path: &Path, evidence: &str) -> Result<()> {
    let dir = path.parent().unwrap();
    let _pins = super::paths::directories(dir, true)?;
    regular(path)?;
    let mut pending = tempfile::NamedTempFile::new_in(dir)?;
    pending.write_all(evidence.as_bytes())?;
    pending.as_file().sync_all()?;
    pending.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_and_last_instant_changes_at_the_save_boundary() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let path = dir.join("Game.rbxl");
        let stage = dir.join("temp.rbxl");
        let target = Target::claim(dir, path.clone(), Consent::Overwrite, None, None).unwrap();
        assert!(
            target
                .save(dir, &stage, "missing", || panic!("missing output"))
                .is_err()
        );
        fs::write(&stage, "new").unwrap();
        let owned = regular(&stage).unwrap().unwrap();
        let early = Control::default();
        let err = target
            .save(dir, &stage, &owned, || {
                assert!(early.cancel());
                early.begin_save()
            })
            .unwrap_err();
        assert!(crate::interrupt::is_cancelled(&err));
        assert!(!path.exists());
        let err = target
            .save(dir, &stage, &owned, || {
                fs::write(&path, "late arrival").unwrap();
                true
            })
            .unwrap_err();
        assert!(err.to_string().contains("changed"));
        assert_eq!(fs::read(&path).unwrap(), b"late arrival");
        drop(target);

        let target = Target::claim(dir, path.clone(), Consent::Overwrite, None, None).unwrap();
        let late = Control::default();
        let saved = target
            .save(dir, &stage, &owned, || {
                assert!(late.begin_save());
                assert!(!late.cancel());
                true
            })
            .unwrap();
        assert_eq!(fs::read(saved.path).unwrap(), b"new");
        assert!(!late.cancelled());
    }

    #[test]
    fn recovery_never_overwrites_or_discards_an_unverified_file() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let path = dir.join("Game.rbxl");
        let stage = dir.join("temp.rbxl");
        fs::write(&path, "old").unwrap();
        fs::write(&stage, "new").unwrap();
        let target = Target::claim(dir, path.clone(), Consent::Overwrite, None, None).unwrap();
        let owned = regular(&stage).unwrap().unwrap();
        let err = target
            .save(dir, &stage, &owned, || {
                fs::rename(&path, dir.join("original")).unwrap();
                fs::write(&path, "replacement").unwrap();
                true
            })
            .unwrap_err();
        assert!(err.to_string().contains("changed"), "{err:#}");
        assert_eq!(fs::read(&path).unwrap(), b"replacement");
        fs::rename(&stage, dir.join("original-stage")).unwrap();
        fs::write(&stage, "unrelated").unwrap();
        assert!(target.cleanup(&stage, &owned).is_err());
        assert_eq!(fs::read(&stage).unwrap(), b"unrelated");

        // Simulate interruption between the two non-replacing moves.
        let previous = target.previous.clone();
        move_new(&path, &previous).unwrap();
        drop(target);
        assert!(Target::claim(dir, path.clone(), Consent::Overwrite, None, None).is_err());
        assert_eq!(fs::read(previous).unwrap(), b"replacement");
        assert!(!path.exists());
    }
}
