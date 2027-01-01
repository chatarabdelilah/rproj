#[cfg(test)]
mod audit_tests;
mod build;
mod composition;
mod creation;
mod diff_view;
mod file_symbol;
mod library;
mod notice;
mod operation;
mod overview;
mod packages;
mod plugins;
mod preferences;
mod project_template;
mod project_tool;
mod projects;
mod saved_setups;
#[cfg(windows)]
mod self_update;
mod serve;
mod settings;
mod setup;
mod source_copy;
mod test_arguments;
mod theme;
#[cfg(test)]
mod ui_tests;
mod updates;
mod upgrade;
mod view;
mod workspace;
use operation::{OperationPresentation, RunStatus, WatchSwitch};

use gpui_kit::component::{
    input::{InputEvent, InputState},
    *,
};
use gpui_kit::*;
use rproj_core::{
    ProjectSnapshot,
    catalog::CatalogEntry,
    desktop_state::{Appearance, DesktopState},
    operations::{
        Cancellation, Operation as WorkerOperation, OperationEvent, OperationOutcome, WatchStatus,
        WorkbenchClient,
    },
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

const EVENT_CAPACITY: usize = 128;
const LOG_CAPACITY: usize = 2_000;
const LOG_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    StartWatch,
    StopWatch,
    SwitchWatch,
    Check,
    Build(rproj_core::build::Format),
    Test,
    CustomTest,
    LoadTestContext,
    PrepareCreation,
    CreateProject,
    PrepareComposition,
    ApplyComposition,
    PrepareUpgrade,
    ApplyUpgrade,
    LoadSettings,
    PrepareSettings,
    SaveSettings,
    LoadSetup,
    PrepareSetup,
    ApplySetup,
    LoadTemplate,
    PrepareTemplate,
    SaveTemplate,
    ResetTemplate,
    LoadSaved,
    PrepareSaved,
    ManageSaved,
    ReuseSaved,
    PrepareProjectTool,
    SetupProjectTool,
    PrepareReviewedUpdate,
    ApplyReviewedUpdate,
}
impl Operation {
    fn is_template(self) -> bool {
        matches!(
            self,
            Self::LoadTemplate | Self::PrepareTemplate | Self::SaveTemplate | Self::ResetTemplate
        )
    }
    fn is_setup(self) -> bool {
        matches!(
            self,
            Self::LoadSetup | Self::PrepareSetup | Self::ApplySetup
        )
    }
    fn cancellable(self) -> bool {
        matches!(
            self,
            Self::Check
                | Self::Build(_)
                | Self::Test
                | Self::CustomTest
                | Self::LoadTestContext
                | Self::PrepareCreation
                | Self::CreateProject
                | Self::PrepareComposition
                | Self::ApplyComposition
                | Self::PrepareUpgrade
                | Self::ApplyUpgrade
                | Self::LoadSettings
                | Self::PrepareSettings
        )
    }
    fn worker(self) -> Option<WorkerOperation> {
        Some(match self {
            Self::StartWatch => WorkerOperation::StartWatch,
            Self::StopWatch => WorkerOperation::StopWatch,
            Self::SwitchWatch => WorkerOperation::SwitchWatch,
            Self::Check => WorkerOperation::Check,
            Self::Build(format) => WorkerOperation::Build(format),
            Self::Test => WorkerOperation::Test,
            Self::PrepareCreation
            | Self::CustomTest
            | Self::LoadTestContext
            | Self::CreateProject
            | Self::PrepareComposition
            | Self::ApplyComposition
            | Self::PrepareUpgrade
            | Self::ApplyUpgrade
            | Self::LoadSettings
            | Self::PrepareSettings
            | Self::SaveSettings
            | Self::LoadSetup
            | Self::PrepareSetup
            | Self::ApplySetup
            | Self::LoadTemplate
            | Self::PrepareTemplate
            | Self::SaveTemplate
            | Self::ResetTemplate
            | Self::LoadSaved
            | Self::PrepareSaved
            | Self::ManageSaved
            | Self::ReuseSaved
            | Self::PrepareProjectTool
            | Self::SetupProjectTool
            | Self::PrepareReviewedUpdate
            | Self::ApplyReviewedUpdate => return None,
        })
    }
}

pub fn worker_path() -> anyhow::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(if cfg!(windows) { "rproj.exe" } else { "rproj" }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Home,
    Plugins,
    Updates,
    Overview,
    Dependencies,
    Tools,
    Checks,
}
impl Section {
    fn icon(self) -> gpui_kit::assets::IconName {
        use gpui_kit::assets::IconName;
        match self {
            Self::Home => IconName::House,
            Self::Plugins => IconName::Package,
            Self::Updates => IconName::Package,
            Self::Overview => IconName::LayoutDashboard,
            Self::Dependencies => IconName::Package,
            Self::Tools => IconName::Wrench,
            Self::Checks => IconName::ListChecks,
        }
    }
    fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Plugins => "Plugins",
            Self::Updates => "Updates",
            Self::Overview => "Overview",
            Self::Dependencies => "Dependencies",
            Self::Tools => "Tools",
            Self::Checks => "Checks",
        }
    }
}

struct Inspection {
    snapshot: ProjectSnapshot,
    facts: rproj_core::inspection::WorkspaceFacts,
    fingerprint: String,
}

