use super::*;
use gpui_kit::component::{
    button::*,
    input::Input,
    menu::{DropdownMenu, PopupMenuItem},
    resizable::{resizable_panel, v_resizable},
    tooltip::Tooltip,
};
use gpui_kit::prelude::FluentBuilder;
use rproj_core::operations::WatchState;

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
        let short = window.viewport_size().height < px(680.);
        div()
            .id("workbench-sidebar")
            .when(self.app_settings.return_focus.is_some(), |v| {
                v.absolute().invisible()
            })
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
            .when(short, |v| v.py_2().gap_1())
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
                                .h(px(if short { 28. } else { 36. }))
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
                    .child(
                        Button::new("plugins")
                            .ghost()
                            .w_full()
                            .icon(Section::Plugins.icon())
                            .label(Section::Plugins.title())
                            .child(div().flex_1())
                            .selected(section == Some(Section::Plugins))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.show_plugins(window, cx)),
                            ),
                    )
                    .child(self.saved_entry(cx))
                    .child(self.template_entry(cx))
                    .child(self.catalog_entry(cx)),
            )
            .child(
                self.app_settings_entry(cx)
                    .ghost()
                    .w_full()
                    .child(div().flex_1()),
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

    fn with_activity(&mut self, content: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        // Keep the content's element path stable when Activity opens, including
        // automatic failure reports while the user is working on another screen.
        let expanded = self.operations.expanded;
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
                    .size_range(px(140.)..Pixels::MAX)
                    .child(content),
            )
            .child(
                resizable_panel()
                    .size(self.activity_height)
                    .size_range(px(144.)..px(1000.))
                    .visible(expanded)
                    .when(expanded, |panel| panel.child(self.render_activity(cx))),
            )
            .into_any_element()
    }

    fn collapse_activity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.operations.expanded = false;
        self.activity_toggle.focus(window, cx);
        cx.notify();
    }

    fn activity_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            self.collapse_activity(window, cx);
            cx.stop_propagation();
            return;
        }
        let state = self.activity_scroll.0.borrow();
        let scroll = &state.base_handle;
        let Some(size) = state.last_item_size else {
            return;
        };
        let line = size.item.height;
        let page = (scroll.bounds().size.height - line).max(line);
        let max = scroll.max_offset();
        let mut offset = scroll.offset();
        match event.keystroke.key.as_str() {
            "up" => offset.y += line,
            "down" => offset.y -= line,
            "left" => offset.x += line,
            "right" => offset.x -= line,
            "pageup" => offset.y += page,
            "pagedown" => offset.y -= page,
            "home" => offset = Point::default(),
            "end" => offset.y = -max.y,
            _ => return,
        }
        scroll.set_offset(point(
            offset.x.clamp(-max.x, px(0.)),
            offset.y.clamp(-max.y, px(0.)),
        ));
        cx.stop_propagation();
        cx.notify();
    }

    fn render_activity(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.filter.read(cx).value().to_lowercase();
        let large = self.activity_height >= px(290.);
        let visible = Arc::new(self.activity.visible_rows(&query));
        if let Some(run) = &self.operations.latest
            && matches!(run.status, RunStatus::Failed(_))
            && self.displayed_failure != Some(run.id)
            && !visible.is_empty()
            && query.is_empty()
        {
            self.activity_scroll
                .scroll_to_item(visible.len() - 1, ScrollStrategy::Bottom);
            self.displayed_failure = Some(run.id);
        }
        let empty = visible.is_empty();
        let copy_lines = Arc::clone(&visible);
        let widest = visible
            .iter()
            .enumerate()
            .max_by_key(|(_, line)| line.1.len())
            .map(|(ix, _)| ix);
        let list = uniform_list("activity-lines", visible.len(), move |range, _, _| {
            range
                .map(|ix| {
                    div()
                        .h(rems(1.5))
                        .whitespace_nowrap()
                        .text_sm()
                        .child(visible[ix].1.clone())
                })
                .collect::<Vec<_>>()
        })
        .with_width_from_item(widest)
        .track_scroll(&self.activity_scroll)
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
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Activity"))
                    .child(
                        Input::new(&self.filter)
                            .id("output-filter")
                            .aria_label("Search output")
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(
                        Button::new("copy-output")
                            .ghost()
                            .label("Copy output")
                            .disabled(empty)
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    copy_lines
                                        .iter()
                                        .map(|row| row.0.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                ));
                            }),
                    )
                    .child(Button::new("clear-output").ghost().label("Clear").on_click(
                        cx.listener(|this, _, window, cx| {
                            let origin = this.activity.origin.clone();
                            this.activity = Activity {
                                origin,
                                ..Default::default()
                            };
                            this.filter
                                .update(cx, |field, cx| field.set_value("", window, cx));
                            cx.notify();
                        }),
                    ))
                    .child(
                        Button::new("activity-size")
                            .ghost()
                            .label(if large { "Smaller" } else { "Larger" })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                let height = match (large, theme::compact(w)) {
                                    (true, true) => 200.,
                                    (true, false) => 244.,
                                    (false, true) => 336.,
                                    (false, false) => 424.,
                                };
                                this.activity_panels.update(cx, |state, cx| {
                                    state.resize_panel(1, px(height), w, cx)
                                });
                                if let Some(size) = this.activity_panels.read(cx).sizes().get(1) {
                                    this.activity_height = *size;
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("activity-close")
                            .ghost()
                            .icon(gpui_kit::assets::IconName::X)
                            .accessibility_label("Collapse Activity")
                            .tooltip("Collapse Activity")
                            .on_click(cx.listener(|this, _, w, cx| this.collapse_activity(w, cx))),
                    ),
            )
            .when(self.activity.omitted > 0, |view| {
                view.child(
                    div()
                        .px_4()
                        .text_sm()
                        .child(format!("{} earlier lines omitted", self.activity.omitted)),
                )
            })
            .child(
                div()
                    .id("activity-output")
                    .role(Role::Group)
                    .aria_label("Operation output. Use arrow keys or Page Up and Page Down to scroll. Escape collapses Activity.")
                    .test_support()
                    .track_focus(&self.activity_focus)
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    .focus_visible({
                        let ring = cx.theme().ring;
                        move |style| style.border_color(ring)
                    })
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                        this.activity_focus.focus(window, cx);
                    }))
                    .on_key_down(cx.listener(Self::activity_key))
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
                    .track_focus(&self.activity_toggle)
                    .toggled(self.operations.expanded)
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
            .children(self.reveal_button(cx))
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
                                    || self.operations.latest.as_ref().is_some_and(|run| {
                                        matches!(
                                            run.status,
                                            RunStatus::Cancelling | RunStatus::Saving
                                        )
                                    }),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some((operation, cancellation)) = &this.running
                                    && operation.cancellable()
                                    && this
                                        .operations
                                        .latest
                                        .as_ref()
                                        .is_some_and(|run| run.status == RunStatus::Running)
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

    pub(super) fn watch_button(
        &self,
        height: Pixels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
            .when(compact && active, |v| v.min_w(px(130.)))
            .child(Button::new("watch-start").w_full().h(height).label(label)
                .when(!compact, |b| b.icon(gpui_kit::assets::IconName::Radio))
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
                        .child(self.watch_button(px(32.), false, cx)),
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
        if self.focus_after_package_change && !self.inspecting {
            self.focus_after_package_change = false;
            if self.section == Section::Dependencies
                && !self.library.visible
                && let Some(snapshot) = &self.snapshot
            {
                if let Some(ix) = snapshot.packages.iter().position(|p| {
                    self.selected_package.as_ref() == Some(&workspace::package_key(p))
                }) {
                    self.package_list.reset(snapshot.packages.len());
                    self.package_list.scroll_to(ListOffset {
                        item_ix: ix,
                        offset_in_item: px(0.),
                    });
                } else {
                    self.selected_package = None;
                }
                self.package_focus.focus(window, cx);
            }
        }
        if self.upgrade_list_width != window.viewport_size().width {
            self.upgrade_list_width = window.viewport_size().width;
            self.reset_package_list(self.package_list.item_count());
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
        } else if self.project_tool.visible && !self.inline_setup() {
            self.render_project_tool(stacked, cx)
        } else if self.settings.visible && !self.inline_settings() {
            self.render_settings(stacked, cx)
        } else if self.upgrade.visible {
            self.render_upgrade(stacked, cx)
        } else if self.composition.visible {
            self.render_composition(stacked, cx)
        } else if self.creation.visible {
            self.render_creation(cx)
        } else if self.test_args.visible && !self.inline_arguments() {
            self.render_test_arguments(stacked, cx)
        } else {
            let current = if self.project.is_none() && self.section != Section::Plugins {
                Section::Home
            } else {
                self.section
            };
            section = Some(current);
            let body = match current {
                Section::Home => self.render_home(compact, cx),
                Section::Plugins => self.render_plugins(stacked, cx),
                Section::Updates => self.render_updates(window, cx),
                Section::Overview => self.render_overview(compact, cx),
                Section::Dependencies | Section::Tools | Section::Checks => {
                    self.render_workspace(compact, cx)
                }
            };
            if current == Section::Updates {
                div()
                    .id("section-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .child(body)
                    .into_any_element()
            } else {
                body
            }
        };
        let catalog = self.library.visible && !self.browser.visible && !self.source.visible;
        let landing = catalog || section.is_some_and(|s| s != Section::Updates);
        let sidebar = (!catalog).then(|| self.render_sidebar(window, section, cx));
        let watch = self.render_watch(
            !matches!(section, Some(Section::Home | Section::Overview)) && self.project.is_some(),
            cx,
        );
        let settings = self.app_settings.return_focus.is_some();
        // Keep the workspace inside the same Activity panel at its original width.
        // GPUI keys focus handles and scroll offsets by the full element path.
        let content = div()
            .relative()
            .size_full()
            .child(
                div()
                    .size_full()
                    .when(settings, |v| v.invisible())
                    .when(settings && !catalog, |v| v.pl(theme::sidebar_width(window)))
                    .child(content),
            )
            .when(settings, |v| {
                v.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(cx.theme().background)
                        .child(self.render_app_settings(compact, cx)),
                )
            });
        let content = self.with_activity(content.into_any_element(), cx);
        let workspace = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .h_flex()
                    .items_stretch()
                    .size_full()
                    .min_h_0()
                    .children(sidebar)
                    .child(
                        div()
                            .v_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .when(!landing && !settings, |v| {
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
                                    (
                                        "preferences-error",
                                        self.preferences_error.as_ref().filter(|_| !settings),
                                    ),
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
            .children(self.render_success_notice(window, cx));
        div()
            .track_focus(&self.focus)
            .size_full()
            .v_flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if event.keystroke.modifiers.control && event.keystroke.key == "," {
                    this.open_settings_page(w, cx);
                    cx.stop_propagation();
                }
            }))
            .child(workspace)
            .when(
                compact && (self.active_watch() || self.operations.latest.is_some()),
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
                        !(compact && (self.active_watch() || self.operations.latest.is_some())),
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
