//! Blocking, UI-independent control of an explicitly located, matching CLI worker.
//! Call these services off the UI thread; output is progress, never a state protocol.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub const WORKER_FLAG: &str = "--rproj-workbench";
pub(crate) const QUERY_LIMIT: usize = 2 * 1024 * 1024 + 4096;

// Only failures after a successful spawn can leave owned teardown unconfirmed.
// Keep startup errors distinct so frontends can recover without a close lock.
#[derive(Debug)]
struct OwnedTeardownUnconfirmed;
impl std::fmt::Display for OwnedTeardownUnconfirmed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Owned worker teardown was not confirmed")
    }
}
impl std::error::Error for OwnedTeardownUnconfirmed {}

#[doc(hidden)]
pub fn owned_teardown_unconfirmed(error: &anyhow::Error) -> bool {
    error.is::<OwnedTeardownUnconfirmed>()
}

#[cfg(windows)]
mod build;
#[path = "operations/composition.rs"]
mod composition;
#[path = "operations/creation.rs"]
mod creation;
#[cfg(feature = "template-editor")]
mod project_template;
mod project_tool;
mod reviewed_update;
mod saved_setups;
mod settings;
mod setup;
mod test_execution;
pub use setup::{SetupEvent, SetupStop};
#[path = "operations/upgrade.rs"]
mod upgrade;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum WatchState {
    Stopped,
    Preparing,
    Watching,
    Stopping,
    Failed,
    Unresponsive,
    Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WatchStatus {
    pub supported: bool,
    pub project: Option<PathBuf>,
    pub state: WatchState,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    StartWatch,
    StopWatch,
    SwitchWatch,
    Check,
    Test,
    Build(crate::build::Format),
}

impl Operation {
    pub fn cancellable(self) -> bool {
        matches!(self, Self::Check | Self::Test | Self::Build(_))
    }
}

/// Reserved by the private default Test worker. Direct CLI exit codes are independent.
pub const STUDIO_GUIDANCE_EXIT: u8 = 254;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationOutcome {
    Succeeded,
    Failed { code: Option<i32> },
    Cancelled,
}

#[derive(Clone, Debug)]
pub enum OperationEvent {
    Started,
    ReviewBuild {
        path: PathBuf,
        approve: std::sync::mpsc::SyncSender<()>,
    },
    Saving,
    Saved(crate::build::SavedPlace),
    Output {
        stderr: bool,
        text: String,
    },
    Finished {
        outcome: OperationOutcome,
    },
}

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone)]
pub struct WorkbenchClient {
    worker: PathBuf,
    busy: Arc<Mutex<()>>,
}

impl WorkbenchClient {
    pub fn plugins(&self, check: bool) -> Result<crate::plugins::Inventory> {
        let verb = if check {
            "plugins-check-v1"
        } else {
            "plugins-v1"
        };
        let text = query(&self.worker, &[WORKER_FLAG, verb], None)?;
        let inventory: crate::plugins::Inventory =
            serde_json::from_str(&text).context("Invalid Studio plugin inventory.")?;
        ensure!(inventory.checked == check, "Unexpected plugin check mode.");
        Ok(inventory)
    }

    pub fn updates_support(&self) -> Result<()> {
        let version = query(&self.worker, &[WORKER_FLAG, "updates-support"], None)
            .context("Update discovery requires a matching desktop/CLI distribution")?;
        ensure!(
            version.trim().parse::<u32>()? == crate::updates::VERSION,
            "Unsupported update worker version"
        );
        Ok(())
    }

    pub fn check_updates(&self, project: &Path) -> Result<crate::updates::Report> {
        let root = project.canonicalize()?;
        let text = query(&self.worker, &[WORKER_FLAG, "updates-v1"], Some(&root))?;
        let report: crate::updates::Report =
            serde_json::from_str(&text).context("Invalid update report")?;
        ensure!(
            report.schema_version == crate::updates::VERSION && report.project == root,
            "Mismatched update report"
        );
        Ok(report)
    }