enum Event {
    Plugins(u64, Result<rproj_core::plugins::Inventory, String>),
    #[cfg(windows)]
    DesktopUpdate(self_update::Message),
    ReviewedUpdateSupport(u64, Result<(), String>),
    ReviewedUpdateFinished(
        u64,
        Box<Result<rproj_core::updates::review::State, anyhow::Error>>,
    ),
    UpdatesSupport(u64, Result<(), String>),
    UpdatesInventory(u64, PathBuf, Vec<rproj_core::updates::Local>),
    UpdatesComplete(
        u64,
        PathBuf,
        Box<Result<rproj_core::updates::Report, String>>,
    ),
    TestSupport(u64, Result<(), test_arguments::Failure>),
    TestContext(
        u64,
        u64,
        Result<rproj_core::test_execution::TestContext, test_arguments::Failure>,
    ),
    CustomTestComplete(
        u64,
        Result<rproj_core::test_execution::protocol::Completion, test_arguments::Failure>,
    ),
    DefaultTestComplete(u64, Result<OperationOutcome, test_arguments::Failure>),
    ProjectToolSupport(Result<(), String>),
    ProjectToolPrepared(
        u64,
        u64,
        Result<rproj_core::project_tool_setup::Plan, project_tool::Failure>,
    ),
    ProjectToolApplied(
        u64,
        Result<rproj_core::project_tool_setup::protocol::Completion, project_tool::Failure>,
    ),
    SourcePrepared(u64, Box<Result<source_copy::Prepared, String>>),
    BrowserScan(u64, projects::Scan),
    BrowserPreview(u64, PathBuf, Box<Result<ProjectSnapshot, String>>),
    BrowserOpen(u64, PathBuf, Box<Result<(ProjectSnapshot, String), String>>),
    TemplateSupport(Result<(), String>),
    TemplateResponse(u64, Box<Result<project_template::Response, anyhow::Error>>),
    SavedSupport(Result<(), String>),
    SavedResponse(
        u64,
        u64,
        Box<Result<saved_setups::Response, saved_setups::Failure>>,
    ),
    SetupSupport(Result<(), String>),
    SetupLoaded(
        u64,
        u64,
        Result<rproj_core::machine_setup::SetupContext, setup::Failure>,
    ),
    SetupPrepared(
        u64,
        u64,
        Result<rproj_core::machine_setup::SetupReview, setup::Failure>,
    ),
    SetupProgress(u64, Box<rproj_core::machine_setup::protocol::SetupReport>),
    SetupApplied(
        u64,
        Box<Result<rproj_core::machine_setup::protocol::SetupReport, setup::Failure>>,
    ),
    SettingsSupport(Result<(), String>),
    SettingsLoaded(
        u64,
        u64,
        Result<rproj_core::tool_configuration::protocol::SettingsLoaded, settings::ReadFailure>,
    ),
    SettingsPrepared(u64, u64, Result<settings::Prepared, settings::ReadFailure>),
    SettingsSaved(
        u64,
        Result<rproj_core::tool_configuration::protocol::SettingsOutcome, String>,
    ),
    UpgradeSupport(Result<(), String>),
    UpgradePrepared(u64, u64, Result<upgrade::Preparation, String>),
    UpgradeApplied(
        u64,
        Result<rproj_core::upgrade::protocol::UpgradeOutcome, String>,
    ),
    CompositionContext(
        u64,
        Box<
            Result<
                (
                    rproj_core::creation::composition_protocol::CompositionContext,
                    ProjectSnapshot,
                ),
                String,
            >,
        >,
    ),
    CompositionPrepared(
        u64,
        u64,
        Result<rproj_core::creation::composition_protocol::CompositionPreparation, String>,
    ),
    CompositionApplied(
        u64,
        Result<rproj_core::creation::composition_protocol::CompositionOutcome, String>,
    ),
    Connected(Result<WorkbenchClient, String>),
    Preferences(Result<(DesktopState, PathBuf), String>),
    PreferencesSaved(DesktopState, Result<(), String>),
    Inspected(u64, Box<Result<Inspection, String>>),
    Status(Result<WatchStatus, String>),
    Serve(u64, Result<rproj_core::serve::Report, String>),
    ServeFiles(u64, Vec<PathBuf>),
    ServeAliases(u64, Vec<PathBuf>),
    Progress(u64, OperationEvent),
    Unconfirmed(u64),
    RevealFailed(u64, PathBuf, String),
    Complete(u64, Result<OperationOutcome, String>),
    WatchLogs(u64, Result<String, String>),
    CreationContext(
        u64,
        Result<rproj_core::creation::protocol::CreationContext, String>,
    ),
    Prepared(
        u64,
        u64,
        Result<rproj_core::creation::protocol::PreparationOutcome, String>,
    ),
    Created(
        u64,
        Result<rproj_core::creation::protocol::CreationOutcome, String>,
    ),
}

fn connection_event(worker: anyhow::Result<PathBuf>) -> Event {
    let client = worker
        .and_then(WorkbenchClient::new)
        .map_err(|error| format!("{error:#}"));
    Event::Connected(client)
}

#[derive(Default)]
struct WatchLogRequest {
    context: u64,
    next_id: u64,
    pending: Option<(u64, u64)>,
}

impl WatchLogRequest {
    fn begin(&mut self) -> Option<u64> {
        if self.pending.is_some() {
            return None;
        }
        self.next_id = self.next_id.wrapping_add(1);
        self.pending = Some((self.next_id, self.context));
        Some(self.next_id)
    }

    fn invalidate(&mut self) {
        self.context = self.context.wrapping_add(1);
        // Keep the guard until the old worker finishes, even across project switches.
    }

    fn finish(&mut self, id: u64) -> bool {
        let Some((pending_id, context)) = self.pending else {
            return false;
        };
        if pending_id != id {
            return false;
        }
        self.pending = None;
        context == self.context
    }
}

#[derive(Default)]
struct Activity {
    lines: VecDeque<String>,
    origins: VecDeque<Option<Arc<str>>>,
    origin: Option<Arc<str>>,
    bytes: usize,
    omitted: usize,
    partial: [String; 2],
}
impl Activity {
    fn append_untagged(&mut self, text: &str) {
        self.flush();
        let origin = self.origin.take();
        self.append(text);
        self.origin = origin;
    }

    fn set_origin(&mut self, origin: Option<String>) {
        if self.origin.as_deref() != origin.as_deref() {
            self.flush();
            self.origin = origin.map(Arc::from);
        }
    }

    fn append_stream(&mut self, stderr: bool, text: &str) {
        let stream = usize::from(stderr);
        for character in text.chars() {
            if character == '\n' {
                self.flush_stream(stream);
            } else {
                self.partial[stream].push(character);
                // Reserve the display prefix so the bounded line writer keeps every chunk.
                if self.partial[stream].len() >= 8_192 - "[stderr] ".len() {
                    self.flush_stream(stream);
                }
            }
        }
    }
    fn flush_stream(&mut self, stream: usize) {
        let pending = std::mem::take(&mut self.partial[stream]);
        let text = pending.trim_end_matches('\r');
        if stream == 1 {
            self.append(&format!("[stderr] {text}"));
        } else {
            self.append(text);
        }
    }
    fn flush(&mut self) {
        for stream in 0..2 {
            if !self.partial[stream].is_empty() {
                self.flush_stream(stream);
            }
        }
    }
    fn rows(&self) -> impl Iterator<Item = (Option<&str>, String)> + '_ {
        self.lines
            .iter()
            .zip(&self.origins)
            .map(|(line, origin)| (origin.as_deref(), line.clone()))
            .chain(
                self.partial
                    .iter()
                    .enumerate()
                    .filter(|(_, text)| !text.is_empty())
                    .map(|(stream, text)| {
                        (
                            self.origin.as_deref(),
                            if stream == 1 {
                                format!("[stderr] {text}")
                            } else {
                                text.clone()
                            },
                        )
                    }),
            )
    }

    fn displayed(&self) -> impl Iterator<Item = String> + '_ {
        self.rows().map(|(origin, line)| match origin {
            Some(owner) => format!("[{owner}] {line}"),
            None => line,
        })
    }

    // Keep complete paths in searches and clipboard text. On screen, shorten only
    // the ownership prefix so that the actual output starts inside the viewport.
    fn visible_rows(&self, query: &str) -> Vec<(String, String)> {
        self.rows()
            .filter_map(|(origin, line)| {
                let Some(owner) = origin else {
                    return (query.is_empty() || line.to_lowercase().contains(query))
                        .then(|| (line.clone(), line));
                };
                let full = format!("[{owner}] {line}");
                if !query.is_empty() && !full.to_lowercase().contains(query) {
                    return None;
                }
                let short = overview::activity_label(owner);
                let body = line
                    .strip_prefix(owner)
                    .and_then(|tail| tail.strip_prefix(" · "))
                    .unwrap_or(&line);
                Some((full, format!("[{short}] {body}")))
            })
            .collect()
    }
    fn append(&mut self, text: &str) {
        for line in text.lines() {
            let line: String = line.chars().take(8_192).collect();
            self.bytes += line.len();
            self.lines.push_back(line);
            self.origins.push_back(self.origin.clone());
            while self.lines.len() > LOG_CAPACITY || self.bytes > LOG_BYTES {
                if let Some(line) = self.lines.pop_front() {
                    self.origins.pop_front();
                    self.bytes -= line.len();
                    self.omitted += 1;
                }
            }
        }
    }
}

