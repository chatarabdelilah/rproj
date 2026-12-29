//! Only the lock holder can publish a session. A private, local pipe proves
//! that the owner still has the same record before a client can request Stop.
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    path::Path,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use rproj_core::serve::{Identity, Mode, Session, State};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions},
    time::{sleep, timeout},
};

use crate::background_watch::windows::{lock_state, open_lock, random_token};

const RECORD: &str = "session.json";
const UNRESPONSIVE: &str = "Serve is unresponsive. Cannot verify the current owner. Check \"rproj serve status\" before retrying.";
const FOREGROUND: &str = "Press Ctrl+C in the original Serve terminal to stop.";
const POLL: Duration = Duration::from_millis(40);

#[derive(Serialize, Deserialize)]
pub(super) struct Record {
    pub session: Session,
    token: String,
}

pub(super) fn save(root: &Path, name: &str, data: &impl Serialize) -> Result<()> {
    let mut pending = tempfile::NamedTempFile::new_in(root)?;
    pending.write_all(&serde_json::to_vec(data)?)?;
    pending.as_file().sync_all()?;
    let _state = lock_state(root, true)?;
    pending.persist(root.join(name)).map_err(|e| e.error)?;
    Ok(())
}

pub(super) fn read<T: DeserializeOwned>(root: &Path, name: &str) -> Result<Option<T>> {
    let mut bytes = Vec::new();
    {
        let _state = lock_state(root, false)?;
        match File::open(root.join(name)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            file => file?.take(1024 * 1024).read_to_end(&mut bytes)?,
        };
    }
    Ok(Some(serde_json::from_slice(&bytes)?))
}

