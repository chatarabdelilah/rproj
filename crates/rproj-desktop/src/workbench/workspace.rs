use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::prelude::FluentBuilder;
use rproj_core::{
    FileState, PackageDependency, PresenceState, ResolutionState,
    catalog::{tool_catalog, tool_settings},
    creation::graph::{JestBackend, TestRunner},
    inspection::WorkspaceFacts,
    project_tool_setup::rokit_target,
};

#[derive(Default)]
pub(super) struct State {
    pub(super) facts: WorkspaceFacts,
    pub(super) tool: Option<String>,
    pub(super) check: bool,
    pub(super) test: bool,
}

pub(super) fn package_key(package: &PackageDependency) -> String {
    format!("{}:{}", package.realm.section(), package.alias)
}

fn columns(
    compact: bool,
    name: &str,
    version: &str,
    status: &str,
    healthy: Option<bool>,
    cx: &App,
) -> Div {
    let muted = cx.theme().muted_foreground;
    let color = match healthy {
        None => muted,
        Some(true) => cx.theme().success,
        Some(false) => cx.theme().warning,
    };
    div()
        .h_flex()
        .flex_1()
        .min_w_0()
        .gap(px(10.))
        .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
        .child(
            div()
                .w(px(if compact { 118. } else { 160. }))
                .flex_none()
                .truncate()
                .text_sm()
                .text_color(muted)
                .child(version.to_owned()),
        )
        .child(
            div()
                .h_flex()
                .gap_1()
                .w(px(if compact { 124. } else { 154. }))
                .flex_none()
                .text_sm()
                .text_color(color)
                .when_some(healthy, |v, ok| {
                    v.child(
                        Icon::new(if ok {
                            IconName::CircleCheck
                        } else {
                            IconName::TriangleAlert
                        })
                        .small(),
                    )
                })
                .child(status.to_owned()),
        )
}

fn header(compact: bool, labels: [&str; 3], cx: &App) -> Div {
    div()
        .h_flex()
        .pl(px(36.))
        .pr_2()
        .h(px(34.))
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .border_b_1()
        .border_color(cx.theme().border)
        .child(columns(compact, labels[0], labels[1], labels[2], None, cx))
}

fn disclosure(key: String, open: bool, compact: bool) -> Button {
    Button::new(SharedString::from(key))
        .ghost()
        .w_full()
        .px_2()
        .h(px(if compact { 42. } else { 54. }))
        .toggled(open)
        .icon(if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
}

fn tray(cx: &App) -> Div {
    div()
        .v_flex()
        .min_w_0()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(cx.theme().sidebar)
}

fn pair(label: &'static str, value: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .h_flex()
        .items_start()
        .gap(px(10.))
        .text_sm()
        .child(
            div()
                .w(px(94.))
                .flex_none()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .child(value.into()),
        )
}

fn package_status(package: &PackageDependency) -> &'static str {
    match package.resolution {
        ResolutionState::Stale => "Stale lock",
        ResolutionState::Unknown => "Unknown",
        ResolutionState::Unlocked => "Not locked",
        ResolutionState::Resolved => match package.presence.state {
            PresenceState::Present => "Resolved",
            PresenceState::Missing => "Files missing",
            PresenceState::Unknown => "Files unknown",
        },
    }
}

impl Workbench {
    pub(super) fn inline_setup(&self) -> bool {
        self.section == Section::Tools
            && self.project_tool.visible
            && self.snapshot.is_some()
            && self.project_tool.project == self.project
            && self.workspace.tool.as_deref() == Some(&self.project_tool.tool)
    }

    pub(super) fn inline_settings(&self) -> bool {
        self.section == Section::Tools
            && self.settings.visible
            && self.snapshot.is_some()
            && self.settings.project == self.project
            && self.workspace.tool.as_deref() == Some(self.settings.tool_key())
    }

    pub(super) fn inline_arguments(&self) -> bool {
        self.section == Section::Checks
            && self.test_args.visible
            && self.snapshot.is_some()
            && self.test_args.project == self.project
            && self.workspace.test
    }