pub struct Workbench {
    #[cfg(windows)]
    desktop_update: self_update::State,
    test_args: test_arguments::Session,
    test_args_inputs: test_arguments::Inputs,
    test_args_focus: FocusHandle,
    test_support_generation: u64,
    project_tool: project_tool::Session,
    project_tool_focus: FocusHandle,
    updates_focus: FocusHandle,
    project_tool_query: Entity<InputState>,
    source: source_copy::Session,
    updates: updates::Session,
    read_notice: Option<(Option<u64>, String)>,
    library: library::Library,
    plugins: plugins::Session,
    package_editor: Option<packages::Editor>,
    package_action: Option<packages::Management>,
    package_release_request: Option<Task<()>>,
    browser: projects::Browser,
    template: project_template::Session,
    template_inputs: project_template::Inputs,
    saved: saved_setups::SavedSession,
    saved_focus: FocusHandle,
    saved_diff_focus: FocusHandle,
    saved_list: ListState,
    saved_query: Entity<InputState>,
    saved_package_query: Entity<InputState>,
    saved_name: Entity<InputState>,
    setup: setup::SetupSession,
    setup_focus: FocusHandle,
    setup_query: Entity<InputState>,
    settings: settings::SettingsSession,
    settings_focus: FocusHandle,
    settings_diff_focus: FocusHandle,
    settings_list: ListState,
    settings_integer: Entity<InputState>,
    upgrade: upgrade::UpgradeSession,
    upgrade_focus: FocusHandle,
    upgrade_diff_focus: FocusHandle,
    upgrade_list: ListState,
    upgrade_list_width: Pixels,
    composition: composition::CompositionSession,
    composition_inputs: composition::CompositionInputs,
    creation: creation::CreationSession,
    creation_inputs: creation::CreationInputs,
    window: AnyWindowHandle,
    focus: FocusHandle,
    watch_focus: FocusHandle,
    section: Section,
    details: overview::Details,
    project: Option<PathBuf>,
    snapshot: Option<ProjectSnapshot>,
    selected_package: Option<String>,
    package_focus: FocusHandle,
    focus_after_package_change: bool,
    package_list: ListState,
    workspace: workspace::State,
    generation: u64,
    inspecting: bool,
    inspection_fingerprint: String,
    error: Option<String>,
    preferences: DesktopState,
    app_settings: preferences::Settings,
    preferences_error: Option<String>,
    picker_error: Option<String>,
    client: Option<WorkbenchClient>,
    client_error: Option<String>,
    catalog: Vec<CatalogEntry>,
    catalog_error: Option<String>,
    watch: Option<WatchStatus>,
    serve: serve::Panel,
    querying_status: bool,
    watch_log_request: WatchLogRequest,
    running: Option<(Operation, Cancellation)>,
    worker_uncertain: bool,
    build_review: Option<(u64, SyncSender<()>)>,
    operations: OperationPresentation,
    notice: notice::Focus,
    pending_switch: Option<WatchSwitch>,
    watch_generation: u64,
    activity_height: Pixels,
    activity_scroll: UniformListScrollHandle,
    activity_focus: FocusHandle,
    activity_toggle: FocusHandle,
    displayed_failure: Option<u64>,
    activity_panels: Entity<resizable::ResizableState>,
    activity: Activity,
    filter: Entity<InputState>,
    sender: SyncSender<Event>,
    receiver: Receiver<Event>,
    dropped: Arc<AtomicUsize>,
    last_poll: Instant,
    _subscriptions: Vec<Subscription>,
    _pump: Task<()>,
}

impl Workbench {
    pub fn new(
        initial: Option<PathBuf>,
        preferences_override: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        theme::install(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let (sender, receiver) = sync_channel(EVENT_CAPACITY);
        let template_inputs = project_template::Inputs::new(window, cx);
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Search output"));
        let subscription = cx.subscribe(&filter, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let settings_integer =
            cx.new(|cx| InputState::new(window, cx).placeholder("Exact whole number"));
        let saved_query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search saved setups"));
        let saved_package_query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search packages"));
        let saved_name = cx.new(|cx| InputState::new(window, cx).placeholder("New setup name"));
        let saved_subscription = cx.subscribe(&saved_query, |_, _, _: &InputEvent, cx| cx.notify());
        let saved_package_subscription =
            cx.subscribe(&saved_package_query, |_, _, _: &InputEvent, cx| cx.notify());
        let saved_name_subscription =
            cx.subscribe(&saved_name, |_, _, _: &InputEvent, cx| cx.notify());
        let setup_query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search setup choices"));
        let project_tool_query =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search project tools"));
        let project_tool_subscription =
            cx.subscribe(&project_tool_query, |_, _, _: &InputEvent, cx| cx.notify());
        let setup_subscription = cx.subscribe(&setup_query, |_, _, _: &InputEvent, cx| cx.notify());
        let settings_subscription =
            cx.subscribe(&settings_integer, |_, _, _: &InputEvent, cx| cx.notify());
        let appearance_subscription = cx.observe_window_appearance(window, |this, window, cx| {
            if this.preferences.appearance == Appearance::System {
                Theme::sync_system_appearance(Some(window), cx);
            }
        });
        let (creation_inputs, creation_subscriptions) = creation::CreationInputs::new(window, cx);
        let (composition_inputs, composition_subscription) =
            composition::CompositionInputs::new(window, cx);
        let owner = cx.entity().downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            owner
                .update(cx, |this, cx| this.request_close(window, cx))
                .unwrap_or(true)
        });
        let preferences = DesktopState::default();
        apply_appearance(preferences.appearance, window, cx);
        let preferences_events = sender.clone();
        std::thread::spawn(move || {
            let loaded = load_preferences(preferences_override);
            let _ = preferences_events.send(Event::Preferences(loaded));
        });
        let executor = cx.background_executor().clone();
        let pump = cx.spawn(async move |this, cx| {
            loop {
                executor.timer(Duration::from_millis(100)).await;
                if this.update(cx, |this, cx| this.drain(cx)).is_err() {
                    break;
                }
            }
        });
        let bundled_catalog = rproj_core::catalog::browser::package_entries();
        let catalog_error = bundled_catalog
            .as_ref()
            .err()
            .map(|e| format!("Bundled package guidance is unavailable: {e:#}"));
        let mut view = Self {
            #[cfg(windows)]
            desktop_update: self_update::State::default(),
            test_args: test_arguments::Session::default(),
            test_args_inputs: test_arguments::Inputs::default(),
            test_args_focus: cx.focus_handle(),
            test_support_generation: 0,
            source: source_copy::Session::new(cx),
            updates: updates::Session::default(),
            read_notice: None,
            library: library::Library::new(window, cx),
            plugins: plugins::Session::new(cx),
            package_editor: None,
            package_action: None,
            package_release_request: None,
            settings: settings::SettingsSession::default(),
            project_tool: project_tool::Session::default(),
            project_tool_focus: cx.focus_handle(),
            updates_focus: cx.focus_handle(),
            project_tool_query,
            browser: projects::Browser::new(window, cx),
            template: project_template::Session::default(),
            template_inputs,
            saved: saved_setups::SavedSession::default(),
            saved_focus: cx.focus_handle(),
            saved_diff_focus: cx.focus_handle().tab_stop(true),
            saved_list: ListState::new(0, ListAlignment::Top, px(40.)),
            saved_query,
            saved_package_query,
            saved_name,
            setup: setup::SetupSession::default(),
            setup_focus: cx.focus_handle(),
            setup_query,
            settings_focus: cx.focus_handle(),
            settings_diff_focus: cx.focus_handle().tab_stop(true),
            settings_list: ListState::new(0, ListAlignment::Top, px(40.)),
            settings_integer,
            upgrade: upgrade::UpgradeSession::default(),
            upgrade_focus: cx.focus_handle(),
            upgrade_diff_focus: cx.focus_handle().tab_stop(true),
            upgrade_list: ListState::new(0, ListAlignment::Top, px(40.)),
            upgrade_list_width: px(0.),
            composition: composition::CompositionSession::default(),
            composition_inputs,
            creation: creation::CreationSession::default(),
            creation_inputs,
            window: window.window_handle(),
            focus,
            watch_focus: cx.focus_handle(),
            section: Section::Overview,
            details: overview::Details::default(),
            project: None,
            snapshot: None,
            selected_package: None,
            package_focus: cx.focus_handle().tab_stop(true),
            focus_after_package_change: false,
            package_list: ListState::new(0, ListAlignment::Top, px(64.)),
            workspace: workspace::State::default(),
            generation: 0,
            inspecting: false,
            inspection_fingerprint: String::new(),
            error: None,
            preferences,
            app_settings: preferences::Settings::new(cx),
            preferences_error: None,
            picker_error: None,
            client: None,
            client_error: Some("Connecting to the bundled CLI…".into()),
            catalog: bundled_catalog.unwrap_or_default(),
            catalog_error,
            watch: None,
            serve: serve::Panel::default(),
            querying_status: false,
            watch_log_request: WatchLogRequest::default(),
            running: None,
            worker_uncertain: false,
            build_review: None,
            operations: OperationPresentation::default(),
            notice: notice::Focus::new(cx),
            pending_switch: None,
            watch_generation: 0,
            activity_height: px(244.),
            activity_scroll: UniformListScrollHandle::new(),
            activity_focus: cx.focus_handle().tab_stop(true),
            activity_toggle: cx.focus_handle().tab_stop(true),
            displayed_failure: None,
            // Keep the divider state alive while the expanded panel is unmounted.
            activity_panels: cx.new(|_| resizable::ResizableState::default()),
            activity: Activity::default(),
            filter,
            sender,
            receiver,
            dropped: Arc::new(AtomicUsize::new(0)),
            last_poll: Instant::now(),
            _subscriptions: vec![
                subscription,
                settings_subscription,
                project_tool_subscription,
                setup_subscription,
                saved_subscription,
                saved_package_subscription,
                saved_name_subscription,
                appearance_subscription,
                composition_subscription,
            ]
            .into_iter()
            .chain(creation_subscriptions)
            .collect(),
            _pump: pump,
        };
        let sender = view.sender.clone();
        std::thread::spawn(move || {
            let _ = sender.send(connection_event(worker_path()));
        });
        if let Some(path) = initial {
            view.open_project(path, cx);
        }
        #[cfg(all(windows, not(test)))]
        view.check_desktop_update(true, cx);
        view
    }

