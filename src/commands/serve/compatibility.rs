//! The owner lock excludes a second session. A shorter project gate closes
//! the race between starting Serve and checking a conflicting operation.
//! Only the live owner holds the delete-on-close list of synced paths.
use std::{
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::mpsc::{self, RecvTimeoutError},
    time::Duration,
};

use anyhow::{Context, Result};
use rproj_core::{
    build::Control,
    serve::{Operation, check_operation},
};

use crate::background_watch::windows::{open_lock, private_directory};

pub(super) fn storage() -> Result<PathBuf> {
    #[cfg(test)]
    let path = {
        thread_local! { static TEMP: tempfile::TempDir = tempfile::tempdir().unwrap(); }
        std::env::var_os("RPROJ_TEST_SERVE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| TEMP.with(|dir| dir.path().to_owned()))
            .join("serve")
    };
    #[cfg(not(test))]
    let path = crate::config::GlobalConfig::dirs()?
        .data_local_dir()
        .join("serve");
    private_directory(&path)?;
    Ok(path)
}

pub(super) struct Gate {
    lock: File,
    live: PathBuf,
}

pub(super) struct Active {
    _live: File,
    _checked: File,
}

fn checked_path(dir: &Path, project: &Path) -> PathBuf {
    let id = blake3::hash(project.as_os_str().as_encoded_bytes()).to_hex();
    dir.join(format!("{id}.checked"))
}

impl Gate {
    fn open(root: &Path) -> Result<Self> {
        let dir = storage()?;
        let identity = crate::path_identity::identity(&root.canonicalize()?, true)?
            .context("Check the project folder and retry.")?;
        let id = blake3::hash(identity.as_bytes()).to_hex();
        Ok(Self {
            lock: open_lock(&dir, &format!("{id}.lock"))?,
            live: dir.join(format!("{id}.active")),
        })
    }

    pub(super) fn start(root: &Path) -> Result<Self> {
        let gate = Self::open(root)?;
        gate.lock.try_lock().context("Wait for this project's build or dependency and configuration changes to finish before starting Serve.")?;
        Ok(gate)
    }

    // Keep outputs.lock until publication at launch. A switch only checks for
    // existing conflicts and drops the lock before contacting the old server.
    pub(super) fn check(&self, mounts: &[PathBuf]) -> Result<File> {
        let dir = storage()?;
        let gate = outputs(&dir, None)?;
        for file in reservations(&dir, "preparing")? {
            let (root, configuring): (PathBuf, bool) = serde_json::from_reader(file)?;
            anyhow::ensure!(
                !overlaps(mounts, &root, configuring),
                "Wait for dependency or configuration changes in a synced folder to finish before starting Serve."
            );
        }
        for file in reservations(&dir, "output")? {
            let output: PathBuf = serde_json::from_reader(file)?;
            anyhow::ensure!(
                !mounts.iter().any(|m| rproj_core::serve::synced(&output, m)),
                "Wait for Build to finish writing inside this project's synced paths."
            );
        }
        Ok(gate)
    }

    pub(super) fn publish(self, project: &Path, mounts: &[PathBuf]) -> Result<Active> {
        let dir = storage()?;
        let _gate = self.check(mounts)?;
        let file = reserve(&self.live)?;
        serde_json::to_writer(&file, &(project, mounts))?;
        // Keep the original reservation immutable. Under mapping.lock,
        // readers can also update the last verified mapping until Serve ends.
        let checked = reserve_with_sharing(&checked_path(&dir, project), 3)?;
        serde_json::to_writer(&checked, mounts)?;
        Ok(Active {
            _live: file,
            _checked: checked,
        })
    }
}

// Build can target another project's sources. Serialize only the exchange of
// reservations so unrelated builds and Serve can continue concurrently.
fn outputs(dir: &Path, build: Option<&Control>) -> Result<File> {
    let gate = open_lock(dir, "outputs.lock")?;
    loop {
        crate::interrupt::check()?;
        if build.is_some_and(Control::cancelled) {
            return Err(crate::interrupt::Cancelled.into());
        }
        match gate.try_lock() {
            Ok(()) => return Ok(gate),
            Err(fs::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
            Err(fs::TryLockError::Error(e)) => return Err(e.into()),
        }
    }
}

const DELETE_ON_CLOSE: u32 = 0x0400_0000;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;

// Only the live writer denies delete sharing. An orphan left by power loss
// opens successfully and is removed by closing that same handle. Never
// follow a linked file when reclaiming an internal reservation.
fn live(path: &Path) -> Result<bool> {
    match OpenOptions::new()
        .write(true)
        .custom_flags(DELETE_ON_CLOSE | OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) if e.raw_os_error() == Some(32) => Ok(true), // ERROR_SHARING_VIOLATION
        Err(e) => Err(e.into()),
    }
}

fn reserve(path: &Path) -> Result<File> {
    reserve_with_sharing(path, 1)
}

fn reserve_with_sharing(path: &Path, sharing: u32) -> Result<File> {
    anyhow::ensure!(
        !live(path)?,
        "Cannot reserve this path. Wait for the other operation to finish and retry."
    );
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(sharing)
        .custom_flags(DELETE_ON_CLOSE)
        .open(path)
        .context("Cannot reserve this path. Check local storage and retry.")
}

// Each starter holds a distinct delete-on-close reservation. A delayed worker
// must have owner.lock before checking it, so losing the starter either cancels
// the launch or leaves an already locked, visible owner.
pub(super) fn handoff(root: &Path, id: &str) -> Result<File> {
    reserve(&root.join(format!("{id}.handoff")))
}

pub(super) fn verify_handoff(root: &Path, id: &str) -> Result<()> {
    anyhow::ensure!(
        id.len() == 64
            && id.bytes().all(|c| c.is_ascii_hexdigit())
            && live(&root.join(format!("{id}.handoff")))?,
        "The Serve starter exited before handing off ownership. Restart Serve manually."
    );
    Ok(())
}

fn reservations(dir: &Path, extension: &str) -> Result<Vec<File>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let internal = name.len() == 64 && name.bytes().all(|c| c.is_ascii_hexdigit());
        if internal && path.extension().is_some_and(|ext| ext == extension) && live(&path)? {
            match File::open(path) {
                Ok(file) => files.push(file),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(files)
}

pub(crate) fn build_guard(output: &Path, control: &Control) -> Result<Vec<File>> {
    let dir = storage()?;
    let _gate = outputs(&dir, Some(control))?;
    let mut pins = Vec::new();
    check_output(&dir, output, &mut pins)?;
    // Use Windows casing even for new files that cannot be canonicalized yet.
    let mut key = winsafe::WString::from_str(output.to_string_lossy());
    key.make_uppercase();
    let id = blake3::hash(key.to_string().as_bytes()).to_hex();
    let file = reserve(&dir.join(format!("{id}.output")))?;
    serde_json::to_writer(&file, output)?;
    pins.push(file);
    Ok(pins)
}

// Serve may have started while Rojo was producing the temporary place.
pub(crate) fn before_save(output: &Path, pins: &mut Vec<File>, control: &Control) -> Result<()> {
    let dir = storage()?;
    let _gate = outputs(&dir, Some(control))?;
    check_output(&dir, output, pins)
}

fn check_output(dir: &Path, output: &Path, pins: &mut Vec<File>) -> Result<()> {
    for file in reservations(dir, "active")? {
        let (project, mounts): (PathBuf, Vec<PathBuf>) = serde_json::from_reader(file)?;
        check_operation(&mounts, Operation::Build(output))?;
        let current = current_mounts(dir, &project, pins)?;
        check_operation(&current, Operation::Build(output))?;
    }
    Ok(())
}

// A saved edit can change the mapping while Rojo is watching. Keep the
// checked project and its nested project files stable through the write.
fn current_mounts(dir: &Path, project: &Path, pins: &mut Vec<File>) -> Result<Vec<PathBuf>> {
    let (current, incomplete) = inspect_mounts(project, Some(pins), &mut Vec::new())?;
    let guard = open_lock(dir, "mapping.lock")?;
    guard.lock()?;
    remember(&checked_path(dir, project), current, incomplete)
}

fn inspect_mounts(
    project: &Path,
    mut pins: Option<&mut Vec<File>>,
    projects: &mut Vec<PathBuf>,
) -> Result<(Vec<PathBuf>, bool)> {
    match super::paths::serve_document(project, pins.as_deref_mut()) {
        Ok(doc) => super::paths::serve_mounts(project, &doc["tree"], pins, false, projects),
        Err(error) if super::paths::malformed(&error) => Ok((Vec::new(), true)),
        Err(error) => Err(error),
    }
}

// Rojo can load a remap and keep serving it through a later malformed
// save, even if nobody ran Build or Watch between those edits. Observe
// project file changes independently. Guarded operations still inspect
// the current documents synchronously and pin them through publication.
pub(super) fn observe(
    dir: &Path,
    project: &Path,
    mut projects: Vec<PathBuf>,
) -> Result<mpsc::Sender<()>> {
    let gate = open_lock(dir, "mapping.lock")?;
    let path = checked_path(dir, project);
    let project = project.to_owned();
    let (stop, receiver) = mpsc::channel();
    // Editors can replace a document without changing its size or timestamp.
    // Read only project documents, never the source files they reference.
    let stamps = |paths: &[PathBuf]| {
        paths
            .iter()
            .map(|p| {
                let mut file = OpenOptions::new()
                    .read(true)
                    .custom_flags(OPEN_REPARSE_POINT)
                    .open(p)
                    .ok()?;
                let mut hash = blake3::Hasher::new();
                std::io::copy(&mut file, &mut hash).ok()?;
                Some(hash.finalize())
            })
            .collect::<Vec<_>>()
    };
    let mut last = stamps(&projects);
    std::thread::Builder::new().spawn(move || {
        while let Err(RecvTimeoutError::Timeout) = receiver.recv_timeout(Duration::from_millis(100))
        {
            let before = stamps(&projects);
            if before == last {
                continue;
            }
            let mut next = vec![project.clone()];
            let Ok((current, mut incomplete)) = inspect_mounts(&project, None, &mut next) else {
                continue;
            };
            // A directory mount discovers its default project by presence.
            // Keep observing it during the gap in an editor replacement.
            for (file, stamp) in projects.iter().zip(&before) {
                if stamp.is_none()
                    && file.ends_with(rproj_core::build::PROJECT_FILE)
                    && current.iter().any(|source| file.starts_with(source))
                    && !next.contains(file)
                {
                    next.push(file.clone());
                    incomplete = true;
                }
            }
            // Serialize only the short cache update, independently of
            // Build's output lock. A concurrent save needs another scan.
            let after = stamps(&next);
            let changed = before != stamps(&projects) || projects != next;
            if gate.lock().is_err() {
                break;
            }
            if !matches!(receiver.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                break;
            }
            let saved = remember(&path, current, incomplete || changed);
            if gate.unlock().is_err() {
                break;
            }
            if saved.is_ok() {
                projects = next;
                last = if changed { Vec::new() } else { after };
            }
        }
    })?;
    Ok(stop)
}

fn remember(path: &Path, mut current: Vec<PathBuf>, incomplete: bool) -> Result<Vec<PathBuf>> {
    // Older foreground owners have only the original reservation.
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if !incomplete && e.kind() == ErrorKind::NotFound => return Ok(current),
        Err(e) => return Err(e.into()),
    };
    let previous = serde_json::from_reader::<_, Vec<PathBuf>>(file);
    if incomplete {
        let last = previous
            .as_ref()
            .ok()
            .context("Cannot verify the last Serve mapping. Check the project and retry.")?;
        current.extend(last.iter().cloned());
        current.sort_unstable();
        current.dedup();
    }
    if previous.as_ref().ok() != Some(&current) {
        let file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .custom_flags(OPEN_REPARSE_POINT)
            .open(path)?;
        serde_json::to_writer(file, &current)?;
    }
    Ok(current)
}

pub(crate) struct Access {
    _gate: Gate,
    _pins: Vec<File>,
    active: bool,
}

fn overlaps(mounts: &[PathBuf], root: &Path, configuring: bool) -> bool {
    rproj_core::serve::overlaps_preparation(mounts, root)
        || (configuring && rproj_core::serve::overlaps_configuration(mounts, root))
}

impl Access {
    pub(crate) fn new(root: &Path) -> Result<Self> {
        Self::reserve(root, false)
    }

    fn reserve(root: &Path, configuring: bool) -> Result<Self> {
        let gate = Gate::open(root)?;
        gate.lock
            .try_lock_shared()
            .context("Serve is starting for this project. Wait for startup and retry.")?;
        let dir = storage()?;
        let _outputs = outputs(&dir, None)?;
        let root = root.canonicalize()?;
        let mut active = live(&gate.live)?;
        let mut pins = Vec::new();
        // A custom project in a different folder may sync this package tree.
        // Reserve both directions, including foreground Watch and Test.
        for file in reservations(&dir, "active")? {
            if active {
                break;
            }
            let (project, mounts): (PathBuf, Vec<PathBuf>) = serde_json::from_reader(file)?;
            active = overlaps(&mounts, &root, configuring)
                || overlaps(
                    &current_mounts(&dir, &project, &mut pins)?,
                    &root,
                    configuring,
                );
        }
        if active {
            pins.clear();
        } else {
            let id = crate::background_watch::windows::random_token()?;
            let file = reserve(&dir.join(format!("{id}.preparing")))?;
            serde_json::to_writer(&file, &(root, configuring))?;
            pins.push(file);
        }
        Ok(Self {
            _gate: gate,
            _pins: pins,
            active,
        })
    }

    pub(crate) fn serving(&self) -> bool {
        self.active
    }
}

pub(crate) fn guard(root: &Path, operation: Operation<'_>) -> Result<Access> {
    let access = Access::reserve(root, true)?;
    if access.serving() {
        check_operation(&[], operation)?;
    }
    Ok(access)
}

#[test]
fn observe_directory_project_replacements_with_preserved_timestamps() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let project = root.join("game.project.json");
    let feature = root.join("feature");
    fs::create_dir(&feature).unwrap();
    let child = feature.join(rproj_core::build::PROJECT_FILE);
    fs::write(&project, r#"{"tree":{"Feature":{"$path":"feature"}}}"#).unwrap();
    let save = |target: &str| {
        let doc = serde_json::json!({"tree":{"Shared":{"$path":target}}});
        fs::write(&child, doc.to_string()).unwrap();
    };
    save("../A");
    let modified = child.metadata().unwrap().modified().unwrap();
    let mut projects = vec![project.clone()];
    let (mounts, _) = inspect_mounts(&project, None, &mut projects).unwrap();
    let _active = Gate::start(root)
        .unwrap()
        .publish(&project, &mounts)
        .unwrap();
    let dir = storage().unwrap();
    let _observer = observe(&dir, &project, projects).unwrap();
    let wait = |name: &str| {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let gate = open_lock(&dir, "mapping.lock").unwrap();
            gate.lock().unwrap();
            let file = File::open(checked_path(&dir, &project)).unwrap();
            let cached: Vec<PathBuf> = serde_json::from_reader(file).unwrap();
            drop(gate);
            if cached.iter().any(|source| source.ends_with(name)) {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "Missing remap to {name}"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    save("../B");
    OpenOptions::new()
        .write(true)
        .open(&child)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    wait("B");
    fs::remove_file(&child).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    save("../C");
    wait("C");
}

#[test]
fn orphaned_reservations_cannot_block_a_new_session() {
    let root = tempfile::tempdir().unwrap();
    let gate = Gate::open(root.path()).unwrap();
    fs::write(&gate.live, "incomplete").unwrap();
    let output = gate.live.with_extension("output");
    fs::write(&output, "incomplete").unwrap();
    assert!(!Access::new(root.path()).unwrap().serving());
    let owner = Gate::start(root.path())
        .unwrap()
        .publish(&root.path().join("default.project.json"), &[])
        .unwrap();
    assert!(!output.exists());
    assert!(Access::new(root.path()).unwrap().serving());
    drop(owner);
    assert!(!gate.live.exists());
}