// A concurrent status probe holds a shared lock just long enough to inspect
// the gate. Give it time to leave, without queuing a start behind a server.
fn exclusive(file: File) -> Result<File> {
    let deadline = Instant::now() + Duration::from_millis(100);
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

pub(super) fn owner(root: &Path) -> Result<File> {
    exclusive(open_lock(root, "owner.lock")?).context("Another rproj Serve session is active or starting. Run \"rproj serve status\" for details.")
}

pub(super) fn starting(root: &Path) -> Result<File> {
    exclusive(open_lock(root, "start.lock")?)
        .context("Another rproj Serve session is starting. Run \"rproj serve status\".")
}

fn held(root: &Path) -> Result<bool> {
    match open_lock(root, "owner.lock")?.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

impl Record {
    // Both session and log snapshots must fit the bounded JSON reader even
    // after escaping arbitrary project text. Keep the error and recovery.
    pub fn bound_message(&mut self) {
        let message = &mut self.session.message;
        if message.len() > 64 * 1024 {
            let first = message.floor_char_boundary(16 * 1024);
            let last = message.ceil_char_boundary(message.len() - 47 * 1024);
            message.replace_range(first..last, "\n[...]\n");
        }
    }

    pub fn new(id: String, mode: Mode, project: &Path) -> Result<Self> {
        Ok(Self {
            session: Session {
                id,
                mode,
                state: State::Starting,
                project: project.into(),
                address: None,
                requested_port: None,
                suggested_port: None,
                message: String::new(),
            },
            token: random_token()?,
        })
    }

    pub fn publish(&mut self, root: &Path, state: State) -> Result<()> {
        self.bound_message();
        #[cfg(test)]
        if state == State::Stopping
            && let Ok(barrier) = File::open(root.join("delay-status"))
        {
            barrier.lock_shared()?;
        }
        self.session.state = state;
        if matches!(state, State::Stopped | State::Failed) {
            self.token.clear();
        }
        save(root, RECORD, self).context("Cannot save Serve status. Check local storage.")
    }

    fn name(&self) -> Result<String> {
        let id = &self.session.id;
        ensure!(
            id.len() == 64 && id.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid Serve session."
        );
        Ok(format!(r"\\.\pipe\rproj-serve-{id}"))
    }

    pub fn listen(&self, first: bool) -> Result<NamedPipeServer> {
        Ok(ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create(self.name()?)?)
    }

    // Include the complete session and the private random token. A replaced
    // pipe or a record with another project, mode or port must fail closed.
    fn fingerprint(&self) -> Result<blake3::Hash> {
        Ok(blake3::hash(&serde_json::to_vec(self)?))
    }

    pub async fn control(
        &self,
        pipe: &mut NamedPipeServer,
        listener: Option<&super::ListenerProcess>,
    ) -> Result<bool> {
        let connected = timeout(POLL, pipe.connect()).await;
        let Ok(connected) = connected else {
            return Ok(false);
        };
        if connected.is_err() {
            *pipe = self.listen(false)?;
            return Ok(false);
        }
        // Each client owns a fresh instance. Keep the name reserved across
        // connections without reusing pending reads from the previous peer.
        let mut client = std::mem::replace(pipe, self.listen(false)?);
        // Verify the live record before acting. Stop authorizes only the owned
        // job and must still work when Windows cannot answer a status probe.
        match timeout(Duration::from_secs(1), self.reply(&mut client)).await {
            Ok(Ok(true)) => return Ok(true),
            Ok(Ok(false)) => {}
            _ => return Ok(false),
        }
        if self.session.state == State::Serving {
            let process = listener.context("Missing Serve listener.")?;
            let address = self.session.address.context("Missing Serve address.")?;
            let Ok(Ok(actual)) =
                timeout(Duration::from_secs(2), super::listener::owner(address)).await
            else {
                return Ok(false);
            };
            ensure!(
                actual == Some(process.GetProcessId()?)
                    && process.WaitForSingleObject(Some(0))? == winsafe::co::WAIT::TIMEOUT,
                "The verified Rojo listener on {address} disappeared. Check the logs and restart manually."
            );
        }
        let _ = timeout(POLL, client.write_u8(0)).await;
        Ok(false)
    }

    async fn reply(&self, pipe: &mut NamedPipeServer) -> Result<bool> {
        pipe.write_all(self.fingerprint()?.as_bytes()).await?;
        match pipe.read_u8().await? {
            0 => return Ok(false),
            1 => {}
            _ => bail!("Unknown Serve request."),
        }
        ensure!(self.session.mode == Mode::Background, "{FOREGROUND}");
        let mut token = [0; 64];
        pipe.read_exact(&mut token).await?;
        ensure!(token == self.token.as_bytes(), "Serve ownership changed.");
        pipe.write_u8(1).await?;
        Ok(true)
    }

    #[cfg(test)]
    pub(super) async fn previous_client_status(&self) -> Result<()> {
        // Keep the original CLI wire layout independent of the current
        // serializer, including field order and omitted optional fields.
        #[derive(Serialize)]
        struct PreviousSession<'a> {
            id: &'a str,
            mode: Mode,
            state: State,
            project: &'a Path,
            address: Option<std::net::SocketAddrV4>,
            message: &'a str,
        }
        #[derive(Serialize)]
        struct PreviousRecord<'a> {
            session: PreviousSession<'a>,
            token: &'a str,
        }
        let s = &self.session;
        let previous = PreviousRecord {
            session: PreviousSession {
                id: &s.id,
                mode: s.mode,
                state: s.state,
                project: &s.project,
                address: s.address,
                message: &s.message,
            },
            token: &self.token,
        };
        ensure!(
            self.fingerprint()? == blake3::hash(&serde_json::to_vec(&previous)?),
            "The original CLI cannot verify the current record."
        );
        timeout(Duration::from_secs(5), self.contact(false)).await?
    }

    async fn contact(&self, stop: bool) -> Result<()> {
        let mut pipe = loop {
            match ClientOptions::new().open(self.name()?) {
                Ok(pipe) => break pipe,
                Err(e) if e.raw_os_error() == Some(231) => sleep(POLL).await, // ERROR_PIPE_BUSY
                Err(e) => return Err(e.into()),
            }
        };
        let mut proof = [0; 32];
        pipe.read_exact(&mut proof).await?;
        ensure!(
            &proof == self.fingerprint()?.as_bytes(),
            "Serve ownership changed."
        );
        if stop && self.session.mode == Mode::Background {
            pipe.write_u8(1).await?;
            pipe.write_all(self.token.as_bytes()).await?;
            ensure!(
                pipe.read_u8().await? == 1,
                "Serve did not acknowledge Stop."
            );
        } else {
            pipe.write_u8(0).await?;
            ensure!(pipe.read_u8().await? == 0, "Serve did not confirm status.");
        }
        Ok(())
    }
}

