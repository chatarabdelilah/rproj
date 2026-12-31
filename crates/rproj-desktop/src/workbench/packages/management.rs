use super::*;
use rproj_core::catalog::registry;
use rproj_core::updates::Local;

pub(in super::super) struct Management {
    project: PathBuf,
    local: Local,
    intent: Intent,
    version: Option<String>,
    releases: Option<Result<Vec<String>, String>>,
    page: usize,
}

impl Management {
    fn selection(&self) -> Option<Selection> {
        Some(Selection {
            intent: self.intent,
            project: self.project.clone(),
            local: self.local.clone(),
            version: self.version.clone()?,
        })
    }
}

impl Workbench {
    pub(super) fn management_matches(&self, selection: &Selection) -> bool {
        let id = updates::key(&selection.local);
        self.section == Section::Dependencies
            && !self.library.visible
            && self.can_manage_packages()
            && self.project.as_ref() == Some(&selection.project)
            && self.selected_package.as_ref() == Some(&id)
            && self
                .updates
                .projects
                .get(&selection.project)
                .and_then(|p| p.dependency(&id))
                == Some(&selection.local)
            && self
                .package_action
                .as_ref()
                .and_then(Management::selection)
                .as_ref()
                == Some(selection)
    }

    fn begin_management(&mut self, local: Local, intent: Intent, cx: &mut Context<Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let Local::Package {
            package: Some(name),
            locked: Some(locked),
            ..
        } = &local
        else {
            return;
        };
        if self.running.is_some() || !self.can_manage_packages() || local.source().is_err() {
            return;
        }
        self.updates.apply.plan = None;
        let mut action = Management {
            project,
            local: local.clone(),
            intent,
            version: Some(locked.clone()),
            releases: None,
            page: 0,
        };
        if intent == Intent::Pin {
            // Cancel discards the picker immediately. As with Catalog, keep
            // the one bounded HTTP read until it returns, even on navigation.
            if self.package_release_request.is_some() {
                return;
            }
            action.version = None;
            let name = name.clone();
            let request = cx.background_executor().spawn(async move {
                registry::stable_releases(&name)
                    .map(|versions| {
                        versions
                            .into_iter()
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                    })
                    .map_err(|error| error.to_string())
            });
            self.package_release_request = Some(cx.spawn(async move |owner, cx| {
                let releases = request.await;
                let _ = owner.update(cx, |this, cx| {
                    this.package_release_request = None;
                    if let Some(action) = &mut this.package_action
                        && action.intent == Intent::Pin
                        && action.local == local
                        && Some(&action.project) == this.project.as_ref()
                    {
                        action.releases = Some(releases);
                    }
                    cx.notify();
                });
            }));
        }
        self.package_action = Some(action);
        cx.notify();
    }

