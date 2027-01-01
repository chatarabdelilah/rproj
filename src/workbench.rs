//! CLI worker entrypoint for the desktop's shared operation service.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use rproj_core::operations::WORKER_FLAG;

mod composition;
mod creation;
mod project_template;
mod project_tool;
mod reviewed_update;
mod saved_setups;
mod settings;
mod setup;
mod test_execution;
mod upgrade;

pub(crate) fn internal_entry() -> Option<Result<()>> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(WORKER_FLAG)) {
        return None;
    }
    Some(parse_operation(args).and_then(dispatch))
}

fn dispatch(operation: Operation) -> Result<()> {
    match operation {
        Operation::ReviewedUpdateSupport => {
            println!("{}", rproj_core::updates::review::PROTOCOL);
            Ok(())
        }
        Operation::ReviewedUpdateJob(dir) => reviewed_update::job(&dir),
        Operation::UpdatesSupport => {
            println!("{}", rproj_core::updates::VERSION);
            Ok(())
        }
        Operation::UpdatesV1 => crate::commands::updates::worker(),
        Operation::Plugins { check } => crate::commands::plugins::worker(check),
        Operation::TestSupport => {
            println!("{}", rproj_core::test_execution::protocol::TEST_PROTOCOL);
            Ok(())
        }
        Operation::TestJob(directory) => test_execution::job(&directory),
        Operation::Catalog => {
            println!("{}", serde_json::to_string(&catalog_entries()?)?);
            Ok(())
        }
        Operation::ProjectsContext => {
            let context = projects_context(crate::config::GlobalConfig::load()?)?;
            println!("{}", serde_json::to_string(&context)?);
            Ok(())
        }
        Operation::Status => {
            println!(
                "{}",
                serde_json::to_string(&crate::background_watch::structured_status()?)?
            );
            Ok(())
        }
        Operation::Logs => crate::background_watch::show_logs(),
        Operation::Stop => crate::background_watch::stop_and_wait(),
        Operation::Start => {
            let project = std::env::current_dir().context("could not read project directory")?;
            crate::background_watch::start_in(&project)
        }
        Operation::Check => {
            let project = std::env::current_dir().context("could not read project directory")?;
            run_check(&project)
        }
        #[cfg(windows)]
        Operation::Build => crate::commands::build::worker(),
        #[cfg(windows)]
        Operation::Serve(control) => {
            let report = crate::commands::serve::worker(control)?;
            println!("{}", serde_json::to_string(&report)?);
            Ok(())
        }
        Operation::Test => crate::commands::test::run(&[]),
        Operation::CreationContext => {
            let text = serde_json::to_string(&creation::context()?)?;
            ensure!(
                text.len() as u64 <= rproj_core::creation::protocol::IPC_LIMIT,
                "Creation context exceeded its size limit; use rproj new or reduce the template/setup data"
            );
            println!("{text}");
            Ok(())
        }
        Operation::CreationJob(directory) => creation::job(&directory),
        Operation::CompositionContext => {
            let context = composition::context(&std::env::current_dir()?)?;
            let text = serde_json::to_string(&context)?;
            ensure!(
                text.len() as u64 <= rproj_core::creation::composition_protocol::IPC_LIMIT,
                "Composition context exceeded its size limit"
            );
            println!("{text}");
            Ok(())
        }
        Operation::CompositionJob(directory) => composition::job(&directory),
        Operation::SavedSetupsSupport => {
            println!(
                "{}",
                rproj_core::saved_setups::protocol::SAVED_SETUPS_PROTOCOL
            );
            Ok(())
        }
        Operation::SavedSetupsJob(directory) => saved_setups::job(&directory),
        Operation::SettingsSupport => {
            println!(
                "{}",
                rproj_core::tool_configuration::protocol::SETTINGS_PROTOCOL
            );
            Ok(())
        }
        Operation::SettingsJob(directory) => settings::job(&directory),
        Operation::ProjectToolSupport => {
            println!(
                "{}",
                rproj_core::project_tool_setup::protocol::PROJECT_TOOL_PROTOCOL
            );
            Ok(())
        }
        Operation::ProjectToolJob(directory) => project_tool::job(&directory),
        Operation::TemplateSupport => {
            println!(
                "{}",
                rproj_core::project_template::protocol::TEMPLATE_PROTOCOL
            );
            Ok(())
        }
        Operation::TemplateJob(directory) => project_template::job(&directory),
        Operation::SetupSupport => {
            println!("{}", rproj_core::machine_setup::protocol::SETUP_PROTOCOL);
            Ok(())
        }
        Operation::SetupJob(directory) => setup::job(&directory),
        Operation::UpgradeSupport => {
            println!("{}", rproj_core::upgrade::protocol::UPGRADE_PROTOCOL);
            Ok(())
        }
        Operation::UpgradeContext => {
            println!(
                "{}",
                serde_json::to_string(&upgrade::context(&std::env::current_dir()?)?)?
            );
            Ok(())
        }
        Operation::UpgradeJob(directory) => upgrade::job(&directory),
    }
}

