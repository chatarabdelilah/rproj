use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::base::text::{TextView, TextViewStyle};
use gpui_kit::component::button::*;
use gpui_kit::prelude::FluentBuilder;

fn token(prefix: &str, id: &EntryId) -> SharedString {
    format!("{prefix}-{:?}-{}", id.kind, id.key).into()
}

impl Workbench {
    pub(in super::super) fn catalog_entry(&self, cx: &mut Context<Self>) -> AnyElement {
        Button::new("catalog")
            .ghost()
            .w_full()
            .label("Catalog")
            .child(div().flex_1())
            .icon(gpui_kit::assets::IconName::BookOpen)
            .selected(self.library.visible && !self.browser.visible)
            .on_click(cx.listener(|this, _, window, cx| this.show_catalog(None, window, cx)))
            .into_any_element()
    }

    pub(in super::super) fn render_catalog(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = theme::compact(window);
        // On collapse keep the pane the user is working in, including tab focus.
        if self.library.guide_focus.contains_focused(window, cx) {
            self.library.reading = true;
        } else if self.library.results_focus.contains_focused(window, cx) {
            self.library.reading = false;
        }
        let library = &self.library;
        let mut header = div()
            .h_flex()
            .flex_none()
            .h(px(if compact { 62. } else { 76. }))
            .px(px(if compact { 20. } else { 24. }))
            .gap_4()
            .border_b_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                Button::new("catalog-back")
                    .label("Back")
                    .icon(IconName::ChevronLeft)
                    .on_click(cx.listener(|this, _, w, cx| this.catalog_back(w, cx))),
            )
            .child(
                div()
                    .text_size(px(if compact { 20. } else { 24. }))
                    .font_weight(FontWeight::BOLD)
                    .child("Catalog"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .when_some(self.project.as_ref(), |v, path| {
                        v.child(overview::compact_path(
                            &overview::display_path(path),
                            if compact { 30 } else { 48 },
                        ))
                    }),
            );
        for section in [Section::Home, Section::Overview, Section::Dependencies] {
            if (section == Section::Home) == self.project.is_none() {
                header = header.child(
                    Button::new(section.title())
                        .label(section.title())
                        .icon(section.icon())
                        .on_click(
                            cx.listener(move |this, _, w, cx| this.leave_catalog(section, w, cx)),
                        ),
                );
            }
        }
        div()
            .id("catalog-browser")
            .role(Role::Group)
            .aria_label("Catalog")
            .test_support()
            .track_focus(&library.focus)
            .size_full()
            .overflow_y_scroll()
            .min_w_0()
            .min_h_0()
            .v_flex()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if event.keystroke.key == "escape" {
                    this.catalog_back(w, cx);
                    cx.stop_propagation();
                }
            }))
            .child(header.child(self.app_settings_entry(cx)))
            .when(self.package_editor.is_some(), |v| {
                v.child(self.package_editor_view(cx))
            })
            .when(
                self.package_editor.is_none() && library.registry.visible(),
                |v| v.child(self.registry_results(cx)),
            )
            .when(
                self.package_editor.is_none() && !library.registry.visible(),
                |v| {
                    v.child(
                        div()
                            .id("catalog-panes")
                            .role(Role::Group)
                            .aria_label(if !compact {
                                "Adjacent catalog panes"
                            } else if library.reading {
                                "Catalog reader"
                            } else {
                                "Catalog results"
                            })
                            .test_support()
                            .h_flex()
                            .items_stretch()
                            .flex_1()
                            .min_h(px(if compact { 248. } else { 360. }))
                            .min_w_0()
                            .when(!compact || !library.reading, |v| {
                                v.child(self.catalog_results(compact, cx))
                            })
                            .when(!compact || library.reading, |v| {
                                v.child(self.catalog_guide(compact, cx))
                            }),
                    )
                },
            )
            .into_any_element()
    }

    fn catalog_results(&self, compact: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let library = &self.library;
        let scope = div().h_flex().flex_wrap().gap(px(6.)).children(
            std::iter::once(None)
                .chain(Kind::ALL.map(Some))
                .map(|kind| {
                    let key = kind.map_or_else(|| "all".to_owned(), |k| format!("{k:?}"));
                    Button::new(SharedString::from(format!("catalog-scope-{key}")))
                        .label(kind.map_or("All", Kind::label))
                        .secondary()
                        .small()
                        .h(px(30.))
                        .px_2()
                        .when(library.scope == kind, |b| b.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.library.scope = kind;
                            this.library.filter();
                            cx.notify();
                        }))
                }),
        );
        let mut list = div()
            .id("catalog-list")
            .role(Role::Group)
            .aria_label("Catalog results. Use arrows, Home or End to select and Enter to open.")
            .test_support()
            .track_focus(&library.rows_focus)
            .v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .rounded_md()
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible({
                let ring = cx.theme().ring;
                move |s| s.border_color(ring)
            })
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, w, cx| {
                let lib = &mut this.library;
                let n = lib.indices.len();
                if n == 0 {
                    return;
                }
                let current = lib.selected_index().unwrap_or(0);
                let index = match event.keystroke.key.as_str() {
                    "up" => current.saturating_sub(1),
                    "down" => (current + 1).min(n - 1),
                    "home" => 0,
                    "end" => n - 1,
                    "enter" | "space" => {
                        let id = lib.at(current).unwrap().id.clone();
                        this.open_result(id, w, cx);
                        cx.stop_propagation();
                        return;
                    }
                    _ => return,
                };
                let id = lib.at(index).unwrap().id.clone();
                if lib.selected != id {
                    lib.load(id, cx);
                }
                lib.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
                cx.stop_propagation();
                cx.notify();
            }));
        if library.indices.is_empty() {
            list = list
                .child(
                    div()
                        .id("catalog-no-matches")
                        .role(Role::Status)
                        .aria_label("No guides match these filters")
                        .test_support()
                        .child("No guides match these filters."),
                )
                .child(
                    Button::new("catalog-clear")
                        .label("Clear filters")
                        .on_click(cx.listener(|this, _, w, cx| {
                            let lib = &mut this.library;
                            lib.scope = None;
                            lib.query_text.clear();
                            lib.query
                                .update(cx, |input, cx| input.replace_all("", w, cx));
                            lib.filter();
                            lib.query.read(cx).focus_handle(cx).focus(w, cx);
                            cx.notify();
                        })),
                );
        } else {
            list = list.child(
                uniform_list(
                    "catalog-rows",
                    library.indices.len(),
                    cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                        let library = &this.library;
                        let active = library.selected_index();
                        let focused = library.rows_focus.contains_focused(window, cx);
                        range
                            .filter_map(|index| {
                                let entry = library.at(index)?;
                                let id = entry.id.clone();
                                let selected = if focused {
                                    active.unwrap_or(0) == index
                                } else {
                                    !compact && active == Some(index)
                                };
                                let subtitle = package_source(entry).unwrap_or(&entry.kind_label);
                                Some(
                                    div()
                                        // Keep the list offset anchored across a live resize.
                                        .h(px(68.))
                                        .w_full()
                                        .pb_1()
                                        .child(
                                            Button::new(token("catalog-row", &id))
                                                .ghost()
                                                .size_full()
                                                .tab_stop(false)
                                                .accessibility_label(format!(
                                                    "{} · {subtitle}",
                                                    entry.name
                                                ))
                                                .when(selected, |b| b.bg(cx.theme().accent))
                                                .when(selected && focused, |b| {
                                                    b.border_1().border_color(cx.theme().ring)
                                                })
                                                .child(entry_icon(entry, cx))
                                                .child(
                                                    div()
                                                        .v_flex()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .gap_1()
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .text_size(px(15.))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .child(entry.name.clone()),
                                                        )
                                                        .child(
                                                            div()
                                                                .truncate()
                                                                .text_size(px(13.))
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(subtitle.to_owned()),
                                                        ),
                                                )
                                                .child(Icon::new(IconName::ChevronRight).small())
                                                .on_click(cx.listener(move |this, _, w, cx| {
                                                    this.open_result(id.clone(), w, cx)
                                                })),
                                        ),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&library.scroll)
                .flex_1()
                .min_h_0()
                .w_full(),
            );
        }
        div()
            .id("catalog-results")
            .track_focus(&library.results_focus)
            .v_flex()
            .min_h_0()
            .min_w_0()
            .bg(cx.theme().sidebar)
            .when(compact, |v| v.flex_1())
            .when(!compact, |v| {
                v.w(px(340.))
                    .flex_none()
                    .border_r_1()
                    .border_color(cx.theme().sidebar_border)
            })
            .px(px(20.))
            .pt(px(if compact { 16. } else { 24. }))
            .gap_3()
            .child(self.registry_input(cx))
            .child(scope)
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(overview::count(library.indices.len(), "guide")),
            )
            .child(list)
    }

    fn open_result(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        // A compact bookmark returns to the activated row. In split view the
        // previous reader and its scroll position are also part of the bookmark.
        if theme::compact(window) {
            if self.library.selected != id {
                self.library.load(id.clone(), cx);
            }
        } else if self.library.selected == id {
            self.library.guide_focus.focus(window, cx);
            return;
        }
        // This bookmark targets the list even when the previous focus was in
        // the adjacent reader. Back may run after the list has been hidden.
        self.library.reading = false;
        self.select_catalog(id, self.library.rows_focus.clone(), cx);
        self.library.guide_focus.focus(window, cx);
    }

    fn catalog_guide(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let library = &self.library;
        let mut detail = div()
            .id("catalog-guide")
            .role(Role::Group)
            .aria_label("Selected Catalog guide")
            .test_support()
            .track_focus(&library.guide_focus)
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .focus_visible({
                let ring = cx.theme().ring;
                move |s| s.border_color(ring)
            })
            .flex_1()
            .min_w_0()
            .min_h_0()
            .v_flex()
            .gap(px(if compact { 8. } else { 12. }))
            .px(px(if compact { 28. } else { 32. }))
            .py(px(if compact { 16. } else { 32. }))
            .overflow_y_scroll()
            .track_scroll(&library.guide_scroll)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let scroll = &this.library.guide_scroll;
                let top = scroll.offset().y;
                let page = scroll.bounds().size.height * 0.85;
                let next = match event.keystroke.key.as_str() {
                    "pageup" => top + page,
                    "pagedown" => top - page,
                    "home" => px(0.),
                    "end" => -scroll.max_offset().y,
                    _ => return,
                };
                scroll.set_offset(point(px(0.), next.clamp(-scroll.max_offset().y, px(0.))));
                cx.stop_propagation();
                cx.notify();
            }));
        let Some(guide) = &library.guide else {
            return detail.child(div().id("catalog-unavailable").role(Role::Status)
                .aria_label("Guidance is unavailable for this entry").test_support()
                .child("Guidance is unavailable for this entry. Choose another bundled catalog entry."))
                .into_any_element();
        };
        let entry = &guide.entry;
        let muted = cx.theme().muted_foreground;
        detail = detail
            .child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .flex_1()
                            .min_w(px(210.))
                            .text_size(px(if compact { 24. } else { 28. }))
                            .font_weight(FontWeight::BOLD)
                            .when(entry.id.kind == Kind::File, |v| {
                                v.child(entry_icon(entry, cx))
                            })
                            .child(
                                div().min_w_0().flex_1().child(
                                    TextView::new(&library.title).selectable(true).style(
                                        TextViewStyle::default()
                                            .with_foreground(cx.theme().foreground)
                                            .with_selection(cx.theme().selection),
                                    ),
                                ),
                            ),
                    )
                    .when_some(package_source(entry), |v, name| {
                        v.child(
                            Button::new("catalog-find-versions")
                                .label("Find versions on Wally")
                                .disabled(library.registry_request.is_some())
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.library.query_text = name.to_owned();
                                    this.library
                                        .query
                                        .update(cx, |field, cx| field.replace_all(name, w, cx));
                                    this.library.filter();
                                    this.search_registry(cx);
                                    this.library.query.read(cx).focus_handle(cx).focus(w, cx);
                                })),
                        )
                    })
                    .children(guide.links.iter().enumerate().map(|(index, link)| {
                        let id = entry.id.clone();
                        Button::new(SharedString::from(format!("catalog-doc-{index}")))
                            .label(link.label.clone())
                            .icon(IconName::ArrowUpRight)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_catalog_docs(&id, index, cx)
                            }))
                    })),
            )
            .child(
                TextView::new(&library.description).selectable(true).style(
                    TextViewStyle::default()
                        .with_foreground(muted)
                        .with_selection(cx.theme().selection),
                ),
            )
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(muted)
                    .when(entry.id.kind != Kind::File, |v| {
                        v.child(entry_icon(entry, cx))
                    })
                    .child(format!(
                        "{}   /   {}",
                        package_source(entry).unwrap_or(&entry.kind_label),
                        entry.category
                    )),
            );
        if library.selected_index().is_none() && !compact {
            detail = detail.child(
                div()
                    .id("catalog-filtered-selection")
                    .role(Role::Status)
                    .aria_label("Selected guide is outside the current filters")
                    .test_support()
                    .text_sm()
                    .text_color(muted)
                    .child("This guide is outside the current filters."),
            );
        }
        let mut code = StyleRefinement::default();
        code.text.white_space = Some(WhiteSpace::Normal);
        code.text.color = Some(rgb(0xe6e7ec).into());
        let style = TextViewStyle::default()
            .with_foreground(cx.theme().foreground)
            .with_muted_foreground(muted)
            .with_link(cx.theme().link)
            .with_selection(cx.theme().selection)
            .with_paragraph_gap(rems(0.45))
            .with_code_background(rgb(0).into())
            .with_border(cx.theme().border)
            .with_code_block(code);
        for (index, example) in library.examples.iter().enumerate() {
            let id = entry.id.clone();
            detail = detail.child(
                div()
                    .v_flex()
                    .flex_none()
                    .min_w_0()
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .px_3()
                            .py_2()
                            .text_sm()
                            .border_1()
                            .border_b_0()
                            .rounded_t_lg()
                            .border_color(cx.theme().border)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().flex_1().child(guide.examples[index].label.clone()))
                            .child(
                                Button::new(SharedString::from(format!("catalog-copy-{index}")))
                                    .label(if library.copied == Some(index) {
                                        "Copy requested"
                                    } else {
                                        "Copy"
                                    })
                                    .icon(IconName::Copy)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_catalog_example(&id, index, cx)
                                    })),
                            ),
                    )
                    .child(
                        TextView::new(example)
                            .selectable(true)
                            .style(style.clone())
                            .code_block_highlighter(|block| luau::highlights(&block.code())),
                    ),
            );
        }
        let sections = || {
            TextView::new(&library.text)
                .selectable(true)
                .style(style.clone())
        };
        if library.examples.is_empty() {
            detail = detail.child(sections());
        } else {
            detail = detail.child(self.import_aliases(entry, cx));
        }
        if !guide.related.is_empty() {
            detail = detail
                .child(
                    div()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .pt_3()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Related guides"),
                )
                .child(div().h_flex().flex_wrap().gap_2().children(
                    guide.related.iter().filter_map(|id| {
                        let entry = library.entries.iter().find(|e| &e.id == id)?;
                        let focus = library.related_focus.get(id)?.clone();
                        let target = id.clone();
                        Some(
                            Button::new(token("catalog-related", id))
                                .track_focus(&focus)
                                .secondary()
                                .accessibility_label(format!(
                                    "{} · {}",
                                    entry.name, entry.kind_label
                                ))
                                .when(id.kind == Kind::File, |b| b.child(entry_icon(entry, cx)))
                                .child(entry.name.clone())
                                .child(Icon::new(IconName::ChevronRight).small())
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.library.reading = true;
                                    this.select_catalog(target.clone(), focus.clone(), cx);
                                    this.library.guide_focus.focus(w, cx);
                                })),
                        )
                    }),
                ));
        }
        if !library.examples.is_empty() {
            detail = detail.child(sections());
        }
        detail.into_any_element()
    }

    fn import_aliases(&self, entry: &Entry, cx: &App) -> Div {
        use rproj_core::catalog::{package_usage, wally_packages};
        let mut rows = div().v_flex().gap_1().text_sm();
        let Some(usage) = package_usage::find(&entry.id.key) else {
            return rows;
        };
        for key in usage.imports {
            let Some(spec) = wally_packages::find(key) else {
                continue;
            };
            let Some((source, _)) = spec.source.split_once('@') else {
                continue;
            };
            let aliases = self
                .snapshot
                .iter()
                .flat_map(|s| &s.packages)
                .filter(|p| p.package.as_deref() == Some(source))
                .map(|p| format!("{} ({})", p.alias, p.realm.section()))
                .collect::<Vec<_>>();
            rows = rows.child(
                div()
                    .h_flex()
                    .flex_wrap()
                    .gap_3()
                    .child(file_symbol::label("wally.toml", cx))
                    .child(format!("Catalog alias  {}", spec.alias()))
                    .when(!aliases.is_empty(), |v| {
                        v.child(format!("Project aliases  {}", aliases.join(", ")))
                    }),
            );
        }
        if !usage.imports.is_empty() {
            rows = rows.child(div().text_color(cx.theme().muted_foreground).child(
                "Use your project's alias and package folder in each import. Keep the local name.",
            ));
        }
        rows
    }
}

fn entry_icon(entry: &Entry, cx: &App) -> AnyElement {
    let icon = match entry.id.kind {
        Kind::Package => IconName::Package,
        Kind::Tool => IconName::Wrench,
        Kind::Capability => IconName::Layers,
        Kind::Settings => IconName::Settings,
        Kind::Topic => IconName::BookOpen,
        Kind::File => return file_symbol::icon(&entry.name, cx).into_any_element(),
    };
    Icon::new(icon).small().into_any_element()
}
