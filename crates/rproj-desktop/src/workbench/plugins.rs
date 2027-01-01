use super::*;
use gpui_kit::component::button::*;
use gpui_kit::prelude::FluentBuilder;
use rproj_core::plugins::{Entry, Inventory};

pub(super) struct Session {
    inventory: Option<Inventory>,
    selected: usize,
    reading: bool,
    request: u64,
    pending: Option<bool>,
    active_check: Option<u64>,
    error: Option<String>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    details_scroll: ScrollHandle,
}

impl Session {
    pub(super) fn new(cx: &mut Context<Workbench>) -> Self {
        Self {
            inventory: None,
            selected: 0,
            reading: false,
            request: 0,
            pending: None,
            active_check: None,
            error: None,
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            details_scroll: ScrollHandle::default(),
        }
    }

    fn entries(&self) -> &[Entry] {
        self.inventory
            .as_ref()
            .map_or(&[], |report| &report.entries)
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.details_scroll.set_offset(Point::default());
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
    }

    fn begin(&mut self, check: bool) -> Option<u64> {
        // Reopening the page must supersede an earlier online result. Coalesce
        // repeated local requests and never start a second check from a busy page.
        if self.pending == Some(false) || (check && self.active_check.is_some()) {
            return None;
        }
        self.request = self.request.wrapping_add(1);
        self.pending = Some(check);
        if check {
            self.active_check = Some(self.request);
        }
        self.error = None;
        Some(self.request)
    }

    pub(super) fn accept(&mut self, request: u64, result: Result<Inventory, String>) {
        // A superseded worker still holds the single online slot until it exits.
        if self.active_check == Some(request) {
            self.active_check = None;
        }
        if self.request != request {
            return;
        }
        self.pending = None;
        match result {
            Ok(report) => {
                let selected = self.entries().get(self.selected).and_then(|old| {
                    // A checksum can associate a previously unidentified file
                    // with a catalog row or expose a duplicate.
                    old.file
                        .as_ref()
                        .and_then(|file| {
                            report
                                .entries
                                .iter()
                                .position(|row| row.file.as_ref() == Some(file))
                        })
                        .or_else(|| report.entries.iter().position(|row| row.id == old.id))
                });
                self.reading &= selected.is_some();
                self.inventory = Some(report);
                self.select(selected.unwrap_or(0));
                self.error = None;
            }
            Err(error) => {
                self.inventory = None;
                self.reading = false;
                self.error = Some(error);
            }
        }
    }
}