    pub(super) fn render_workspace(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(snapshot) = &self.snapshot else {
            return self.project_placeholder(cx);
        };
        let mut heading = div()
            .h_flex()
            .gap_3()
            .child(overview::heading(self.section.title().into(), compact));
        let mut body = div().v_flex().min_w_0().gap_1();
        match self.section {
            Section::Dependencies => {
                heading = heading.child(overview::count(snapshot.packages.len(), "package"));
                body = body.child(self.dependencies(snapshot, compact, cx)).child(
                    div()
                        .h_flex()
                        .flex_wrap()
                        .gap_2()
                        .pt_3()
                        .child(
                            Button::new("add-package")
                                .when(self.selected_package.is_none(), |b| {
                                    b.track_focus(&self.package_focus)
                                })
                                .label("Add package…")
                                .on_click(
                                    cx.listener(|this, _, w, cx| this.show_catalog(None, w, cx)),
                                ),
                        )
                        .child(self.composition_entry(cx))
                        .child(self.updates_entry(cx)),
                );
            }
            Section::Tools => {
                heading = heading.child(overview::count(snapshot.tools.len(), "project pin"));
                body = body
                    .child(
                        div()
                            .h_flex()
                            .flex_wrap()
                            .gap_2()
                            .child(self.project_tool_entry(cx))
                            .child(self.settings_entry(cx))
                            .child(self.updates_entry(cx)),
                    )
                    .when_some(
                        self.settings.project.as_ref().filter(|p| {
                            **p != snapshot.root || self.settings.dirty() && !self.inline_settings()
                        }),
                        |v, p| {
                            v.child(
                                Button::new("resume-settings")
                                    .label(format!(
                                        "Resume {} settings · {}",
                                        self.settings.tool_key(),
                                        overview::compact_path(&overview::display_path(p), 34)
                                    ))
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.show_settings(w, cx)),
                                    ),
                            )
                        },
                    )
                    .when_some(
                        self.project_tool
                            .project
                            .as_ref()
                            .filter(|p| **p != snapshot.root),
                        |v, p| {
                            v.child(
                                Button::new("project-tool-resume")
                                    .label(format!(
                                        "Resume {} setup · {}",
                                        self.project_tool.tool,
                                        overview::compact_path(&overview::display_path(p), 34)
                                    ))
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.show_project_tool(w, cx)),
                                    ),
                            )
                        },
                    )
                    .child(self.tools(snapshot, compact, cx));
            }
            Section::Checks => body = body.child(self.checks(snapshot, compact, cx)),
            _ => unreachable!(),
        }
        let title = self.project_name().unwrap_or_default();
        overview::page(
            match self.section {
                Section::Tools => "workspace-tools",
                Section::Checks => "workspace-checks",
                _ => "workspace-dependencies",
            },
            compact,
        )
        .child(
            div()
                .v_flex()
                .gap_1()
                .min_w_0()
                .child(
                    heading.text_sm().child(
                        Button::new("refresh")
                            .ghost()
                            .label("Refresh")
                            .disabled(self.inspecting)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.inspect();
                                this.poll_status();
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    div()
                        .h_flex()
                        .gap_2()
                        .pb(px(if compact { 8. } else { 18. }))
                        .child(
                            div()
                                .max_w(px(155.))
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(div().h(px(12.)).w(px(1.)).bg(cx.theme().border))
                        .child(overview::path_label(
                            "project-path",
                            &snapshot.root,
                            compact,
                            cx,
                        )),
                )
                .child(body),
        )
        .into_any_element()
    }

    fn dependencies(
        &self,
        snapshot: &ProjectSnapshot,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let table = div()
            .id("package-list")
            .role(Role::Group)
            .aria_label("Dependencies")
            .test_support()
            .v_flex()
            .min_w_0()
            .child(header(compact, ["Package", "Version", "Status"], cx));
        if snapshot.packages.is_empty() {
            return table.child(div().py_4().child(match snapshot.files.wally.state {
                FileState::Invalid | FileState::Unreadable => {
                    "Cannot read dependencies. See the Wally diagnostics in Overview."
                }
                _ => "No declared Wally dependencies.",
            }));
        }
        // Keep small tables in the page's normal tab order. Large manifests only
        // build visible rows, with variable heights for the expanded package.
        let count = snapshot.packages.len();
        if count <= 12 {
            return table.children(
                snapshot
                    .packages
                    .iter()
                    .map(|package| self.package_row(package, compact, cx)),
            );
        }
        if self.package_list.item_count() != count {
            self.reset_package_list(count);
        }
        table.child(
            list(
                self.package_list.clone(),
                cx.processor(move |this, ix: usize, _, cx| {
                    let Some(package) = this.snapshot.as_ref().and_then(|s| s.packages.get(ix))
                    else {
                        return div().into_any_element();
                    };
                    this.package_row(package, compact, cx).into_any_element()
                }),
            )
            .w_full()
            .h(px(if compact { 300. } else { 460. })),
        )
    }

    pub(super) fn reset_package_list(&self, count: usize) {
        let top = self.package_list.logical_scroll_top();
        self.package_list.reset(count);
        if top.item_ix < count {
            self.package_list.scroll_to(top);
        }
    }

    fn package_row(
        &self,
        package: &PackageDependency,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = package_key(package);
        let open = self.selected_package.as_ref() == Some(&key);
        let status = package_status(package);
        let version = package
            .resolved
            .as_ref()
            .filter(|_| package.resolution == ResolutionState::Resolved)
            .map_or("Unknown", |r| r.version.as_str());
        let name = match package.realm {
            rproj_core::Realm::Shared => package.alias.clone(),
            rproj_core::Realm::Dev => format!("{} · Dev", package.alias),
            rproj_core::Realm::Server => format!("{} · Server", package.alias),
        };
        let row = disclosure(key.clone(), open, compact)
            .when(open, |b| b.track_focus(&self.package_focus))
            .accessibility_label(format!("{name} · {version} · {status}"))
            .child(columns(
                compact,
                &name,
                version,
                status,
                Some(status == "Resolved"),
                cx,
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.package_action = None;
                this.selected_package = (!open).then(|| key.clone());
                this.reset_package_list(this.package_list.item_count());
                cx.notify();
            }));
        div()
            .v_flex()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(row)
            .when(open, |v| v.child(self.package_detail(package, cx)))
    }

    fn package_detail(
        &self,
        package: &PackageDependency,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let lock = match package.resolution {
            ResolutionState::Resolved => "wally.lock matches",
            ResolutionState::Stale => "wally.lock is stale",
            ResolutionState::Unknown => "Lock resolution unknown",
            ResolutionState::Unlocked => "No wally.lock",
        };
        let version = package
            .resolved
            .as_ref()
            .map(|r| format!("{}@{}", r.package, r.version))
            .unwrap_or_else(|| "Unknown".into());
        let files = match package.presence.state {
            PresenceState::Present => "Alias module and package index present",
            PresenceState::Missing => "Alias module or package index missing",
            PresenceState::Unknown => "Unknown",
        };
        let mut detail = tray(cx)
            .id("package-detail")
            .role(Role::Group)
            .aria_label("Dependency details")
            .test_support()
            .child(
                div()
                    .h_flex()
                    .gap_4()
                    .text_sm()
                    .child(file_symbol::label("wally.toml", cx))
                    .child(file_symbol::label("wally.lock", cx)),
            )
            .child(pair(
                "Declared",
                format!("{} · {}", package.declaration, package.realm.section()),
                cx,
            ))
            .child(pair("Resolved", format!("{version} · {lock}"), cx))
            .child(pair("Package files", files, cx))
            .child(self.manage_dependency(&package_key(package), cx));
        if let Some(path) = &package.presence.path {
            detail = detail.child(overview::path_label("package-files", path, true, cx));
        }
        if let Some(id) = self.catalog_package(package)
            && let Some(entry) = self
                .catalog
                .iter()
                .find(|e| Some(&e.package) == package.package.as_ref())
        {
            detail.child(
                div()
                    .h_flex()
                    .gap_4()
                    .child(
                        Button::new("view-in-catalog")
                            .label("View in Catalog")
                            .track_focus(&self.library.example_focus)
                            .icon(IconName::BookOpen)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.show_catalog(Some(id.clone()), w, cx)
                            })),
                    )
                    .child(
                        gpui_kit::base::Link::new("package-documentation")
                            .href(entry.docs_url.clone())
                            .text_color(cx.theme().link)
                            .child("Documentation ↗"),
                    ),
            )
        } else {
            detail.child("No Catalog entry for this package.")
        }
    }

    fn tools(&self, snapshot: &ProjectSnapshot, compact: bool, cx: &mut Context<Self>) -> Div {
        let mut list =
            div()
                .v_flex()
                .min_w_0()
                .child(header(compact, ["Tool", "Project pin", "On PATH"], cx));
        let mut rows = Vec::new();
        for entry in tool_catalog::ROKIT_TOOLS {
            let Ok(Some((source, alias))) = rokit_target(entry.key) else {
                continue;
            };
            let pin = snapshot.tools.iter().find(|pin| {
                pin.alias == alias
                    && pin
                        .source
                        .split_once('@')
                        .is_some_and(|(repo, _)| repo.trim().eq_ignore_ascii_case(source))
            });
            rows.push((alias, Some(entry.key), pin));
        }
        let supported = rows.len();
        for pin in &snapshot.tools {
            if !rows[..supported]
                .iter()
                .any(|(alias, _, matched)| matched.is_some() && alias == &pin.alias)
            {
                rows.push((pin.alias.as_str(), None, Some(pin)));
            }
        }
        rows.sort_by_key(|(alias, _, pin)| (pin.is_none(), *alias));
        for (alias, target, pin) in rows {
            let key = target
                .map(str::to_owned)
                .unwrap_or_else(|| format!("pin:{alias}"));
            let open = self.workspace.tool.as_ref() == Some(&key);
            // PATH resolves the executable alias, regardless of which repository owns it.
            let alias_pin = pin.or_else(|| snapshot.tools.iter().find(|p| p.alias == alias));
            let conflict = pin.is_none() && alias_pin.is_some();
            let path = match alias_pin {
                Some(pin) => pin.executable.as_ref(),
                None => self
                    .workspace
                    .facts
                    .executables
                    .get(alias)
                    .and_then(Option::as_ref),
            };
            let version = match pin {
                Some(pin) => pin.version_requirement.as_deref().unwrap_or("Invalid pin"),
                None if conflict => "Alias in use",
                None if matches!(
                    snapshot.files.rokit.state,
                    FileState::Invalid | FileState::Unreadable
                ) =>
                {
                    "Unknown"
                }
                None => "No pin",
            };
            let found = if path.is_some() { "Found" } else { "Missing" };
            let custom;
            let name = match alias {
                _ if target.is_none() => {
                    custom = format!("{alias} · Custom");
                    custom.as_str()
                }
                "stylua" => "StyLua",
                "selene" => "Selene",
                "asphalt" => "Asphalt",
                "rojo" => "Rojo",
                "wally" => "Wally",
                "lute" => "Lute",
                other => other,
            };
            let row = disclosure(format!("tool-{key}"), open, compact)
                .accessibility_label(format!("{name} · {version} · {found} on PATH"))
                .child(columns(
                    compact,
                    name,
                    version,
                    found,
                    Some(path.is_some()),
                    cx,
                ))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.visible = false;
                    this.project_tool.visible = false;
                    this.workspace.tool = (!open).then(|| key.clone());
                    cx.notify();
                }));
            let mut group = div()
                .v_flex()
                .min_w_0()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(row);
            if open {
                let mut detail = tray(cx).child(pair(
                    "Project pin",
                    pin.map_or(version, |p| p.source.as_str()).to_owned(),
                    cx,
                ));
                if let Some(path) = path {
                    detail =
                        detail.child(overview::path_label("tool-executable", path, compact, cx));
                } else {
                    detail =
                        detail.child(pair("On PATH", format!("Could not find \"{alias}\"."), cx));
                }
                if let Some(key) = target {
                    if conflict {
                        detail = detail.child(div().text_color(cx.theme().warning).child(format!(
                            "A different pin uses \"{alias}\". PATH only checks the name. Setup preserves the existing pin."
                        )));
                    }
                    detail = detail.child(self.tool_actions(key, alias, compact, cx));
                }
                group = group.child(detail);
            }
            list = list.child(group);
        }
        list
    }

    fn tool_actions(
        &self,
        key: &'static str,
        alias: &str,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut body = div().v_flex().min_w_0().gap_2();
        if self.inline_setup() {
            return body.child(self.render_project_tool(compact, cx));
        }
        if self.inline_settings() {
            return body.child(self.render_settings(compact, cx));
        }
        let busy = self.actions_busy();
        if let Some(Err(message)) = &self.project_tool.support {
            body = body.child(message.clone());
        }
        if tool_settings::find(alias).is_some()
            && let Some(Err(message)) = &self.settings.support
        {
            body = body.child(message.clone());
        }
        let resume = self.project_tool.project == self.project && self.project_tool.tool == key;
        let mut actions = div().h_flex().gap_2().flex_wrap().child(
            Button::new("tool-setup")
                .label(if resume {
                    "Resume setup"
                } else {
                    "Review setup"
                })
                .disabled(!resume && (busy || !matches!(self.project_tool.support, Some(Ok(())))))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_tool_setup(Some(key), window, cx)
                })),
        );
        for config in tool_settings::CONFIGURABLE_TOOLS.iter().filter(|config| {
            config.key == alias || (alias == "stylua" && config.key == "stylua-vscode")
        }) {
            let resume = self.settings.project == self.project && self.settings.tool == config.key;
            let editor = matches!(config.key, "stylua-vscode" | "luau-lsp");
            actions = actions.child(
                Button::new(if editor {
                    "tool-editor-settings"
                } else {
                    "tool-settings"
                })
                .label(if resume && editor {
                    "Resume VS Code settings"
                } else if resume {
                    "Resume settings"
                } else if editor {
                    "VS Code settings"
                } else {
                    "Edit settings"
                })
                .disabled(!resume && (busy || !matches!(self.settings.support, Some(Ok(())))))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_tool_settings(config.key.into(), window, cx)
                })),
            );
        }
        if let Some(entry) = tool_catalog::find(key) {
            body = body.child(pair("Setup source", entry.kind.provider(), cx));
            actions = actions.child(
                gpui_kit::base::Link::new("tool-docs")
                    .href(entry.docs_url)
                    .text_color(cx.theme().link)
                    .child("Documentation ↗"),
            );
        }
        body.child(actions)
    }

    fn checks(&self, snapshot: &ProjectSnapshot, compact: bool, cx: &mut Context<Self>) -> Div {
        let mut list = div().v_flex().min_w_0().child(
            div()
                .h_flex()
                .gap_2()
                .py_3()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::TriangleAlert).small())
                .child("Run scripts and external tools only in projects you trust."),
        );
        let graph = self.workspace.facts.graph.as_ref();
        let runner = match graph.and_then(|g| g.test_runner()) {
            Some(TestRunner::TestEz) => "TestEZ",
            Some(TestRunner::JestRoblox)
                if graph.is_some_and(|g| g.jest_backend() == JestBackend::OpenCloud) =>
            {
                "Jest Roblox · Open Cloud"
            }
            Some(TestRunner::JestRoblox) => "Jest Roblox · Studio",
            None if matches!(
                snapshot.files.rproj.state,
                FileState::Invalid | FileState::Unreadable
            ) =>
            {
                "Unknown"
            }
            None => "Not configured",
        };
        let checks = [
            ("lint", "selene", "Selene"),
            ("format", "stylua", "StyLua"),
            ("typecheck", "luau-lsp", "luau-lsp"),
        ]
        .into_iter()
        .filter(|(cap, key, _)| {
            graph
                .and_then(|g| g.capabilities.get(*cap))
                .is_some_and(|v| v == key)
        })
        .collect::<Vec<_>>();
        for test in [false, true] {
            let (title, action, open, operation, icon) = if test {
                (
                    "Test",
                    &snapshot.actions.test,
                    self.workspace.test,
                    Operation::Test,
                    IconName::FlaskConical,
                )
            } else {
                (
                    "Check",
                    &snapshot.actions.check,
                    self.workspace.check,
                    Operation::Check,
                    IconName::CircleCheck,
                )
            };
            let result = self.operations.check_result(&snapshot.root, test);
            let running = result.is_some_and(|r| self.operations.accepts(r.id));
            let summary = if !running && !action.available {
                "Blocked".into()
            } else if let Some(run) = result {
                let status = match &run.status {
                    RunStatus::Failed(_) => "Failed",
                    RunStatus::StudioGuidance => "No tests ran",
                    status => status.label(),
                };
                if run.operation == Operation::CustomTest {
                    format!("Custom · {status}")
                } else {
                    status.to_owned()
                }
            } else if test {
                runner.into()
            } else if checks.is_empty() {
                "Project script".into()
            } else {
                overview::count(checks.len(), "check")
            };
            let mut group = div()
                .v_flex()
                .min_w_0()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .h_flex()
                        .gap_3()
                        .h(px(if compact { 58. } else { 68. }))
                        .child(
                            Button::new(if test {
                                "test-details"
                            } else {
                                "check-details"
                            })
                            .ghost()
                            .flex_1()
                            .min_w_0()
                            .h(px(48.))
                            .icon(icon)
                            .label(title)
                            .toggled(open)
                            .accessibility_label(format!("{title} · {summary}"))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(summary),
                            )
                            .child(
                                Icon::new(if open {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .small(),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if test {
                                        this.workspace.test = !open;
                                        if open {
                                            this.test_args.visible = false;
                                        }
                                    } else {
                                        this.workspace.check = !open;
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            Button::new(if test { "run-tests" } else { "run-checks" })
                                .when(!test, |b| b.primary())
                                .icon(icon)
                                .label(if running {
                                    "Running…"
                                } else if test {
                                    "Run test"
                                } else {
                                    "Run check"
                                })
                                .disabled(self.actions_busy() || !action.available)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.start(operation, cx)),
                                ),
                        ),
                );
            if open {
                let mut detail = tray(cx);
                if let Some(reason) = &action.reason {
                    detail =
                        detail.child(div().text_color(cx.theme().warning).child(reason.clone()));
                }
                if let Some(run) = result {
                    let label = if run.operation == Operation::CustomTest {
                        "With arguments"
                    } else {
                        "Result"
                    };
                    let status = match run.status {
                        RunStatus::Failed(_) => "Failed. See Activity for details.",
                        RunStatus::StudioGuidance => {
                            "Studio guidance only. The command returned a nonzero exit code. No tests ran."
                        }
                        _ => run.status.label(),
                    };
                    detail = detail.child(pair(label, status.to_owned(), cx));
                }
                if test {
                    detail = detail.child(pair("Runner", runner, cx));
                    if runner == "TestEZ" {
                        detail = detail.child("Run specs in Roblox Studio with TestEZ Companion. Run test shows guidance only. Explicit arguments select Lute-native tests.");
                    }
                    if self.inline_arguments() {
                        detail = detail.child(self.render_test_arguments(compact, cx));
                    } else if action.available {
                        detail = detail.child(self.test_arguments_entry(cx));
                    }
                } else {
                    detail = detail.child(pair("Script", ".lute/check.luau", cx));
                    for (cap, _, name) in &checks {
                        detail = detail.child(pair(name, format!("Configured · {cap}"), cx));
                    }
                    if snapshot.diagnostics.is_empty() {
                        detail = detail.child("No configuration issues found.");
                    }
                    for d in &snapshot.diagnostics {
                        detail = detail.child(pair(
                            match d.severity {
                                rproj_core::DiagnosticSeverity::Warning => "Warning",
                                rproj_core::DiagnosticSeverity::Error => "Error",
                                rproj_core::DiagnosticSeverity::Info => "Info",
                            },
                            format!(
                                "{} · {}",
                                overview::display_path(
                                    d.path.strip_prefix(&snapshot.root).unwrap_or(&d.path)
                                ),
                                d.message
                            ),
                            cx,
                        ));
                    }
                }
                group = group.child(detail);
            }
            list = list.child(group);
        }
        list
    }
}
