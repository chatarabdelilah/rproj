//! Foreground and detached Windows Serve share one project gate and Rojo job.
use std::{
    fs,
    net::{SocketAddrV4, TcpListener},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use process_wrap::tokio::{ChildWrapper, CommandWrap, CreationFlags, JobObject, KillOnDrop};
use rproj_core::{
    FileState, PresenceState, Realm,
    build::PROJECT_FILE,
    serve::{Control, Mode, Report, Request, State, Status},
};

use super::build::paths;
use crate::{
    background_watch::windows::random_token,
    cli::{ServeCommand, ServeOptions},
    interrupt,
    steps::{jest, wally},
};

mod background;
mod compatibility;
mod listener;
mod output;
mod session;
#[cfg(test)]
mod tests;
pub(crate) use background::internal_entry;
pub(crate) use compatibility::{Access, before_save, build_guard, guard};

#[cfg(test)]
pub(crate) fn with_active_serve(root: &std::path::Path, check: impl FnOnce()) {
    let _active = compatibility::Gate::start(root)
        .unwrap()
        .publish(&root.join("default.project.json"), &[])
        .unwrap();
    check();
}

fn runtime() -> Result<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?)
}

pub(crate) fn worker(control: Control) -> Result<Report> {
    let root = &compatibility::storage()?;
    let runtime = runtime()?;
    let session = match control {
        Control::Status => runtime.block_on(session::current(root, false))?,
        Control::Logs(owner) => {
            let text = output::recent(root, Some(&owner))?;
            return Ok(Report::Logs { owner, text });
        }
        Control::Stop { owner, switch_to } => {
            let _target = if let Some(request) = switch_to {
                ensure!(
                    request.project.is_absolute(),
                    "Choose a saved Rojo project file."
                );
                // Validate before interrupting the old owner. The new owner
                // repeats inspection under its gate and checks the freed port.
                let folder = request
                    .project
                    .parent()
                    .context("Choose a saved Rojo project file.")?;
                let gate = compatibility::Gate::start(folder)?;
                let target = inspect(&request)
                    .context("Cannot switch Serve. Check the selected file and retry.")?;
                drop(gate.check(&target.mounts)?);
                let current = runtime
                    .block_on(session::current(root, false))?
                    .filter(|s| {
                        s.identity() == owner
                            && s.mode == Mode::Background
                            && s.state == State::Serving
                    })
                    .context(
                        "Cannot verify the original server. Check Serve status before switching.",
                    )?;
                ensure!(
                    !rproj_core::serve::same_project(&current.project, &request.project)
                        .context("Cannot compare the two Rojo project files. Restore access to both files or stop the current server manually.")?,
                    "This Rojo project is already serving."
                );
                let address = target.status.address;
                if current.address != Some(address)
                    && let Err(error) = available(address, Some(&request.project), true)
                {
                    if let Some(suggested) = error
                        .downcast_ref::<Busy>()
                        .and_then(|busy| std::num::NonZeroU16::new(busy.next))
                    {
                        return Ok(Report::SwitchBusy {
                            owner,
                            request,
                            port: address.port(),
                            suggested,
                        });
                    }
                    return Err(error);
                }
                Some(target)
            } else {
                None
            };
            Some(runtime.block_on(session::stop(root, &owner))?)
        }
        Control::Start { request, previous } => {
            ensure!(
                request.project.is_absolute(),
                "Choose a saved Rojo project file."
            );
            // A file can disappear while a menu is open. Reject it before
            // replacing the previous background session and its output.
            ensure!(
                crate::path_identity::identity(&request.project, false)?.is_some(),
                "Cannot find \"{}\". Choose a saved Rojo project file.",
                request.project.display()
            );
            let options = ServeOptions {
                project: Some(request.project),
                port: request.port,
            };
            Some(runtime.block_on(background::launch(root, options, Some(&previous)))?)
        }
    };
    Ok(Report::Status(session))
}