    pub fn new(worker: PathBuf) -> Result<Self> {
        let worker = worker
            .canonicalize()
            .context("Could not locate the bundled rproj CLI")?;
        let version = query(&worker, &["--version"], None)?;
        ensure!(
            version.trim() == concat!("rproj ", env!("CARGO_PKG_VERSION")),
            "Desktop and CLI versions differ; run `cargo install rproj --locked` to install both"
        );
        Ok(Self {
            worker,
            busy: Arc::new(Mutex::new(())),
        })
    }

    pub fn serve(&self, control: &crate::serve::Control) -> Result<crate::serve::Report> {
        let payload = serde_json::to_string(control)?;
        let output = query(&self.worker, &[WORKER_FLAG, "serve-v1", &payload], None)?;
        serde_json::from_str(&output).context("CLI returned an invalid Serve report.")
    }

    pub fn watch_status(&self) -> Result<WatchStatus> {
        let output = query(&self.worker, &[WORKER_FLAG, "status"], None)?;
        serde_json::from_str(&output).context("CLI returned an invalid Watch status")
    }

    /// Resolve the configured projects folder anew for each browser refresh.
    pub fn projects_root(&self, launch_dir: Option<&Path>) -> Result<PathBuf> {
        use crate::project_discovery::{PROJECTS_CONTEXT_VERSION, ProjectsContext};
        let response = query(&self.worker, &[WORKER_FLAG, "projects-context"], None)
            .context("Cannot read the projects folder from the bundled CLI. Check the configuration and matching distribution")?;
        let context: ProjectsContext = serde_json::from_str(&response)
            .context("Invalid projects context from the bundled CLI")?;
        ensure!(
            context.protocol == PROJECTS_CONTEXT_VERSION,
            "Unsupported projects context; use a matching distribution"
        );
        if context.root.is_absolute() {
            return Ok(context.root);
        }
        ensure!(
            !context.root.as_os_str().is_empty()
                && !context.root.has_root()
                && !matches!(
                    context.root.components().next(),
                    Some(std::path::Component::Prefix(_))
                ),
            "Use an absolute projects folder or a path relative to the launch directory"
        );
        let base = launch_dir
            .filter(|p| p.is_absolute())
            .context("Cannot resolve the relative projects folder without a launch directory")?;
        Ok(base.join(context.root))
    }

    pub fn watch_logs(&self) -> Result<String> {
        query(&self.worker, &[WORKER_FLAG, "logs"], None)
    }

    pub fn catalog(&self) -> Result<Vec<crate::catalog::CatalogEntry>> {
        let output = query(&self.worker, &[WORKER_FLAG, "catalog"], None)?;
        serde_json::from_str(&output).context("CLI returned an invalid package catalog")
    }

