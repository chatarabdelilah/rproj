use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{button::*, switch::Switch};
use gpui_kit::prelude::FluentBuilder;
use std::path::Path;

#[cfg(test)]
mod tests;

pub(super) struct Settings {
    pub(super) saved: Option<(DesktopState, PathBuf)>,
    pub(super) saving: bool,
    pub(super) close_pending: bool,
    pub(super) return_focus: Option<FocusHandle>,
    back: FocusHandle,
}

impl Settings {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            saved: None,
            saving: false,
            close_pending: false,
            return_focus: None,
            back: cx.focus_handle().tab_stop(true),
        }
    }
}

fn save(path: &Path, expected: &DesktopState, state: &DesktopState) -> anyhow::Result<()> {
    // Refuse to replace an unreadable or changed profile, including during Retry.
    anyhow::ensure!(
        &DesktopState::load(path)? == expected,
        "Desktop preferences changed outside this window. Reopen Desktop to load them."
    );
    if state != expected {
        state.save(path)?;
    }
    Ok(())
}

fn unsaved(saved: &DesktopState, current: &DesktopState) -> &'static str {
    match (
        current.appearance != saved.appearance,
        current.success_notices != saved.success_notices,
    ) {
        (true, true) => "appearance and success notices",
        (true, false) => "appearance",
        (false, true) => "success notices",
        (false, false) => "recent projects",
    }
}