pub(crate) fn run(options: ServeOptions, action: Option<ServeCommand>) -> Result<()> {
    let root = compatibility::storage()?;
    let runtime = runtime()?;
    match action {
        None => {
            interrupt::install()?;
            runtime.block_on(serve(&root, random_token()?, Mode::Foreground, options))
        }
        Some(ServeCommand::Start(options)) => runtime.block_on(background::start(&root, options)),
        Some(ServeCommand::Status) => runtime.block_on(session::show(&root, false)),
        Some(ServeCommand::Stop) => runtime.block_on(session::show(&root, true)),
        Some(ServeCommand::Logs) => output::show(&root),
    }
}

struct Owner<'a> {
    storage: &'a Path,
    deadline: Instant,
    record: session::Record,
    pipe: tokio::net::windows::named_pipe::NamedPipeServer,
    output: output::Output,
}

impl Owner<'_> {
    fn publish(&mut self, state: State) -> Result<()> {
        self.record.session.state = state;
        self.record.bound_message();
        let output = self.output.snapshot(self.storage, &self.record.session);
        if let Err(error) = &output {
            let message = &mut self.record.session.message;
            if !message.is_empty() {
                message.push('\n');
            }
            message.push_str(&format!("{error:#} Recent output may be incomplete."));
        }
        self.record.publish(self.storage, state)?;
        output
    }

    fn background(&self) -> bool {
        self.record.session.mode == Mode::Background
    }

    fn note(&mut self, message: String) {
        if !self.background() {
            eprintln!("{message}");
        }
        self.record.session.message = message;
    }
}

async fn serve(storage: &Path, id: String, mode: Mode, options: ServeOptions) -> Result<()> {
    let gate = (mode == Mode::Foreground)
        .then(|| session::starting(storage))
        .transpose()?;
    let _lock = session::owner(storage)?;
    if mode == Mode::Background {
        compatibility::verify_handoff(storage, &id)?;
    }
    drop(gate);
    let selected = options
        .project
        .as_deref()
        .unwrap_or(Path::new(PROJECT_FILE));
    let project = std::path::absolute(selected)?;
    let mut record = session::Record::new(id, mode, &project)?;
    // Keep an explicit endpoint through interrupted preparation. Only the
    // listener check can transition this record from Starting to Serving.
    record.session.address = options
        .port
        .map(|port| SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, port.get()));
    let mut owner = Owner {
        storage,
        deadline: Instant::now() + Duration::from_secs(30),
        pipe: record.listen(true)?,
        record,
        output: output::Output::new(),
    };
    let request = Request {
        project,
        port: options.port,
    };
    // Background errors and retry commands can be viewed from any folder.
    let selection = match mode {
        Mode::Background => Some(request.project.clone()),
        Mode::Foreground => options.project,
    };
    let result = run_owner(&mut owner, request, selection.as_deref()).await;
    // Join the periodic writer even on failure. Never let a late write
    // replace terminal output or escape this session's ownership.
    let result = result.and(owner.output.flush().await);
    if let Err(error) = &result {
        // Keep retry metadata out of the live record. Existing CLI clients
        // must serialize the same complete record for the pipe handshake.
        if let Some(busy) = error.downcast_ref::<Busy>() {
            owner.record.session.suggested_port = std::num::NonZeroU16::new(busy.next);
        }
        let message = &mut owner.record.session.message;
        if !message.is_empty() {
            message.push('\n');
        }
        message.push_str(&format!("{error:#}"));
        owner.publish(State::Failed)?;
    } else {
        owner.record.session.message.clear();
        owner.publish(State::Stopped)?;
        if mode == Mode::Foreground {
            println!("{}", session::describe(&owner.record.session));
        }
    }
    result
}

struct Prepared {
    rojo: PathBuf,
    status: Status,
    sources: Vec<fs::File>,
    reservation: Result<(compatibility::Active, std::sync::mpsc::Sender<()>)>,
}

