use super::{
    Control, Identity, Mode, Panel, PathBuf, Report, Request, Section, Session, State,
    TestAppContext,
};
use gpui_kit::AppContext;
use gpui_kit::test::TestWindowExt;

#[test]
fn delayed_file_matches_do_not_disable_another_projects_controls() {
    let mut panel = Panel::default();
    let active = PathBuf::from("default.project.json");
    let first = panel.begin_aliases().unwrap();
    panel.accept_aliases(first, vec![active.clone()]);
    let query = panel.begin_aliases().unwrap();
    assert!(panel.begin_aliases().is_none());
    assert!(panel.aliases.contains(&active));
    panel.change_project();
    let next = panel.begin_aliases().unwrap();
    panel.accept_aliases(query, vec![active]);
    assert!(panel.aliases.is_empty());
    panel.accept_aliases(next, vec!["custom.project.json".into()]);
    assert_eq!(panel.aliases, vec![PathBuf::from("custom.project.json")]);
}

#[gpui_kit::test]
fn port_recovery_expires_on_project_or_owner_change_and_lost_verification(cx: &mut TestAppContext) {
    let (_project, _, view) = super::super::ui_tests::fixture(cx);
    cx.update(|cx| {
        view.update(cx, |this, cx| {
            this.section = Section::Overview;
            let failed = session("first", State::Failed);
            let recovery = super::Recovery {
                owner: failed.identity(),
                switch_to: None,
                revision: this.serve.revision,
            };
            this.serve.session = Some(failed.clone());
            this.serve.checked = true;
            assert!(recovery.current(&this.serve));
            this.serve.checked = false;
            assert!(!this.retry_serve(&recovery, None, cx));
            assert!(this.operations.expanded);
            assert!(
                this.activity
                    .displayed()
                    .any(|line| line.contains("recovery expired"))
            );
            this.serve.checked = true;
            this.serve.session = Some(session("second", State::Failed));
            assert!(!this.retry_serve(&recovery, None, cx));
            this.serve.session = Some(failed);
            this.serve.change_project();
            assert!(!this.retry_serve(&recovery, None, cx));
            assert!(this.serve.pending.is_none());
        })
    });
}

fn session(id: &str, state: State) -> Session {
    Session {
        id: id.into(),
        mode: Mode::Background,
        state,
        project: PathBuf::from("Game A").join("Lobby Room.project.json"),
        address: Some("127.0.0.1:34872".parse().unwrap()),
        message: String::new(),
        suggested_port: None,
    }
}

fn switch(owner: Identity) -> Control {
    Control::Stop {
        owner,
        switch_to: Some(Request {
            project: PathBuf::from("Game B").join("default.project.json"),
            port: None,
        }),
    }
}

#[test]
fn temporary_port_requires_the_confirmed_endpoint_in_the_live_report() {
    let mut live = session("replacement", State::Serving);
    let pending = super::Pending {
        id: 1,
        control: Control::Start {
            request: Request {
                project: live.project.clone(),
                port: std::num::NonZeroU16::new(34872),
            },
            previous: None,
        },
        revision: 1,
    };
    assert!(pending.accepts(&Report::Status(Some(live.clone()))));
    live.address = Some("127.0.0.1:34873".parse().unwrap());
    assert!(!pending.accepts(&Report::Status(Some(live))));
}

#[test]
fn foreground_and_unverified_owners_never_switch() {
    let mut live = session("first", State::Serving);
    live.mode = Mode::Foreground;
    let mut panel = Panel {
        checked: true,
        session: Some(live.clone()),
        ..Default::default()
    };
    assert!(!panel.can_start());
    assert!(panel.begin(switch(live.identity())).is_none());
    assert!(panel.begin(Control::Logs(live.identity())).is_none());
    let stop = Control::Stop {
        owner: live.identity(),
        switch_to: None,
    };
    assert!(panel.begin(stop.clone()).is_none());
    panel.session = Some(session("first", State::Unresponsive));
    assert!(!panel.can_start());
    assert!(panel.begin(switch(live.identity())).is_none());
    assert!(panel.begin(stop).is_some());
}