pub(super) fn describe(session: &Session) -> String {
    let project = session.project.display();
    let endpoint = session
        .address
        .map(|a| format!(" on {a}"))
        .unwrap_or_default();
    let mode = session.mode;
    let state = match session.state {
        State::Starting => "Starting Serve",
        State::Serving => "Serving",
        State::Stopping => "Stopping Serve",
        State::Stopped => "Stopped Serve",
        State::Failed => "Serve failed",
        State::Unresponsive => "Serve is unresponsive",
    };
    let mut text = format!("{state} \"{project}\"{endpoint} ({mode:?}).");
    if !session.message.is_empty() {
        text.push_str(&format!("\n{}", session.message));
    }
    if matches!(session.state, State::Serving | State::Starting) {
        text.push_str(match mode {
            Mode::Foreground => "\nPress Ctrl+C in the original Serve terminal to stop.",
            Mode::Background => "\nRun \"rproj serve stop\" to stop.",
        });
    }
    text
}

pub(super) async fn current(root: &Path, stop: bool) -> Result<Option<Session>> {
    checked(root, stop, None).await
}

pub(super) fn last_owner(root: &Path) -> Result<Option<Identity>> {
    Ok(read::<Record>(root, RECORD)?.map(|record| record.session.identity()))
}

async fn checked(root: &Path, stop: bool, expected: Option<&Identity>) -> Result<Option<Session>> {
    let locked = held(root)?;
    let cached = read::<Record>(root, RECORD);
    if !locked {
        // A detached child may be on its way to acquiring owner.lock. Never
        // report the previous session as stopped during that handoff.
        let gate = open_lock(root, "start.lock")?;
        gate.try_lock_shared()
            .context("Serve is starting. Run \"rproj serve status\" before retrying.")?;
        ensure!(!held(root)?, "Serve changed sessions. Retry the command.");
        let Some(mut record) =
            cached.context("Cannot read the last Serve session. Start Serve manually.")?
        else {
            return Ok(None);
        };
        if !matches!(record.session.state, State::Stopped | State::Failed) {
            record.session.state = State::Failed;
            // An abrupt exit bypasses normal failure publication. Retry the
            // endpoint shown to the user, including a temporary port.
            record.session.requested_port = record
                .session
                .address
                .and_then(|address| std::num::NonZeroU16::new(address.port()));
            record.session.message = "The owner exited. Restart Serve manually.".into();
        }
        return Ok(Some(record.session));
    }
    let mut record = cached.ok().flatten().context(UNRESPONSIVE)?;
    if let Some(expected) = expected {
        ensure!(
            record.session.identity() == *expected,
            "Serve changed sessions. Check the current project before retrying."
        );
        ensure!(record.session.mode == Mode::Background, "{FOREGROUND}");
    }
    for _ in 0..3 {
        if !matches!(
            record.session.state,
            State::Starting | State::Serving | State::Stopping
        ) {
            break;
        }
        if matches!(
            timeout(Duration::from_secs(3), record.contact(stop)).await,
            Ok(Ok(()))
        ) {
            return Ok(Some(record.session));
        }
        // A phase transition can race the handshake. Never redirect a Stop
        // request to the next owner, even for the same project and address.
        let Some(next) = read::<Record>(root, RECORD)? else {
            break;
        };
        if next.session.identity() != record.session.identity()
            || next.session.mode != record.session.mode
            || next.session == record.session
            || (next.token != record.token && !next.token.is_empty())
        {
            break;
        }
        record = next;
    }
    // Closing the control pipe and releasing the owner lock are separate
    // steps. Only accept a terminal record once ownership is released.
    if matches!(record.session.state, State::Stopped | State::Failed) {
        for _ in 0..6 {
            if !held(root)?
                && let Some(last) = cached_session(root, &record.session.id)?
                && last == record.session
            {
                return Ok(Some(last));
            }
            sleep(POLL).await;
        }
    }
    record.session.state = State::Unresponsive;
    record.session.message = UNRESPONSIVE.into();
    Ok(Some(record.session))
}

pub(super) async fn show(root: &Path, stop: bool) -> Result<()> {
    let Some(session) = current(root, stop).await? else {
        println!("Serve is stopped.");
        return Ok(());
    };
    ensure!(
        session.state != State::Unresponsive,
        "{}",
        describe(&session)
    );
    if !stop || session.state == State::Stopped {
        println!("{}", describe(&session));
        return Ok(());
    }
    ensure!(session.state != State::Failed, "{}", describe(&session));
    ensure!(session.mode == Mode::Background, "{FOREGROUND}");
    let stopped = wait_for_stop(root, &session).await?;
    println!("{}", describe(&stopped));
    Ok(())
}