async fn run_owner(
    owner: &mut Owner<'_>,
    request: Request,
    selection: Option<&Path>,
) -> Result<()> {
    output::begin(owner.storage, &owner.record.session)?;
    owner.publish(State::Starting)?;
    // Filesystem inspection and the output reservation can block. Service the
    // pipe on this thread until preparation has released its guards or handed
    // them back. A cancelled preparation must never launch a late server.
    let selected = selection.map(Path::to_path_buf);
    let background = owner.background();
    // A Windows filesystem call can stall even after cancellation. A dedicated
    // thread lets this CLI process exit without waiting on Tokio's blocking
    // pool. Only this owner can launch Rojo from the returned preparation.
    let preparing = std::thread::Builder::new().spawn(move || {
        let inspect = || prepare(request, selected.as_deref(), background);
        #[cfg(test)]
        {
            if std::env::var_os("RPROJ_TEST_STALLED_READ").is_some() {
                std::thread::sleep(Duration::from_secs(30));
            }
            let root = PathBuf::from(std::env::var_os("RPROJ_TEST_SERVE_ROOT").unwrap());
            crate::background_watch::with_test_root(&root.join("watch"), inspect)
        }
        #[cfg(not(test))]
        inspect()
    })?;
    while !preparing.is_finished() {
        let expired = Instant::now() >= owner.deadline;
        if expired || interrupt::requested() || owner.record.control(&mut owner.pipe, None).await? {
            interrupt::request();
            owner.publish(State::Stopping)?;
            let deadline = Instant::now() + Duration::from_secs(1);
            while !preparing.is_finished() {
                ensure!(
                    Instant::now() < deadline,
                    "Cannot confirm cancellation of Serve preparation. Check project storage before retrying."
                );
                owner.record.control(&mut owner.pipe, None).await?;
            }
            ensure!(
                !expired,
                "Serve preparation timed out. Check for running builds and retry."
            );
            return Ok(());
        }
    }
    let prepared = preparing
        .join()
        .map_err(|_| anyhow::anyhow!("Serve preparation failed."))??;
    let status = &prepared.status;
    owner.record.session.address = Some(status.address);
    if let Some(address) = &status.overridden_address {
        owner.note(format!(
            "Overriding \"serveAddress\" \"{address}\" with \"127.0.0.1\" for this session. The project file is unchanged. Run Rojo directly for network access."
        ));
    }
    let _active = prepared.reservation?;
    owner.publish(State::Starting)?;
    if owner.record.control(&mut owner.pipe, None).await? {
        return Ok(());
    }
    ensure!(
        Instant::now() < owner.deadline,
        "Serve preparation timed out. Check the project and retry."
    );
    let root = status
        .project
        .parent()
        .context("Missing project directory.")?;
    launch(
        owner,
        &prepared.rojo,
        root,
        status,
        selection,
        prepared.sources,
    )
    .await
}

struct Inputs {
    watch: crate::background_watch::windows::MutationGuard,
    rojo: PathBuf,
    status: Status,
    sources: Vec<fs::File>,
    mounts: Vec<PathBuf>,
    projects: Vec<PathBuf>,
}

fn inspect(request: &Request) -> Result<Inputs> {
    let project = request.project.as_path();
    ensure!(
        project
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|s| s.ends_with(".project.json"))
            && crate::path_identity::identity(project, false)?.is_some(),
        "Choose a saved Rojo project file with \"--project\". Check \"{}\".",
        project.display()
    );
    let root = project
        .parent()
        .context("Choose a saved Rojo project file.")?;
    let rojo = crate::steps::executable("rojo")
        .context("Rojo is missing. Restore Rojo on PATH and retry Serve.")?;
    let (source, document) = paths::document(project)?;
    let status = request.resolve(&document)?;
    let mut sources = vec![source];
    let mut projects = vec![project.to_owned()];
    let (mounts, _) = paths::serve_mounts(
        project,
        &document["tree"],
        Some(&mut sources),
        true,
        &mut projects,
    )?;
    let watch = crate::background_watch::windows::serve_guard(root, &mounts)
        .context("Wait for Watch preparation to finish before starting Serve.")?;
    packages(root, &mounts)?;
    Ok(Inputs {
        watch,
        rojo,
        status,
        sources,
        mounts,
        projects,
    })
}

