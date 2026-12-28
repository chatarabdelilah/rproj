use std::{
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
use rproj_core::build::{Consent, Control, Format, PROJECT_FILE, Request, SavedPlace};

mod files;
pub(super) mod paths;
mod worker;
pub(crate) use worker::worker;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::build_while_watching;

#[derive(Debug)]
struct UnconfirmedStop;

impl std::fmt::Display for UnconfirmedStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Could not confirm that all build processes stopped.")
    }
}

pub fn run(output: Option<PathBuf>, format: Option<Format>, overwrite: bool) -> Result<()> {
    let request = Request {
        project: std::env::current_dir()?,
        output,
        format,
        consent: if overwrite {
            Consent::Overwrite
        } else {
            Consent::RecognizedOnly
        },
    };
    let control = Arc::new(Control::default());
    let signal = control.clone();
    ctrlc::try_set_handler(move || {
        signal.cancel();
    })?;
    let saved = build(&request, &control, None)?;
    println!("Saved place \"{}\".", saved.path.display());
    if let Some(message) = saved.warning {
        eprintln!("Warning » {message}");
    }
    Ok(())
}

fn build(
    request: &Request,
    control: &Control,
    desktop: Option<&worker::Session>,
) -> Result<SavedPlace> {
    let _guard = crate::background_watch::mutation_guard(Some(&request.project), true)
        .context("Wait for Watch startup or recovery to finish and retry the build.")?;
    let rojo = crate::steps::executable("rojo")
        .context("Rojo is missing. Restore Rojo on PATH and retry the build.")?;
    #[cfg(not(test))]
    let records = crate::config::GlobalConfig::dirs()
        .ok()
        .map(|dirs| dirs.data_local_dir().join("builds"));
    #[cfg(test)]
    let records = Some(request.project.join("records"));
    execute(request, records.as_deref(), control, desktop, |stage| {
        let status = run_rojo(&rojo, &request.project, stage, control, desktop.is_some())?;
        ensure!(
            status.success(),
            "Rojo failed with {status}. Check \"default.project.json\" and restore any missing tools or dependencies before retrying."
        );
        Ok(())
    })
}

fn execute(
    request: &Request,
    records: Option<&Path>,
    control: &Control,
    desktop: Option<&worker::Session>,
    run: impl FnOnce(&Path) -> Result<()>,
) -> Result<SavedPlace> {
    check(control)?;
    let root = &request.project;
    let _project = paths::directories(root, false)?;
    let (_source, document) = paths::project(root)?;
    let destination = request.destination(document["name"].as_str())?;
    if destination.used_folder_name {
        eprintln!(
            "The project name is missing or unsafe as a filename. Using the project folder name."
        );
    }
    let path = paths::destination(root, &destination.path, &document["tree"])?;
    let output = paths::resolved(&path)?;
    let mut pins = super::serve::build_guard(&output, control)?;
    let _parents = paths::directories(path.parent().context("Choose an output folder.")?, true)?;
    let target = files::Target::claim(root, path, request.consent, records, desktop)?;
    check(control)?;
    target.build(root, destination.format, control, desktop, |stage| {
        run(stage)?;
        super::serve::before_save(&output, &mut pins, control)
    })
}

fn check(control: &Control) -> Result<()> {
    if control.cancelled() {
        return Err(crate::interrupt::Cancelled.into());
    }
    Ok(())
}

fn run_rojo(
    rojo: &Path,
    root: &Path,
    stage: &Path,
    control: &Control,
    desktop: bool,
) -> Result<ExitStatus> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut command = CommandWrap::with_new(rojo, |cmd| {
            cmd.current_dir(root)
                .args(["build", PROJECT_FILE, "-o"])
                .arg(stage)
                .stdin(Stdio::null())
                // Reserve worker stdout for structured reports only.
                .stdout(if desktop {
                    Stdio::from(std::io::stderr())
                } else {
                    Stdio::inherit()
                })
                .stderr(Stdio::inherit());
        });
        command.wrap(KillOnDrop).wrap(JobObject).wrap(CreationFlags(
            windows::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP.0,
        ));
        check(control)?;
        let mut child = command
            .spawn()
            .context("Could not start Rojo. Check the installed tool and retry.")?;
        loop {
            // Poll the job, including descendants launched by tool shims.
            if let Some(status) = child.try_wait().context(UnconfirmedStop)? {
                check(control)?;
                return Ok(status);
            }
            if control.cancelled() {
                if let Err(error) = child.start_kill() {
                    return Err(anyhow::Error::new(crate::interrupt::Cancelled)
                        .context(error)
                        .context(UnconfirmedStop));
                }
                if let Err(error) = child.wait().await {
                    return Err(anyhow::Error::new(crate::interrupt::Cancelled)
                        .context(error)
                        .context(UnconfirmedStop));
                }
                return Err(crate::interrupt::Cancelled.into());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
}