    pub fn run(
        &self,
        operation: Operation,
        project: &Path,
        cancellation: &Cancellation,
        sink: impl Fn(OperationEvent) + Send + Sync + 'static,
    ) -> Result<OperationOutcome> {
        let _guard = self
            .busy
            .try_lock()
            .map_err(|_| anyhow::anyhow!("Another operation is running"))?;
        let project = if operation == Operation::StopWatch {
            project.to_path_buf()
        } else {
            project
                .canonicalize()
                .context("Project folder is unavailable")?
        };
        sink(OperationEvent::Started);
        let sink: Arc<dyn Fn(OperationEvent) + Send + Sync> = Arc::new(sink);
        let outcome = if cancellation.is_cancelled() {
            OperationOutcome::Cancelled
        } else if operation.cancellable() {
            execute(
                &self.worker,
                operation,
                &project,
                cancellation,
                sink.clone(),
            )?
        } else {
            // Control calls wait for acknowledgements. Cancelling their launcher cannot
            // establish that a detached Watch was stopped, so controls are not cancellable.
            if matches!(operation, Operation::StopWatch | Operation::SwitchWatch) {
                let output = query(&self.worker, &[WORKER_FLAG, "stop"], None)?;
                sink(OperationEvent::Output {
                    stderr: false,
                    text: output,
                });
                let stopped = self.watch_status()?;
                ensure!(
                    matches!(stopped.state, WatchState::Stopped | WatchState::Failed),
                    "Watch has not acknowledged Stop: {}",
                    stopped.message
                );
            }
            if matches!(operation, Operation::StartWatch | Operation::SwitchWatch) {
                let output = query(&self.worker, &[WORKER_FLAG, "start"], Some(&project))?;
                sink(OperationEvent::Output {
                    stderr: false,
                    text: output,
                });
                let active = self.watch_status()?;
                ensure!(
                    matches!(active.state, WatchState::Preparing | WatchState::Watching)
                        && active.project.as_deref() == Some(&project),
                    "Watch did not acknowledge the requested project: {}",
                    active.message
                );
            }
            OperationOutcome::Succeeded
        };
        sink(OperationEvent::Finished {
            outcome: outcome.clone(),
        });
        Ok(outcome)
    }
}

fn read_bounded(mut pipe: impl Read) -> std::io::Result<Vec<u8>> {
    let mut kept = Vec::new();
    let mut chunk = [0; 8192];
    loop {
        let n = pipe.read(&mut chunk)?;
        if n == 0 {
            return Ok(kept);
        }
        let remaining = QUERY_LIMIT.saturating_sub(kept.len());
        kept.extend_from_slice(&chunk[..n.min(remaining)]);
    }
}