impl Workbench {
    pub(super) fn save_preferences(&mut self) {
        let Some((saved, path)) = &self.app_settings.saved else {
            return;
        };
        // Only one snapshot can be in flight. Its acknowledgement starts another
        // write if the user edited either preference or opened a project meanwhile.
        if self.app_settings.saving
            || (saved == &self.preferences && self.preferences_error.is_none())
        {
            return;
        }
        self.preferences_error = None;
        self.app_settings.saving = true;
        let (expected, path) = (saved.clone(), path.clone());
        let state = self.preferences.clone();
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = save(&path, &expected, &state).map_err(|error| format!("{error:#}"));
            let _ = sender.send(Event::PreferencesSaved(state, result));
        });
    }

    pub(super) fn saved_preferences(
        &mut self,
        state: DesktopState,
        result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        self.app_settings.saving = false;
        let Some((saved, _)) = &mut self.app_settings.saved else {
            return;
        };
        let changed = state != self.preferences;
        match result {
            Ok(()) => *saved = state,
            Err(error) => {
                // A revert while writing still needs to surface a damaged file.
                // Retry verifies the saved snapshot without rewriting it.
                self.preferences_error = Some(if saved == &self.preferences {
                    format!("Couldn’t verify desktop settings. {error}")
                } else {
                    format!(
                        "Couldn’t save {}. {error}",
                        unsaved(saved, &self.preferences)
                    )
                });
            }
        }
        if changed && saved != &self.preferences {
            self.save_preferences();
        }
        if !self.app_settings.saving
            && std::mem::take(&mut self.app_settings.close_pending)
            && self.preferences_error.is_none()
        {
            self.continue_close(cx);
        }
    }

    pub(super) fn app_settings_entry(&self, cx: &mut Context<Self>) -> Button {
        Button::new("app-settings")
            .label("Settings")
            .icon(IconName::Settings)
            .on_click(cx.listener(|this, _, window, cx| this.open_settings_page(window, cx)))
    }

    pub(super) fn open_settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app_settings.return_focus.is_none() {
            self.app_settings.return_focus =
                Some(window.focused(cx).unwrap_or_else(|| self.focus.clone()));
            self.app_settings.back.focus(window, cx);
            cx.notify();
        }
    }

    fn back_from_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.app_settings.return_focus.take() {
            focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn render_app_settings(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let ready = self.app_settings.saved.is_some();
        let error = self.preferences_error.as_ref();
        let notices = self.preferences.success_notices;
        let appearance = div()
            .id("appearance")
            .role(Role::Group)
            .aria_label("Appearance")
            .h_flex()
            .gap_1()
            .p_1()
            .rounded_lg()
            .bg(cx.theme().sidebar)
            .children(
                [
                    (Appearance::System, "System"),
                    (Appearance::Light, "Light"),
                    (Appearance::Dark, "Dark"),
                ]
                .into_iter()
                .map(|(choice, label)| {
                    let selected = self.preferences.appearance == choice;
                    Button::new(label)
                        .label(label)
                        .toggled(selected)
                        .disabled(!ready)
                        .when(selected, |b| b.primary().icon(IconName::CircleCheck))
                        .when(!selected, |b| b.ghost())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.preferences.appearance = choice;
                            apply_appearance(choice, window, cx);
                            this.save_preferences();
                            cx.notify();
                        }))
                }),
            );
        let switch = div()
            .h_flex()
            .gap_3()
            .child(if notices { "On" } else { "Off" })
            .child(
                Switch::new("success-notices")
                    .accessibility_label("Check and Test success notices")
                    .checked(notices)
                    .disabled(!ready)
                    .on_change(cx.listener(|this, value: &bool, _, cx| {
                        this.preferences.success_notices = *value;
                        this.save_preferences();
                        cx.notify();
                    })),
            );
        let row = |title: &'static str, detail: &'static str| {
            div()
                .h_flex()
                .gap_4()
                .min_h(px(89.))
                .border_b_1()
                .border_color(cx.theme().sidebar_border)
                .child(
                    div()
                        .v_flex()
                        .flex_1()
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(detail),
                        ),
                )
        };
        let status = match (ready, error, self.app_settings.saving) {
            (false, None, _) => "Loading settings…",
            (false, Some(_), _) => "Settings unavailable",
            (true, Some(_), _)
                if self
                    .app_settings
                    .saved
                    .as_ref()
                    .is_some_and(|(saved, _)| saved == &self.preferences) =>
            {
                "Check settings"
            }
            (true, Some(_), _) => "Unsaved changes",
            (_, _, true) => "Saving…",
            _ => "Changes save automatically",
        };
        div()
            .id("settings-page")
            .role(Role::Group)
            .aria_label("Settings")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if event.keystroke.key == "escape" {
                    this.back_from_settings(w, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .h_flex()
                    .gap_4()
                    .h(px(if compact { 67. } else { 77. }))
                    .px(px(if compact { 20. } else { 28. }))
                    .border_b_1()
                    .border_color(cx.theme().sidebar_border)
                    .child(
                        Button::new("settings-back")
                            .track_focus(&self.app_settings.back)
                            .icon(IconName::ChevronLeft)
                            .label("Back")
                            .on_click(cx.listener(|this, _, w, cx| this.back_from_settings(w, cx))),
                    )
                    .child(
                        div()
                            .text_size(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child("Settings"),
                    ),
            )
            .child(
                div()
                    .px(px(if compact { 40. } else { 56. }))
                    .py_6()
                    .child(
                        div()
                            .h_flex()
                            .h(px(45.))
                            .justify_between()
                            .border_b_1()
                            .border_color(cx.theme().sidebar_border)
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Applies to all projects"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(if error.is_some() {
                                        cx.theme().danger
                                    } else {
                                        cx.theme().muted_foreground
                                    })
                                    .child(status),
                            ),
                    )
                    .child(row("Appearance", "System follows Windows.").child(appearance))
                    .child(
                        row(
                            "Check and Test success notices",
                            "Show a five-second notice when Activity is closed.",
                        )
                        .child(switch),
                    )
                    .when_some(error, |page, error| {
                        page.child(
                            div()
                                .id("settings-save-error")
                                .role(Role::Alert)
                                .aria_label(error.clone())
                                .test_support()
                                .h_flex()
                                .py_4()
                                .gap_3()
                                .text_color(cx.theme().danger)
                                .child(Icon::new(IconName::CircleAlert))
                                .child(div().flex_1().min_w_0().text_sm().child(error.clone()))
                                .when(ready, |v| {
                                    v.child(
                                        Button::new("settings-retry")
                                            .primary()
                                            .icon(IconName::RefreshCw)
                                            .label("Retry")
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.app_settings.back.focus(window, cx);
                                                this.save_preferences();
                                                cx.notify();
                                            })),
                                    )
                                }),
                        )
                    })
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .py_5()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(Icon::new(IconName::Wrench).small())
                            .child("Project changes still need review and confirmation in Tools."),
                    ),
            )
            .into_any_element()
    }
}
