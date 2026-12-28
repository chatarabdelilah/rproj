//! Snapshot the bounded background tail together with its session, so readers
//! never pair one project's output with the next project's status.
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use rproj_core::serve::{Mode, Session};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    task::JoinHandle,
};

use super::session;

const LOG: &str = "background.json";
const LIMIT: usize = 64 * 1024;

#[derive(Serialize, Deserialize)]
struct Log {
    session: Session,
    text: String,
}

pub(super) fn show(root: &Path) -> Result<()> {
    if let Some(log) = session::read::<Log>(root, LOG)? {
        println!(
            "Recent background output for \"{}\".",
            log.session.project.display()
        );
        println!("{}", log.text);
        if !log.session.message.is_empty() {
            println!("{}", log.session.message);
        }
    } else {
        println!("No background Serve output is available.");
    }
    Ok(())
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
    last: Instant,
}

impl Output {
    pub fn new() -> Self {
        Self {
            tail: Default::default(),
            tasks: Vec::new(),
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
        if self.last.elapsed() >= Duration::from_millis(250) {
            self.snapshot(root, session, false)?;
            self.last = Instant::now();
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

    pub fn snapshot(&self, root: &Path, session: &Session, force: bool) -> Result<()> {
        if session.mode == Mode::Foreground {
            return Ok(());
        }
        let mut tail = self
            .tail
            .lock()
            .map_err(|_| anyhow::anyhow!("Cannot lock Serve output."))?;
        if !force && !tail.dirty {
            return Ok(());
        }
        // Like Watch, do not replay terminal controls from an external tool.
        let text = String::from_utf8_lossy(tail.bytes.make_contiguous())
            .chars()
            .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
            .collect();
        tail.dirty = false;
        drop(tail);
        session::save(
            root,
            LOG,
            &Log {
                session: session.clone(),
                text,
            },
        )
        .context("Cannot save Serve logs. Check local storage.")
    }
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
