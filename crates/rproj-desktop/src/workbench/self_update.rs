use super::{Context, Event, WatchStatus, Window, Workbench};
use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled, div};
use rproj_core::{
    operations::WatchState,
    self_update::{self, Prepared, Release},
};

pub(super) enum Message {
    Checked(Result<Option<Release>, String>, Option<String>, bool),
    Prepared(Result<Prepared, String>),
}

#[derive(Default)]
pub(super) struct State {
    release: Option<Release>,
    prepared: Option<Prepared>,
    status: Option<String>,
    restart_result: Option<String>,
    busy: bool,
    can_install: bool,
}

impl State {
    pub(super) fn receive(&mut self, message: Message) {
        self.busy = false;
        match message {
            Message::Checked(result, restart_result, can_install) => {
                self.can_install = can_install;
                if restart_result.is_some() {
                    self.restart_result = restart_result;
                }
                match result {
                    Ok(release) => {
                        self.release = release;
                        self.status = self
                            .release
                            .is_none()
                            .then(|| "No newer Cargo release found.".into());
                    }
                    Err(error) => {
                        self.release = None;
                        self.status = Some(error);
                    }
                }
            }
            Message::Prepared(Ok(prepared)) => {
                self.status =
                    Some("Cargo will compile both apps. This may take several minutes.".into());
                self.prepared = Some(prepared);
            }
            Message::Prepared(Err(error)) => self.status = Some(error),
        }
    }
}

fn stopped(watch: Option<&WatchStatus>) -> bool {
    watch.is_some_and(|watch| watch.state == WatchState::Stopped)
}

impl Workbench {
    pub(super) fn check_desktop_update(&mut self, startup: bool, cx: &mut Context<Self>) {
        if self.desktop_update.busy {
            return;
        }
        self.desktop_update.busy = true;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let notice = startup.then(self_update::take_result).flatten();
            let result = self_update::discover()
                .map_err(|error| format!("Could not check for rproj updates. {error:#}"));
            let _ = sender.send(Event::DesktopUpdate(Message::Checked(
                result,
                notice,
                self_update::installation_available(),
            )));
        });
        cx.notify();
    }

    fn prepare_desktop_update(&mut self, cx: &mut Context<Self>) {
        if self.desktop_update.busy {
            return;
        }
        let Some(release) = self.desktop_update.release.clone() else {
            return;
        };
        self.desktop_update.busy = true;
        self.desktop_update.status = None;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = self_update::prepare(release).map_err(|error| format!("{error:#}"));
            let _ = sender.send(Event::DesktopUpdate(Message::Prepared(result)));
        });
        cx.notify();
    }

    fn update_restart_blocker(&self) -> Option<&'static str> {
        if self.running.is_some() || self.teardown_uncertain() {
            Some("Wait for the active operation to finish and confirm teardown before updating.")
        } else if !stopped(self.watch.as_ref()) {
            Some("Stop Watch and wait for its stopped status before updating.")
        } else if self.creation.dirty
            || self.composition.dirty
            || self.template.has_unsaved_changes()
            || self.saved.dirty()
            || self.setup.has_unsaved_changes()
            || self.settings.dirty()
            || self.test_args.dirty()
        {
            Some("Save or discard your drafts before updating.")
        } else {
            None
        }
    }

    fn restart_for_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(problem) = self.update_restart_blocker() {
            self.desktop_update.status = Some(problem.into());
        } else if self.request_close(window, cx)
            && let Some(prepared) = self.desktop_update.prepared.take()
        {
            match prepared.restart(include_str!("update_window.ps1")) {
                Ok(()) => window.remove_window(),
                Err(error) => self.desktop_update.status = Some(format!("{error:#}")),
            }
        }
        cx.notify();
    }

    pub(super) fn desktop_update_controls(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = &self.desktop_update;
        let mut controls = Vec::new();
        if let Some(release) = &state.release {
            let page = "https://crates.io/crates/rproj";
            let label = if state.can_install {
                format!("Update rproj to {release}")
            } else {
                format!("View {release} on crates.io")
            };
            let button = Button::new("update-rproj")
                .icon(gpui_kit::assets::IconName::ArrowUp)
                .label(label)
                .disabled(state.busy || state.prepared.is_some());
            controls.push(
                if state.can_install {
                    button.on_click(cx.listener(|this, _, _, cx| this.prepare_desktop_update(cx)))
                } else {
                    button.on_click(move |_, _, cx| cx.open_url(page))
                }
                .into_any_element(),
            );
        }
        if state.prepared.is_some() {
            controls.push(
                Button::new("restart-to-update")
                    .primary()
                    .label("Restart to update")
                    .on_click(
                        cx.listener(|this, _, window, cx| this.restart_for_update(window, cx)),
                    )
                    .into_any_element(),
            );
        } else {
            controls.push(
                Button::new("check-rproj-updates")
                    .ghost()
                    .disabled(state.busy)
                    .label(if state.busy {
                        "Checking Cargo…"
                    } else {
                        "Check for updates"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.check_desktop_update(false, cx)))
                    .into_any_element(),
            );
        }
        for message in [&state.restart_result, &state.status].into_iter().flatten() {
            controls.push(div().text_xs().child(message.clone()).into_any_element());
        }
        controls
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::{Cancellation, Operation, ui_tests};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn restart_respects_work_watch_and_drafts(cx: &mut TestAppContext) {
        let (_project, _, view) = ui_tests::fixture(cx);
        cx.update(|cx| {
            view.update(cx, |this, _| {
                assert!(this.update_restart_blocker().unwrap().contains("Watch"));
                this.watch = Some(WatchStatus {
                    supported: true,
                    project: None,
                    state: WatchState::Watching,
                    message: String::new(),
                });
                assert!(this.update_restart_blocker().unwrap().contains("Watch"));
                this.watch.as_mut().unwrap().state = WatchState::Failed;
                assert!(this.update_restart_blocker().unwrap().contains("Watch"));
                this.watch.as_mut().unwrap().state = WatchState::Stopped;
                this.creation.dirty = true;
                assert!(this.update_restart_blocker().unwrap().contains("drafts"));
                this.creation.dirty = false;
                this.running = Some((Operation::Check, Cancellation::default()));
                assert!(this.update_restart_blocker().unwrap().contains("operation"));
                this.running = None;
                assert_eq!(this.update_restart_blocker(), None);
            })
        });
    }
}
