//! Snapshot the bounded background tail together with its session, so readers
//! never pair one project's output with the next project's status.
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use rproj_core::serve::{Mode, Session, State};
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

pub(super) fn recent(
    root: &Path,
    expected: Option<&rproj_core::serve::Identity>,
) -> Result<String> {
    let log = session::read::<Log>(root, LOG)?;
    if let Some(id) = session::read::<String>(root, LATEST)? {
        ensure!(
            log.as_ref().is_some_and(|log| log.session.id == id),
            "Recent output is unavailable for the last background session. Check local storage before retrying."
        );
    }
    if let Some(owner) = expected {
        ensure!(
            log.as_ref().is_some_and(
                |log| log.session.mode == Mode::Background && log.session.identity() == *owner
            ) && session::last_owner(root)?.as_ref() == Some(owner),
            "Serve changed sessions. Reopen logs for the current session."
        );
    }
    let Some(log) = log else {
        return Ok("No background Serve output is available.".into());
    };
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
        session::save(root, LOG, self).context("Cannot save Serve logs. Check local storage.")
    }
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