#[cfg(all(test, windows))]
#[path = "workbench/worker_tests.rs"]
mod worker_tests;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Operation {
    ReviewedUpdateSupport,
    ReviewedUpdateJob(std::path::PathBuf),
    UpdatesSupport,
    UpdatesV1,
    Plugins {
        check: bool,
    },
    TestSupport,
    TestJob(std::path::PathBuf),
    ProjectsContext,
    Catalog,
    Status,
    Logs,
    Start,
    Stop,
    Check,
    #[cfg(windows)]
    Build,
    #[cfg(windows)]
    Serve(rproj_core::serve::Control),
    Test,
    CreationContext,
    CreationJob(std::path::PathBuf),
    CompositionContext,
    CompositionJob(std::path::PathBuf),
    SavedSetupsSupport,
    SavedSetupsJob(std::path::PathBuf),
    SettingsSupport,
    ProjectToolSupport,
    ProjectToolJob(std::path::PathBuf),
    SettingsJob(std::path::PathBuf),
    TemplateSupport,
    TemplateJob(std::path::PathBuf),
    SetupSupport,
    SetupJob(std::path::PathBuf),
    UpgradeSupport,
    UpgradeContext,
    UpgradeJob(std::path::PathBuf),
}

fn parse_operation(mut args: impl Iterator<Item = OsString>) -> Result<Operation> {
    let verb = args.next().context("missing workbench operation")?;
    #[cfg(windows)]
    if verb == "serve-v1" {
        let payload = args.next().context("Missing Serve request.")?;
        ensure!(args.next().is_none(), "Unexpected Serve argument.");
        return Ok(Operation::Serve(serde_json::from_str(
            payload.to_str().context("Invalid Serve request.")?,
        )?));
    }
    if verb == "test-job"
        || verb == "reviewed-update-job"
        || verb == "creation-job"
        || verb == "composition-job"
        || verb == "upgrade-job"
        || verb == "saved-setups-job"
        || verb == "settings-job"
        || verb == "project-tool-job"
        || verb == "template-job"
        || verb == "setup-job"
    {
        let directory = args.next().context("missing workbench IPC directory")?;
        ensure!(args.next().is_none(), "unexpected workbench argument");
        return Ok(if verb == "reviewed-update-job" {
            Operation::ReviewedUpdateJob(directory.into())
        } else if verb == "test-job" {
            Operation::TestJob(directory.into())
        } else if verb == "creation-job" {
            Operation::CreationJob(directory.into())
        } else if verb == "composition-job" {
            Operation::CompositionJob(directory.into())
        } else if verb == "saved-setups-job" {
            Operation::SavedSetupsJob(directory.into())
        } else if verb == "settings-job" {
            Operation::SettingsJob(directory.into())
        } else if verb == "project-tool-job" {
            Operation::ProjectToolJob(directory.into())
        } else if verb == "template-job" {
            Operation::TemplateJob(directory.into())
        } else if verb == "setup-job" {
            Operation::SetupJob(directory.into())
        } else {
            Operation::UpgradeJob(directory.into())
        });
    }
    ensure!(args.next().is_none(), "unexpected workbench argument");
    match verb.to_str() {
        Some("updates-support") => Ok(Operation::UpdatesSupport),
        Some("updates-v1") => Ok(Operation::UpdatesV1),
        Some("plugins-v1") => Ok(Operation::Plugins { check: false }),
        Some("plugins-check-v1") => Ok(Operation::Plugins { check: true }),
        Some("test-support") => Ok(Operation::TestSupport),
        Some("creation-context") => Ok(Operation::CreationContext),
        Some("composition-context") => Ok(Operation::CompositionContext),
        Some("saved-setups-support") => Ok(Operation::SavedSetupsSupport),
        Some("settings-support") => Ok(Operation::SettingsSupport),
        Some("project-tool-support") => Ok(Operation::ProjectToolSupport),
        Some("reviewed-update-support") => Ok(Operation::ReviewedUpdateSupport),
        Some("template-support") => Ok(Operation::TemplateSupport),
        Some("setup-support") => Ok(Operation::SetupSupport),
        Some("upgrade-support") => Ok(Operation::UpgradeSupport),
        Some("upgrade-context") => Ok(Operation::UpgradeContext),
        Some("projects-context") => Ok(Operation::ProjectsContext),
        Some("catalog") => Ok(Operation::Catalog),
        Some("status") => Ok(Operation::Status),
        Some("logs") => Ok(Operation::Logs),
        Some("start") => Ok(Operation::Start),
        Some("stop") => Ok(Operation::Stop),
        Some("check") => Ok(Operation::Check),
        #[cfg(windows)]
        Some("build-v1") => Ok(Operation::Build),
        Some("test") => Ok(Operation::Test),
        _ => bail!("unknown workbench operation"),
    }
}

fn projects_context(
    config: crate::config::GlobalConfig,
) -> Result<rproj_core::project_discovery::ProjectsContext> {
    use rproj_core::project_discovery::{PROJECTS_CONTEXT_VERSION, ProjectsContext};
    Ok(ProjectsContext {
        protocol: PROJECTS_CONTEXT_VERSION,
        root: config.projects_root()?,
    })
}