    pub(in super::super) fn manage_dependency(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut panel = div().v_flex().gap_2();
        let Some(project) = self.project.as_ref().filter(|_| self.can_manage_packages()) else {
            return panel.into_any_element();
        };
        let Some(local) = self
            .updates
            .projects
            .get(project)
            .and_then(|p| p.dependency(id))
        else {
            return panel.into_any_element();
        };
        if let Err(message) = local.source() {
            return panel.child(message).into_any_element();
        }
        let Local::Package {
            locked: Some(version),
            resolution: rproj_core::ResolutionState::Resolved,
            ..
        } = local
        else {
            return panel
                .child("A matching wally.lock is required to manage this dependency.")
                .into_any_element();
        };
        let busy = self.running.is_some();
        let Some(action) = self
            .package_action
            .as_ref()
            .filter(|a| &a.project == project && &a.local == local)
        else {
            let item = id.to_owned();
            let mut buttons =
                div().h_flex().flex_wrap().gap_2().child(
                    Button::new("package-update")
                        .label("Update…")
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.package_updates(item.clone(), w, cx)
                        })),
                );
            for (id, label, intent) in [
                ("package-pin", "Change version…", Intent::Pin),
                ("package-restore", "Restore files…", Intent::Restore),
                ("package-remove", "Remove…", Intent::Remove),
            ] {
                let local = local.clone();
                let disabled =
                    busy || (intent == Intent::Pin && self.package_release_request.is_some());
                buttons = buttons.child(Button::new(id).label(label).disabled(disabled).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.begin_management(local.clone(), intent, cx)
                    }),
                ));
            }
            return panel.child(buttons).into_any_element();
        };
        panel = panel.child(
            Button::new("package-cancel")
                .label("Cancel")
                .disabled(busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.package_action = None;
                    this.updates.apply.plan = None;
                    cx.notify();
                })),
        );
        if action.intent == Intent::Pin {
            const PAGE: usize = 6;
            let releases = match &action.releases {
                None => {
                    return panel
                        .child("Checking stable releases on Wally…")
                        .into_any_element();
                }
                Some(Err(message)) => return panel.child(message.clone()).into_any_element(),
                Some(Ok(list)) => list,
            };
            let mut versions = div().h_flex().flex_wrap().gap_2();
            for choice in releases.iter().skip(action.page * PAGE).take(PAGE) {
                let target = choice.clone();
                versions = versions.child(
                    Button::new(SharedString::from(format!("package-version-{choice}")))
                        .label(choice.clone())
                        .selected(action.version.as_ref() == Some(choice))
                        .disabled(busy)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(action) = &mut this.package_action {
                                action.version = Some(target.clone());
                                this.updates.apply.plan = None;
                                cx.notify();
                            }
                        })),
                );
            }
            if releases.len() > PAGE {
                for (id, label, page) in [
                    ("pin-newer", "Newer", action.page.saturating_sub(1)),
                    (
                        "pin-older",
                        "Older",
                        (action.page + 1).min((releases.len() - 1) / PAGE),
                    ),
                ] {
                    versions = versions.child(
                        Button::new(id)
                            .label(label)
                            .disabled(busy || action.page == page)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(action) = &mut this.package_action {
                                    action.page = page;
                                    cx.notify();
                                }
                            })),
                    );
                }
            }
            panel = panel
                .child("Choose an exact stable release")
                .child(versions);
        }
        if let Some(s) = action.selection() {
            let declaration = match s.declaration() {
                Ok(value) => value,
                Err(error) => return panel.child(error.to_string()).into_any_element(),
            };
            let description = match s.intent {
                Intent::Remove => format!(
                    "Remove {} from wally.toml. Review source that imports this alias.",
                    local.alias()
                ),
                Intent::Restore => String::from(
                    "Restore missing generated files across this project using the current lock.",
                ),
                _ if s.downgrade() => format!(
                    "Downgrade from {version} to {declaration}. Check callers for incompatible changes."
                ),
                _ => format!("Pin {declaration}"),
            };
            panel = panel.child(description);
            panel = match &self.updates.apply.support {
                Some(Ok(())) if !busy => panel.child(self.review_controls(s, cx)),
                Some(Ok(())) => panel.child("Operation in progress. See Activity for details."),
                Some(Err(message)) => panel.child(message.clone()),
                None => panel.child("Connect the matching worker to prepare a review."),
            };
        }
        panel.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Intent, Section, Workbench};
    use crate::workbench::ui_tests::fixture;
    use gpui_kit::{AppContext, TestAppContext, test::TestWindowExt};

    #[gpui_kit::test]
    fn missing_files_can_be_reviewed_only_for_the_selected_project_and_alias(
        cx: &mut TestAppContext,
    ) {
        let (root, handle, view) = fixture(cx);
        std::fs::write(
            root.path().join("rproj.toml"),
            "package_workflow='wally'\npackages=[]\n",
        )
        .unwrap();
        std::fs::write(root.path().join("wally.toml"), "[package]\nname='example/game'\nversion='0.1.0'\nrealm='shared'\nregistry='https://github.com/UpliftGames/wally-index'\n[dependencies]\nSignal='sleitnick/signal@=1.5.0'\n").unwrap();
        std::fs::write(root.path().join("wally.lock"), "registry='test'\n[[package]]\nname='example/game'\nversion='0.1.0'\ndependencies=[['Signal','sleitnick/signal@1.5.0']]\n[[package]]\nname='sleitnick/signal'\nversion='1.5.0'\ndependencies=[]\n").unwrap();
        let snapshot = rproj_core::inspect(root.path()).unwrap();
        let entries = rproj_core::updates::inventory(root.path()).unwrap().entries;
        cx.update_window(handle, |_, w, cx| {
            view.update(cx, |this, _| {
                this.navigate(Section::Dependencies);
                this.updates
                    .projects
                    .entry(snapshot.root.clone())
                    .or_default()
                    .inventory(entries);
                this.snapshot = Some(snapshot);
                this.updates.apply.support = Some(Ok(()));
                this.selected_package = Some("dependencies:Signal".into());
                this.focus_after_package_change = true;
            });
            w.render_frame(cx);
            assert!(view.read(cx).package_focus.is_focused(w));
            w.click("package-restore", cx);
            w.render_frame(cx);
            let selection =
                |this: &Workbench| this.package_action.as_ref().unwrap().selection().unwrap();
            let restore = selection(view.read(cx));
            assert_eq!(restore.intent, Intent::Restore);
            assert!(view.read(cx).current_package_request(&restore));
            w.click("package-cancel", cx);
            w.render_frame(cx);
            w.click("package-remove", cx);
            let remove = selection(view.read(cx));
            assert!(!view.read(cx).current_package_request(&restore));
            assert!(view.read(cx).current_package_request(&remove));
            view.update(cx, |this, _| this.enter_project(root.path().join("Other")));
            assert!(!view.read(cx).current_package_request(&remove));
        })
        .unwrap();
    }
}