#[gpui_kit::test]
fn stale_polls_and_failed_switches_cannot_replace_the_displayed_session(cx: &mut TestAppContext) {
    let (_project, handle, view) = super::super::ui_tests::fixture(cx);
    cx.update(|cx| {
        view.update(cx, |this, cx| {
            this.section = Section::Overview;
            let first = session("one", State::Serving);
            let id = this.serve.begin(Control::Status).unwrap();
            this.receive_serve(id, Ok(Report::Status(Some(first.clone()))), cx);
            assert!(!this.operations.expanded);
            let poll = this.serve.begin(Control::Status).unwrap();
            let stop = this.serve.begin(switch(first.identity())).unwrap();
            let other = session("two", State::Stopped);
            this.receive_serve(poll, Ok(Report::Status(Some(other.clone()))), cx);
            assert_eq!(this.serve.session.as_ref(), Some(&first));
            this.receive_serve(stop, Ok(Report::Status(Some(other))), cx);
            assert!(this.operations.expanded && !this.serve.can_start());
            assert!(
                this.activity
                    .displayed()
                    .any(|line| line.contains("Game A") && line.contains("Game B"))
            );
            assert_eq!(this.serve.session.as_ref(), Some(&first));
            let current = session("three", State::Serving);
            let poll = this.serve.begin(Control::Status).unwrap();
            this.receive_serve(poll, Ok(Report::Status(Some(current.clone()))), cx);
            assert!(this.serve.begin(Control::Logs(first.identity())).is_none());
            assert!(this.serve.begin(switch(first.identity())).is_none());
        })
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |this, cx| {
            this.filter
                .update(cx, |input, cx| input.set_value("unrelated", window, cx));
            let current = session("three", State::Serving);
            let stop = this.serve.begin(switch(current.identity())).unwrap();
            this.worker_uncertain = true;
            this.receive_serve(
                stop,
                Ok(Report::Status(Some(session("three", State::Stopped)))),
                cx,
            );
            assert!(this.activity.displayed().any(|line| line.contains("Game B")
                && line.contains("default.project.json")
                && line.contains("Cannot start Serve")));
            assert!(this.serve.pending.is_none());
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let this = view.read(cx);
        assert!(this.filter.read(cx).value().is_empty());
    });
}

#[gpui_kit::test]
fn background_failure_expands_once_and_preserves_output_across_projects(cx: &mut TestAppContext) {
    let (_project, handle, view) = super::super::ui_tests::fixture(cx);
    cx.update(|cx| {
        view.update(cx, |this, cx| {
            this.section = Section::Overview;
            this.activity.set_origin(Some("Game B · Check".into()));
            this.activity.append_stream(false, "before ");
            let mut failure = session("one", State::Failed);
            failure.project = PathBuf::from(r"\\?\C:\Game A\Lobby.project.json");
            failure.message = "Rojo exited unexpectedly.".into();
            for first in [true, false] {
                let poll = this.serve.begin(Control::Status).unwrap();
                this.receive_serve(poll, Ok(Report::Status(Some(failure.clone()))), cx);
                assert_eq!(this.operations.expanded, first);
                this.operations.expanded = false;
            }
            this.activity.append_stream(false, "after\n");
            assert!(
                this.activity
                    .displayed()
                    .any(|s| s.contains("Game B") && s.contains("before after"))
            );
            assert!(
                this.activity
                    .displayed()
                    .any(|s| s.contains(r"\\?\C:\Game A\Lobby.project.json")
                        && s.contains("unexpectedly"))
            );
            cx.notify();
        })
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("serve-retry").label(), Some("Retry"));
        assert_eq!(window.find("serve-logs").label(), Some("View logs"));
        assert!(window.try_find("serve-stop").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn log_viewer_fits_twelve_rows_and_padding_at_minimum_size(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};

    let (_project, handle, view) = super::super::ui_tests::fixture(cx);
    cx.simulate_window_resize(handle, size(px(800.), px(580.)));
    cx.update(|cx| {
        view.update(cx, |this, cx| {
            let failure = session("failed", State::Failed);
            this.serve.session = Some(failure.clone());
            let text = "Rojo output\n".repeat(11) + "Check the logs and restart manually.";
            this.show_serve_logs(failure.identity(), text, cx);
        });
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let output = window.find("serve-log-output").bounds();
        let rows = window
            .within("serve-log-output")
            .find("input-state")
            .bounds();
        assert!(rows.size.height > px(0.));
        assert!(rows.bottom() < output.bottom(), "{rows:?} in {output:?}");
        assert!(output.bottom() <= window.viewport_size().height);
    })
    .unwrap();
}