fn catalog_entries() -> Result<Vec<rproj_core::catalog::CatalogEntry>> {
    rproj_core::catalog::browser::package_entries()
}

pub(crate) fn run_check(project: &Path) -> Result<()> {
    ensure!(
        project.join(".lute/check.luau").is_file(),
        "No .lute/check.luau quality script in this project"
    );
    let _guard = crate::background_watch::mutation_guard(Some(project), true)?;
    crate::interrupt::check()?;
    let status = Command::new("lute")
        .args(["run", "check"])
        .current_dir(project)
        .status()
        .context(
            "could not run the quality check; ensure Lute is installed and available on PATH",
        )?;
    crate::diagnostics::tool_exit("lute", status);
    crate::interrupt::check()?;
    ensure!(status.success(), "lute run check failed ({status})");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_accepts_exact_operations_and_refuses_extra_arguments() {
        for (verb, expected) in [
            ("test-support", Operation::TestSupport),
            ("projects-context", Operation::ProjectsContext),
            ("catalog", Operation::Catalog),
            ("plugins-v1", Operation::Plugins { check: false }),
            ("plugins-check-v1", Operation::Plugins { check: true }),
            ("status", Operation::Status),
            ("logs", Operation::Logs),
            ("start", Operation::Start),
            ("stop", Operation::Stop),
            ("check", Operation::Check),
            ("test", Operation::Test),
            ("settings-support", Operation::SettingsSupport),
            ("project-tool-support", Operation::ProjectToolSupport),
            ("template-support", Operation::TemplateSupport),
            ("setup-support", Operation::SetupSupport),
        ] {
            assert_eq!(
                parse_operation([OsString::from(verb)].into_iter()).unwrap(),
                expected
            );
            assert!(
                parse_operation([OsString::from(verb), OsString::from("extra")].into_iter())
                    .is_err()
            );
        }
        assert!(parse_operation(std::iter::empty()).is_err());
        assert!(parse_operation([OsString::from("test-job")].into_iter()).is_err());
        assert_eq!(
            parse_operation([OsString::from("test-job"), OsString::from("fixture")].into_iter())
                .unwrap(),
            Operation::TestJob("fixture".into())
        );
        assert!(
            parse_operation(
                [
                    OsString::from("test-job"),
                    OsString::from("fixture"),
                    OsString::from("extra")
                ]
                .into_iter()
            )
            .is_err()
        );
        assert!(parse_operation([OsString::from("unknown")].into_iter()).is_err());
        assert!(parse_operation([OsString::from("project-tool-job")].into_iter()).is_err());
        assert_eq!(
            parse_operation(
                [
                    OsString::from("project-tool-job"),
                    OsString::from("fixture")
                ]
                .into_iter()
            )
            .unwrap(),
            Operation::ProjectToolJob("fixture".into())
        );
        assert!(
            parse_operation(
                [
                    OsString::from("project-tool-job"),
                    OsString::from("fixture"),
                    OsString::from("extra")
                ]
                .into_iter()
            )
            .is_err()
        );
    }

    #[test]
    fn projects_context_does_not_create_the_configured_folder_or_require_setup() {
        let fixture = tempfile::tempdir().unwrap();
        let path = fixture.path().join("not created");
        let config = crate::config::GlobalConfig {
            roblox_projects_root: Some(path.clone()),
            ..Default::default()
        };
        assert!(!config.machine_configured());
        let context = projects_context(config).unwrap();
        assert_eq!(context.root, std::path::absolute(&path).unwrap());
        assert!(!path.exists());
    }

    #[test]
    fn missing_quality_script_does_not_create_project_files() {
        let root = tempfile::tempdir().unwrap();
        let error = run_check(root.path()).unwrap_err();
        assert!(error.to_string().contains("No .lute/check.luau"));
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn catalog_guidance_matches_canonical_packages_and_preserves_real_examples() {
        let entries = catalog_entries().unwrap();
        assert_eq!(
            entries.len(),
            crate::catalog::wally_packages::PACKAGES.len()
        );
        let renderer = entries
            .iter()
            .find(|entry| entry.package == "jsdotlua/react-roblox")
            .unwrap();
        assert_eq!(renderer.key, "reactRoblox");
        assert_eq!(renderer.title, "ReactRoblox");
        assert!(renderer.docs_url.starts_with("https://"));
        let profile = entries
            .iter()
            .find(|entry| entry.package == "lm-loleris/profilestore")
            .unwrap();
        assert!(
            profile
                .example
                .contains("ServerScriptService\").serverPackages.profilestore")
        );
        let guide = crate::catalog::package_usage::find("profilestore").unwrap();
        assert_eq!(profile.caveats, guide.caveats);
        assert_eq!(profile.context, guide.context);
        assert!(!profile.when_useful.is_empty());
        let serialized = serde_json::to_string(&entries).unwrap();
        let decoded: Vec<rproj_core::catalog::CatalogEntry> =
            serde_json::from_str(&serialized).unwrap();
        assert_eq!(decoded, entries);
        assert!(
            entries
                .iter()
                .all(|entry| entry.package != "unknown/third-party")
        );
    }
}