fn prepare(request: Request, selection: Option<&Path>, background: bool) -> Result<Prepared> {
    let project = request.project.as_path();
    let root = project
        .parent()
        .context("Choose a saved Rojo project file.")?;
    let gate = compatibility::Gate::start(root)?;
    let Inputs {
        watch: _watch,
        rojo,
        status,
        sources,
        mounts,
        projects,
    } = inspect(&request)?;
    // Report a busy port before waiting for a Build reservation. Keep the
    // selected address and override guidance even on a failed reservation.
    let reservation = available(status.address, selection, background).and_then(|()| {
        let active = gate.publish(project, &mounts)?;
        let observer = compatibility::observe(&compatibility::storage()?, project, projects)?;
        Ok((active, observer))
    });
    Ok(Prepared {
        rojo,
        status,
        sources,
        reservation,
    })
}

fn packages(root: &Path, mounts: &[PathBuf]) -> Result<()> {
    if !root.join("wally.toml").try_exists()? {
        return Ok(());
    }
    let snapshot = rproj_core::inspect(root)?;
    ensure!(
        snapshot.files.wally.state == FileState::Ready,
        "Check \"wally.toml\" before starting Serve."
    );
    for package in snapshot.packages {
        if package.realm == Realm::Dev {
            let dev = paths::resolved(&root.join(package.realm.directory()))?;
            if !mounts
                .iter()
                .any(|m| rproj_core::serve::synced(&dev, m) || rproj_core::serve::synced(m, &dev))
            {
                continue;
            }
        }
        ensure!(
            package.presence.state == PresenceState::Present,
            "Restore the Wally dependency \"{}\" in \"{}\" before retrying Serve.",
            package.alias,
            package.realm.directory()
        );
    }
    Ok(())
}

// While serving, Watch and Test must reuse prepared inputs. Even a nominally
// idempotent install can replace an entire package tree under Rojo.
pub(crate) fn prepared(
    root: &Path,
    project: Option<&crate::graph::ProjectGraph>,
    testing: bool,
) -> Result<()> {
    let jest = project.and_then(|p| p.test_runner()) == Some(crate::graph::TestRunner::JestRoblox);
    let selected = project.map(|p| p.packages.as_slice()).unwrap_or_default();
    if !testing
        || project.is_some_and(|p| p.package_workflow == crate::config::PackageWorkflow::Wally)
    {
        let ready = if root.join("wally.toml").try_exists()? {
            wally::packages_ready(root, selected)
        } else {
            !jest && selected.is_empty()
        };
        if !ready {
            rproj_core::serve::check_operation(&[], rproj_core::serve::Operation::Restore)?;
        }
    }
    if jest {
        let project = project.context("Check the Jest project configuration.")?;
        let production = serde_json::from_slice(&fs::read(root.join(PROJECT_FILE))?)?;
        ensure!(
            fs::read_to_string(root.join(jest::PROJECT_FILE)).ok()
                == Some(jest::project_contents(&production)?)
                && (!testing
                    || fs::read_to_string(root.join(jest::CONFIG_FILE)).ok()
                        == Some(jest::merged_config(root, project.jest_backend())?)),
            "Stop Serve before refreshing the Jest configuration. Run \"rproj serve stop\" or press Ctrl+C in the original Serve terminal."
        );
    }
    Ok(())
}