fn query(worker: &Path, args: &[&str], project: Option<&Path>) -> Result<String> {
    let mut command = Command::new(worker);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(project) = project {
        command.current_dir(project);
    } else if let Some(directory) = worker.parent() {
        command.current_dir(directory);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .context("Could not launch rproj CLI worker")?;
    let stdout = child.stdout.take().context("Missing worker stdout")?;
    let stderr = child.stderr.take().context("Missing worker stderr")?;
    let out = std::thread::spawn(move || read_bounded(stdout));
    let err = std::thread::spawn(move || read_bounded(stderr));
    // Serve may spend up to 40 seconds confirming detached startup.
    let serving = args.get(1) == Some(&"serve-v1");
    let deadline = Instant::now() + Duration::from_secs(if serving { 50 } else { 25 });
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            if serving {
                bail!("CLI control timed out. Check \"rproj serve status\" before retrying.");
            }
            if matches!(args.get(1), Some(&"plugins-v1" | &"plugins-check-v1")) {
                bail!("Studio plugin inventory timed out. Refresh to try again.");
            }
            bail!("CLI control timed out; inspect Watch status before retrying");
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let out = out
        .join()
        .map_err(|_| anyhow::anyhow!("Worker output reader failed"))??;
    let err = err
        .join()
        .map_err(|_| anyhow::anyhow!("Worker error reader failed"))??;
    ensure!(
        status.success(),
        "CLI worker failed: {}",
        String::from_utf8_lossy(&err)
    );
    ensure!(
        out.len() < QUERY_LIMIT,
        "CLI response exceeded its size limit"
    );
    String::from_utf8(out).context("CLI worker returned invalid UTF-8")
}

#[cfg(not(windows))]
fn execute(
    _: &Path,
    _: Operation,
    _: &Path,
    _: &Cancellation,
    _: Arc<dyn Fn(OperationEvent) + Send + Sync>,
) -> Result<OperationOutcome> {
    bail!(
        "Desktop execution is currently supported on Windows; direct CLI commands remain available"
    )
}

#[cfg(windows)]
fn execute(
    worker: &Path,
    operation: Operation,
    project: &Path,
    cancellation: &Cancellation,
    sink: Arc<dyn Fn(OperationEvent) + Send + Sync>,
) -> Result<OperationOutcome> {
    let verb = match operation {
        Operation::Build(format) => {
            return build::execute(worker, project, format, cancellation, sink);
        }
        Operation::Check => "check",
        Operation::Test => "test",
        _ => bail!("Watch requires an acknowledged control call."),
    };
    execute_owned(worker, &[WORKER_FLAG, verb], project, cancellation, sink)
}

#[cfg(windows)]
fn execute_owned(
    worker: &Path,
    args: &[&str],
    project: &Path,
    cancellation: &Cancellation,
    sink: Arc<dyn Fn(OperationEvent) + Send + Sync>,
) -> Result<OperationOutcome> {
    let args: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    execute_owned_os(worker, &args, project, cancellation, sink)
}

#[cfg(windows)]
fn execute_owned_os(
    worker: &Path,
    args: &[std::ffi::OsString],
    project: &Path,
    cancellation: &Cancellation,
    sink: Arc<dyn Fn(OperationEvent) + Send + Sync>,
) -> Result<OperationOutcome> {
    use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut command = CommandWrap::with_new(worker, |command| {
            command
                .args(args)
                .current_dir(project)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        });
        command.wrap(KillOnDrop).wrap(JobObject).wrap(CreationFlags(
            windows::Win32::System::Threading::CREATE_NO_WINDOW.0,
        ));
        let mut child = command
            .spawn()
            .context("Could not start owned CLI operation")?;
        async move {
            let stdout = tokio::spawn(drain(
                child.stdout().take().context("Missing worker stdout")?,
                false,
                sink.clone(),
            ));
            let stderr = tokio::spawn(drain(
                child.stderr().take().context("Missing worker stderr")?,
                true,
                sink,
            ));
            let result = loop {
                // Leader exit triggers cleanup even when descendants still hold the pipes.
                if let Some(status) = child.inner_mut().try_wait()? {
                    break if status.success() {
                        OperationOutcome::Succeeded
                    } else {
                        OperationOutcome::Failed {
                            code: status.code(),
                        }
                    };
                }
                if cancellation.is_cancelled() {
                    break OperationOutcome::Cancelled;
                }
                tokio::time::sleep(Duration::from_millis(30)).await;
            };
            // Confirm the job is empty even when descendants have already closed their pipes.
            child.start_kill()?;
            child.wait().await?;
            drop(child);
            stdout.await??;
            stderr.await??;
            Ok::<_, anyhow::Error>(result)
        }
        .await
        .context(OwnedTeardownUnconfirmed)
    })
}