    fn open_project(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.enter_project(path);
        self.inspect();
        cx.notify();
    }
    fn navigate(&mut self, section: Section) {
        self.package_editor = None;
        self.source.visible = false;
        self.library.visible = false;
        self.creation.visible = false;
        self.switch_workspace(section);
    }

    // Changing the selected folder leaves independent Catalog and Copy Source
    // sessions on screen. Explicit sidebar navigation leaves those sessions.
    fn switch_workspace(&mut self, section: Section) {
        self.package_action = None;
        self.focus_after_package_change = false;
        self.picker_error = None;
        self.section = section;
        self.test_args.visible = false;
        self.browser.leave();
        self.template.visible = false;
        self.saved.visible = false;
        self.setup.visible = false;
        self.settings.visible = false;
        self.project_tool.visible = false;
        self.upgrade.visible = false;
        self.composition.visible = false;
    }

    fn enter_project(&mut self, path: PathBuf) {
        self.serve.change_project();
        self.build_review = None;
        self.library.project_changed();
        self.package_editor = None;
        self.creation.visible = false;
        self.switch_workspace(Section::Overview);
        self.details = overview::Details::default();
        self.pending_switch = None;
        self.watch_log_request.invalidate();
        self.generation = self.generation.wrapping_add(1);
        self.project = Some(path);
        self.inspecting = false;
        self.snapshot = None;
        self.selected_package = None;
        self.package_list.reset(0);
        self.workspace = workspace::State::default();
        self.error = None;
        self.inspection_fingerprint.clear();
    }

    fn close_project(&mut self, cx: &mut Context<Self>) {
        self.serve.change_project();
        self.build_review = None;
        self.library.project_changed();
        self.package_editor = None;
        self.switch_workspace(Section::Home);
        self.pending_switch = None;
        self.watch_log_request.invalidate();
        self.generation = self.generation.wrapping_add(1);
        self.project = None;
        self.snapshot = None;
        self.selected_package = None;
        self.workspace = workspace::State::default();
        self.inspecting = false;
        self.error = None;
        self.inspection_fingerprint.clear();
        cx.notify();
    }

    fn inspect(&mut self) {
        if self.inspecting {
            return;
        }
        let Some(path) = self.project.clone() else {
            return;
        };
        // The worker replaces the package tree and manifests in stages.
        // Keep the reviewed rows until completion triggers a fresh inspection.
        if matches!(self.running, Some((Operation::ApplyReviewedUpdate, _)))
            && self
                .updates
                .apply
                .active
                .as_ref()
                .is_some_and(|(_, s)| s.project == path)
        {
            return;
        }
        self.inspecting = true;
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let sender = self.sender.clone();
        let updates = self.section == Section::Updates;
        std::thread::spawn(move || {
            let result = rproj_core::inspection::inspect_workspace(&path)
                .and_then(|(snapshot, facts, registry)| {
                    if cfg!(windows) {
                        let files = serve::projects(&snapshot.root);
                        let _ = sender.send(Event::ServeFiles(generation, files));
                    }
                    if updates || snapshot.files.wally.state == rproj_core::FileState::Ready {
                        let entries = rproj_core::updates::local_entries(&snapshot, registry);
                        let _ = sender.send(Event::UpdatesInventory(
                            generation,
                            snapshot.root.clone(),
                            entries,
                        ));
                    }
                    let fingerprint = serde_json::to_string(&snapshot)?;
                    Ok(Inspection {
                        snapshot,
                        facts,
                        fingerprint,
                    })
                })
                .map_err(|error| {
                    if error
                        .downcast_ref::<std::io::Error>()
                        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                    {
                        "The folder is missing. Check its location or open another folder.".into()
                    } else {
                        format!("{error:#}").replace(
                            path.to_string_lossy().as_ref(),
                            &overview::display_path(&path),
                        )
                    }
                });
            let _ = sender.send(Event::Inspected(generation, Box::new(result)));
        });
    }