// PowerShell treats the four typographic apostrophes as delimiters too.
fn quote_powershell(value: &str) -> String {
    let mut quoted = String::new();
    for c in value.chars() {
        if matches!(c, '\'' | '\u{2018}'..='\u{201b}') {
            quoted.push(c);
        }
        quoted.push(c);
    }
    quoted
}

#[derive(Debug)]
struct Busy {
    next: u16,
    message: String,
}

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Busy {}

fn busy(address: SocketAddrV4, selection: Option<&Path>, background: bool) -> anyhow::Error {
    let mode = if background { " start" } else { "" };
    let port = address.port();
    let next = TcpListener::bind((*address.ip(), 0))
        .and_then(|listener| listener.local_addr())
        .map(|addr| addr.port())
        .ok()
        .filter(|p| *p != port)
        .unwrap_or(if port == u16::MAX { port - 1 } else { port + 1 });
    let flag = selection
        .map(|p| format!(" --project '{}'", quote_powershell(&p.to_string_lossy())))
        .unwrap_or_default();
    Busy { next, message: format!(
        "Port {port} is busy. Leave the existing server running and retry in PowerShell with\nrproj serve{mode}{flag} --port {next}"
    ) }.into()
}

fn available(address: SocketAddrV4, selection: Option<&Path>, background: bool) -> Result<()> {
    match TcpListener::bind(address) {
        Ok(_) => Ok(()),
        Err(e)
            if e.kind() == std::io::ErrorKind::AddrInUse
                || e.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            Err(busy(address, selection, background))
        }
        Err(e) => {
            Err(e).with_context(|| format!("Cannot bind to {address}. Check the port and retry."))
        }
    }
}

async fn launch(
    owner: &mut Owner<'_>,
    rojo: &Path,
    root: &Path,
    status: &Status,
    selection: Option<&Path>,
    sources: Vec<fs::File>,
) -> Result<()> {
    let address = status.address;
    let file = status
        .project
        .file_name()
        .context("Missing project filename.")?;
    let mut command = CommandWrap::with_new(rojo, |cmd| {
        cmd.current_dir(root)
            .args(["serve", "--address", "127.0.0.1", "--port"])
            .arg(address.port().to_string())
            .arg(Path::new(".").join(file));
        if owner.background() {
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        }
    });
    command
        .wrap(KillOnDrop)
        .wrap(JobObject)
        .wrap(CreationFlags(if owner.background() {
            windows::Win32::System::Threading::CREATE_NO_WINDOW.0
        } else {
            windows::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP.0
        }));
    interrupt::check()?;
    let mut child = command
        .spawn()
        .context("Cannot start Rojo. Check the installed tool and retry.")?;
    if owner.background() {
        owner
            .output
            .drain(child.stdout().take().context("Missing Rojo output.")?);
        owner
            .output
            .drain(child.stderr().take().context("Missing Rojo errors.")?);
    }
    let result = supervise(owner, child.as_mut(), status, selection, sources).await;
    // Terminate only through the job we created. A cached PID never authorizes a kill.
    // Initiate termination before any potentially blocking status write.
    let killing = child
        .start_kill()
        .context("Cannot stop the Serve process tree.");
    let stopping = if result.is_ok() {
        owner.publish(State::Stopping)
    } else {
        Ok(())
    };
    let shutdown = async {
        killing?;
        child
            .wait()
            .await
            .context("Cannot confirm that Serve stopped.")?;
        if let Ok(Some(process)) = &result {
            ensure!(
                listener::owner(address).await? != Some(process.GetProcessId()?),
                "Cannot confirm release of the Serve listener on {address}."
            );
        }
        Ok::<_, anyhow::Error>(())
    };
    let stopped = {
        let mut wait = std::pin::pin!(tokio::time::timeout(Duration::from_secs(8), shutdown));
        loop {
            if let Ok(result) = tokio::time::timeout(Duration::from_millis(50), &mut wait).await {
                break result;
            }
            if owner.record.session.state == State::Stopping {
                owner.record.control(&mut owner.pipe, None).await?;
            }
        }
    };
    drop(child);
    let drained = owner.output.finish().await;
    stopped.context("Timed out waiting for Serve shutdown.")??;
    result?;
    stopping?;
    drained
}

