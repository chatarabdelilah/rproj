// `forbid`, not `deny`: an inner `#[allow(unsafe_code)]` cannot override
// it, so granting an exception has to happen here, in a diff a reviewer
// sees. The crate has never contained `unsafe` - this is what keeps that
// true. It caught its first case immediately: a test written to steer a
// path lookup reached for `std::env::set_var`, which is `unsafe` in
// edition 2024, and the lint forced the better design (pass the base
// directory in, rather than mutating process-global state).
#![forbid(unsafe_code)]

mod background_watch;
mod catalog;
mod catalog_view;
mod cli;
mod commands;
mod config;
mod diagnostics;
mod file_replace;
mod graph;
mod interrupt;
mod path_identity;
mod steps;
mod ui;
mod workbench;

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod test_common;

use std::process::ExitCode;

use clap::{CommandFactory, Parser};

use cli::{Cli, Command};

/// Returns `ExitCode` rather than `anyhow::Result` so the error is printed
/// by `ui::error` instead of by Rust's default `Termination` impl, which
/// writes an uncoloured `Error: ...` with the chain in `Debug` form.
fn main() -> ExitCode {
    #[cfg(windows)]
    if let Some(result) = commands::serve::internal_entry() {
        return ExitCode::from(internal_result_exit_code(result));
    }
    if let Some(result) = background_watch::internal_entry().or_else(workbench::internal_entry) {
        return ExitCode::from(internal_result_exit_code(result));
    }
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let code = error.exit_code() as u8;
            if error.use_stderr() && !is_inspection_invocation() {
                let log = diagnostics::start();
                diagnostics::event(
                    "cli.invalid",
                    "argument parsing failed; raw arguments omitted",
                );
                let _ = error.print();
                log.finish(code);
            } else {
                let _ = error.print();
            }
            return ExitCode::from(code);
        }
    };
    // Inspection is read-only, including avoiding a new global diagnostic log.
    if matches!(
        cli.command,
        Some(Command::Inspect { .. } | Command::Updates { .. } | Command::Plugins { .. })
    ) {
        return ExitCode::from(internal_result_exit_code(dispatch(cli)));
    }
    let log = diagnostics::start();
    log_command(&cli);
    ui::set_verbose(cli.verbose);

    let code = match dispatch(cli) {
        Ok(()) => 0,
        Err(err) => {
            ui::error(&err);
            err.downcast_ref::<commands::test::RunnerFailure>()
                .map(commands::test::RunnerFailure::exit_code)
                .unwrap_or(1)
        }
    };
    log.finish(code);
    ExitCode::from(code)
}

fn is_inspection_invocation() -> bool {
    // Reuse Clap's grammar, including global flags, to classify failed input.
    // Partial matches only control logging; they are never dispatched.
    Cli::command()
        .ignore_errors(true)
        .try_get_matches()
        .is_ok_and(|matches| {
            matches!(
                matches.subcommand_name(),
                Some("inspect" | "updates" | "plugins")
            )
        })
}

fn internal_result_exit_code(result: anyhow::Result<()>) -> u8 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error:#}");
            // A runner can return any byte. Keep its actual code in the diagnostic
            // but never let a runner failure masquerade as Studio guidance.
            if error.is::<commands::test::StudioGuidance>() {
                return rproj_core::operations::STUDIO_GUIDANCE_EXIT;
            }
            error
                .downcast_ref::<commands::test::RunnerFailure>()
                .map(commands::test::RunnerFailure::exit_code)
                .filter(|code| *code != rproj_core::operations::STUDIO_GUIDANCE_EXIT)
                .unwrap_or(1)
        }
    }
}

fn log_command(cli: &Cli) {
    let message = match &cli.command {
        None => "welcome".into(),
        Some(Command::New {
            name,
            reconfigure,
            like,
            save_setup,
        }) => format!(
            "new name={name:?} reconfigure={reconfigure} like={like:?} save_setup={save_setup:?}"
        ),
        Some(Command::Setup { tool }) => format!("setup tool={tool:?}"),
        Some(Command::Configure { key }) => format!("configure key={key:?}"),
        Some(Command::Upgrade { yes }) => format!("upgrade yes={yes}"),
        Some(Command::Watch { .. }) => "watch".into(),
        Some(Command::Serve { .. }) => "serve".into(),
        Some(Command::Build { .. }) => "build".into(),
        Some(Command::Test { args }) => format!(
            "test; {} passthrough arguments (values omitted)",
            args.len()
        ),
        Some(Command::Copy) => "copy (source and clipboard contents omitted)".into(),
        Some(Command::Info { key }) => format!("info key={key:?}"),
        Some(Command::Inspect { .. }) => "inspect".into(),
        Some(Command::Updates { .. }) => "updates".into(),
        Some(Command::Plugins { .. }) => "plugins".into(),
        Some(Command::App { .. }) => "app".into(),
    };
    diagnostics::event("command", message);
}

fn dispatch(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        None => {
            commands::welcome::run();
            Ok(())
        }
        Some(Command::Setup { tool }) => commands::setup::run(tool.as_deref()),
        Some(Command::New {
            name,
            reconfigure,
            like,
            save_setup,
        }) => commands::new::run(&name, reconfigure, like.as_deref(), save_setup.as_deref()),
        Some(Command::Configure { key }) => commands::configure::run(key.as_deref()),
        Some(Command::Upgrade { yes }) => commands::upgrade::run(yes),
        Some(Command::Watch { action }) => match action {
            None => commands::watch::run(),
            Some(cli::WatchCommand::Start) => background_watch::start_in(&std::env::current_dir()?),
            Some(cli::WatchCommand::Status) => background_watch::show_status(),
            Some(cli::WatchCommand::Logs) => background_watch::show_logs(),
            Some(cli::WatchCommand::Stop) => background_watch::stop(),
        },
        #[cfg(windows)]
        Some(Command::Serve { options, action }) => commands::serve::run(options, action),
        #[cfg(not(windows))]
        Some(Command::Serve { .. }) => anyhow::bail!("Rojo Serve requires Windows."),
        #[cfg(windows)]
        Some(Command::Build {
            output,
            format,
            overwrite,
        }) => commands::build::run(output, format, overwrite),
        #[cfg(not(windows))]
        Some(Command::Build { .. }) => anyhow::bail!("Safe place builds require Windows."),
        Some(Command::Test { args }) => commands::test::run(&args),
        Some(Command::Copy) => commands::copy::run(),
        Some(Command::Info { key }) => commands::info::run(key.as_deref()),
        Some(Command::Inspect { path, json }) => commands::inspect::run(path.as_deref(), json),
        Some(Command::Updates { path, json }) => commands::updates::run(path.as_deref(), json),
        Some(Command::Plugins { action }) => commands::plugins::run(action),
        Some(Command::App { path }) => commands::app::run(path.as_deref()),
    }
}