    fn choose_project(&mut self, cx: &mut Context<Self>) {
        self.picker_error = None;
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open project".into()),
        });
        cx.spawn(async move |this, cx| match paths.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.open_project(path, cx));
                }
            }
            Ok(Ok(None)) => {}
            error => {
                let _ = this.update(cx, |this, cx| {
                    this.picker_error =
                        Some(format!("Could not open the folder picker: {error:?}"));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn poll_status(&mut self) {
        self.poll_serve();
        if self.querying_status {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        self.querying_status = true;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let _ = sender.send(Event::Status(
                client.watch_status().map_err(|error| format!("{error:#}")),
            ));
        });
    }

    fn request_watch_logs(&mut self, cx: &mut Context<Self>) {
        if self.changing_watch() {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        let Some(request) = self.watch_log_request.begin() else {
            return;
        };
        self.operations.expanded = true;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = client.watch_logs().map_err(|error| format!("{error:#}"));
            let _ = sender.send(Event::WatchLogs(request, result));
        });
        cx.notify();
    }

    fn changing_watch(&self) -> bool {
        self.running.as_ref().is_some_and(|(operation, _)| {
            matches!(
                operation,
                Operation::StartWatch | Operation::StopWatch | Operation::SwitchWatch
            )
        })
    }

    fn drain(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        for _ in 0..EVENT_CAPACITY {
            let Ok(event) = self.receiver.try_recv() else {
                break;
            };
            match event {
                Event::Plugins(request, result) => self.plugins.accept(request, result),
                Event::TestSupport(generation, result) => {
                    self.accept_test_support(generation, result, cx);
                }
                Event::TestContext(id, revision, result) => {
                    self.accept_test_context(id, revision, result, cx)
                }
                Event::CustomTestComplete(id, result) => self.accept_custom_tests(id, result, cx),
                Event::DefaultTestComplete(id, result) => self.accept_default_tests(id, result, cx),
                Event::ProjectToolSupport(result) => self.project_tool.support = Some(result),
                Event::ReviewedUpdateSupport(id, result) => {
                    if id == self.updates.probe {
                        self.updates.apply.support = Some(result);
                    }
                }
                Event::ReviewedUpdateFinished(id, result) => {
                    self.finish_reviewed_update(id, *result, cx)
                }
                Event::UpdatesSupport(id, result) => {
                    if id == self.updates.probe {
                        self.updates.support = Some(result);
                    }
                }
                Event::UpdatesInventory(id, path, entries) => {
                    if id == self.generation {
                        self.updates
                            .projects
                            .entry(path)
                            .or_default()
                            .inventory(entries);
                    }
                }
                Event::UpdatesComplete(id, path, result) => self.finish_updates(id, path, *result),
                Event::ProjectToolPrepared(id, revision, result) => {
                    self.accept_project_tool_prepared(id, revision, result, cx)
                }
                Event::ProjectToolApplied(id, result) => {
                    self.accept_project_tool_applied(id, result, cx)
                }
                Event::SourcePrepared(id, result) => self.accept_source(id, *result, cx),
                Event::BrowserScan(id, scan) => self.accept_projects_scan(id, scan, cx),
                Event::BrowserPreview(id, path, result) => {
                    self.accept_project_preview(id, path, *result, cx)
                }
                Event::BrowserOpen(id, path, result) => {
                    self.accept_browser_open(id, path, *result, cx)
                }
                Event::TemplateResponse(id, result) => self.accept_template(id, *result, cx),
                Event::TemplateSupport(result) => self.template_connected(result, cx),
                Event::SavedSupport(result) => self.saved.support = Some(result),
                Event::SavedResponse(id, revision, result) => {
                    self.accept_saved(id, revision, *result, cx)
                }
                Event::SetupSupport(result) => self.setup.support = Some(result),
                Event::SetupLoaded(id, revision, result) => {
                    self.accept_setup_loaded(id, revision, result, cx)
                }
                Event::SetupPrepared(id, revision, result) => {
                    self.accept_setup_prepared(id, revision, result, cx)
                }
                Event::SetupProgress(id, report) => self.accept_setup_progress(id, report),
                Event::SetupApplied(id, result) => self.accept_setup_applied(id, *result, cx),
                Event::SettingsSupport(result) => self.settings.support = Some(result),
                Event::SettingsLoaded(id, revision, result) => {
                    self.accept_settings_loaded(id, revision, result, cx)
                }
                Event::SettingsPrepared(id, revision, result) => {
                    self.accept_settings_prepared(id, revision, result, cx)
                }
                Event::SettingsSaved(id, result) => self.accept_settings_saved(id, result, cx),
                Event::UpgradeSupport(result) => self.upgrade.support = Some(result),
                Event::UpgradePrepared(id, revision, result) => {
                    self.accept_upgrade_prepared(id, revision, result, cx)
                }
                Event::UpgradeApplied(id, result) => self.accept_upgrade_result(id, result, cx),
                Event::CompositionContext(id, result) => {
                    self.composition.accept_context(id, *result)
                }
                Event::CompositionPrepared(id, revision, result) => {
                    self.accept_composition_prepared(id, revision, result, cx)
                }
                Event::CompositionApplied(id, result) => {
                    self.accept_composition_result(id, result, cx)
                }
                Event::Preferences(loaded) => match loaded {
                    Ok((mut state, path)) => {
                        self.app_settings.saved = Some((state.clone(), path));
                        // Keep projects opened while asynchronous preference loading was in flight.
                        let opened_before_load = !self.preferences.recent_projects.is_empty();
                        for recent in self.preferences.recent_projects.iter().rev() {
                            state.recent_projects.retain(|p| p != recent);
                            state.recent_projects.insert(0, recent.clone());
                        }
                        state.recent_projects.truncate(12);
                        self.preferences = state;
                        match self.preferences.appearance {
                            Appearance::System => Theme::sync_system_appearance(None, cx),
                            Appearance::Light => Theme::change(ThemeMode::Light, None, cx),
                            Appearance::Dark => Theme::change(ThemeMode::Dark, None, cx),
                        }
                        if let Some(snapshot) = &self.snapshot {
                            let root = snapshot.root.clone();
                            self.remember(root);
                        } else if opened_before_load {
                            self.save_preferences();
                        }
                    }
                    Err(error) => self.preferences_error = Some(error),
                },
                Event::PreferencesSaved(state, result) => self.saved_preferences(state, result, cx),
                Event::Connected(client) => {
                    self.serve.disconnect();
                    self.updates.probe = self.updates.probe.wrapping_add(1);
                    self.updates.support = None;
                    self.updates.apply.support = None;
                    self.updates.apply.plan = None;
                    self.watch_log_request.invalidate();
                    self.watch_generation = self.watch_generation.wrapping_add(1);
                    self.pending_switch = None;
                    match client {
                        Ok(client) => {
                            self.client = Some(client);
                            self.probe_updates();
                            self.client_error = None;
                            if self.section == Section::Plugins {
                                self.load_plugins(false, cx);
                            }
                            if self.browser.visible {
                                self.refresh_projects(cx);
                            }
                            self.probe_upgrade();
                            self.probe_settings();
                            self.probe_project_tool();
                            self.probe_tests();
                            self.probe_setup();
                            self.probe_template();
                            self.probe_saved();
                            self.poll_status();
                            self.load_creation_context(cx);
                        }
                        Err(error) => {
                            self.updates.support = Some(Err(
                                "Update discovery requires a matching desktop/CLI distribution."
                                    .into(),
                            ));
                            self.test_support_generation =
                                self.test_support_generation.wrapping_add(1);
                            self.test_args.support = Some(Err("Custom tests need a matching CLI distribution; reconnect and recheck support.".into()));
                            self.client_error = Some(error);
                        }
                    }
                }
                Event::Inspected(generation, result) if generation == self.generation => {
                    self.inspecting = false;
                    match *result {
                        Ok(Inspection {
                            snapshot,
                            facts,
                            fingerprint,
                        }) => {
                            if fingerprint == self.inspection_fingerprint
                                && self.workspace.facts == facts
                                && self.snapshot.is_some()
                                && self.error.is_none()
                            {
                                continue;
                            }
                            self.inspection_fingerprint = fingerprint;
                            self.workspace.facts = facts;
                            self.reset_package_list(snapshot.packages.len());
                            if self.snapshot.is_none() {
                                self.remember(snapshot.root.clone());
                            }
                            self.project = Some(snapshot.root.clone());
                            self.snapshot = Some(snapshot);
                            self.error = None;
                        }
                        Err(error) => {
                            self.snapshot = None;
                            self.error = Some(error);
                        }
                    }
                }
                Event::Inspected(_, _) => continue,
                #[cfg(windows)]
                Event::DesktopUpdate(message) => self.desktop_update.receive(message),
                Event::Serve(id, result) => self.receive_serve(id, result, cx),
                Event::ServeFiles(id, files) => {
                    if id == self.generation {
                        self.serve.files = files;
                        self.refresh_serve_aliases();
                    }
                }
                Event::ServeAliases(id, files) => self.serve.accept_aliases(id, files),
                Event::Status(status) => {
                    self.querying_status = false;
                    if self
                        .watch
                        .as_ref()
                        .map(|watch| (&watch.project, watch.state))
                        != status
                            .as_ref()
                            .ok()
                            .map(|watch| (&watch.project, watch.state))
                    {
                        self.watch_log_request.invalidate();
                        self.watch_generation = self.watch_generation.wrapping_add(1);
                        self.pending_switch = None;
                        if status.as_ref().is_ok_and(|watch| {
                            matches!(
                                watch.state,
                                rproj_core::operations::WatchState::Failed
                                    | rproj_core::operations::WatchState::Unresponsive
                            )
                        }) {
                            self.operations.expanded = true;
                        }
                    }
                    match status {
                        Ok(status) => {
                            self.watch = Some(status);
                            self.client_error = None;
                        }
                        Err(error) => {
                            self.watch = None;
                            self.client_error = Some(error);
                        }
                    }
                }
                Event::CreationContext(id, result) => {
                    self.accept_creation_context(id, result);
                }
                Event::Prepared(id, revision, result) => {
                    self.accept_preparation(id, revision, result, cx);
                }
                Event::Created(id, result) => {
                    self.accept_creation_result(id, result, cx);
                }
                Event::Progress(id, OperationEvent::Output { stderr, text })
                    if self.operations.accepts(id) =>
                {
                    self.activity
                        .set_origin(self.operations.latest.as_ref().map(|run| run.origin()));
                    self.activity.append_stream(stderr, &text);
                }
                Event::Progress(id, progress) if self.operations.accepts(id) => {
                    self.build_progress(id, progress, cx);
                }
                Event::Progress(_, _) => continue,
                Event::Unconfirmed(id) => {
                    if self.operations.accepts(id) {
                        self.worker_uncertain = true;
                    }
                }
                Event::RevealFailed(id, path, error) => {
                    if self
                        .operations
                        .latest
                        .as_ref()
                        .is_some_and(|run| run.id == id)
                    {
                        self.activity.append_untagged(&format!(
                            "Explorer could not show the place. {error}\nCheck the saved path and try again.\n\"{}\"",
                            path.display()
                        ));
                        self.show_activity_tail(cx);
                    }
                }
                Event::Complete(id, result) => {
                    if !self.operations.finish(id, &result) {
                        continue;
                    }
                    self.running = None;
                    self.activity
                        .set_origin(self.operations.latest.as_ref().map(|run| run.origin()));
                    self.activity.flush();
                    self.activity.append(&self.operations.summary());
                    self.finish_build(cx);
                    self.activity.set_origin(None);
                    self.poll_status();
                    if !self.inspecting {
                        self.inspect();
                    }
                }
                Event::WatchLogs(request, result) => {
                    if self.watch_log_request.finish(request) {
                        match result {
                            Ok(logs) => {
                                let origin = self
                                    .watch
                                    .as_ref()
                                    .and_then(|watch| watch.project.as_ref())
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_else(|| "No active project".into());
                                self.activity.flush();
                                self.activity.set_origin(Some(format!("{origin} · Watch")));
                                self.activity.append(&format!("Watch output — {origin}"));
                                self.activity.append(if logs.is_empty() {
                                    "No Watch output yet."
                                } else {
                                    &logs
                                });
                                self.activity.set_origin(None);
                            }
                            Err(error) => {
                                self.operations.expanded = true;
                                self.activity.append_untagged(&format!(
                                    "Could not read Watch output: {error}"
                                ));
                            }
                        }
                    }
                }
            }
            changed = true;
        }
        let dropped = self.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            self.activity.append_untagged(&format!(
                "{dropped} output chunks omitted while the queue was full."
            ));
            changed = true;
        }
        if self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.last_poll = Instant::now();
            self.poll_status();
            if !self.inspecting {
                self.inspect();
            }
        }
        if self.operations.expire_notice(Instant::now()) || changed {
            cx.notify();
        }
    }

    fn remember(&mut self, root: PathBuf) {
        // A recent folder may have been stored before inspection supplied its
        // verbatim Windows path. Keep the inspected path for reopening and Watch.
        let alias = overview::ordinary_path(&root);
        self.preferences
            .recent_projects
            .retain(|path| path != &root && Some(path) != alias.as_ref());
        self.preferences.recent_projects.insert(0, root);
        self.preferences.recent_projects.truncate(12);
        self.save_preferences();
    }

    fn start(&mut self, operation: Operation, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        let project = if operation == Operation::StopWatch {
            self.watch
                .as_ref()
                .and_then(|status| status.project.clone())
                .or(self.project.clone())
        } else {
            self.project.clone()
        };
        let Some(project) = project else { return };
        self.start_for(operation, project, cx);
    }

    fn confirm_watch_switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.watch.as_ref().and_then(|watch| watch.project.clone()) else {
            return;
        };
        let Some(to) = self.project.clone() else {
            return;
        };
        if self.running.is_some() || from == to {
            return;
        }
        let pending = WatchSwitch {
            from,
            to,
            generation: self.watch_generation,
        };
        if !pending.matches(
            self.project.as_deref(),
            self.watch.as_ref(),
            self.watch_generation,
        ) {
            return;
        }
        self.pending_switch = Some(pending.clone());
        // Component Button owns its focus handle and suppresses pointer focus.
        // Enter its native tab stop through the preceding, non-tab-stop anchor.
        self.watch_focus.focus(window, cx);
        window.focus_next(cx);
        let owner = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let confirm = owner.clone();
            let close = owner.clone();
            let pending = pending.clone();
            dialog.confirm().title("Switch the active Watch?")
                .child(div().v_flex().gap_3()
                    .child(format!("Stop Watch in {}", overview::display_path(&pending.from)))
                    .child(format!("Then start in {}", overview::display_path(&pending.to)))
                    .child("The new Watch starts only after the current Watch acknowledges Stop."))
                .button_props(dialog::DialogButtonProps::default().ok_text("Stop and switch").cancel_text("Keep current Watch").show_cancel(true))
                .on_ok(move |_, _, cx| {
                    let _ = confirm.update(cx, |this, cx| {
                        let valid = this.pending_switch.as_ref().is_some_and(|current|
                            current.from == pending.from && current.to == pending.to
                                && current.generation == pending.generation
                                && current.matches(this.project.as_deref(), this.watch.as_ref(), this.watch_generation));
                        if valid && this.running.is_none() {
                            this.start_for(Operation::SwitchWatch, pending.to.clone(), cx);
                        } else {
                            this.operations.expanded = true;
                            this.activity.append_untagged("Watch switch expired because the project or Watch changed. Open Switch Watch again.");
                            cx.notify();
                        }
                    });
                    true
                })
                .on_close(move |_, _, cx| { let _ = close.update(cx, |this, _| this.pending_switch = None); })
        });
    }

    fn start_for(&mut self, operation: Operation, project: PathBuf, cx: &mut Context<Self>) {
        if matches!(operation, Operation::Build(_))
            && (self.build_blocker().is_some() || self.project.as_ref() != Some(&project))
        {
            return;
        }
        if operation == Operation::Test {
            self.start_default_test(project, cx);
            return;
        }
        if self.running.is_some() || self.teardown_uncertain() {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        let Some(worker_operation) = operation.worker() else {
            return;
        };
        self.pending_switch = None;
        if !operation.cancellable() {
            self.watch_log_request.invalidate();
        }
        let cancellation = Cancellation::default();
        let id = self.begin_project_run(operation, project.clone());
        self.running = Some((operation, cancellation.clone()));
        self.activity.flush();
        self.activity.set_origin(Some(format!(
            "{} · {}",
            project.display(),
            operation_label(operation)
        )));
        let sender = self.sender.clone();
        let progress = sender.clone();
        let dropped = self.dropped.clone();
        std::thread::spawn(move || {
            let result = client
                .run(worker_operation, &project, &cancellation, move |event| {
                    // Keep the worker's consent, cutoff and outcome messages even
                    // when streamed output fills the queue.
                    if matches!(
                        event,
                        OperationEvent::ReviewBuild { .. }
                            | OperationEvent::Saving
                            | OperationEvent::Saved(_)
                    ) || (matches!(operation, Operation::Build(_))
                        && matches!(event, OperationEvent::Output { stderr: true, .. }))
                    {
                        let _ = progress.send(Event::Progress(id, event));
                    } else if progress.try_send(Event::Progress(id, event)).is_err() {
                        dropped.fetch_add(1, Ordering::Relaxed);
                    }
                })
                .map_err(|error| {
                    if rproj_core::operations::owned_teardown_unconfirmed(&error) {
                        let _ = sender.send(Event::Unconfirmed(id));
                    }
                    format!("{error:#}")
                });
            let _ = sender.send(Event::Complete(id, result));
        });
        cx.notify();
    }
}

