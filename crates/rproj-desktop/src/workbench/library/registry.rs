use super::*;
use gpui_kit::component::{button::*, input::Input};
use gpui_kit::prelude::FluentBuilder;
use rproj_core::catalog::registry::{self, Package};

const PAGE_SIZE: usize = 8;

#[derive(Default)]
pub(super) struct Search {
    pending: bool,
    result: Option<Result<Vec<Package>, String>>,
    page: usize,
    expanded: Option<usize>,
    scroll: ScrollHandle,
    guide_depth: Option<usize>,
    version_page: usize,
}

impl Search {
    pub(super) fn trim_history(&mut self) {
        if self.guide_depth == Some(1) {
            *self = Self::default();
        } else if let Some(depth) = &mut self.guide_depth {
            *depth -= 1;
        }
    }

    pub(super) fn visible(&self) -> bool {
        self.guide_depth.is_none() && (self.pending || self.result.is_some())
    }
}

impl Workbench {
    pub(super) fn search_registry(&mut self, cx: &mut Context<Self>) {
        // Keep one task through foreground delivery. Cancellation discards the
        // result immediately but cannot interrupt an in-flight synchronous read.
        if self.library.registry_request.is_some() {
            return;
        }
        let query = self.library.query_text.clone();
        let request = cx
            .background_executor()
            .spawn(async move { registry::search(&query).map_err(|error| error.to_string()) });
        self.await_registry(request, cx);
    }

    fn await_registry(
        &mut self,
        request: Task<Result<Vec<Package>, String>>,
        cx: &mut Context<Self>,
    ) {
        let pending = cx.spawn(async move |owner, cx| {
            let result = request.await;
            let _ = owner.update(cx, |this, cx| {
                let lib = &mut this.library;
                lib.registry_request = None;
                if lib.visible && lib.registry.pending {
                    lib.registry.result = Some(result);
                }
                lib.registry.pending = false;
                cx.notify();
            });
        });
        self.library.registry_request = Some(pending);
        self.library.registry = Search {
            pending: true,
            ..Default::default()
        };
        cx.notify();
    }

