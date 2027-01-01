//! Snapshot the bounded background tail together with its session, so readers
//! never pair one project's output with the next project's status.
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use rproj_core::serve::{Identity, Mode, Session, State};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    task::JoinHandle,
};

use super::session;

const LOG: &str = "background.json";
const LATEST: &str = "background-id.json";
const LIMIT: usize = 64 * 1024;

#[derive(Serialize, Deserialize)]
struct Log {
    session: Session,
    text: String,
}

// A failed replacement of LOG must not make the previous attempt's output
// reappear when a later foreground owner replaces the status record.
pub(super) fn begin(root: &Path, session: &Session) -> Result<()> {
    if session.mode == Mode::Background {
        session::save(root, LATEST, &session.id).context("Cannot record the Serve log session.")?;
    }
    Ok(())
}

pub(super) fn show(root: &Path) -> Result<()> {
    println!("{}", recent(root, None)?);
    Ok(())
}

fn read_latest(root: &Path) -> Result<Option<Log>> {
    let log = session::read::<Log>(root, LOG)?;
    if let Some(id) = session::read::<String>(root, LATEST)? {
        ensure!(
            log.as_ref().is_some_and(|log| log.session.id == id),
            "Recent output is unavailable for the last background session. Check local storage before retrying."
        );
    }
    Ok(log)
}

pub(super) fn recent(root: &Path, expected: Option<&Identity>) -> Result<String> {
    // The owner saves the log before publishing terminal status. Read in reverse
    // order so a successful final write wins over the previous snapshot.
    // Standalone logs remain readable even when the status file is damaged.
    let status = session::last_session(root).ok().flatten();
    recent_with_status(root, expected, status)
}

fn recent_with_status(
    root: &Path,
    expected: Option<&Identity>,
    mut status: Option<Session>,
) -> Result<String> {
    let mut log = read_latest(root)?;
    if let Some(owner) = expected {
        const CHANGED: &str = "Serve changed sessions. Reopen logs for the current session.";
        let current = session::last_session(root)?.context(CHANGED)?;
        ensure!(
            current.mode == Mode::Background && current.identity() == *owner,
            CHANGED
        );
        // The first status read may have failed or raced the terminal write.
        // Read the tail after that publication and check ownership again.
        if matches!(current.state, State::Stopped | State::Failed)
            && status.as_ref() != Some(&current)
        {
            log = read_latest(root)?;
            ensure!(session::last_owner(root)?.as_ref() == Some(owner), CHANGED);
        }
        status = Some(current);
        ensure!(
            log.as_ref().is_some_and(
                |log| log.session.mode == Mode::Background && log.session.identity() == *owner
            ),
            CHANGED
        );
    }
    let Some(mut log) = log else {
        return Ok("No background Serve output is available.".into());
    };
    // If Windows denied the final replacement, keep the tail but show the
    // failure and incomplete-output warning from this exact background session.
    if let Some(last) = status
        && last.mode == Mode::Background
        && log.session.mode == Mode::Background
        && last.identity() == log.session.identity()
        && matches!(last.state, State::Stopped | State::Failed)
        && !matches!(log.session.state, State::Stopped | State::Failed)
    {
        log.session = last;
    }
    let mut text = format!(
        "Recent background output for \"{}\".\n{}",
        log.session.project.display(),
        log.text
    );
    if !log.session.message.is_empty() {
        text.push('\n');
        text.push_str(&log.session.message);
    }
    Ok(text)
}

#[derive(Default)]
struct Tail {
    bytes: VecDeque<u8>,
    dirty: bool,
}

impl Tail {
    fn append(&mut self, data: &[u8]) {
        self.bytes.extend(data);
        self.bytes.drain(..self.bytes.len().saturating_sub(LIMIT));
        self.dirty = true;
    }
}

pub(super) struct Output {
    tail: Arc<Mutex<Tail>>,
    tasks: Vec<JoinHandle<Result<()>>>,
    writer: Option<JoinHandle<Result<()>>>,
    last: Instant,
}