impl Workbench {
    pub(super) fn show_plugins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Section::Plugins);
        self.plugins.reading = false;
        self.plugins.focus.focus(window, cx);
        self.load_plugins(false, cx);
    }

    pub(super) fn load_plugins(&mut self, check: bool, cx: &mut Context<Self>) {
        let session = &mut self.plugins;
        let Some(client) = self.client.clone() else {
            session.inventory = None;
            cx.notify();
            return;
        };
        let Some(request) = session.begin(check) else {
            cx.notify();
            return;
        };
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = client.plugins(check).map_err(|error| format!("{error:#}"));
            let _ = sender.send(Event::Plugins(request, result));
        });
        cx.notify();
    }

    fn plugin_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.plugins;
        let Some(last) = state.entries().len().checked_sub(1) else {
            return;
        };
        match event.keystroke.key.as_str() {
            "escape" if state.reading => {
                state.reading = false;
                state.select(state.selected);
                state.focus.focus(window, cx);
            }
            _ if !state.focus.is_focused(window) => return,
            "up" | "down" | "pageup" | "pagedown" | "home" | "end" if state.reading => {
                let scroll = &state.details_scroll;
                let top = scroll.offset().y;
                let page = scroll.bounds().size.height * 0.85;
                let next = match event.keystroke.key.as_str() {
                    "up" => top + px(36.),
                    "down" => top - px(36.),
                    "pageup" => top + page,
                    "pagedown" => top - page,
                    "home" => px(0.),
                    _ => -scroll.max_offset().y,
                };
                scroll.set_offset(point(px(0.), next.clamp(-scroll.max_offset().y, px(0.))));
            }
            "up" => state.select(state.selected.saturating_sub(1)),
            "down" => state.select((state.selected + 1).min(last)),
            "home" => state.select(0),
            "end" => state.select(last),
            "enter" | "space" => state.reading = true,
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn plugin_rows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = &self.plugins;
        div()
            .v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "Inventory · {} entries · ↑ ↓ to select · Enter for details",
                        state.entries().len()
                    )),
            )
            .child(
                uniform_list(
                    "plugin-rows",
                    state.entries().len(),
                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .filter_map(|index| {
                                let row = this.plugins.entries().get(index)?;
                                let label = format!("{} · {}", row.name, row.evidence.label());
                                Some(
                                    div().h(px(48.)).w_full().pb_1().child(
                                        Button::new(("plugin-row", index))
                                            .ghost()
                                            .size_full()
                                            .tab_stop(false)
                                            .selected(this.plugins.selected == index)
                                            .accessibility_label(label)
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .child(row.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(row.evidence.label()),
                                            )
                                            .on_click(cx.listener(move |this, _, w, cx| {
                                                this.plugins.select(index);
                                                this.plugins.reading = true;
                                                this.plugins.focus.focus(w, cx);
                                                cx.notify();
                                            })),
                                    ),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&state.scroll)
                .flex_1()
                .min_h_0()
                .w_full(),
            )
    }

    fn plugin_details(
        &self,
        row: &Entry,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let latest = match &self.plugins.inventory {
            Some(report) if !report.checked => "Not checked",
            _ => row.latest.as_deref().unwrap_or("Unknown"),
        };
        let details = [
            ("ID", row.id.as_str()),
            ("File", row.file.as_deref().unwrap_or("No local match")),
            ("Version", row.version.as_deref().unwrap_or("Unknown")),
            ("Latest release", latest),
            ("Evidence", row.evidence.label()),
            ("Management", row.management()),
        ];
        div()
            .id("plugin-details")
            .v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.plugins.details_scroll)
            .gap_3()
            .when(stacked, |v| {
                v.child(
                    Button::new("plugin-back")
                        .label("Back to inventory")
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.plugins.reading = false;
                            this.plugins.select(this.plugins.selected);
                            this.plugins.focus.focus(w, cx);
                            cx.notify();
                        })),
                )
            })
            .when(self.plugins.reading, |v| {
                v.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child("PgUp / PgDn to scroll · Esc to return to the list"),
                )
            })
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.name.clone()),
            )
            .child(div().text_sm().child(row.description.clone()))
            .children(details.into_iter().map(|(label, value)| {
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_2()
                    .text_sm()
                    .child(div().text_color(muted).child(label))
                    .child(value.to_owned())
            }))
            .child(div().text_sm().child(row.evidence.explanation()))
            .when_some(row.note.clone(), |v, note| {
                v.child(div().text_sm().child(note))
            })
    }

    pub(super) fn render_plugins(&self, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.plugins;
        let busy = state.pending.is_some() || self.client.is_none();
        let mut page = div()
            .id("plugins-page")
            .role(Role::Group)
            .aria_label(
                "Studio plugins. Use arrows to select, Enter for details, Page Up or Page Down to scroll and Escape to return.",
            )
            .test_support()
            .track_focus(&state.focus)
            .on_key_down(cx.listener(Self::plugin_key))
            .v_flex()
            .size_full()
            .min_h_0()
            .gap_3()
            .p_4()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible({
                let ring = cx.theme().ring;
                move |style| style.border_color(ring)
            })
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_2()
                    .flex_none()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1()
                            .child("Plugins"),
                    )
                    .child(
                        Button::new("plugin-refresh")
                            .ghost()
                            .label("Refresh local")
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.plugins.focus.focus(w, cx);
                                this.load_plugins(false, cx);
                            })),
                    )
                    .child(
                        Button::new("plugin-check")
                            .label("Check for updates")
                            .disabled(busy || state.active_check.is_some())
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.plugins.focus.focus(w, cx);
                                this.load_plugins(true, cx);
                            })),
                    ),
            );
        if let Some(message) = state.error.as_ref().or(self.client_error.as_ref()) {
            return page
                .child(div().text_color(cx.theme().danger).child(message.clone()))
                .into_any_element();
        }
        if let Some(check) = state.pending {
            page = page.child(if check {
                "Checking public releases…"
            } else {
                "Scanning local files…"
            });
        } else if state.active_check.is_some() {
            page = page.child("Finishing the previous release check…");
        }
        if state.pending != Some(false)
            && let Some(report) = &state.inventory
        {
            let mut body = div().h_flex().items_stretch().gap_4().flex_1().min_h_0();
            if !stacked || !state.reading {
                body = body.child(self.plugin_rows(cx));
            }
            if (!stacked || state.reading)
                && let Some(row) = report.entries.get(state.selected)
            {
                body = body.child(self.plugin_details(row, stacked, cx));
            }
            page = page
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Roblox Studio · {}", report.summary())),
                )
                .child(body);
        }
        page.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Section;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext, px, size};
    use rproj_core::plugins::{Folder, LocalFile, inventory};

    #[gpui_kit::test]
    fn reopening_discards_the_earlier_release_check(cx: &mut TestAppContext) {
        let (_temp, _handle, view) = super::super::ui_tests::fixture(cx);
        cx.update(|cx| {
            view.update(cx, |this, _| {
                let session = &mut this.plugins;
                let old = session.begin(true).unwrap();
                let current = session.begin(false).unwrap();
                let report = inventory(Folder::Missing, vec![], false, |_| panic!("network"));
                session.accept(current, Ok(report));
                assert!(session.begin(true).is_none());
                session.accept(old, Err("Stale response".into()));
                assert_eq!(session.inventory.as_ref().unwrap().folder, Folder::Missing);
                assert!(session.error.is_none());
                assert!(session.begin(true).is_some());
            })
        });
    }

    #[gpui_kit::test]
    fn plugins_without_a_project_keep_keyboard_selection_across_resize(cx: &mut TestAppContext) {
        let (_temp, handle, view) = super::super::ui_tests::fixture(cx);
        cx.update(|cx| {
            view.update(cx, |this, cx| {
                this.close_project(cx);
                this.operations.expanded = false;
                this.client = None;
                this.client_error = None;
            })
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("plugins", cx);
            view.update(cx, |this, cx| {
                assert!(this.section == Section::Plugins);
                let mut report = inventory(
                    Folder::Scanned,
                    vec![LocalFile {
                        name: "試験.lua".into(),
                        unreadable: false,
                        sha256: None,
                    }],
                    false,
                    |_| panic!("network"),
                );
                report.entries.last_mut().unwrap().description = "More evidence. ".repeat(120);
                this.plugins.accept(this.plugins.request, Ok(report));
                cx.notify();
            });
            window.render_frame(cx);
            window.press("end", cx);
            window.press("enter", cx);
            window.render_frame(cx);
            assert!(window.find("plugins-page").visible());
        })
        .unwrap();
        cx.simulate_window_resize(handle, size(px(800.), px(580.)));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.find("plugin-back").visible());
            window.press("pagedown", cx);
            window.render_frame(cx);
            assert!(view.read(cx).plugins.details_scroll.offset().y < px(0.));
            window.press("home", cx);
            window.render_frame(cx);
            assert_eq!(view.read(cx).plugins.details_scroll.offset().y, px(0.));
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(window.try_find("plugin-back").is_none());
            let state = &view.read(cx).plugins;
            assert_eq!(state.entries()[state.selected].id, "file:試験.lua");
            window.press("up", cx);
            window.press("enter", cx);
            window.render_frame(cx);
            window.click("plugin-back", cx);
            window.render_frame(cx);
            let state = &view.read(cx).plugins;
            assert_eq!(state.entries()[state.selected].id, "resurface");
            assert!(state.focus.is_focused(window));
            assert!(!view.read(cx).operations.expanded);
        })
        .unwrap();
    }
}