pub(super) async fn stop(root: &Path, expected: &Identity) -> Result<Session> {
    let session = checked(root, true, Some(expected))
        .await?
        .context("No active Serve session. Check Serve status.")?;
    ensure!(
        session.identity() == *expected,
        "Serve changed sessions. Check the current project before retrying."
    );
    ensure!(session.mode == Mode::Background, "{FOREGROUND}");
    ensure!(
        matches!(
            session.state,
            State::Serving | State::Starting | State::Stopping
        ),
        "{}",
        describe(&session)
    );
    wait_for_stop(root, &session).await
}

async fn wait_for_stop(root: &Path, session: &Session) -> Result<Session> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let record = read::<Record>(root, RECORD)?.context("Cannot confirm Serve shutdown.")?;
        ensure!(
            record.session.identity() == session.identity()
                && record.session.mode == Mode::Background,
            "Serve changed sessions. Check \"rproj serve status\"."
        );
        match record.session.state {
            State::Stopped if !held(root)? => {
                return Ok(record.session);
            }
            State::Failed => bail!("{}", describe(&record.session)),
            _ => {}
        }
        ensure!(
            Instant::now() < deadline,
            "Cannot confirm Serve shutdown. Run \"rproj serve status\" before retrying."
        );
        sleep(POLL).await;
    }
}

pub(super) fn cached_session(root: &Path, id: &str) -> Result<Option<Session>> {
    Ok(read::<Record>(root, RECORD)?
        .map(|r| r.session)
        .filter(|s| s.id == id))
}

#[test]
fn owner_survives_a_short_status_probe() {
    let dir = tempfile::tempdir().unwrap();
    let probe = open_lock(dir.path(), "owner.lock").unwrap();
    probe.try_lock_shared().unwrap();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_millis(15));
            drop(probe);
        });
        owner(dir.path()).unwrap();
    });
}

#[test]
fn snapshots_remain_readable_during_replacement() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    save(root, RECORD, &0).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..150 {
                    assert!(read::<usize>(root, RECORD).unwrap().is_some());
                }
            });
        }
        for n in 1..=100 {
            save(root, RECORD, &n).unwrap();
        }
    });
    assert_eq!(read::<usize>(root, RECORD).unwrap(), Some(100));
}

#[test]
fn status_preserves_a_terminal_result_published_during_contact() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let lock = owner(root).unwrap();
    let mut record = Record::new(
        random_token().unwrap(),
        Mode::Background,
        &root.join("test.project.json"),
    )
    .unwrap();
    record.publish(root, State::Stopping).unwrap();
    super::runtime().unwrap().block_on(async {
        let pipe = record.listen(true).unwrap();
        let path = root.to_path_buf();
        let peer = tokio::spawn(async move {
            pipe.connect().await.unwrap();
            record.publish(&path, State::Stopped).unwrap();
            drop(pipe);
            sleep(POLL).await;
            drop(lock);
        });
        assert_eq!(
            current(root, false).await.unwrap().unwrap().state,
            State::Stopped
        );
        peer.await.unwrap();
    });
}

#[test]
fn unavailable_control_and_failed_shutdown_never_report_success() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let gate = starting(root).unwrap();
    assert!(
        super::runtime()
            .unwrap()
            .block_on(show(root, true))
            .is_err()
    );
    drop(gate);
    let _owner = owner(root).unwrap();
    let mut record = Record::new(
        random_token().unwrap(),
        Mode::Background,
        &root.join("test.project.json"),
    )
    .unwrap();
    record.publish(root, State::Serving).unwrap();
    super::runtime().unwrap().block_on(async {
        assert_eq!(
            current(root, false).await.unwrap().unwrap().state,
            State::Unresponsive
        );
        assert!(show(root, true).await.is_err());
        assert!(owner(root).is_err());
        let mut pipe = record.listen(true).unwrap();
        let path = root.to_path_buf();
        let client = tokio::spawn(async move { show(&path, true).await });
        // Stop must authenticate even without a listener probe available.
        while !record.control(&mut pipe, None).await.unwrap() {
            assert!(!client.is_finished());
        }
        record.session.message = "Fixture shutdown failure".into();
        record.publish(root, State::Failed).unwrap();
        let err = client.await.unwrap().unwrap_err();
        assert!(
            err.to_string().contains("Fixture shutdown failure"),
            "{err:#}"
        );
    });
}