#[cfg(windows)]
async fn drain(
    mut pipe: impl tokio::io::AsyncRead + Unpin,
    stderr: bool,
    sink: Arc<dyn Fn(OperationEvent) + Send + Sync>,
) -> Result<()> {
    use tokio::io::AsyncReadExt;
    let mut bytes = [0; 8192];
    let mut strip = anstream::adapter::StripBytes::new();
    let mut pending = Vec::new();
    loop {
        let n = pipe.read(&mut bytes).await?;
        for printable in strip.strip_next(&bytes[..n]) {
            pending.extend_from_slice(printable);
        }
        let keep = match std::str::from_utf8(&pending) {
            Ok(_) => pending.len(),
            Err(error) if error.error_len().is_none() && n != 0 => error.valid_up_to(),
            Err(_) => pending.len(),
        };
        let text: String = String::from_utf8_lossy(&pending[..keep])
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        pending.drain(..keep);
        if !text.is_empty() {
            sink(OperationEvent::Output { stderr, text });
        }
        if n == 0 {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn worker_output_strips_lute_formatting_across_reads() {
        use tokio::io::AsyncReadExt;

        let pipe = AsyncReadExt::chain(
            b"\x1b[1mResults: \x1b".as_slice(),
            b"[22m\x1b[32m1 passed\x1b[39m, ".as_slice(),
        )
        .chain(b"\x1b[31".as_slice())
        .chain(b"m0 failed\x1b[39m of 1\r\n\t\xf0\x9f".as_slice())
        .chain(b"\xa6\x80\n".as_slice());
        let events = Arc::new(std::sync::Mutex::new(String::new()));
        let collected = events.clone();
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(drain(
                pipe,
                true,
                Arc::new(move |event| {
                    let OperationEvent::Output { stderr, text } = event else {
                        panic!("expected output");
                    };
                    assert!(stderr);
                    collected.lock().unwrap().push_str(&text);
                }),
            ))
            .unwrap();

        assert_eq!(
            *events.lock().unwrap(),
            "Results: 1 passed, 0 failed of 1\n\t🦀\n"
        );
    }
    #[test]
    fn cancellation_is_shared_and_controls_require_acknowledgement() {
        let flag = Cancellation::default();
        let other = flag.clone();
        other.cancel();
        assert!(flag.is_cancelled());
        assert!(!Operation::SwitchWatch.cancellable());
        assert!(Operation::Test.cancellable());
    }
    #[test]
    fn capture_is_bounded_but_drains_both_pipes() {
        let bytes = vec![b'x'; QUERY_LIMIT + 100];
        let mut reader = std::io::Cursor::new(bytes);
        assert_eq!(read_bounded(&mut reader).unwrap().len(), QUERY_LIMIT);
        assert_eq!(reader.position(), (QUERY_LIMIT + 100) as u64);
    }

    #[cfg(windows)]
    #[test]
    fn owned_operation_preserves_failure_and_both_streams() {
        let root = tempfile::tempdir().unwrap();
        let output = Arc::new(Mutex::new(Vec::new()));
        let copy = output.clone();
        let result = execute_owned(
            Path::new("cmd.exe"),
            &[
                "/D",
                "/C",
                "echo worker-out & echo worker-err 1>&2 & exit /B 7",
            ],
            root.path(),
            &Cancellation::default(),
            Arc::new(move |event| copy.lock().unwrap().push(event)),
        )
        .unwrap();
        assert_eq!(result, OperationOutcome::Failed { code: Some(7) });
        let events = output.lock().unwrap();
        assert!(events.iter().any(|e| matches!(e, OperationEvent::Output { stderr: false, text } if text.contains("worker-out"))));
        assert!(events.iter().any(|e| matches!(e, OperationEvent::Output { stderr: true, text } if text.contains("worker-err"))));
    }

    #[cfg(windows)]
    #[test]
    fn cancellation_closes_inherited_descendant_pipes() {
        let root = tempfile::tempdir().unwrap();
        let cancellation = Cancellation::default();
        let trigger = cancellation.clone();
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            trigger.cancel();
        });
        let start = Instant::now();
        let result = execute_owned(
            Path::new("cmd.exe"),
            &["/D", "/C", "ping.exe -n 30 127.0.0.1"],
            root.path(),
            &cancellation,
            Arc::new(|_| {}),
        )
        .unwrap();
        thread.join().unwrap();
        assert_eq!(result, OperationOutcome::Cancelled);
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "Inherited output pipes remained open after cancellation"
        );
    }

    #[cfg(windows)]
    #[test]
    fn owned_errors_distinguish_pre_spawn_from_post_spawn_reader_failure() {
        let root = tempfile::tempdir().unwrap();
        let missing = execute_owned(
            &root.path().join("missing.exe"),
            &[],
            root.path(),
            &Cancellation::default(),
            Arc::new(|_| {}),
        )
        .unwrap_err();
        assert!(!missing.is::<OwnedTeardownUnconfirmed>());
        let reader_failure = execute_owned(
            Path::new("cmd.exe"),
            &["/D", "/C", "echo fault-fixture"],
            root.path(),
            &Cancellation::default(),
            Arc::new(|_| panic!("fixture output sink failure")),
        )
        .unwrap_err();
        assert!(
            reader_failure.is::<OwnedTeardownUnconfirmed>(),
            "{reader_failure:#}"
        );
    }
}
