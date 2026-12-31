use super::*;
mod management;
use gpui_kit::{
    component::{button::*, input::Input},
    prelude::FluentBuilder,
};
pub(super) use management::Management;
use rproj_core::{
    FileState, ProjectKind, Realm,
    updates::review::{Intent, Selection},
};

pub(super) struct Editor {
    project: PathBuf,
    name: String,
    version: String,
    alias: String,
    input: Entity<InputState>,
    realm: Realm,
    _subscription: Subscription,
}

impl Editor {
    pub(super) fn selection(&self) -> anyhow::Result<Selection> {
        Selection::install(
            self.project.clone(),
            &self.name,
            &self.version,
            &self.alias,
            self.realm,
        )
    }
}

impl Workbench {
    pub(super) fn can_manage_packages(&self) -> bool {
        self.snapshot.as_ref().is_some_and(|s| {
            self.project.as_ref() == Some(&s.root)
                && s.kind == ProjectKind::Rproj
                && s.files.rproj.state == FileState::Ready
                && s.files.wally.state == FileState::Ready
        })
    }

    pub(super) fn install_package(
        &mut self,
        name: String,
        version: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_manage_packages() || self.running.is_some() {
            return;
        }
        let Some(project) = self.project.clone() else {
            return;
        };
        let spec = rproj_core::catalog::wally_packages::PACKAGES
            .iter()
            .find(|p| p.source.split_once('@').is_some_and(|(id, _)| id == name));
        let alias = spec.map_or_else(
            || {
                name.split_once('/')
                    .map_or("", |(_, suffix)| suffix)
                    .replace('-', "_")
            },
            |spec| spec.alias().into(),
        );
        use rproj_core::catalog::wally_packages::Realm as Placement;
        let realm = match spec.map(|p| p.realm) {
            Some(Placement::Server) => Realm::Server,
            Some(Placement::Dev) => Realm::Dev,
            _ => Realm::Shared,
        };
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |field, cx| field.replace_all(&alias, window, cx));
        let subscription = cx.subscribe(&input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(editor) = this.package_editor.as_mut()
                && editor.input == input
            {
                editor.alias = input.read(cx).value().to_string();
                this.updates.apply.plan = None;
                cx.notify();
            }
        });
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.updates.apply.plan = None;
        self.package_editor = Some(Editor {
            project,
            name,
            version,
            alias,
            input,
            realm,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn package_editor_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = &self.package_editor else {
            return div().into_any_element();
        };
        let busy = self.running.is_some();
        let mut pane = div().id("package-review").test_support().v_flex().flex_1().min_h_0()
            .overflow_y_scroll().p_5().gap_3()
            .child(div().text_xl().font_weight(FontWeight::BOLD).child(format!("Install {}   {}",editor.name,editor.version)))
            .child(overview::path_label("package-owner",&editor.project,true,cx))
            .child("Module alias").child(Input::new(&editor.input).disabled(busy))
            .child("Placement")
            .child(div().h_flex().flex_wrap().gap_2().children(
                [(Realm::Shared,"Shared"),(Realm::Server,"Server"),(Realm::Dev,"Development")].into_iter()
                .map(|(realm,label)| Button::new(realm.section()).label(label).selected(editor.realm==realm)
                    .disabled(busy).on_click(cx.listener(move |this,_,_,cx| {
                        if let Some(editor) = &mut this.package_editor {
                            editor.realm = realm;
                            this.updates.apply.plan = None;
                            cx.notify();
                        }
                    })))))
            .child(format!("{} / [{}]", editor.realm.directory(), editor.realm.section()))
            .when(editor.realm==Realm::Dev,|v| v.child("Requires an existing DevPackages mount. Check its client visibility."))
            .child("Preparation downloads public packages to temporary storage. Review the source before applying.");
        match editor.selection() {
            Err(error) => pane = pane.child(error.to_string()),
            Ok(s) => {
                if self
                    .snapshot
                    .iter()
                    .flat_map(|p| &p.packages)
                    .any(|p| p.alias.eq_ignore_ascii_case(&editor.alias))
                {
                    return pane
                        .child("Choose an alias that is unique across all dependency groups.")
                        .into_any_element();
                }
                pane = pane.child(format!(
                    "{} = \"{}@={}\"",
                    editor.alias, editor.name, editor.version
                ));
                pane = match &self.updates.apply.support {
                    Some(Ok(())) if !busy => pane.child(self.review_controls(s, cx)),
                    Some(Ok(())) => pane.child("Operation in progress. See Activity for details."),
                    Some(Err(message)) => pane.child(message.clone()),
                    None => pane.child("Installation requires the matching Desktop worker."),
                };
            }
        }
        pane.into_any_element()
    }

    pub(super) fn current_package_request(&self, s: &Selection) -> bool {
        if s.intent != Intent::Install {
            return self.management_matches(s);
        }
        self.library.visible
            && self.can_manage_packages()
            && self.package_editor.as_ref().is_some_and(|editor| {
                editor
                    .selection()
                    .as_ref()
                    .is_ok_and(|candidate| candidate == s)
            })
    }
}

#[cfg(test)]
mod tests {
    use crate::workbench::ui_tests::fixture;
    use gpui_kit::{AppContext, TestAppContext, test::TestWindowExt};
    use rproj_core::Realm;

    #[gpui_kit::test]
    fn install_keeps_alias_and_project_bound_to_review(cx: &mut TestAppContext) {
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
                this.updates.apply.support = Some(Ok(()));
                this.show_catalog(None, w, cx);
                this.install_package("evaera/promise".into(), "4.0.0".into(), w, cx);
                let editor = this.package_editor.as_ref().unwrap();
                assert_eq!(editor.realm, Realm::Shared);
                assert_eq!(editor.alias, "promise");
                editor
                    .input
                    .update(cx, |field, cx| field.replace_all("Async", w, cx));
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, w, cx| {
            w.render_frame(cx);
            assert!(w.find("package-review").visible());
            let proposed = view
                .read(cx)
                .package_editor
                .as_ref()
                .unwrap()
                .selection()
                .unwrap();
            assert_eq!(proposed.local.alias(), "Async");
            assert!(view.read(cx).current_package_request(&proposed));
            w.click("server-dependencies", cx);
            assert!(!view.read(cx).current_package_request(&proposed));
            w.render_frame(cx);
            w.click("catalog-back", cx);
            assert!(view.read(cx).package_editor.is_none());
            assert!(view.read(cx).library.visible);
        })
        .unwrap();
        assert!(
            !std::fs::read_to_string(root.path().join("wally.toml"))
                .unwrap()
                .contains("Async")
        );
    }
}
