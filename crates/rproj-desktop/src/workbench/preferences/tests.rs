use super::{Appearance, DesktopState, Event, Theme, Workbench};
use crate::workbench::ui_tests::fixture;
use gpui_kit::{App, AppContext, Entity, TestAppContext, px, size, test::TestWindowExt};
use std::{fs, time::Duration};

fn acknowledge(view: &Entity<Workbench>, cx: &mut App) {
    view.update(cx, |this, cx| {
        let Event::PreferencesSaved(snapshot, result) =
            this.receiver.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("Expected a save result")
        };
        this.saved_preferences(snapshot, result, cx);
        cx.notify();
    });
}

#[gpui_kit::test]
fn retry_preserves_an_invalid_file_and_writes_the_latest_choices(cx: &mut TestAppContext) {
    let (root, handle, view) = fixture(cx);
    let path = root.path().join("desktop.json");
    cx.simulate_window_resize(handle, size(px(800.), px(580.)));
    cx.update_window(handle, |_, w, cx| {
        let initial = view.read(cx).preferences.clone();
        initial.save(&path).unwrap();
        view.update(cx, |this, cx| {
            this.app_settings.saved = Some((initial.clone(), path.clone()));
            cx.notify();
        });
        w.render_frame(cx);
        w.press("tab", cx);
        w.click("app-settings", cx);
        fs::write(&path, "invalid").unwrap();
        w.click("Light", cx);
        w.click("Dark", cx);
        acknowledge(&view, cx);
        w.render_frame(cx);
        assert!(
            w.find("settings-save-error")
                .label()
                .unwrap()
                .contains("verify desktop settings")
        );
        w.click("settings-retry", cx);
        acknowledge(&view, cx);
        w.render_frame(cx);
        assert!(w.find("settings-save-error").visible());
        w.click("Light", cx);
        w.click("success-notices", cx);
        assert_eq!(Theme::global(cx).theme_name().as_ref(), "rproj Light");
        acknowledge(&view, cx);
        acknowledge(&view, cx);
        w.render_frame(cx);
        assert!(
            w.find("settings-save-error")
                .label()
                .unwrap()
                .contains("appearance and success notices")
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "invalid");
        w.click("Dark", cx);
        acknowledge(&view, cx);
        w.render_frame(cx);
        assert!(
            w.find("settings-save-error")
                .label()
                .unwrap()
                .contains("save success notices")
        );
        initial.save(&path).unwrap();
        w.click("settings-retry", cx);
        acknowledge(&view, cx);
        w.render_frame(cx);
        assert!(w.try_find("settings-save-error").is_none());
        let disk = DesktopState::load(&path).unwrap();
        assert_eq!(disk.appearance, Appearance::Dark);
        assert!(!disk.success_notices);
        assert_eq!(disk.recent_projects, initial.recent_projects);
        w.press("escape", cx);
        w.render_frame(cx);
        assert_eq!(w.find("project-switcher").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn last_change_wins_while_an_earlier_write_is_pending(cx: &mut TestAppContext) {
    let (root, _, view) = fixture(cx);
    let path = root.path().join("desktop.json");
    cx.update(|cx| {
        view.update(cx, |this, _| {
            this.app_settings.saved = Some((DesktopState::default(), path.clone()));
            this.preferences.appearance = Appearance::Light;
            this.save_preferences();
            this.preferences.appearance = Appearance::Dark;
            this.preferences.success_notices = false;
            this.save_preferences();
        });
        acknowledge(&view, cx);
        acknowledge(&view, cx);
        assert_eq!(
            DesktopState::load(&path).unwrap(),
            view.read(cx).preferences
        );
        assert!(view.read(cx).preferences_error.is_none());
    });
}