    pub(super) fn registry_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let lib = &mut self.library;
        if lib.registry.guide_depth == Some(lib.history.len()) {
            lib.registry.guide_depth = None;
            if let Some(previous) = lib.history.pop_back() {
                lib.load(previous.selected, cx);
                lib.guide_scroll.set_offset(previous.guide_offset);
                lib.scroll
                    .0
                    .borrow()
                    .base_handle
                    .set_offset(previous.list_offset);
            }
        } else if lib.registry.visible() {
            if lib.registry.expanded.take().is_none() {
                lib.registry = Search::default();
            }
        } else {
            return false;
        }
        lib.reading = false;
        lib.query.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
        true
    }

    pub(super) fn registry_input(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lib = &self.library;
        let pending = lib.registry.pending;
        let cancelling = !pending && lib.registry_request.is_some();
        div()
            .h_flex()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .child(Input::new(&lib.query).large().cleanable(true).h(px(42.))),
            )
            .child(
                Button::new("catalog-search-wally")
                    .label(if pending {
                        "Cancel search"
                    } else if cancelling {
                        "Cancelling…"
                    } else {
                        "Search Wally"
                    })
                    .disabled(cancelling || lib.query_text.trim().is_empty())
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if pending {
                            this.registry_back(w, cx);
                        } else {
                            this.search_registry(cx);
                        }
                    })),
            )
    }

    pub(super) fn registry_results(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = &self.library.registry;
        let mut pane = div().v_flex().flex_1().min_h_0().p_4().gap_3().child(
            div()
                .h_flex()
                .gap_3()
                .child(div().flex_1().min_w_0().child(self.registry_input(cx)))
                .child(
                    Button::new("catalog-bundled")
                        .label("Bundled guides")
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.library.registry = Search::default();
                            this.library.reading = false;
                            this.library.query.read(cx).focus_handle(cx).focus(w, cx);
                            cx.notify();
                        })),
                ),
        );
        let packages = match &state.result {
            None => {
                return pane
                    .child("Searching the public Wally registry...")
                    .into_any_element();
            }
            Some(Err(message)) => {
                return pane
                    .child(
                        div()
                            .id("wally-search-error")
                            .test_support()
                            .role(Role::Alert)
                            .child(message.clone()),
                    )
                    .into_any_element();
            }
            Some(Ok(rows)) if rows.is_empty() => {
                return pane
                    .child("No packages matched on Wally. Try another name.")
                    .into_any_element();
            }
            Some(Ok(rows)) => rows,
        };
        let start = state.page * PAGE_SIZE;
        let mut bar = div().h_flex().gap_2().child(div().flex_1().child(format!(
            "Wally results   {} to {} of {}",
            start + 1,
            (start + PAGE_SIZE).min(packages.len()),
            packages.len()
        )));
        for (id, label, page, disabled) in [
            (
                "wally-previous",
                "Previous",
                state.page.saturating_sub(1),
                start == 0,
            ),
            (
                "wally-next",
                "Next",
                state.page + 1,
                start + PAGE_SIZE >= packages.len(),
            ),
        ] {
            bar = bar.child(
                Button::new(id)
                    .label(label)
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let state = &mut this.library.registry;
                        state.page = page;
                        state.expanded = None;
                        state.scroll.set_offset(Point::default());
                        cx.notify();
                    })),
            );
        }
        pane = pane.child(bar);
        let mut list = div()
            .id("wally-results")
            .v_flex()
            .flex_1()
            .min_h_0()
            .track_scroll(&state.scroll)
            .overflow_y_scroll();
        for (index, package) in packages.iter().enumerate().skip(start).take(PAGE_SIZE) {
            let expanded = state.expanded == Some(index);
            let name = &package.name;
            let guide = package.guide();
            let aliases = self
                .snapshot
                .iter()
                .flat_map(|s| &s.packages)
                .filter(|p| p.package.as_ref() == Some(name))
                .map(|p| format!("{} ({})", p.alias, p.realm.section()))
                .collect::<Vec<_>>();
            let mut row = div()
                .v_flex()
                .gap_2()
                .py_3()
                .border_b_1()
                .border_color(cx.theme().sidebar_border)
                .child(
                    div()
                        .h_flex()
                        .gap_3()
                        .flex_wrap()
                        .child(
                            Button::new(SharedString::from(format!("wally-result-{name}")))
                                .label(name.clone())
                                .selected(expanded)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let state = &mut this.library.registry;
                                    state.expanded = (!expanded).then_some(index);
                                    state.version_page = 0;
                                    state.scroll.scroll_to_item(index % PAGE_SIZE);
                                    cx.notify();
                                })),
                        )
                        .when(guide.is_some(), |v| v.child("Curated guide"))
                        .when(!aliases.is_empty(), |v| {
                            v.child(format!("Declared as {}", aliases.join(", ")))
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .when(!expanded, |v| v.truncate())
                        .child(package.description.clone()),
                );
            if expanded {
                let versions = package
                    .versions
                    .iter()
                    .skip(state.version_page * PAGE_SIZE)
                    .take(PAGE_SIZE)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                row = row.child(div().id("wally-versions").test_support().text_sm().child(
                    if versions.is_empty() {
                        "No stable versions available.".to_owned()
                    } else {
                        format!("Stable versions   {}", versions.join(", "))
                    },
                ));
                if !aliases.is_empty() {
                    let name = name.clone();
                    row = row.child(
                        Button::new("wally-manage")
                            .label("Manage dependency")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.leave_catalog(Section::Dependencies, w, cx);
                                if let Some(snapshot) = &this.snapshot
                                    && let Some(index) = snapshot
                                        .packages
                                        .iter()
                                        .position(|p| p.package.as_ref() == Some(&name))
                                {
                                    this.selected_package =
                                        Some(workspace::package_key(&snapshot.packages[index]));
                                    this.package_list.reset(snapshot.packages.len());
                                    this.package_list.scroll_to(ListOffset {
                                        item_ix: index,
                                        offset_in_item: px(0.),
                                    });
                                }
                            })),
                    );
                } else if !self.can_manage_packages() {
                    row = row.child("Open an rproj Wally project to install packages.");
                } else if guide.is_some_and(|spec| rproj_core::creation::capability_owned(spec.key))
                {
                    row = row
                        .child("This package is managed by a project capability.")
                        .child(self.composition_entry(cx));
                } else {
                    row = row.child(div().h_flex().flex_wrap().gap_2().children(
                        versions.into_iter().map(|version| {
                            let name = name.clone();
                            Button::new(SharedString::from(format!("wally-install-{version}")))
                                .label(format!("Install {version}…"))
                                .disabled(self.running.is_some())
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.install_package(name.clone(), version.clone(), w, cx)
                                }))
                        }),
                    ));
                }
                let pages = package.versions.len().div_ceil(PAGE_SIZE);
                if pages > 1 {
                    let page = state.version_page;
                    let mut controls = div()
                        .h_flex()
                        .gap_2()
                        .child(format!("Versions   {} of {pages}", page + 1));
                    for (id, label, next) in [
                        ("wally-newer", "Newer", page.saturating_sub(1)),
                        ("wally-older", "Older", (page + 1).min(pages - 1)),
                    ] {
                        controls = controls.child(
                            Button::new(id)
                                .label(label)
                                .disabled(next == page)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.library.registry.version_page = next;
                                    cx.notify();
                                })),
                        );
                    }
                    row = row.child(controls);
                }
                if let Some(spec) = guide {
                    row = row.child(
                        Button::new("wally-open-guide")
                            .label("Open guide")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                let lib = &mut this.library;
                                // Keep ordinary navigation intact if a query edit
                                // discards the registry results while reading a guide.
                                lib.history.push_back(lib.bookmark(lib.rows_focus.clone()));
                                if lib.history.len() > HISTORY_LIMIT {
                                    lib.history.pop_front();
                                }
                                lib.registry.guide_depth = Some(lib.history.len());
                                lib.load(EntryId::new(Kind::Package, spec.key), cx);
                                lib.reading = true;
                                lib.guide_focus.focus(w, cx);
                                cx.notify();
                            })),
                    );
                }
            }
            list = list.child(row);
        }
        pane.child(list).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Package;
    use crate::workbench::ui_tests::fixture;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Focusable, Task, TestAppContext, px, size};

    #[test]
    fn evicting_the_registry_bookmark_keeps_the_current_guide() {
        let mut state = super::Search {
            guide_depth: Some(2),
            result: Some(Ok(Vec::new())),
            ..Default::default()
        };
        state.trim_history();
        assert_eq!(state.guide_depth, Some(1));
        state.trim_history();
        assert!(!state.visible());
    }

    #[gpui_kit::test]
    fn back_focuses_compact_results_after_resize(cx: &mut TestAppContext) {
        let (_root, handle, view) = fixture(cx);
        cx.update_window(handle, |_, w, cx| {
            view.update(cx, |this, cx| {
                this.show_catalog(None, w, cx);
                this.library.reading = true;
                this.library.registry.result = Some(Ok(Vec::new()));
            });
        })
        .unwrap();
        cx.simulate_window_resize(handle, size(px(800.), px(580.)));
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            w.click("catalog-back", cx);
            w.render_frame(cx);
            assert!(w.find("catalog-list").visible());
            assert!(
                view.read(cx)
                    .library
                    .query
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(w)
            );
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn undeclared_jest_opens_the_capability_route(cx: &mut TestAppContext) {
        let (root, handle, view) = fixture(cx);
        std::fs::write(
            root.path().join("rproj.toml"),
            "package_workflow='wally'\npackages=[]\n",
        )
        .unwrap();
        std::fs::write(root.path().join("wally.toml"),
            "[package]\nname='example/game'\nversion='0.1.0'\nrealm='shared'\nregistry='https://github.com/UpliftGames/wally-index'\n[dependencies]\n").unwrap();
        let snapshot = rproj_core::inspect(root.path()).unwrap();
        cx.update_window(handle, |_, w, cx| {
            view.update(cx, |this, cx| {
                this.snapshot = Some(snapshot);
                this.show_catalog(None, w, cx);
                this.library.registry.result = Some(Ok(vec![Package {
                    name: "roblox/jest".into(),
                    description: "Test runner".into(),
                    versions: vec!["3.20.1".parse().unwrap()],
                }]));
            });
            w.render_frame(cx);
            w.click("wally-result-roblox/jest", cx);
            w.render_frame(cx);
            assert!(w.find("edit-composition").visible());
            assert!(w.try_find("wally-install-3.20.1").is_none());
            view.update(cx, |this, cx| {
                this.begin_composition_load(this.project.clone().unwrap(), w, cx);
                assert!(this.composition.visible);
                assert!(!this.library.visible);
            });
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn registry_details_guide_and_back_preserve_selection(cx: &mut TestAppContext) {
        let (_root, handle, view) = fixture(cx);
        cx.update_window(handle, |_, w, cx| {
            view.update(cx, |this, cx| {
                this.show_catalog(None, w, cx);
                this.library.registry.result = Some(Ok(vec![Package {
                    name: "evaera/promise".into(),
                    description: "Promise".into(),
                    versions: (0..1024)
                        .rev()
                        .map(|n| format!("4.0.{n}").parse().unwrap())
                        .collect(),
                }]));
            });
            w.render_frame(cx);
            w.click("wally-result-evaera/promise", cx);
            w.render_frame(cx);
            assert!(w.find("wally-versions").visible());
            w.click("wally-older", cx);
            w.render_frame(cx);
            w.click("wally-open-guide", cx);
            w.render_frame(cx);
            assert!(w.find("catalog-panes").visible());
            w.click("catalog-back", cx);
            w.render_frame(cx);
            assert!(w.find("wally-versions").visible());
            assert_eq!(view.read(cx).library.registry.version_page, 1);
            assert_eq!(view.read(cx).library.selected.key, "scribe");
            w.click("wally-open-guide", cx);
            view.update(cx, |this, cx| {
                this.library
                    .query
                    .update(cx, |input, cx| input.replace_all("new query", w, cx));
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert!(!view.read(cx).library.registry.visible());
            w.click("catalog-back", cx);
            assert_eq!(view.read(cx).library.selected.key, "scribe");
            w.render_frame(cx);
            assert!(w.find("catalog-panes").visible());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn offline_search_keeps_local_guides_available(cx: &mut TestAppContext) {
        let (_root, handle, view) = fixture(cx);
        cx.update_window(handle, |_, w, cx| {
            view.update(cx, |this, cx| {
                this.show_catalog(None, w, cx);
                this.library
                    .query
                    .update(cx, |input, cx| input.replace_all("promise", w, cx));
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            view.update(cx, |this, cx| {
                this.await_registry(Task::ready(Err("Offline".into())), cx);
            })
        });
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert!(w.find("wally-search-error").visible());
            w.click("catalog-bundled", cx);
            w.render_frame(cx);
            assert!(w.find("catalog-row-Package-promise").visible());
            assert_eq!(view.read(cx).library.query_text, "promise");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn cancellation_blocks_same_query_until_delivery_then_allows_retry(cx: &mut TestAppContext) {
        let (_root, handle, view) = fixture(cx);
        cx.update_window(handle, |_, w, cx| {
            view.update(cx, |this, cx| {
                this.show_catalog(None, w, cx);
                this.await_registry(Task::ready(Err("late response".into())), cx);
                this.catalog_back(w, cx);
                this.search_registry(cx);
                assert!(!this.library.registry.pending);
                assert!(this.library.registry_request.is_some());
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| {
            view.update(cx, |this, cx| {
                assert!(!this.library.registry.visible());
                assert!(this.library.registry_request.is_none());
                this.await_registry(Task::ready(Ok(Vec::new())), cx);
            })
        });
        cx.run_until_parked();
        cx.update(|cx| assert!(matches!(view.read(cx).library.registry.result, Some(Ok(_)))));
    }
}
