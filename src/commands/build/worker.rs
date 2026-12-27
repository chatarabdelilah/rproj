use super::*;
use rproj_core::build::Report;
use std::io::{self, BufRead, Read, Write};
use std::sync::mpsc::{self, Receiver};

pub(super) struct Session {
    approval: Receiver<()>,
}

fn report(message: Report) -> Result<()> {
    let mut pipe = io::stdout().lock();
    serde_json::to_writer(&mut pipe, &message)?;
    pipe.write_all(b"\n")?;
    pipe.flush()?;
    Ok(())
}

impl Session {
    pub(super) fn review(&self, path: &Path) -> Result<()> {
        report(Report::Review(path.to_owned()))?;
        self.approval
            .recv()
            .map_err(|_| crate::interrupt::Cancelled)?;
        Ok(())
    }

    pub(super) fn saving(&self) {
        // The atomic transition already won. Losing Desktop cannot abort the save.
        let _ = report(Report::Saving);
    }
}

pub(crate) fn worker() -> Result<()> {
    let mut line = String::new();
    io::stdin().lock().take(1024 * 1024).read_line(&mut line)?;
    let request: Request = serde_json::from_str(&line)?;
    ensure!(
        request.project == std::env::current_dir()?.canonicalize()?
            && request.output.is_none()
            && request.consent == Consent::RecognizedOnly,
        "Invalid Desktop build request. Reopen the project and retry."
    );
    let control = Arc::new(Control::default());
    let (respond, approval) = mpsc::channel();
    let signal = control.clone();
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        let mut byte = [0];
        if input.read_exact(&mut byte).is_ok() && byte[0] == b'y' {
            let _ = respond.send(());
            let _ = input.read_exact(&mut byte);
        }
        // EOF covers both explicit cancellation and loss of the Desktop process.
        signal.cancel();
    });
    report(
        match build(&request, &control, Some(&Session { approval })) {
            Ok(saved) => Report::Saved(saved),
            Err(error)
                if !error.is::<UnconfirmedStop>() && crate::interrupt::is_cancelled(&error) =>
            {
                Report::Cancelled(format!("{error:#}"))
            }
            Err(error) => Report::Failed {
                message: format!("{error:#}"),
                uncertain: error.is::<UnconfirmedStop>(),
            },
        },
    )
}