fn operation_label(operation: Operation) -> &'static str {
    match operation {
        Operation::StartWatch => "Starting Watch",
        Operation::StopWatch => "Stopping Watch",
        Operation::SwitchWatch => "Switching Watch",
        Operation::Check => "Running checks",
        Operation::Build(rproj_core::build::Format::Rbxl) => "Build",
        Operation::Build(rproj_core::build::Format::Rbxlx) => "Build XML",
        Operation::Test => "Running tests",
        Operation::CustomTest => "Running tests with arguments",
        Operation::LoadTestContext => "Reading test context",
        Operation::PrepareCreation => "Preparing creation",
        Operation::CreateProject => "Creating project",
        Operation::PrepareComposition => "Preparing composition",
        Operation::ApplyComposition => "Applying composition",
        Operation::PrepareUpgrade => "Preparing configuration review",
        Operation::ApplyUpgrade => "Applying configuration changes",
        Operation::LoadSettings => "Loading tool settings",
        Operation::PrepareSettings => "Preparing settings review",
        Operation::SaveSettings => "Saving tool settings",
        Operation::LoadSetup => "Loading machine selections",
        Operation::PrepareSetup => "Preparing setup review",
        Operation::ApplySetup => "Applying machine setup",
        Operation::LoadTemplate => "Reading Project Template",
        Operation::PrepareTemplate => "Validating Project Template",
        Operation::SaveTemplate => "Saving Project Template",
        Operation::ResetTemplate => "Restoring built-in template",
        Operation::LoadSaved => "Reading Saved Setups",
        Operation::PrepareSaved => "Reviewing saved setup changes",
        Operation::ManageSaved => "Updating saved setup",
        Operation::ReuseSaved => "Loading saved composition",
        Operation::PrepareProjectTool => "Preparing project tool setup",
        Operation::SetupProjectTool => "Setting up project tool",
        Operation::PrepareReviewedUpdate => "Preparing review",
        Operation::ApplyReviewedUpdate => "Applying reviewed changes",
    }
}
fn apply_appearance(appearance: Appearance, window: &mut Window, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(Some(window), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}
fn load_preferences(override_path: Option<PathBuf>) -> Result<(DesktopState, PathBuf), String> {
    (|| -> anyhow::Result<_> {
        let path = match override_path {
            Some(path) => path,
            None => DesktopState::path()?,
        };
        Ok((DesktopState::load(&path)?, path))
    })()
    .map_err(|error| format!("{error:#}"))
}

#[cfg(test)]
mod tests {
    use super::{Activity, Event, Section, Workbench, connection_event, load_preferences};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AppContext, Bounds, Point, TestAppContext, WindowBounds, WindowOptions, px, size,
    };

    #[test]
    fn opening_preferences_ignores_old_registration_without_rewriting() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.json");
        let text = r#"{"schema_version":1,"appearance":"dark","recent_projects":[],"desktop_executable":"old.exe"}"#;
        std::fs::write(&path, text).unwrap();
        let (loaded, loaded_path) = load_preferences(Some(path.clone())).unwrap();
        assert_eq!(loaded_path, path);
        assert_eq!(loaded.appearance, super::Appearance::Dark);
        assert_eq!(std::fs::read(path).unwrap(), text.as_bytes());
    }

    #[test]
    fn output_stays_bounded_and_retains_recent_lines() {
        let mut output = Activity::default();
        for ix in 0..10_000 {
            output.append(&format!("line {ix}"));
        }
        assert_eq!(output.lines.len(), 2_000);
        assert_eq!(output.lines.back().unwrap(), "line 9999");
        assert_eq!(output.omitted, 8_000);
        output.append(&"🦀".repeat(200_000));
        assert!(output.bytes <= super::LOG_BYTES);
    }

    #[test]
    fn output_origins_survive_eviction_and_interleaved_sources() {
        let mut output = Activity::default();
        output.set_origin(Some("first project · Check".into()));
        output.append_stream(false, "partial");
        output.append_untagged("Workbench notice");
        assert_eq!(output.displayed().last().unwrap(), "Workbench notice");
        output.append_stream(false, "continued\n");
        assert_eq!(
            output.displayed().last().unwrap(),
            "[first project · Check] continued"
        );
        output.set_origin(Some("other project · Watch".into()));
        output.append("watch line");
        assert!(
            output
                .displayed()
                .next()
                .unwrap()
                .starts_with("[first project · Check] partial")
        );
        assert!(
            output
                .displayed()
                .last()
                .unwrap()
                .starts_with("[other project · Watch] watch line")
        );
        for _ in 0..super::LOG_CAPACITY {
            output.append("bounded output");
        }
        assert_eq!(output.origins.len(), output.lines.len());
        assert!(
            output
                .displayed()
                .all(|line| line.starts_with("[other project · Watch]"))
        );
        output.set_origin(None);
        output.append("workbench message");
        assert_eq!(output.displayed().last().unwrap(), "workbench message");
    }

    #[test]
    fn streamed_chunks_preserve_searchable_lines_and_separate_stderr() {
        let mut output = Activity::default();
        output.append_stream(false, "test ");
        output.append_stream(true, "warning ");
        output.append_stream(false, "failed\r\nnext");
        output.append_stream(true, "details\n");
        assert_eq!(output.lines[0], "test failed");
        assert_eq!(output.lines[1], "[stderr] warning details");
        assert_eq!(output.displayed().last().unwrap(), "next");
        output.flush();
        assert_eq!(output.lines.back().unwrap(), "next");
    }

    #[test]
    fn long_stream_lines_keep_every_character_with_bounded_segments() {
        for stderr in [false, true] {
            let mut output = Activity::default();
            output.append_stream(stderr, &"a".repeat(40_000));
            output.flush();
            assert_eq!(
                output
                    .lines
                    .iter()
                    .map(|line| line.trim_start_matches("[stderr] ").len())
                    .sum::<usize>(),
                40_000
            );
            assert!(output.lines.iter().all(|line| line.len() <= 8_192));
        }
    }

    #[gpui_kit::test]
    fn watch_output_is_bounded_and_rejects_stale_contexts(cx: &mut TestAppContext) {
        let fixture = tempfile::tempdir().unwrap();
        let preferences = fixture.path().join("desktop-state.json");
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| Workbench::new(None, Some(preferences), window, cx))
            })
        });
        let (_, view) = cx.foreground_executor().block_test(opening).unwrap();
        cx.update(|cx| {
            view.update(cx, |this, cx| {
                (this.sender, this.receiver) = std::sync::mpsc::sync_channel(super::EVENT_CAPACITY);
                let first = this.watch_log_request.begin().unwrap();
                assert!(this.watch_log_request.begin().is_none());
                this.open_project(fixture.path().to_path_buf(), cx);
                assert!(
                    this.watch_log_request.begin().is_none(),
                    "switching projects must not release an unfinished worker"
                );
                this.sender
                    .send(Event::WatchLogs(first, Ok("old project output".into())))
                    .unwrap();
                this.drain(cx);
                assert!(this.activity.lines.is_empty());

                let second = this.watch_log_request.begin().unwrap();
                this.sender
                    .send(Event::Connected(Err("Worker replaced".into())))
                    .unwrap();
                this.sender
                    .send(Event::WatchLogs(second, Err("old worker error".into())))
                    .unwrap();
                this.drain(cx);
                assert!(this.activity.lines.is_empty());

                let third = this.watch_log_request.begin().unwrap();
                this.sender
                    .send(Event::Status(Ok(super::WatchStatus {
                        supported: true,
                        project: Some(fixture.path().to_path_buf()),
                        state: rproj_core::operations::WatchState::Watching,
                        message: "Watching another project".into(),
                    })))
                    .unwrap();
                this.sender
                    .send(Event::WatchLogs(third, Ok("old Watch output".into())))
                    .unwrap();
                this.drain(cx);
                assert!(this.activity.lines.is_empty());

                let current = this.watch_log_request.begin().unwrap();
                this.sender
                    .send(Event::WatchLogs(first, Ok("duplicate stale event".into())))
                    .unwrap();
                this.drain(cx);
                assert!(this.watch_log_request.begin().is_none());
                this.sender
                    .send(Event::WatchLogs(current, Ok("current output".into())))
                    .unwrap();
                this.drain(cx);
                assert_eq!(this.activity.lines.back().unwrap(), "current output");
                assert_eq!(this.activity.lines.len(), 2);
                assert!(
                    this.activity
                        .lines
                        .front()
                        .unwrap()
                        .contains(&fixture.path().display().to_string())
                );
                assert!(this.watch_log_request.pending.is_none());
            });
        });
    }

    #[gpui_kit::test]
    fn bundled_catalog_survives_invalid_worker_responses_and_inspection(cx: &mut TestAppContext) {
        let fixture = tempfile::tempdir().unwrap();
        let source = fixture.path().join("worker.rs");
        std::fs::write(
            &source,
            format!(
                r#"fn main() {{
                    if std::env::args().nth(1).as_deref() == Some("--version") {{
                        println!("rproj {}");
                    }} else {{
                        println!("invalid catalog response");
                    }}
                }}"#,
                env!("CARGO_PKG_VERSION")
            ),
        )
        .unwrap();
        let worker = fixture
            .path()
            .join(format!("worker{}", std::env::consts::EXE_SUFFIX));
        let compiled = std::process::Command::new("rustc")
            .arg(source)
            .arg("-o")
            .arg(&worker)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let connected = connection_event(Ok(worker));
        assert!(matches!(&connected, Event::Connected(Ok(_))));
        std::fs::write(
            fixture.path().join("default.project.json"),
            r#"{"name":"Catalog fixture","tree":{"$className":"DataModel"}}"#,
        )
        .unwrap();
        let snapshot = rproj_core::inspect(fixture.path()).unwrap();
        let fingerprint = serde_json::to_string(&snapshot).unwrap();
        let preferences = fixture.path().join("desktop-state.json");
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| Workbench::new(None, Some(preferences), window, cx))
            })
        });
        let (handle, view) = cx.foreground_executor().block_test(opening).unwrap();
        cx.update(|cx| {
            view.update(cx, |this, cx| {
                // Isolate this event sequence from startup background workers.
                (this.sender, this.receiver) = std::sync::mpsc::sync_channel(super::EVENT_CAPACITY);
                this.querying_status = true;
                this.sender.send(connected).unwrap();
                this.drain(cx);
                assert!(
                    this.client.is_some(),
                    "connection does not request catalog guidance"
                );
                assert!(this.client_error.is_none());
                assert!(this.catalog_error.is_none());
                assert_eq!(
                    this.catalog,
                    rproj_core::catalog::browser::package_entries().unwrap()
                );
                this.sender
                    .send(Event::Inspected(
                        0,
                        Box::new(Ok(super::Inspection {
                            snapshot,
                            fingerprint,
                            facts: Default::default(),
                        })),
                    ))
                    .unwrap();
                this.sender
                    .send(Event::Status(Ok(super::WatchStatus {
                        supported: true,
                        project: None,
                        state: rproj_core::operations::WatchState::Stopped,
                        message: "Stopped".into(),
                    })))
                    .unwrap();
                this.drain(cx);
                assert!(this.snapshot.is_some());
                assert!(this.error.is_none());
                assert!(this.client_error.is_none());
                assert!(this.catalog_error.is_none());
                assert!(!this.catalog.is_empty());
            });
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("catalog-error").is_none());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn inspection_recovers_and_dependencies_are_keyboard_accessible(cx: &mut TestAppContext) {
        let project = tempfile::tempdir().unwrap();
        std::fs::write(
            project.path().join("default.project.json"),
            r#"{"name":"Fixture","tree":{"$className":"DataModel"}}"#,
        )
        .unwrap();
        std::fs::write(
            project.path().join("wally.toml"),
            "[dependencies]\nSignal = \"sleitnick/signal@2.0.1\"\n",
        )
        .unwrap();
        let snapshot = rproj_core::inspect(project.path()).unwrap();
        let fingerprint = serde_json::to_string(&snapshot).unwrap();
        let preferences = project.path().join("desktop-state.json");
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(1120.), px(780.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Workbench::new(None, Some(preferences), window, cx)),
            )
        });
        let (handle, view) = cx.foreground_executor().block_test(opening).unwrap();
        cx.update(|cx| {
            view.update(cx, |this, cx| {
                this.sender
                    .send(Event::Inspected(
                        0,
                        Box::new(Ok(super::Inspection {
                            snapshot: snapshot.clone(),
                            fingerprint: fingerprint.clone(),
                            facts: Default::default(),
                        })),
                    ))
                    .unwrap();
                this.drain(cx);
                assert!(this.snapshot.is_some());
                this.sender
                    .send(Event::Inspected(
                        0,
                        Box::new(Err("Project folder is unavailable".into())),
                    ))
                    .unwrap();
                this.drain(cx);
                assert!(this.snapshot.is_none());
                this.sender
                    .send(Event::Inspected(
                        0,
                        Box::new(Ok(super::Inspection {
                            snapshot,
                            fingerprint,
                            facts: Default::default(),
                        })),
                    ))
                    .unwrap();
                this.drain(cx);
                assert!(
                    this.snapshot.is_some(),
                    "identical restored project must recover after an error"
                );
                assert!(this.error.is_none());
                this.preferences_error = Some("Existing invalid preferences preserved".into());
            })
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("tab", cx);
            assert_eq!(window.find("project-switcher").focused(), Some(true));
            window.click("Dependencies", cx);
            window.click("dependencies:Signal", cx);
            assert_eq!(
                window.find("dependencies:Signal").label(),
                Some("Signal · Unknown · Not locked")
            );
            window.click("Checks", cx);
            window.click("run-checks", cx);
            window.click("run-tests", cx);
        })
        .unwrap();
        cx.update(|cx| {
            assert_eq!(
                view.read(cx).selected_package.as_deref(),
                Some("dependencies:Signal")
            );
            assert!(view.read(cx).section == Section::Checks);
            assert!(
                view.read(cx).running.is_none(),
                "unavailable actions must not launch an operation"
            );
            assert_eq!(
                view.read(cx).preferences_error.as_deref(),
                Some("Existing invalid preferences preserved")
            );
        });
    }
}
