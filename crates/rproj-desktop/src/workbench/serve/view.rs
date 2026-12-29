use super::*;
use gpui_kit::component::{
    button::*,
    dialog::DialogButtonProps,
    input::{Input, Textarea, TextareaState},
    menu::PopupMenuItem,
};
use gpui_kit::prelude::FluentBuilder;
use rproj_core::build::PROJECT_FILE;
use std::num::NonZeroU16;

impl Workbench {
    pub(in super::super) fn serve_button(
        &self,
        height: Pixels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let revision = self.serve.revision;
        let previous = self.serve.owner();
        let original = previous.clone();
        let files = self.serve.files.clone();
        let default = self
            .project
            .as_ref()
            .filter(|_| {
                self.snapshot
                    .as_ref()
                    .is_some_and(|s| s.files.rojo.state != rproj_core::FileState::Missing)
            })
            .map(|root| root.join(PROJECT_FILE));
        let hint = if default.is_some() {
            "Serve the saved default.project.json on this computer."
        } else {
            "No default.project.json. Choose another saved Rojo file from the menu."
        };
        let mut active = self.serve.aliases.clone();
        if let Some(s) = self
            .serve
            .session
            .as_ref()
            .filter(|s| s.state == State::Serving)
        {
            active.push(s.project.clone());
        }
        DropdownButton::new("rojo-serve")
            .flex_1()
            .with_size(height)
            .disabled(!self.serve.can_start() || self.client.is_none() || self.teardown_uncertain())
            .button(
                Button::new("serve-default")
                    .flex_1()
                    .h(height)
                    .disabled(default.as_ref().is_none_or(|path| active.contains(path)))
                    .accessibility_label("Serve")
                    .when(!compact, |b| {
                        b.child(Icon::new(gpui_kit::assets::IconName::Server).small())
                    })
                    .child("Serve")
                    .tooltip(hint)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(path) = &default {
                            this.choose_serve(path.clone(), revision, original.clone(), window, cx);
                        }
                    })),
            )
            .menu_accessibility_label("Serve another Rojo project file")
            .dropdown_menu(move |mut menu, _, _| {
                for file in &files {
                    let owner = view.clone();
                    let previous = previous.clone();
                    let path = file.clone();
                    let name = file
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    menu = menu.item(
                        PopupMenuItem::new(name)
                            .disabled(active.contains(file))
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    this.choose_serve(
                                        path.clone(),
                                        revision,
                                        previous.clone(),
                                        window,
                                        cx,
                                    );
                                });
                            }),
                    );
                }
                let view = view.clone();
                let previous = previous.clone();
                menu.scrollable(true).max_h(px(260.)).item(
                    PopupMenuItem::new("Choose file…").on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            this.browse_serve(revision, previous.clone(), cx)
                        });
                    }),
                )
            })
    }

    fn browse_serve(&self, revision: u64, previous: Option<Identity>, cx: &mut Context<Self>) {
        let handle = self.window;
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a Rojo .project.json file".into()),
        });
        cx.spawn(async move |owner, cx| {
            let result = paths.await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = owner.update(cx, |this, cx| match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.choose_serve(path, revision, previous, window, cx);
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => this.serve_activity(
                        None,
                        "Could not open the file picker. Choose a saved project in Overview.",
                        true,
                        cx,
                    ),
                });
            });
        })
        .detach();
    }

    fn choose_serve(
        &mut self,
        project: PathBuf,
        revision: u64,
        previous: Option<Identity>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.section != Section::Overview
            || self.serve.revision != revision
            || self.serve.owner() != previous
            || !self.serve.can_start()
            || self.teardown_uncertain()
        {
            return;
        }
        if !project
            .to_str()
            .is_some_and(|s| s.ends_with(".project.json"))
        {
            self.serve_activity(
                Some(&project),
                "Choose a saved Rojo file ending in \".project.json\".",
                true,
                cx,
            );
            cx.notify();
            return;
        }
        let request = Request {
            project,
            port: None,
        };
        if let Some(active) = self
            .serve
            .session
            .as_ref()
            .filter(|s| s.state == State::Serving)
        {
            if active.project == request.project || self.serve.aliases.contains(&request.project) {
                return;
            }
            let from = active.identity();
            let view = cx.entity().downgrade();
            window.open_alert_dialog(cx, move |dialog, _, cx| {
                let owner = view.clone();
                let from = from.clone();
                let request = request.clone();
                dialog.confirm().title("Switch Serve?")
                    .child("Stop the current server and wait for its port to be released.")
                    .child(overview::path_label("serve-from", &from.project, true, cx))
                    .child("Then start Serve for this file.")
                    .child(overview::path_label("serve-to", &request.project, true, cx))
                    .button_props(DialogButtonProps::default().ok_text("Stop and switch").cancel_text("Cancel").show_cancel(true))
                    .on_ok(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            if this.serve.revision == revision && this.section == Section::Overview
                                && this.serve.owner().as_ref() == Some(&from) && this.serve.can_start()
                                && this.serve.session.as_ref().is_some_and(|s| s.state == State::Serving) {
                                this.send_serve(Control::Stop { owner: from.clone(), switch_to: Some(request.clone()) }, cx);
                            } else {
                                this.serve_activity(Some(&from.project), "Serve changed. Check the current server and choose the project again.", true, cx);
                            }
                            cx.notify();
                        });
                        true
                    })
            });
        } else {
            self.send_serve(Control::Start { request, previous }, cx);
            cx.notify();
        }
    }

    pub(in super::super) fn serve_details(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let area = div().v_flex().gap_1().text_sm().min_w_0();
        if self.serve.problem.is_some() {
            return Some(
                area.child("Cannot verify Serve. Check Activity and retry after status refreshes.")
                    .into_any_element(),
            );
        }
        if let Some(p) = &self.serve.pending {
            let pending = match &p.control {
                Control::Start { request, .. } => Some(("Starting Serve…", &request.project)),
                Control::Stop { owner, .. } => Some(("Stopping Serve…", &owner.project)),
                _ => None,
            };
            if let Some((title, project)) = pending {
                return Some(
                    area.child(title)
                        .child(overview::path_label("serve-pending", project, compact, cx))
                        .into_any_element(),
                );
            }
        }
        let s = self.serve.session.as_ref()?;
        let title = match s.state {
            State::Starting => "Starting Serve…",
            State::Serving => "Serving",
            State::Stopping => "Stopping Serve…",
            State::Unresponsive => "Serve is unresponsive",
            State::Failed if s.mode == Mode::Background => "Serve failed",
            _ => return None,
        };
        let address = s.address.map(|a| a.to_string()).unwrap_or_default();
        let owner = s.identity();
        let disabled = self.serve.busy();
        let mut area = area
            .child(
                div()
                    .h_flex()
                    .gap_3()
                    .child(
                        div()
                            .id("serve-status")
                            .role(Role::Status)
                            .aria_label(format!("{title} {address}"))
                            .test_support()
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(s.state == State::Serving, |v| {
                                v.text_color(cx.theme().success)
                            })
                            .child(title),
                    )
                    .child(address.clone()),
            )
            .child(overview::path_label("serve-file", &s.project, compact, cx));
        if s.state == State::Unresponsive {
            area = area
                .child("Cannot verify the listener. Check \"rproj serve status\" before retrying.");
        }
        let mut buttons = div().h_flex().flex_wrap().gap_1();
        if s.state == State::Serving {
            let view = cx.entity().downgrade();
            let displayed = owner.clone();
            let endpoint = address.clone();
            buttons = buttons
                .child(Button::new("serve-copy").label("Copy address").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                }))
                .child(Button::new("serve-connect").label("How to connect").on_click(move |_, window, cx| {
                    let address = endpoint.clone();
                    let view = view.clone();
                    let displayed = displayed.clone();
                    window.open_dialog(cx, move |dialog, _, cx| {
                        if !view.upgrade().is_some_and(|v| {
                            let panel = &v.read(cx).serve;
                            panel.checked && panel.session.as_ref().is_some_and(|s| s.identity() == displayed
                                && s.state == State::Serving && s.address.is_some_and(|a| a.to_string() == address))
                        }) {
                            return dialog.title("Serve changed").child("Check the current project and address before connecting.");
                        }
                        dialog.title("Connect in Roblox Studio")
                        .child("1. Open the intended place in Roblox Studio.")
                        .child("2. Open the Rojo plugin.")
                        .child(format!("3. Check the address and port match {address}, then select Connect."))
                        .child("Serving means Rojo is listening locally. Confirm the connection in the plugin, then save a source edit and check it in Studio.")
                    });
                }));
            if !s.message.is_empty() {
                area = area.child(s.message.clone());
            }
        }
        if s.mode == Mode::Background && matches!(s.state, State::Serving | State::Unresponsive) {
            let stop = owner.clone();
            buttons = buttons.child(
                Button::new("serve-stop")
                    .label("Stop")
                    .accessibility_label("Stop Serve")
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send_serve(
                            Control::Stop {
                                owner: stop.clone(),
                                switch_to: None,
                            },
                            cx,
                        );
                        cx.notify();
                    })),
            );
        }
        if s.mode == Mode::Foreground {
            area = area.child("Foreground Serve. Press Ctrl+C in the original terminal to stop.");
        } else if matches!(s.state, State::Failed | State::Serving) {
            if s.state == State::Failed {
                let retry = Recovery {
                    owner: owner.clone(),
                    switch_to: None,
                    revision: self.serve.revision,
                };
                let current = retry.clone();
                let port = s.port();
                buttons = buttons.child(
                    Button::new("serve-retry")
                        .label("Retry")
                        .disabled(disabled || self.teardown_uncertain())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.retry_serve(&retry, port, cx);
                        })),
                );
                if let Some(next) = s.suggested_port {
                    area =
                        area.child("This port is busy. Retry or choose a port for this session.");
                    buttons = buttons.child(
                        Button::new("serve-port")
                            .label("Use another port")
                            .disabled(disabled || self.teardown_uncertain())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_port(current.clone(), next, None, window, cx)
                            })),
                    );
                } else {
                    area = area.child("Check Activity for the cause, then retry.");
                }
            }
            buttons = buttons.child(
                Button::new("serve-logs")
                    .label("View logs")
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send_serve(Control::Logs(owner.clone()), cx);
                        cx.notify();
                    })),
            );
        }
        Some(area.child(buttons).into_any_element())
    }

    pub(super) fn retry_serve(
        &mut self,
        recovery: &Recovery,
        port: Option<NonZeroU16>,
        cx: &mut Context<Self>,
    ) -> bool {
        let owner = &recovery.owner;
        let control = if let Some(target) = &recovery.switch_to {
            Control::Stop {
                owner: owner.clone(),
                switch_to: Some(Request {
                    project: target.project.clone(),
                    port,
                }),
            }
        } else {
            Control::Start {
                request: Request {
                    project: owner.project.clone(),
                    port,
                },
                previous: Some(owner.clone()),
            }
        };
        let queued = recovery.current(&self.serve)
            && (recovery.switch_to.is_none() || self.section == Section::Overview)
            && self.send_serve(control, cx);
        if !queued {
            self.serve_activity(
                Some(recovery.project()),
                "Serve recovery expired. Cancel and check the current server before retrying.",
                true,
                cx,
            );
        }
        cx.notify();
        queued
    }

    pub(super) fn choose_port(
        &self,
        recovery: Recovery,
        suggested: NonZeroU16,
        busy: Option<u16>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut field = InputState::new(window, cx);
            field.set_value(suggested.to_string(), window, cx);
            field
        });
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let recovery = recovery.clone();
            let input = input.clone();
            let view = view.clone();
            if !view.upgrade().is_some_and(|v| recovery.current(&v.read(cx).serve)) {
                return dialog.title("Serve recovery expired")
                    .child("Close this dialog and check the current server before retrying.");
            }
            let valid = input.read(cx).value().trim().parse::<NonZeroU16>().is_ok();
            let action = if busy.is_some() { "Stop and switch" } else { "Serve" };
            dialog.confirm().title("Use another port")
                .child(overview::path_label("serve-port-file", recovery.project(), true, cx))
                .when_some(busy, |dialog, port| {
                    let retry = recovery.clone();
                    let owner = view.clone();
                    dialog.child(format!("Port {port} is busy. The current server was left running. Retry the switch on that port or choose another."))
                        .child(Button::new("retry-switch").label("Retry").on_click(move |_, window, cx| {
                            let Some(original) = NonZeroU16::new(port) else { return };
                            if owner.update(cx, |this, cx| this.retry_serve(&retry, Some(original), cx)).unwrap_or(false) {
                                window.close_dialog(cx);
                            }
                        }))
                })
                .child(format!("Use the suggested port {suggested} or enter a port from 1 through 65535. This applies only to this session."))
                .child(Input::new(&input).id("serve-port-input").aria_label("Port for this session"))
                .when(!valid, |dialog| dialog.child("Enter a port from 1 through 65535."))
                .button_props(DialogButtonProps::default().ok_text(action).cancel_text("Cancel").show_cancel(true))
                .on_ok(move |_, _, cx| {
                    let Ok(port) = input.read(cx).value().trim().parse() else { return false };
                    view.update(cx, |this, cx| this.retry_serve(&recovery, Some(port), cx)).unwrap_or(false)
                })
        });
    }

    pub(super) fn show_serve_logs(&self, owner: Identity, text: String, cx: &mut Context<Self>) {
        // Activity has line and row limits. Keep the complete CLI tail in a
        // read-only viewer without evicting earlier operation summaries.
        let handle = self.window;
        let view = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                if !view
                    .upgrade()
                    .is_some_and(|v| v.read(cx).serve.owner().as_ref() == Some(&owner))
                {
                    return;
                }
                let logs = cx.new(|cx| {
                    let mut field = TextareaState::new(window, cx).rows(12);
                    field.set_value(text, window, cx);
                    field
                });
                window.open_dialog(cx, move |dialog, _, _| {
                    dialog.title("Recent Serve logs").child(
                        div().id("serve-log-output").test_support().child(
                            Textarea::new(&logs)
                                .readonly(true)
                                .aria_label("Recent background Serve output"),
                        ),
                    )
                });
            });
        });
    }
}