impl Output {
    pub fn new() -> Self {
        Self {
            tail: Default::default(),
            tasks: Vec::new(),
            writer: None,
            last: Instant::now(),
        }
    }

    pub fn drain(&mut self, mut pipe: impl AsyncRead + Unpin + Send + 'static) {
        let tail = self.tail.clone();
        self.tasks.push(tokio::spawn(async move {
            let mut chunk = [0; 8192];
            loop {
                let n = pipe.read(&mut chunk).await?;
                if n == 0 {
                    return Ok(());
                }
                tail.lock()
                    .map_err(|_| anyhow::anyhow!("Cannot lock Serve output."))?
                    .append(&chunk[..n]);
            }
        }));
    }

    pub async fn check(&mut self, root: &Path, session: &Session) -> Result<()> {
        while let Some(i) = self.tasks.iter().position(JoinHandle::is_finished) {
            self.tasks.swap_remove(i).await??;
        }
        // Never queue a backlog behind a slow disk. Keep draining both
        // streams into the same bounded tail while a snapshot is in flight.
        if self.writer.as_ref().is_some_and(JoinHandle::is_finished) {
            self.flush().await?;
        }
        if self.writer.is_none() && self.last.elapsed() >= Duration::from_millis(250) {
            if let Some(log) = self.capture(session, false)? {
                let path = root.to_owned();
                self.writer = Some(tokio::task::spawn_blocking(move || log.save(&path)));
            }
            self.last = Instant::now();
        }
        Ok(())
    }

    pub async fn flush(&mut self) -> Result<()> {
        if let Some(writer) = self.writer.take() {
            writer.await??;
        }
        Ok(())
    }

    pub async fn finish(&mut self) -> Result<()> {
        for task in self.tasks.drain(..) {
            tokio::time::timeout(Duration::from_secs(2), task)
                .await
                .context("Cannot finish reading Serve output.")???;
        }
        Ok(())
    }

    // At startup and after the writer is joined, persist even an empty log
    // so the previous session's output cannot be mistaken for this one.
    pub fn snapshot(&self, root: &Path, session: &Session) -> Result<()> {
        // Include startup output at readiness unless a snapshot is already
        // in flight. Never block an acknowledged Stop on a periodic write.
        if self.writer.is_some() || session.state == State::Stopping {
            return Ok(());
        }
        if let Some(log) = self.capture(session, true)? {
            log.save(root)?;
        }
        Ok(())
    }

    fn capture(&self, session: &Session, force: bool) -> Result<Option<Log>> {
        if session.mode == Mode::Foreground {
            return Ok(None);
        }
        let mut tail = self
            .tail
            .lock()
            .map_err(|_| anyhow::anyhow!("Cannot lock Serve output."))?;
        if !force && !tail.dirty {
            return Ok(None);
        }
        // Like Watch, do not replay terminal controls from an external tool.
        let text = String::from_utf8_lossy(tail.bytes.make_contiguous())
            .chars()
            .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
            .collect();
        tail.dirty = false;
        Ok(Some(Log {
            session: session.clone(),
            text,
        }))
    }
}

impl Log {
    fn save(&self, root: &Path) -> Result<()> {
        let write = || session::save(root, LOG, self);
        if matches!(self.session.state, State::Stopped | State::Failed) {
            save_terminal(write)
        } else {
            write()
        }
        .context("Cannot save Serve logs. Check local storage.")
    }
}

// A scanner or reader may briefly prevent replacement on Windows. The owner
// still holds the session lock, but each attempt releases the state lock.
fn save_terminal(mut write: impl FnMut() -> Result<()>) -> Result<()> {
    for delay in [10, 30, 60] {
        let Err(error) = write() else { return Ok(()) };
        let code = error
            .downcast_ref::<std::io::Error>()
            .and_then(|e| e.raw_os_error());
        if !matches!(code, Some(5 | 32 | 33)) {
            return Err(error);
        }
        std::thread::sleep(Duration::from_millis(delay));
    }
    write()
}

