//! The detached owner runs the same checked launch as foreground Serve.
use std::{
    path::Path,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use rproj_core::serve::{Mode, State};
use tokio::time::sleep;

use crate::{
    background_watch::windows::{detached, random_token},
    cli::ServeOptions,
};

use super::{compatibility, session};

const INTERNAL: &str = "--rproj-serve-internal";

pub(super) async fn start(root: &Path, options: ServeOptions) -> Result<()> {
    // Serialize the short handoff. Keep the long-lived owner lock exclusively
    // in the worker, even if the starter exits before receiving its reply.
    let _gate = session::starting(root)?;
    drop(session::owner(root)?);
    let id = random_token()?;
    let _handoff = compatibility::handoff(root, &id)?;
    let payload = serde_json::to_string(&(&id, options.project, options.port))?;
    let exe = std::env::current_exe()?;
    let child = detached::launch(&exe, &[INTERNAL, &payload])
        .context("Cannot detach Serve. The launcher may prohibit job breakaway. Retry from a normal Windows terminal.")?;
    let started = Instant::now();
    loop {
        let exit = detached::exit_code(&child)?;
        if let Some(session) = session::cached_session(root, &id).ok().flatten() {
            match session.state {
                State::Serving => {
                    if let Some(live) = session::current(root, false).await?
                        && live.id == id
                        && live.state == State::Serving
                    {
                        println!("{}", session::describe(&live));
                        println!("Connect separately with the Rojo plugin in Roblox Studio.");
                        return Ok(());
                    }
                }
                State::Failed | State::Stopped => bail!(
                    "{}\nRun \"rproj serve logs\" for details.",
                    session::describe(&session)
                ),
                _ => {}
            }
        }
        ensure!(
            exit.is_none(),
            "Background Serve exited before acknowledging startup. Check \"rproj serve status\" and \"rproj serve logs\"."
        );
        ensure!(
            started.elapsed() < Duration::from_secs(40),
            "Cannot confirm Serve startup. Run \"rproj serve status\" before retrying."
        );
        sleep(Duration::from_millis(40)).await;
    }
}

fn worker(payload: &str) -> Result<()> {
    let (id, project, port): (String, _, _) = serde_json::from_str(payload)?;
    let root = compatibility::storage()?;
    super::runtime()?.block_on(super::serve(
        &root,
        id,
        Mode::Background,
        ServeOptions { project, port },
    ))
}

pub(crate) fn internal_entry() -> Option<Result<()>> {
    internal(std::env::args_os().skip(1))
}

pub(super) fn internal(mut args: impl Iterator<Item = std::ffi::OsString>) -> Option<Result<()>> {
    if args.next().as_deref() != Some(std::ffi::OsStr::new(INTERNAL)) {
        return None;
    }
    Some((|| {
        let payload = args.next().context("Missing Serve request.")?;
        ensure!(args.next().is_none(), "Unexpected Serve worker arguments.");
        worker(payload.to_str().context("Invalid Serve request.")?)
    })())
}
