use std::path::Path;
use std::process::Command;
use std::{error::Error, fmt};

use anyhow::{Context, Result, bail};

use crate::catalog::tool_catalog::SYSTEM_APPS;
use crate::config::{PackageWorkflow, project_file};
use crate::graph::TestRunner;
use crate::steps::{bootstrap, jest, studio_plugin, toolchain, wally};
use crate::ui;
use rproj_core::test_execution::{invocation, uses_studio_cli};

pub(crate) mod checked;

#[derive(Debug)]
pub(crate) struct RunnerFailure {
    program: String,
    code: i32,
}

impl RunnerFailure {
    pub(crate) fn runner_exit_code(&self) -> i32 {
        self.code
    }

    pub(crate) fn exit_code(&self) -> u8 {
        u8::try_from(self.code).unwrap_or(1)
    }
}

impl fmt::Display for RunnerFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} reported test failures (exit code {})",
            self.program, self.code
        )
    }
}

impl Error for RunnerFailure {}

#[derive(Debug)]
pub(crate) struct StudioGuidance;

impl fmt::Display for StudioGuidance {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Run TestEZ specs in Roblox Studio with TestEZ Companion. For Lute-native tests, pass explicit arguments, such as `rproj test -- tests`.")
    }
}

impl Error for StudioGuidance {}

pub fn run(arguments: &[String]) -> Result<()> {
    let project_dir = std::env::current_dir().context("failed to read current directory")?;
    run_in(&project_dir, arguments)
}

pub(super) fn run_in(project_dir: &Path, arguments: &[String]) -> Result<()> {
    let _guard = crate::background_watch::mutation_guard(Some(project_dir), true)?;
    let Some(project) = project_file::load_from(project_dir)? else {
        bail!("no rproj.toml here - `rproj test` needs the recorded Testing capability");
    };
    run_project(project_dir, &project, arguments)
}

fn run_project(
    project_dir: &Path,
    project: &crate::graph::ProjectGraph,
    arguments: &[String],
) -> Result<()> {
    let Some(runner) = project.test_runner() else {
        bail!("Testing is not enabled for this project; select it when creating a project");
    };
    if !project.testing_is_compatible() {
        bail!("Jest Roblox requires the Wally dependency workflow");
    }
    if runner == TestRunner::TestEz && arguments.is_empty() {
        bail!(StudioGuidance);
    }

    #[cfg(windows)]
    let access = super::serve::Access::new(project_dir)?;
    #[cfg(windows)]
    if access.serving() {
        super::serve::prepared(project_dir, Some(project), true)?;
        if runner == TestRunner::JestRoblox && uses_studio_cli(arguments, project.jest_backend()) {
            ensure_jest_runtime()?;
        }
        let (program, args) = invocation(runner, arguments);
        return run_runner(program, &args, project_dir);
    }

    if project_dir.join("rokit.toml").exists() {
        toolchain::sync_installed_tools(project_dir)?;
    }

    match runner {
        TestRunner::TestEz => {
            if project.package_workflow == PackageWorkflow::Wally
                && project_dir.join("wally.toml").exists()
            {
                wally::sync_for_test(project_dir, "default.project.json", &project.packages)?;
            }
            let (program, args) = invocation(runner, arguments);
            run_runner(program, &args, project_dir)
        }
        TestRunner::JestRoblox => {
            if uses_studio_cli(arguments, project.jest_backend()) {
                ensure_jest_runtime()?;
            }
            if !project_dir.join("wally.toml").exists() {
                bail!("Jest Roblox project is missing wally.toml; run `rproj upgrade`");
            }
            jest::refresh_project(project_dir)?;
            jest::ensure_config(project_dir, project.jest_backend())?;
            wally::sync_for_test(project_dir, jest::PROJECT_FILE, &project.packages)?;
            let (program, args) = invocation(runner, arguments);
            run_runner(program, &args, project_dir)
        }
    }
}

fn ensure_jest_runtime() -> Result<()> {
    let studio = SYSTEM_APPS
        .iter()
        .find(|entry| entry.key == "studio")
        .context("Roblox Studio is missing from rproj's tool catalog")?;
    if !bootstrap::is_installed(studio) {
        bail!(
            "Roblox Studio is required for local Jest Roblox tests; install it with `rproj setup`"
        );
    }
    let plugin = studio_plugin::studio_plugins_dir()?.join("JestRobloxRunner.rbxm");
    if !plugin.is_file() {
        bail!(
            "JestRobloxRunner.rbxm is missing from Roblox Studio plugins; select it in `rproj setup`"
        );
    }
    Ok(())
}