#[test]
fn terminal_output_survives_a_brief_windows_sharing_conflict() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut record = session::Record::new(
        crate::background_watch::windows::random_token().unwrap(),
        Mode::Background,
        root,
    )
    .unwrap();
    let mut log = Log {
        session: record.session.clone(),
        text: "startup".into(),
    };
    log.save(root).unwrap();
    let mut reader = Some(
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(root.join(LOG))
            .unwrap(),
    );
    record.session.state = State::Failed;
    log.session = record.session;
    log.text.push_str("\nlistener exited");
    save_terminal(|| {
        let result = session::save(root, LOG, &log);
        if let Some(handle) = reader.take() {
            assert!(result.is_err());
            drop(handle);
        }
        result
    })
    .unwrap();
    assert!(recent(root, None).unwrap().contains("listener exited"));
}

#[test]
fn incomplete_output_uses_only_its_own_terminal_status() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut record = session::Record::new("first".into(), Mode::Background, root).unwrap();
    begin(root, &record.session).unwrap();
    Log {
        session: record.session.clone(),
        text: "startup".into(),
    }
    .save(root)
    .unwrap();
    let owner = record.session.identity();
    std::fs::write(root.join("session.json"), b"broken").unwrap();
    assert!(recent(root, None).unwrap().contains("startup"));
    assert!(recent(root, Some(&owner)).is_err());
    // Only the status write succeeded after the listener exited.
    record.session.message = "Listener exited. Recent output may be incomplete.".into();
    record.publish(root, State::Failed).unwrap();
    let text = recent(root, Some(&owner)).unwrap();
    assert!(text.contains("startup") && text.contains(&record.session.message));
    // Desktop couldn't read the initial status but can now verify the owner.
    assert_eq!(recent_with_status(root, Some(&owner), None).unwrap(), text);

    record.session.project = root.join("other.project.json");
    record.publish(root, State::Failed).unwrap();
    assert!(!recent(root, None).unwrap().contains("Listener exited"));
    assert!(recent(root, Some(&owner)).is_err());
    record.session.project = owner.project;
    record.session.id = "second".into();
    record.publish(root, State::Failed).unwrap();
    assert!(!recent(root, None).unwrap().contains("Listener exited"));
}

#[test]
fn slow_snapshot_does_not_block_control_or_overwrite_final_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut record = session::Record::new(
        crate::background_watch::windows::random_token().unwrap(),
        Mode::Background,
        root,
    )
    .unwrap();
    record.session.state = State::Serving;
    super::runtime().unwrap().block_on(async {
        let mut output = Output::new();
        let lock = crate::background_watch::windows::lock_state(root, true).unwrap();
        output.tail.lock().unwrap().append(b"one");
        output.last -= Duration::from_secs(1);
        output.check(root, &record.session).await.unwrap();
        output.tail.lock().unwrap().append(b"two");
        output.last -= Duration::from_secs(1);
        output.check(root, &record.session).await.unwrap();
        assert!(!output.writer.as_ref().unwrap().is_finished());
        drop(lock);
        output.flush().await.unwrap();
        record.session.state = State::Failed;
        output.snapshot(root, &record.session).unwrap();
        let log = session::read::<Log>(root, LOG).unwrap().unwrap();
        assert_eq!(log.text, "onetwo");
        assert_eq!(log.session, record.session);
    });
}

#[test]
fn recent_output_is_bounded_even_without_newlines() {
    let mut tail = Tail::default();
    for _ in 0..15 {
        tail.append(&[b'x'; 8192]);
    }
    tail.append(b"last");
    assert_eq!(tail.bytes.len(), LIMIT);
    assert!(tail.bytes.make_contiguous().ends_with(b"last"));
}
