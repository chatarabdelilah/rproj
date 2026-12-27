use super::Operation;
use rproj_core::operations::{OperationOutcome, WatchStatus};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RunStatus {
    Running,
    Saving,
    Cancelling,
    StoppingAfterItem,
    Stopped,
    Succeeded,
    StudioGuidance,
    Failed(String),
    Cancelled,
}

impl RunStatus {
    pub(super) fn label(&self) -> &str {
        match self {
            Self::Running => "Running",
            Self::Saving => "Saving place…",
            Self::Cancelling => "Cancellation requested…",
            Self::StoppingAfterItem => "Stopping after active item…",
            Self::Stopped => "Stopped",
            Self::Succeeded => "Succeeded",
            Self::StudioGuidance => "Studio guidance · No tests ran",
            Self::Failed(message) => message,
            Self::Cancelled => "Cancelled",
        }
    }
}

#[derive(Clone)]
pub(super) struct Run {
    pub(super) id: u64,
    pub(super) operation: Operation,
    pub(super) project: PathBuf,
    pub(super) project_name: Option<String>,
    pub(super) status: RunStatus,
    pub(super) saved: Option<rproj_core::build::SavedPlace>,
}
impl Run {
    pub(super) fn origin(&self) -> String {
        let owner = if self.operation.is_setup() {
            "Machine Setup".into()
        } else if self.operation.is_template() {
            format!("Project Template · {}", self.project.display())
        } else {
            self.project.display().to_string()
        };
        format!("{owner} · {}", super::operation_label(self.operation))
    }
}

#[derive(Default)]
pub(super) struct OperationPresentation {
    next_id: u64,
    pub(super) latest: Option<Run>,
    last_check: Option<Run>,
    last_test: Option<Run>,
    pub(super) expanded: bool,
    pub(super) notice_until: Option<Instant>,
}

impl OperationPresentation {
    pub(super) fn check_result(&self, project: &Path, test: bool) -> Option<&Run> {
        let matches = |run: &&Run| {
            matches!(
                (test, run.operation),
                (true, Operation::Test | Operation::CustomTest) | (false, Operation::Check)
            )
        };
        self.latest
            .as_ref()
            .filter(matches)
            .or(if test {
                self.last_test.as_ref()
            } else {
                self.last_check.as_ref()
            })
            .filter(|run| run.project == project)
    }

    pub(super) fn begin(&mut self, operation: Operation, project: PathBuf) -> u64 {
        self.notice_until = None;
        self.next_id = self.next_id.wrapping_add(1);
        self.latest = Some(Run {
            id: self.next_id,
            operation,
            project,
            project_name: None,
            status: RunStatus::Running,
            saved: None,
        });
        self.next_id
    }

    pub(super) fn accepts(&self, id: u64) -> bool {
        self.latest.as_ref().is_some_and(|run| {
            run.id == id
                && matches!(
                    run.status,
                    RunStatus::Running
                        | RunStatus::Saving
                        | RunStatus::Cancelling
                        | RunStatus::StoppingAfterItem
                )
        })
    }

    pub(super) fn cancel(&mut self) {
        if let Some(run) = self.latest.as_mut()
            && run.operation.cancellable()
            && run.status == RunStatus::Running
        {
            run.status = RunStatus::Cancelling;
        }
    }
    pub(super) fn stop_setup(&mut self) {
        if let Some(run) = self.latest.as_mut()
            && run.operation == Operation::ApplySetup
            && run.status == RunStatus::Running
        {
            run.status = RunStatus::StoppingAfterItem;
        }
    }