type ListenerProcess = winsafe::guard::CloseHandleGuard<winsafe::HPROCESS>;

async fn supervise(
    owner: &mut Owner<'_>,
    child: &mut dyn ChildWrapper,
    status: &Status,
    selection: Option<&Path>,
    sources: Vec<fs::File>,
) -> Result<Option<ListenerProcess>> {
    let mut server: Option<ListenerProcess> = None;
    let address = status.address;
    let leader = child.id().context("Cannot identify the Rojo process.")?;
    // Keep the launcher's identity reserved even if it exits immediately
    // after spawning Rojo and try_wait reaps it before the first probe.
    let launcher = winsafe::HPROCESS::OpenProcess(
        winsafe::co::PROCESS::QUERY_LIMITED_INFORMATION,
        false,
        leader,
    )?;
    let launched = listener::created(&launcher)?;
    let mut startup = Some(sources);
    let mut verified = Instant::now();
    loop {
        owner
            .output
            .check(owner.storage, &owner.record.session)
            .await?;
        if interrupt::requested() {
            break;
        }
        if let Some(exit) = child.try_wait()? {
            if startup.is_some() {
                available(address, selection, owner.background())?;
            }
            bail!(
                "Rojo exited unexpectedly with {exit}. Check \"{}\", the tool installation and the Rojo output before retrying.",
                status.project.display()
            );
        }
        if let Some(process) = &server {
            ensure!(
                process.WaitForSingleObject(Some(0))? == winsafe::co::WAIT::TIMEOUT,
                "The Rojo listener on {address} exited. Check Rojo output and retry Serve."
            );
            // A live process can lose its socket without exiting. A failed
            // observation alone never authorizes ending a healthy session.
            if verified.elapsed() >= Duration::from_secs(5) {
                if let Ok(Ok(actual)) =
                    tokio::time::timeout(Duration::from_secs(1), listener::owner(address)).await
                {
                    ensure!(
                        actual == Some(process.GetProcessId()?),
                        "The verified Rojo listener on {address} disappeared. Check the logs and restart manually."
                    );
                }
                verified = Instant::now();
            }
            if owner.record.control(&mut owner.pipe, Some(process)).await? {
                break;
            }
            continue;
        } else {
            let mut probe = std::pin::pin!(listener::probe(address, leader, launched));
            let state = loop {
                if interrupt::requested() {
                    break listener::State::Waiting;
                }
                ensure!(
                    Instant::now() < owner.deadline,
                    "Cannot verify Rojo listening on {address}. Check the tool and project before retrying."
                );
                if let Ok(result) =
                    tokio::time::timeout(Duration::from_millis(75), &mut probe).await
                {
                    if interrupt::requested() {
                        break listener::State::Waiting;
                    }
                    break result?;
                }
                if owner.record.control(&mut owner.pipe, None).await? {
                    return Ok(None);
                }
            };
            match state {
                listener::State::Waiting => {}
                listener::State::Busy => return Err(busy(address, selection, owner.background())
                    .context("Cannot verify the listener's process tree. If using nested launchers, retry with Rojo directly on PATH.")),
                listener::State::Owned(process) => {
                    server = Some(process);
                    verified = Instant::now();
                    drop(startup.take());
                    owner.publish(State::Serving)?;
                    if !owner.background() {
                        println!("Serving \"{}\" on {address}. Press Ctrl+C here to stop.", status.project.display());
                        println!("Connect separately with the Rojo plugin in Roblox Studio.");
                    }
                }
            }
        }
        if owner
            .record
            .control(&mut owner.pipe, server.as_ref())
            .await?
        {
            break;
        }
    }
    Ok(server)
}
