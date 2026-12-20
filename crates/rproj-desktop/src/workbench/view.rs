use super::*;
use gpui_kit::component::{
    button::*,
    input::Input,
    menu::{DropdownMenu, PopupMenuItem},
    resizable::{resizable_panel, v_resizable},
    tooltip::Tooltip,
};
use gpui_kit::prelude::FluentBuilder;
use rproj_core::{PackageDependency, PresenceState, ResolutionState, operations::WatchState};

impl Workbench {
    fn render_sidebar(
        &self,
        window: &Window,
        section: Option<Section>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let recent = self.preferences.recent_projects.clone();
        let owner = cx.entity().downgrade();
        let has_project = self.project.is_some();
        let has_draft = self.creation.draft.is_some();
        let creation_unavailable = self.creation.context.is_none();
        let creation_reason = self.creation.error.clone();
        let creation_loading = self.creation.loading;
        let composition_name = self
            .composition
            .context
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "captured project".into());
        let has_composition = self.composition.project.is_some();
        let has_project_tool = self.project_tool.project.is_some();
        let project_tool_name = self.project_tool.name();
        let has_test_args = self.test_args.project.is_some();
        let test_name = self.test_args.name();
        let has_settings = self.settings.project.is_some();
        let settings_name = self.settings.name();
        let has_upgrade = self.upgrade.project.is_some();
        let upgrade_name = self.upgrade.name();
        let can_recheck = self.client.is_some() && !self.creation_running();
        let project_name = self.project_name().unwrap_or_else(|| "Projects".into());
        let switcher = Button::new("project-switcher")
            .w_full()
            .label(project_name)
            .icon(IconName::FolderOpen)
            .dropdown_menu(move |mut menu, _, _| {
                if recent.is_empty() {
                    menu = menu.label("No recent projects");
                }
                for path in &recent {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let display = overview::display_path(path);
                    let path = path.clone();
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::element(move |_, cx| {
                            div()
                                .id(SharedString::from(display.clone()))
                                .role(Role::Group)
                                .aria_label(format!("{name}: {display}"))
                                .v_flex()
                                .gap_1()
                                .max_w(rems(26.))
                                .child(name.clone())
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(display.clone()),
                                )
                        })
                        .on_click(move |_, _, cx| {
                            let _ =
                                owner.update(cx, |this, cx| this.open_project(path.clone(), cx));
                        }),
                    );
                }
                let browse = owner.clone();
                let open = owner.clone();
                let close = owner.clone();
                let create = owner.clone();
                let recheck = owner.clone();
                let composition = owner.clone();
                if has_project_tool {
                    let tool = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("Resume tool setup for {project_tool_name}"))
                            .on_click(move |_, window, cx| {
                                let _ =
                                    tool.update(cx, |this, cx| this.show_project_tool(window, cx));
                            }),
                    );
                }
                if has_test_args {
                    let tests = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("Resume test arguments for {test_name}"))
                            .on_click(move |_, w, cx| {
                                let _ = tests.update(cx, |this, cx| this.show_test_args(w, cx));
                            }),
                    );
                }
                if has_settings {
                    let settings = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("Resume settings for {settings_name}"))
                            .on_click(move |_, window, cx| {
                                let _ =
                                    settings.update(cx, |this, cx| this.show_settings(window, cx));
                            }),
                    );
                }
                if has_upgrade {
                    let upgrade = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(format!("Resume Upgrade review for {upgrade_name}"))
                            .on_click(move |_, window, cx| {
                                let _ =
                                    upgrade.update(cx, |this, cx| this.show_upgrade(window, cx));
                            }),
                    );
                }
                if creation_unavailable {
                    menu =
                        menu.label(creation_reason.clone().unwrap_or_else(|| {
                            "New Project: connecting to the bundled CLI…".into()
                        }));
                }
                menu.separator()
                    .item(
                        PopupMenuItem::new(if has_draft {
                            "Resume project creation"
                        } else {
                            "New project…"
                        })
                        .icon(IconName::Plus)
                        .disabled(creation_unavailable && !has_draft)
                        .on_click(move |_, window, cx| {
                            let _ = create.update(cx, |this, cx| this.show_creation(window, cx));
                        }),
                    )
                    .item(
                        PopupMenuItem::new(format!("Resume editing {composition_name}"))
                            .disabled(!has_composition)
                            .on_click(move |_, window, cx| {
                                let _ = composition
                                    .update(cx, |this, cx| this.show_composition(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Recheck creation availability")
                            .disabled(creation_loading || !can_recheck)
                            .on_click(move |_, _, cx| {
                                let _ =
                                    recheck.update(cx, |this, cx| this.load_creation_context(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Browse projects…").on_click(move |_, w, cx| {
                            let _ = browse.update(cx, |this, cx| this.show_projects(false, w, cx));
                        }),
                    )
                    .item(
                        PopupMenuItem::new("Open project…")
                            .icon(IconName::FolderOpen)
                            .on_click(move |_, _, cx| {
                                let _ = open.update(cx, |this, cx| this.choose_project(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Close project")
                            .disabled(!has_project)
                            .on_click(move |_, _, cx| {
                                let _ = close.update(cx, |this, cx| this.close_project(cx));
                            }),
                    )
            });
        let appearance = self.preferences.appearance;
        let short = window.viewport_size().height < px(680.);
        div()
            .id("workbench-sidebar")
            .min_h_0()
            .v_flex()
            .w(theme::sidebar_width(window))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .bg(cx.theme().sidebar)
            .px_3()
            .py_4()
            .gap_3()
            .when(short, |v| v.py_2().gap_2())
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(img(crate::assets::LOGO).size(rems(1.5)).flex_none())
                    .child("rproj"),
            )
            .child(switcher)
            .child(
                div()
                    .id("sidebar-navigation")
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_1()
                    .when(short, |v| v.gap_0())
                    .children(
                        [
                            Section::Home,
                            Section::Overview,
                            Section::Dependencies,
                            Section::Tools,
                            Section::Checks,
                        ]
                        .into_iter()
                        .filter(|item| has_project || *item == Section::Home)
                        .map(|item| {
                            Button::new(item.title())
                                .ghost()
                                .w_full()
                                .h(px(if short { 31. } else { 36. }))
                                .flex_none()
                                .label(item.title())
                                .icon(item.icon())
                                .child(div().flex_1())
                                .selected(section == Some(item))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.navigate(item);
                                    cx.notify();
                                }))
                        }),
                    )
                    .child(
                        div()
                            .my_2()
                            .when(short, |v| v.my_1())
                            .h(px(1.))
                            .bg(cx.theme().sidebar_border)
                            .flex_none(),
                    )
                    .child(self.setup_entry("machine-setup", cx))
                    .child(self.saved_entry(cx))
                    .child(self.template_entry(cx))
                    .child(self.catalog_entry(cx)),
            )
            .child(
                div()
                    .v_flex()
                    .gap_1()
                    .id("appearance")
                    .role(Role::Group)
                    .aria_label("Appearance")
                    .when(!short, |v| {
                        v.child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child("Appearance"),
                        )
                    })
                    .child(
                        div().h_flex().children(
                            [Appearance::System, Appearance::Light, Appearance::Dark]
                                .into_iter()
                                .map(|choice| {
                                    let label = match choice {
                                        Appearance::System => "System",
                                        Appearance::Light => "Light",
                                        Appearance::Dark => "Dark",
                                    };
                                    Button::new(label)
                                        .ghost()
                                        .small()
                                        .flex_1()
                                        .px_1()
                                        .label(label)
                                        .selected(appearance == choice)
                                        .toggled(appearance == choice)
                                        .disabled(self.preferences_path.is_none())
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.preferences.appearance = choice;
                                            apply_appearance(choice, window, cx);
                                            this.save_preferences();
                                            cx.notify();
                                        }))
                                }),
                        ),
                    ),
            )
            .children({
                #[cfg(windows)]
                let controls = vec![
                    div()
                        .id("desktop-update-controls")
                        .v_flex()
                        .gap_2()
                        .min_h_0()
                        .max_h(px(100.))
                        .overflow_y_scroll()
                        .children(self.desktop_update_controls(cx))
                        .into_any_element(),
                ];
                #[cfg(not(windows))]
                let controls = Vec::<AnyElement>::new();
                controls
            })
            .into_any_element()
    }

    fn render_dependencies(&self, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(snapshot) = &self.snapshot else {
            return self.project_placeholder(cx);
        };
        if snapshot.packages.is_empty() {
            return div()
                .p_6()
                .child(
                    "No declared Wally dependencies. Check Overview for configuration diagnostics.",
                )
                .into_any_element();
        }
        let selected = self.selected_package.as_ref().and_then(|key| {
            snapshot
                .packages
                .iter()
                .find(|package| package_key(package) == *key)
        });
        let list = uniform_list(
            "dependencies",
            snapshot.packages.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|ix| {
                        this.snapshot
                            .as_ref()
                            .and_then(|snapshot| snapshot.packages.get(ix))
                    })
                    .map(|package| {
                        let key = package_key(package);
                        let selected = this.selected_package.as_deref() == Some(&key);
                        Button::new(SharedString::from(key.clone()))
                            .ghost()
                            .w_full()
                            .h(rems(2.5))
                            .label(format!("{}  ·  {}", package.alias, package.realm.section()))
                            .selected(selected)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_package = Some(key.clone());
                                cx.notify();
                            }))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .h_full()
        .flex_1();
        let detail = selected
            .map(|package| self.package_detail(package, cx))
            .unwrap_or_else(|| {
                div()
                    .p_6()
                    .child(
                        "Select a package to inspect its requirement, resolved version, and files.",
                    )
                    .into_any_element()
            });
        div()
            .h_flex()
            .when(stacked, |view| view.flex_col())
            .items_stretch()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .id("package-list")
                    .role(Role::Group)
                    .aria_label("Dependencies")
                    .test_support()
                    .when(!stacked, |view| view.w(rems(16.)).h_full().border_r_1())
                    .when(stacked, |view| {
                        view.w_full().h(rems(7.)).flex_none().border_b_1()
                    })
                    .min_h_0()
                    .border_color(cx.theme().border)
                    .child(list),
            )
            .child(
                div()
                    .id("package-detail")
                    .role(Role::Group)
                    .aria_label("Dependency details")
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(detail),
            )
            .into_any_element()
    }

    fn package_detail(&self, package: &PackageDependency, cx: &mut Context<Self>) -> AnyElement {
        let resolved = package
            .resolved
            .as_ref()
            .map(|resolved| resolved.version.clone())
            .unwrap_or_else(|| "Not known".into());
        let presence = match package.presence.state {
            PresenceState::Present => "Alias module and package index present",
            PresenceState::Missing => "Alias module or package index missing",
            PresenceState::Unknown => "Package file state unknown",
        };
        let resolution = match package.resolution {
            ResolutionState::Resolved => "Resolved",
            ResolutionState::Unlocked => "Not locked",
            ResolutionState::Stale => "Lockfile needs attention",
            ResolutionState::Unknown => "Resolution unknown",
        };
        let catalog = self
            .catalog
            .iter()
            .find(|entry| package.package.as_deref() == Some(&entry.package));
        div().v_flex().gap_4().p_6()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(package.alias.clone()))
            .child(format!("Declared: {}", package.declaration))
            .child(format!("Resolved: {resolved} · {resolution}"))
            .child(presence)
            .when_some(catalog, |view, entry| {
                let id = self.catalog_package(package).expect("recognized canonical package");
                view.child(Button::new("view-in-catalog").label("View in Catalog")
                    .on_click(cx.listener(move |this, _, window, cx| this.show_catalog(Some(id.clone()), window, cx))))
                    .child(entry.description.clone()).child(entry.when_useful.clone())
                    .child(entry.context.clone()).child(entry.caveats.clone())
                    .child(gpui_kit::base::Link::new("package-documentation").href(entry.docs_url.clone()).text_color(cx.theme().link).child("Documentation ↗"))
                    .child(div().text_sm().child("Example uses the catalog's default alias; adapt it to your project's alias."))
                    .child(div().font_family("Consolas").text_sm().child(entry.example.clone()))
            }).when(catalog.is_none(), |view| view.child(div().text_sm().text_color(cx.theme().muted_foreground)
                .child("This package has no rproj catalog entry. Its manifest declaration remains available above.")))
            .into_any_element()
    }

    fn render_tools(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(snapshot) = &self.snapshot else {
            return self.project_placeholder(cx);
        };
        div().v_flex().gap_4().p_6().child(div().text_lg().child("Project tool pins"))
            .child("Opening a project does not install or update tools. PATH detection does not execute tools.")
            .children(snapshot.tools.iter().map(|tool| div().v_flex().gap_1()
                .child(format!("{} · {}", tool.alias, tool.source))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(tool.executable.as_ref()
                    .map(|path| format!("Found on PATH: {}", path.display())).unwrap_or_else(|| "Not found on PATH".into())))))
            .into_any_element()
    }

    fn render_checks(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(snapshot) = &self.snapshot else {
            return self.project_placeholder(cx);
        };
        let disabled = self.actions_busy();
        div().v_flex().gap_4().p_6().child(div().text_lg().child("Checks and tests"))
            .child("Run the project's configured tools and inspect their output below.")
            .child(Button::new("run-checks").label("Run checks").disabled(disabled || !snapshot.actions.check.available)
                .on_click(cx.listener(|this, _, _, cx| this.start(Operation::Check, cx))))
            .when_some(snapshot.actions.check.reason.clone(), |view, reason| view.child(reason))
            .child(Button::new("run-tests").label("Run tests").disabled(disabled || !snapshot.actions.test.available)
                .on_click(cx.listener(|this, _, _, cx| this.start(Operation::Test, cx))))
            .when_some(snapshot.actions.test.reason.clone(), |view, reason| view.child(reason))
            .when(snapshot.actions.test.available, |v| v.child(self.test_arguments_entry(cx)))
            .child("Checks execute scripts and tools configured by this project. Run them only for projects you trust.")
            .into_any_element()
    }

    fn render_activity(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.filter.read(cx).value().to_lowercase();
        let visible: Arc<Vec<_>> = Arc::new(
            self.activity
                .displayed()
                .filter(|line| query.is_empty() || line.to_lowercase().contains(&query))
                .collect(),
        );
        let empty = visible.is_empty();
        let copy_lines = Arc::clone(&visible);
        let widest = visible
            .iter()
            .enumerate()
            .max_by_key(|(_, line)| line.len())
            .map(|(ix, _)| ix);
        let list = uniform_list("activity-lines", visible.len(), move |range, _, _| {
            range
                .map(|ix| {
                    div()
                        .h(rems(1.5))
                        .whitespace_nowrap()
                        .text_sm()
                        .child(visible[ix].clone())
                })
                .collect::<Vec<_>>()
        })
        .with_width_from_item(widest)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .size_full();
        div()
            .v_flex()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .id("activity-toolbar")
                    .role(Role::Group)
                    .aria_label("Activity controls")
                    .test_support()
                    .h_flex()
                    .h(rems(3.))
                    .flex_none()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Activity"))
                    .child(
                        Input::new(&self.filter)
                            .id("output-filter")
                            .aria_label("Search output")
                            .w(rems(18.)),
                    )
                    .child(
                        Button::new("copy-output")
                            .ghost()
                            .label("Copy output")
                            .disabled(empty)
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy_lines.join("\n"),
                                ));
                            }),
                    )
                    .child(Button::new("clear-output").ghost().label("Clear").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.activity = Activity::default();
                            cx.notify();
                        }),
                    ))
                    .when(self.activity.omitted > 0, |view| {
                        view.child(format!("{} earlier lines omitted", self.activity.omitted))
                    }),
            )
            .child(
                div()
                    .id("activity-output")
                    .role(Role::Group)
                    .aria_label("Operation output")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .px_4()
                    .overflow_hidden()
                    .child(if empty {
                        let label = if self.activity.displayed().next().is_some() {
                            "No search matches."
                        } else if self.running.is_some() {
                            "Waiting for output…"
                        } else {
                            "No output yet."
                        };
                        div()
                            .id("output-empty")
                            .role(Role::Status)
                            .aria_label(label)
                            .test_support()
                            .child(label)
                            .into_any_element()
                    } else {
                        list.into_any_element()
                    }),
            )
            .into_any_element()
    }

    fn render_activity_summary(&self, cx: &mut Context<Self>) -> AnyElement {
        let summary = self.source_activity_summary(false);
        div()
            .id("activity-summary-row")
            .role(Role::Group)
            .aria_label("Activity status")
            .test_support()
            .h_flex()
            .h(px(44.))
            .flex_none()
            .gap_2()
            .px_4()
            .bg(cx.theme().sidebar)
            .border_t_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                Button::new("activity-toggle")
                    .ghost()
                    .icon(if self.operations.expanded {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronUp
                    })
                    .label("Activity")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.operations.expanded = !this.operations.expanded;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("operation-summary")
                    .role(Role::Status)
                    .aria_label(summary.clone())
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .tooltip(move |window, cx| Tooltip::new(summary.clone()).build(window, cx))
                    .child(self.source_activity_summary(true)),
            )
            .when(self.setup_applying(), |view| {
                view.child(
                    Button::new("activity-stop-setup")
                        .label("Stop setup…")
                        .disabled(self.setup_stop_requested())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.confirm_setup_stop(false, window, cx)
                        })),
                )
            })
            .when_some(
                self.running
                    .as_ref()
                    .filter(|(operation, _)| operation.cancellable()),
                |view, (operation, _)| {
                    view.child(
                        Button::new("cancel-operation")
                            .label("Cancel")
                            .disabled(
                                !operation.cancellable()
                                    || self
                                        .operations
                                        .latest
                                        .as_ref()
                                        .is_some_and(|run| run.status == RunStatus::Cancelling),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some((operation, cancellation)) = &this.running
                                    && operation.cancellable()
                                {
                                    cancellation.cancel();
                                    this.operations.cancel();
                                    cx.notify();
                                }
                            })),
                    )
                },
            )
            .into_any_element()
    }

    pub(super) fn actions_busy(&self) -> bool {
        self.running.is_some() || self.client.is_none() || self.teardown_uncertain()
    }

    fn active_watch(&self) -> bool {
        self.watch
            .as_ref()
            .is_some_and(|status| !matches!(status.state, WatchState::Stopped | WatchState::Failed))
    }

    pub(super) fn watch_button(&self, height: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let active = self.active_watch();
        let same_project = self
            .watch
            .as_ref()
            .and_then(|status| status.project.as_ref())
            == self.project.as_ref();
        let available = self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.actions.watch.available)
            && self.watch.as_ref().is_some_and(|status| status.supported);
        let switchable = self.watch.as_ref().is_some_and(|status| {
            matches!(status.state, WatchState::Watching | WatchState::Preparing)
        });
        let watching = same_project
            && self
                .watch
                .as_ref()
                .is_some_and(|s| s.state == WatchState::Watching);
        let label = if watching {
            "Watching"
        } else if active && !same_project {
            "Switch Watch…"
        } else {
            "Watch"
        };
        div().track_focus(&self.watch_focus).flex_1().min_w_0()
            .child(Button::new("watch-start").w_full().h(height).label(label)
                .icon(gpui_kit::assets::IconName::Radio)
                .tooltip("Watch prepares dependencies and maintains the sourcemap. Closing this window keeps Watch running.")
                .disabled(self.actions_busy() || !available || (active && (same_project || !switchable)))
                .when(watching, |b| b.text_color(cx.theme().success).bg(cx.theme().success.opacity(0.12)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if active { this.confirm_watch_switch(window, cx); } else { this.start(Operation::StartWatch, cx); }
                })))
            .into_any_element()
    }

    fn render_watch(&self, show_start: bool, cx: &mut Context<Self>) -> AnyElement {
        let active = self.active_watch();
        let label = |compact| {
            let Some(status) = &self.watch else {
                return "Watch unavailable".to_string();
            };
            let mut text = if compact && status.state == WatchState::Watching {
                "Watching".to_owned()
            } else {
                format!("Watch · {:?}", status.state)
            };
            if status.state != WatchState::Stopped
                && let Some(path) = &status.project
            {
                let full = overview::display_path(path);
                text.push_str(" · ");
                let owner = if compact
                    && let Some(parent) = path.parent().and_then(|p| p.file_name())
                    && let Some(name) = path.file_name()
                {
                    overview::compact_path(
                        &format!(r"{}\{}", parent.to_string_lossy(), name.to_string_lossy()),
                        24,
                    )
                } else {
                    full
                };
                text.push_str(&owner);
            }
            text
        };
        let full = label(false);
        div()
            .h_flex()
            .gap_2()
            .flex_1()
            .min_w_0()
            .px_3()
            .child(
                div()
                    .id("watch-summary")
                    .role(Role::Status)
                    .aria_label(full.clone())
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .truncate()
                    .text_color(
                        if self
                            .watch
                            .as_ref()
                            .is_some_and(|s| s.state == WatchState::Watching)
                        {
                            cx.theme().success
                        } else {
                            cx.theme().muted_foreground
                        },
                    )
                    .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
                    .child(label(true)),
            )
            .when(show_start, |row| {
                row.child(
                    div()
                        .w(px(150.))
                        .h_flex()
                        .child(self.watch_button(px(32.), cx)),
                )
            })
            .when(active, |row| {
                row.child(
                    Button::new("watch-stop")
                        .label("Stop")
                        .disabled(self.actions_busy())
                        .on_click(
                            cx.listener(|this, _, _, cx| this.start(Operation::StopWatch, cx)),
                        ),
                )
            })
            .child(
                Button::new("watch-logs")
                    .ghost()
                    .label("Watch output")
                    .disabled(
                        self.client.is_none()
                            || self.watch_log_request.pending.is_some()
                            || self.changing_watch(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.request_watch_logs(cx))),
            )
            .into_any_element()
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.upgrade_list_width != window.viewport_size().width {
            self.upgrade_list_width = window.viewport_size().width;
            let source_offset = self.source.rows.logical_scroll_top();
            self.source.rows.reset(self.source.row_count());
            self.source.rows.scroll_to(source_offset);
            let saved_offset = self.saved_list.logical_scroll_top();
            self.saved_list.reset(self.saved.row_count());
            self.saved_list.scroll_to(saved_offset);
            let settings_offset = self.settings_list.logical_scroll_top();
            self.settings_list.reset(self.settings.row_count());
            self.settings_list.scroll_to(settings_offset);
            let offset = self.upgrade_list.logical_scroll_top();
            self.upgrade_list.reset(self.upgrade.row_count());
            self.upgrade_list.scroll_to(offset);
        }
        let title = if self.browser.visible {
            "Projects".into()
        } else if self.source.visible {
            "Copy Source".into()
        } else if self.library.visible {
            "Catalog".into()
        } else if self.template.visible {
            "Project Template".into()
        } else if self.saved.visible {
            "Saved Setups".into()
        } else if self.setup.visible {
            "Machine Setup".into()
        } else if self.project_tool.visible {
            format!("Tool setup for {}", self.project_tool.name())
        } else if self.settings.visible {
            format!("Tool settings for {}", self.settings.name())
        } else if self.upgrade.visible {
            format!("Review configuration for {}", self.upgrade.name())
        } else if self.composition.visible {
            self.composition
                .context
                .as_ref()
                .map(|context| format!("Edit {}", context.name))
                .unwrap_or_else(|| "Edit packages & capabilities".into())
        } else if self.test_args.visible {
            format!("Test arguments · {}", self.test_args.name())
        } else if self.creation.visible {
            "New project".into()
        } else {
            self.snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.name.clone())
                .unwrap_or_else(|| "Project workspace".into())
        };
        let stacked = theme::stacked(window);
        let compact = theme::compact(window);
        let mut section = None;
        let content = if self.browser.visible {
            self.render_projects(window, cx)
        } else if self.source.visible {
            self.render_source(stacked, cx)
        } else if self.library.visible {
            self.render_catalog(window, cx)
        } else if self.template.visible {
            self.render_template(window, cx)
        } else if self.saved.visible {
            self.render_saved(stacked, cx)
        } else if self.setup.visible {
            self.render_setup(stacked, cx)
        } else if self.project_tool.visible {
            self.render_project_tool(stacked, cx)
        } else if self.settings.visible {
            self.render_settings(stacked, cx)
        } else if self.upgrade.visible {
            self.render_upgrade(stacked, cx)
        } else if self.composition.visible {
            self.render_composition(stacked, cx)
        } else if self.creation.visible {
            self.render_creation(cx)
        } else if self.test_args.visible {
            self.render_test_arguments(stacked, cx)
        } else {
            let current = if self.project.is_none() {
                Section::Home
            } else {
                self.section
            };
            section = Some(current);
            let body = match current {
                Section::Home => self.render_home(compact, cx),
                Section::Updates => self.render_updates(window, cx),
                Section::Overview => self.render_overview(compact, cx),
                Section::Dependencies => self.render_dependencies(stacked, cx),
                Section::Tools => self.render_tools(cx),
                Section::Checks => self.render_checks(cx),
            };
            let body = if matches!(
                current,
                Section::Dependencies | Section::Overview | Section::Home
            ) {
                body
            } else {
                div()
                    .id("section-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .child(body)
                    .into_any_element()
            };
            div()
                .v_flex()
                .size_full()
                .min_h_0()
                .when(current == Section::Dependencies, |v| {
                    v.child(self.composition_entry(cx))
                        .child(self.updates_entry(cx))
                })
                .when(current == Section::Tools, |v| {
                    v.child(self.project_tool_entry(cx))
                        .child(self.updates_entry(cx))
                        .child(self.settings_entry(cx))
                })
                .child(div().flex_1().min_h_0().child(body))
                .into_any_element()
        };
        let landing = matches!(section, Some(Section::Home | Section::Overview));
        let sidebar = self.render_sidebar(window, section, cx);
        let watch = self.render_watch(!landing && self.project.is_some(), cx);
        let content = if self.operations.expanded {
            v_resizable("project-activity")
                .with_state(&self.activity_panels)
                .on_resize(
                    cx.listener(|this, state: &Entity<resizable::ResizableState>, _, cx| {
                        if let Some(height) = state.read(cx).sizes().get(1) {
                            this.activity_height = *height;
                        }
                    }),
                )
                .child(
                    resizable_panel()
                        .size(px(400.))
                        .size_range(px(140.)..px(2000.))
                        .child(content),
                )
                .child(
                    resizable_panel()
                        .size(self.activity_height)
                        .size_range(px(144.)..px(1000.))
                        .child(
                            div()
                                .v_flex()
                                .size_full()
                                .min_h_0()
                                .child(self.render_activity_summary(cx))
                                .child(div().flex_1().min_h_0().child(self.render_activity(cx))),
                        ),
                )
                .into_any_element()
        } else {
            content
        };
        div()
            .track_focus(&self.focus)
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .when(!landing, |v| {
                                v.child(
                                    div()
                                        .v_flex()
                                        .gap_2()
                                        .px_6()
                                        .py_4()
                                        .child(
                                            div()
                                                .h_flex()
                                                .gap_4()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .flex_1()
                                                        .child(title),
                                                )
                                                .child(
                                                    Button::new("refresh")
                                                        .ghost()
                                                        .label("Refresh")
                                                        .disabled(
                                                            self.browser.visible
                                                                || self.source.visible
                                                                || self.library.visible
                                                                || self.template.visible
                                                                || self.saved.visible
                                                                || self.setup.visible
                                                                || self.inspecting
                                                                || self.project.is_none()
                                                                || self.composition.visible
                                                                || self.upgrade.visible
                                                                || self.settings.visible
                                                                || self.test_args.visible
                                                                || self.project_tool.visible,
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.inspect();
                                                            this.poll_status();
                                                            cx.notify();
                                                        })),
                                                ),
                                        )
                                        .when_some(
                                            self.project.as_ref().filter(|_| section.is_some()),
                                            |view, path| {
                                                view.child(overview::path_label(
                                                    "project-path",
                                                    path,
                                                    compact,
                                                    cx,
                                                ))
                                            },
                                        ),
                                )
                            })
                            .children(
                                [
                                    ("preferences-error", self.preferences_error.as_ref()),
                                    ("client-error", self.client_error.as_ref()),
                                    (
                                        "catalog-error",
                                        self.catalog_error
                                            .as_ref()
                                            .filter(|_| !self.browser.visible),
                                    ),
                                    ("picker-error", self.picker_error.as_ref()),
                                ]
                                .into_iter()
                                .filter_map(|(id, error)| {
                                    error.map(|message| {
                                        div()
                                            .id(id)
                                            .role(Role::Alert)
                                            .aria_label(message.clone())
                                            .test_support()
                                            .px_6()
                                            .max_h(px(64.))
                                            .overflow_y_scroll()
                                            .text_sm()
                                            .text_color(cx.theme().danger)
                                            .child(message.clone())
                                    })
                                }),
                            )
                            .child(div().flex_1().min_h_0().child(content)),
                    ),
            )
            .when(
                !self.operations.expanded && compact && self.active_watch(),
                |v| v.child(self.render_activity_summary(cx)),
            )
            .child(
                div()
                    .h_flex()
                    .h(px(44.))
                    .flex_none()
                    .bg(cx.theme().sidebar)
                    .border_t_1()
                    .border_color(cx.theme().sidebar_border)
                    .when(
                        !(self.operations.expanded || compact && self.active_watch()),
                        |row| {
                            row.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(self.render_activity_summary(cx)),
                            )
                        },
                    )
                    .child(watch),
            )
    }
}

fn package_key(package: &PackageDependency) -> String {
    format!("{}:{}", package.realm.section(), package.alias)
}
