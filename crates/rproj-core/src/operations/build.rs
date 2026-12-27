use super::*;
use crate::build::{Consent, Format, Report, Request};
use process_wrap::tokio::{CommandWrap, CreationFlags, JobObject};
use std::sync::mpsc::{self, TryRecvError};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

type Sink = Arc<dyn Fn(OperationEvent) + Send + Sync>;

pub(super) fn execute(
    worker: &Path,
    project: &Path,
    format: Format,
    cancellation: &Cancellation,
    sink: Sink,
) -> Result<OperationOutcome> {
    let request = Request {
        project: project.to_owned(),
        output: None,
        format: Some(format),
        consent: Consent::RecognizedOnly,
    };
    let mut line = serde_json::to_vec(&request)?;
    line.push(b'\n');
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        // Only the worker can tell cancellation from a save already in progress.
        // Wait for the entire job on worker failure. Deliberately omit KillOnDrop
        // so closing Desktop cannot tear down a worker halfway through replacement.
        let mut command = CommandWrap::with_new(worker, |command| {
            command.args([WORKER_FLAG, "build-v1"])
                .current_dir(project)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        });
        command.wrap(JobObject).wrap(CreationFlags(
            windows::Win32::System::Threading::CREATE_NO_WINDOW.0,
        ));
        let mut child = command.spawn()
            .context("Could not start Build. Check the matching CLI and retry.")?;
        let mut input = child.stdin().take().unwrap();
        let reports = child.stdout().take().unwrap();
        let output = tokio::spawn(drain(child.stderr().take().unwrap(), false, sink.clone()));
        let (approve, approval) = mpsc::sync_channel(1);
        let token = cancellation.clone();
        let writer = tokio::spawn(async move {
            if input.write_all(&line).await.is_err() {
                return;
            }
            let mut approved = false;
            while !token.is_cancelled() {
                if !approved {
                    match approval.try_recv() {
                        Ok(()) => {
                            if input.write_all(b"y").await.is_err() {
                                return;
                            }
                            approved = true;
                        }
                        Err(TryRecvError::Disconnected) => return,
                        Err(TryRecvError::Empty) => {}
                    }
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            // Closing stdin requests cancellation, including during review.
        });
        let result = read_reports(reports, &request, approve, &sink).await;
        writer.abort();
        let status = child.wait().await.context(OwnedTeardownUnconfirmed)?;
        let log = output.await;
        let report = result.with_context(|| format!(
            "Build stopped without a confirmed result ({status}). Inspect the build folder before retrying."
        ))?;
        if !matches!(log, Ok(Ok(()))) {
            sink(OperationEvent::Output { stderr: true, text: "Some build output was unavailable.\n".into() });
        }
        match report {
            Report::Saved(saved) if status.success() => {
                sink(OperationEvent::Saved(saved));
                Ok(OperationOutcome::Succeeded)
            }
            Report::Cancelled(text) if status.success() => {
                sink(OperationEvent::Output { stderr: true, text });
                Ok(OperationOutcome::Cancelled)
            }
            Report::Failed { message, uncertain } => {
                let error = anyhow::anyhow!(message);
                Err(if uncertain { error.context(OwnedTeardownUnconfirmed) } else { error })
            }
            _ => bail!("Build ended unexpectedly ({status}). Inspect the build folder before retrying."),
        }
    })
}

async fn read_reports(
    pipe: impl tokio::io::AsyncRead + Unpin,
    request: &Request,
    approve: mpsc::SyncSender<()>,
    sink: &Sink,
) -> Result<Report> {
    let mut lines = BufReader::new(pipe.take(QUERY_LIMIT as u64)).lines();
    let mut approve = Some(approve);
    let mut reviewed = None;
    let mut saving = false;
    let check = |path: &Path| -> Result<()> {
        let expected = request.destination(path.file_stem().and_then(|s| s.to_str()))?;
        let text = expected.path.to_str().context("Invalid project path.")?;
        ensure!(
            path.as_os_str().eq_ignore_ascii_case(std::ffi::OsStr::new(
                text.strip_prefix(r"\\?\").unwrap_or(text)
            )),
            "Unexpected build path."
        );
        Ok(())
    };
    while let Some(line) = lines.next_line().await? {
        let report = serde_json::from_str(&line)?;
        match report {
            Report::Review(path) if !saving => {
                check(&path)?;
                reviewed = Some(path.clone());
                sink(OperationEvent::ReviewBuild {
                    path,
                    approve: approve.take().context("Repeated review.")?,
                });
            }
            Report::Saving if !saving => {
                saving = true;
                sink(OperationEvent::Saving);
            }
            Report::Saved(ref saved) if saving => {
                check(&saved.path)?;
                ensure!(
                    reviewed.as_ref().is_none_or(|path| path == &saved.path),
                    "Reviewed path changed."
                );
                return Ok(report);
            }
            Report::Failed { .. } => return Ok(report),
            Report::Cancelled(_) if !saving => return Ok(report),
            _ => bail!("Unexpected build report."),
        }
    }
    bail!("Missing build result.")
}