    pub(super) fn finish(&mut self, id: u64, result: &Result<OperationOutcome, String>) -> bool {
        if !self.accepts(id) {
            return false;
        }
        let run = self.latest.as_ref().unwrap();
        let status = match result {
            Ok(OperationOutcome::Succeeded)
                if matches!(run.operation, Operation::Build(_)) && run.saved.is_none() =>
            {
                RunStatus::Failed("Build did not confirm a saved place. Inspect the build folder before retrying.".into())
            }
            Ok(OperationOutcome::Succeeded) => RunStatus::Succeeded,
            Ok(OperationOutcome::Cancelled)
                if run.operation == Operation::ApplySetup =>
            {
                RunStatus::Stopped
            }
            Ok(OperationOutcome::Cancelled) => RunStatus::Cancelled,
            Ok(OperationOutcome::Failed { code: Some(code) })
                if run.operation == Operation::Test
                    && *code == i32::from(rproj_core::operations::STUDIO_GUIDANCE_EXIT) =>
            {
                RunStatus::StudioGuidance
            }
            Ok(OperationOutcome::Failed { code: Some(code) }) => {
                RunStatus::Failed(format!("Failed (exit code {code})"))
            }
            Ok(OperationOutcome::Failed { code: None }) => {
                RunStatus::Failed("Failed (no exit code)".into())
            }
            Err(error) if matches!(run.operation, Operation::Build(_)) => RunStatus::Failed(error.clone()),
            Err(error) => RunStatus::Failed(format!("Could not complete operation: {error}")),
        };
        if matches!(status, RunStatus::Failed(_)) {
            self.expanded = true;
        }
        let run = self.latest.as_mut().unwrap();
        run.status = status;
        if !self.expanded
            && run.status == RunStatus::Succeeded
            && matches!(
                run.operation,
                Operation::Check | Operation::Test | Operation::CustomTest | Operation::Build(_)
            )
        {
            self.notice_until = Some(Instant::now() + Duration::from_secs(5));
        }
        match run.operation {
            Operation::Check => self.last_check = Some(run.clone()),
            Operation::Test | Operation::CustomTest => self.last_test = Some(run.clone()),
            _ => {}
        }
        true
    }

    pub(super) fn expire_notice(&mut self, now: Instant) -> bool {
        self.notice_until.take_if(|until| *until <= now).is_some()
    }

    pub(super) fn summary(&self) -> String {
        self.latest
            .as_ref()
            .map(|run| format!("{} · {}", run.origin(), run.status.label()))
            .unwrap_or_else(|| "No operations yet".into())
    }

    pub(super) fn compact_summary(&self) -> String {
        self.latest
            .as_ref()
            .map(|run| {
                let project = if run.operation.is_setup() {
                    "Machine Setup".into()
                } else if run.operation.is_template() {
                    "Project Template".into()
                } else {
                    let mut parts = run.project.components().rev();
                    let name = parts.next().map(|p| p.as_os_str()).unwrap_or_default();
                    let tail = parts
                        .next()
                        .map(|p| Path::new(p.as_os_str()).join(name))
                        .unwrap_or_else(|| PathBuf::from(name));
                    super::overview::compact_path(&tail.to_string_lossy(), 28)
                };
                let status = match &run.status {
                    RunStatus::Failed(_) => "Failed",
                    other => other.label(),
                };
                let action = match run.operation {
                    Operation::Test => "Test",
                    Operation::CustomTest => "Test with arguments",
                    Operation::Check => "Check",
                    other => super::operation_label(other),
                };
                format!("{action} · {status} · {project}")
            })
            .unwrap_or_else(|| "No operations yet".into())
    }
}

#[derive(Clone)]
pub(super) struct WatchSwitch {
    pub(super) from: PathBuf,
    pub(super) to: PathBuf,
    pub(super) generation: u64,
}