fn run_runner(program: &str, arguments: &[String], project_dir: &Path) -> Result<()> {
    crate::interrupt::check()?;
    let shown: Vec<&str> = arguments.iter().map(String::as_str).collect();
    ui::command(program, &shown);
    let status = Command::new(program)
        .args(arguments)
        .current_dir(project_dir)
        .status()
        .with_context(|| {
            format!("failed to start `{program}`; run `rproj watch` to restore pinned tools")
        })?;
    crate::diagnostics::tool_exit(program, status);
    crate::interrupt::check()?;
    if !status.success() {
        return Err(RunnerFailure {
            program: program.to_string(),
            code: status.code().unwrap_or(1),
        }
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::ProjectGraph;
    use tempfile::TempDir;

    fn isolated_run(project: &Path, arguments: &[String]) -> Result<()> {
        #[cfg(windows)]
        {
            let storage = TempDir::new()?;
            crate::background_watch::with_test_root(storage.path(), || run_in(project, arguments))
        }
        #[cfg(not(windows))]
        run_in(project, arguments)
    }

    #[test]
    fn invocation_fixtures_preserve_exact_values_before_extraction() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/test-invocations.json"))
                .unwrap();
        for case in cases.as_array().unwrap() {
            let runner = if case["runner"] == "testez" {
                TestRunner::TestEz
            } else {
                TestRunner::JestRoblox
            };
            let arguments: Vec<String> = serde_json::from_value(case["arguments"].clone()).unwrap();
            let (program, argv) = invocation(runner, &arguments);
            assert_eq!(serde_json::json!(program), case["program"]);
            assert_eq!(serde_json::json!(argv), case["argv"]);
        }
    }

    #[test]
    fn missing_project_manifest_is_clear() {
        let dir = TempDir::new().unwrap();
        let error = isolated_run(dir.path(), &[]).unwrap_err().to_string();
        assert!(error.contains("rproj.toml"), "{error}");
    }

    #[test]
    fn project_without_testing_is_rejected_before_running_tools() {
        let dir = TempDir::new().unwrap();
        project_file::save_to(&ProjectGraph::default(), dir.path()).unwrap();
        let error = isolated_run(dir.path(), &[]).unwrap_err().to_string();
        assert!(error.contains("Testing is not enabled"), "{error}");
    }

    #[test]
    fn jest_without_wally_is_rejected_before_running_tools() {
        let dir = TempDir::new().unwrap();
        let mut project = ProjectGraph {
            package_workflow: PackageWorkflow::None,
            ..Default::default()
        };
        project.choose("test", Some("jest-roblox"));
        project_file::save_to(&project, dir.path()).unwrap();
        let error = isolated_run(dir.path(), &[]).unwrap_err().to_string();
        assert!(error.contains("requires the Wally"), "{error}");
    }

    #[test]
    fn runner_arguments_are_forwarded_after_required_defaults() {
        let supplied = vec!["--headed".into(), "-t".into(), "inventory".into()];
        let (program, args) = invocation(TestRunner::JestRoblox, &supplied);
        assert_eq!(program, "jest-roblox-cli");
        assert_eq!(args, ["--passWithNoTests", "--headed", "-t", "inventory"]);
        let (program, args) = invocation(TestRunner::TestEz, &supplied);
        assert_eq!(program, "lute");
        assert_eq!(args[0], "test");
        assert_eq!(&args[1..], supplied);
    }

    #[cfg(windows)]
    #[test]
    fn runner_exit_code_is_preserved() {
        let dir = TempDir::new().unwrap();
        let error =
            run_runner("cmd", &["/C".into(), "exit".into(), "7".into()], dir.path()).unwrap_err();
        let failure = error.downcast_ref::<RunnerFailure>().unwrap();
        assert_eq!(failure.exit_code(), 7);
    }

    #[test]
    #[cfg(windows)]
    fn runner_failure_cannot_signal_studio_guidance_to_desktop() {
        let dir = TempDir::new().unwrap();
        let code = rproj_core::operations::STUDIO_GUIDANCE_EXIT;
        let error = run_runner(
            "cmd",
            &["/C".into(), "exit".into(), code.to_string()],
            dir.path(),
        )
        .unwrap_err();
        assert!(error.to_string().contains(&format!("exit code {code}")));
        assert_eq!(
            error.downcast_ref::<RunnerFailure>().unwrap().exit_code(),
            code
        );
        assert_eq!(crate::internal_result_exit_code(Err(error)), 1);
    }

    #[test]
    fn only_studio_cli_runs_require_the_local_studio_preflight() {
        assert!(!uses_studio_cli(&[], crate::graph::JestBackend::OpenCloud));
        assert!(uses_studio_cli(&[], crate::graph::JestBackend::Studio));
        assert!(uses_studio_cli(
            &["--backend=studio-cli".into()],
            crate::graph::JestBackend::OpenCloud
        ));
        assert!(!uses_studio_cli(
            &["--backend".into(), "open-cloud".into()],
            crate::graph::JestBackend::Studio
        ));
        assert!(!uses_studio_cli(
            &["--backend=workspace".into()],
            crate::graph::JestBackend::Studio
        ));
    }
}
