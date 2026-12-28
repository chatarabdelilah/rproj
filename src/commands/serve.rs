//! Windows foreground Serve. Rojo owns the protocol and all terminal streams.
use std::{
    fs,
    net::{SocketAddrV4, TcpListener},
    num::NonZeroU16,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
use rproj_core::{
    FileState, PresenceState, Realm,
    build::PROJECT_FILE,
    serve::{Request, Status},
};

use super::build::paths;
use crate::{
    interrupt,
    steps::{jest, wally},
};

mod compatibility;
mod listener;
#[cfg(test)]
mod tests;
pub(crate) use compatibility::{Access, before_save, build_guard, guard};

pub(crate) fn run(selection: Option<PathBuf>, port: Option<NonZeroU16>) -> Result<()> {
    interrupt::install()?;
    let _owner = compatibility::owner()?;
    let selected = selection.as_deref().unwrap_or(Path::new(PROJECT_FILE));
    let project = std::path::absolute(selected)?;
    ensure!(
        project
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|s| s.ends_with(".project.json"))
            && crate::path_identity::identity(&project, false)?.is_some(),
        "Choose a saved Rojo project file with \"--project\". Check \"{}\".",
        selected.display()
    );
    let root = project
        .parent()
        .context("Choose a saved Rojo project file.")?;
    let gate = compatibility::Gate::start(root)?;
    let watch = crate::background_watch::mutation_guard(Some(root), true)
        .context("Wait for Watch preparation to finish before starting Serve.")?;
    let rojo = crate::steps::executable("rojo")
        .context("Rojo is missing. Restore Rojo on PATH and retry Serve.")?;
    let (source, document) = paths::document(&project)?;
    let status = Request {
        project: project.clone(),
        port,
    }
    .resolve(&document)?;
    let mut sources = vec![source];
    let mounts = paths::serve_mounts(&project, &document["tree"], &mut sources, true)?;
    packages(root, &mounts)?;
    if let Some(address) = &status.overridden_address {
        eprintln!(
            "Overriding \"serveAddress\" \"{address}\" with \"127.0.0.1\" for this session. The project file is unchanged. Run Rojo directly for network access."
        );
    }
    available(status.address, selection.as_deref())?;
    let _active = gate.publish(&project, &mounts)?;
    drop(watch);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(launch(&rojo, root, &status, selection.as_deref(), sources))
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
pub(super) fn prepared(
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
            "Press Ctrl+C in the original Serve terminal before refreshing the Jest configuration."
        );
    }
    Ok(())
}

fn busy(address: SocketAddrV4, selection: Option<&Path>) -> anyhow::Error {
    let port = address.port();
    let next = TcpListener::bind((*address.ip(), 0))
        .and_then(|listener| listener.local_addr())
        .map(|addr| addr.port())
        .ok()
        .filter(|p| *p != port)
        .unwrap_or(if port == u16::MAX { port - 1 } else { port + 1 });
    let flag = selection
        .map(|p| format!(" --project '{}'", p.to_string_lossy().replace('\'', "''")))
        .unwrap_or_default();
    anyhow::anyhow!(
        "Port {port} is busy. Leave the existing server running and retry in PowerShell with\nrproj serve{flag} --port {next}"
    )
}

fn available(address: SocketAddrV4, selection: Option<&Path>) -> Result<()> {
    match TcpListener::bind(address) {
        Ok(_) => Ok(()),
        Err(e)
            if e.kind() == std::io::ErrorKind::AddrInUse
                || e.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            Err(busy(address, selection))
        }
        Err(e) => {
            Err(e).with_context(|| format!("Cannot bind to {address}. Check the port and retry."))
        }
    }
}

async fn launch(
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
    });
    command.wrap(KillOnDrop).wrap(JobObject).wrap(CreationFlags(
        windows::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP.0,
    ));
    interrupt::check()?;
    let mut child = command
        .spawn()
        .context("Cannot start Rojo. Check the installed tool and retry.")?;
    let leader = child.id().context("Cannot identify the Rojo process.")?;
    // Keep the launcher's identity reserved even if it exits immediately
    // after spawning Rojo and try_wait reaps it before the first probe.
    let launcher = winsafe::HPROCESS::OpenProcess(
        winsafe::co::PROCESS::QUERY_LIMITED_INFORMATION,
        false,
        leader,
    )?;
    let launched = listener::created(&launcher)?;
    let started = Instant::now();
    let mut startup = Some(sources);
    let mut server: Option<winsafe::guard::CloseHandleGuard<winsafe::HPROCESS>> = None;
    loop {
        if interrupt::requested() {
            child
                .start_kill()
                .context("Cannot stop the Serve process tree.")?;
            child
                .wait()
                .await
                .context("Cannot confirm that Serve stopped.")?;
            println!("Stopped Serve on {address}.");
            return Ok(());
        }
        if let Some(exit) = child.try_wait()? {
            if startup.is_some() {
                available(address, selection)?;
            }
            bail!(
                "Rojo exited unexpectedly with {exit}. Check \"{}\", the tool installation and the Rojo output before retrying.",
                status.project.display()
            );
        }
        if let Some(process) = &server {
            ensure!(
                process.GetExitCodeProcess()? == 259,
                "The Rojo listener on {address} exited. Check Rojo output and retry Serve."
            );
        } else {
            let mut probe = std::pin::pin!(listener::probe(address, leader, launched));
            let state = loop {
                if interrupt::requested() {
                    break listener::State::Waiting;
                }
                ensure!(
                    started.elapsed() < Duration::from_secs(30),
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
            };
            match state {
                listener::State::Waiting => {}
                listener::State::Busy => return Err(busy(address, selection)
                    .context("Cannot verify the listener's process tree. If using nested launchers, retry with Rojo directly on PATH.")),
                listener::State::Owned(process) => {
                    server = Some(process);
                    drop(startup.take());
                    println!(
                        "Serving \"{}\" on {address}. Press Ctrl+C here to stop.",
                        status.project.display()
                    );
                    println!("Connect separately with the Rojo plugin in Roblox Studio.");
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(75)).await;
    }
}