impl WatchSwitch {
    pub(super) fn matches(
        &self,
        project: Option<&Path>,
        watch: Option<&WatchStatus>,
        generation: u64,
    ) -> bool {
        self.generation == generation
            && project == Some(self.to.as_path())
            && watch.is_some_and(|watch| {
                watch.supported
                    && watch.project.as_deref() == Some(self.from.as_path())
                    && matches!(
                        watch.state,
                        rproj_core::operations::WatchState::Watching
                            | rproj_core::operations::WatchState::Preparing
                    )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rproj_core::operations::WatchState;

    #[test]
    fn collapse_survives_success_but_failure_reopens_and_stale_results_are_rejected() {
        let mut state = OperationPresentation::default();
        assert!(!state.expanded);
        assert_eq!(state.summary(), "No operations yet");
        let first = state.begin(Operation::Check, PathBuf::from("original-project"));
        assert!(!state.expanded);
        assert!(state.finish(first, &Ok(OperationOutcome::Succeeded)));
        assert!(!state.expanded);
        assert!(state.summary().contains("original-project"));
        let second = state.begin(Operation::Test, PathBuf::from("other-project"));
        state.expanded = false;
        assert!(!state.finish(first, &Err("late failure".into())));
        assert!(!state.expanded);
        assert!(state.finish(second, &Err("runner failed".into())));
        assert!(state.expanded);
        assert!(!state.accepts(second));
        assert!(!state.finish(second, &Ok(OperationOutcome::Succeeded)));
        assert!(state.summary().contains("runner failed"));
    }

    #[test]
    fn only_a_current_success_can_show_a_notice_for_five_seconds() {
        let mut state = OperationPresentation::default();
        let start = Instant::now();
        let first = state.begin(Operation::Check, "Live/Orbit".into());
        state.finish(first, &Ok(OperationOutcome::Succeeded));
        let end = state.notice_until.unwrap();
        assert!(end >= start + Duration::from_secs(5));
        assert!(end <= Instant::now() + Duration::from_secs(5));
        let second = state.begin(Operation::CustomTest, "Sandbox/Orbit".into());
        assert!(state.notice_until.is_none());
        assert!(!state.finish(first, &Ok(OperationOutcome::Succeeded)));
        state.finish(second, &Ok(OperationOutcome::Succeeded));
        assert!(!state.expire_notice(end - Duration::from_millis(1)));
        assert!(state.expire_notice(state.notice_until.unwrap()));
        assert!(!state.finish(second, &Ok(OperationOutcome::Succeeded)));
        assert!(state.notice_until.is_none());
        let load = state.begin(Operation::LoadTestContext, "Sandbox/Orbit".into());
        state.finish(load, &Ok(OperationOutcome::Succeeded));
        assert!(state.notice_until.is_none());
    }

    #[test]
    fn studio_guidance_and_success_respect_panel_choice_and_result_owner() {
        let mut state = OperationPresentation::default();
        let live = Path::new("Live/Orbit");
        let sandbox = Path::new("Sandbox/Orbit");
        let id = state.begin(Operation::Test, live.into());
        let code = i32::from(rproj_core::operations::STUDIO_GUIDANCE_EXIT);
        state.finish(id, &Ok(OperationOutcome::Failed { code: Some(code) }));
        assert!(!state.expanded);
        assert!(state.notice_until.is_none());
        assert!(state.compact_summary().contains("No tests ran"));
        assert!(state.compact_summary().contains("Live"));
        assert!(state.check_result(sandbox, true).is_none());
        state.expanded = true;
        let id = state.begin(Operation::Check, sandbox.into());
        assert!(state.expanded);
        state.finish(id, &Ok(OperationOutcome::Succeeded));
        assert!(state.expanded);
        assert!(state.notice_until.is_none());
        assert_eq!(
            state.check_result(live, true).unwrap().status,
            RunStatus::StudioGuidance
        );
        assert!(state.check_result(live, false).is_none());
        state.expanded = false;
        let id = state.begin(Operation::Check, sandbox.into());
        state.finish(id, &Ok(OperationOutcome::Failed { code: Some(code) }));
        assert!(state.expanded);
    }

    #[test]
    fn cancellation_is_pending_until_worker_acknowledges() {
        let mut state = OperationPresentation::default();
        let id = state.begin(Operation::Check, PathBuf::from("project"));
        state.cancel();
        assert_eq!(state.latest.as_ref().unwrap().status, RunStatus::Cancelling);
        assert!(state.accepts(id));
        state.expanded = false;
        assert!(state.finish(id, &Ok(OperationOutcome::Cancelled)));
        assert!(state.notice_until.is_none());
        assert_eq!(state.latest.as_ref().unwrap().status, RunStatus::Cancelled);
        assert!(!state.expanded);
        state.begin(Operation::StopWatch, PathBuf::from("project"));
        state.cancel();
        assert_eq!(state.latest.as_ref().unwrap().status, RunStatus::Running);
    }

    #[test]
    fn switch_confirmation_cannot_follow_navigation_or_changed_watch() {
        let from = PathBuf::from("from");
        let to = PathBuf::from("to");
        let confirmation = WatchSwitch {
            from: from.clone(),
            to: to.clone(),
            generation: 4,
        };
        let mut watch = WatchStatus {
            supported: true,
            project: Some(from),
            state: WatchState::Watching,
            message: String::new(),
        };
        assert!(confirmation.matches(Some(&to), Some(&watch), 4));
        assert!(!confirmation.matches(Some(Path::new("third")), Some(&watch), 4));
        assert!(!confirmation.matches(Some(&to), Some(&watch), 5));
        assert!(!confirmation.matches(None, Some(&watch), 4));
        watch.state = WatchState::Unresponsive;
        assert!(!confirmation.matches(Some(&to), Some(&watch), 4));
        watch.state = WatchState::Watching;
        watch.project = Some(PathBuf::from("third"));
        assert!(!confirmation.matches(Some(&to), Some(&watch), 4));
    }
}
