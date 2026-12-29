//! Serve has a persistent owner independent of the selected project and Watch.
use super::*;
use rproj_core::serve::{Control, Identity, Mode, Report, Request, Session, State};
use std::path::Path;

#[cfg(test)]
mod tests;
mod view;

#[derive(Default)]
pub(super) struct Panel {
    pub(super) files: Vec<PathBuf>,
    aliases: Vec<PathBuf>,
    alias_query: u64,
    alias_pending: bool,
    session: Option<Session>,
    checked: bool,
    problem: Option<String>,
    revision: u64,
    sequence: u64,
    pending: Option<Pending>,
}

struct Pending {
    id: u64,
    control: Control,
    revision: u64,
}

#[derive(Clone)]
struct Recovery {
    owner: Identity,
    switch_to: Option<Request>,
    revision: u64,
}

impl Recovery {
    fn project(&self) -> &Path {
        self.switch_to
            .as_ref()
            .map_or(&self.owner.project, |r| &r.project)
    }

    fn current(&self, panel: &Panel) -> bool {
        let state = if self.switch_to.is_some() {
            State::Serving
        } else {
            State::Failed
        };
        panel.checked
            && panel.revision == self.revision
            && panel.session.as_ref().is_some_and(|s| {
                s.identity() == self.owner && s.state == state && s.mode == Mode::Background
            })
    }
}

pub(super) fn projects(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = root.read_dir() {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.ends_with(".project.json"))
                && entry.file_type().is_ok_and(|kind| kind.is_file())
            {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    files
}

impl Panel {
    fn invalidate_aliases(&mut self) {
        self.aliases.clear();
        self.alias_pending = false;
        self.alias_query = self.alias_query.wrapping_add(1);
    }

    fn begin_aliases(&mut self) -> Option<u64> {
        if self.alias_pending {
            return None;
        }
        self.alias_pending = true;
        self.alias_query = self.alias_query.wrapping_add(1);
        Some(self.alias_query)
    }

    pub(super) fn accept_aliases(&mut self, id: u64, files: Vec<PathBuf>) {
        if self.alias_pending && self.alias_query == id {
            self.alias_pending = false;
            self.aliases = files;
        }
    }

    pub(super) fn change_project(&mut self) {
        self.invalidate_aliases();
        self.files.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    pub(super) fn disconnect(&mut self) {
        self.invalidate_aliases();
        self.pending = None;
        self.checked = false;
        self.session = None;
        self.problem = None;
        self.revision = self.revision.wrapping_add(1);
    }

    fn owner(&self) -> Option<Identity> {
        self.session.as_ref().map(Session::identity)
    }

    fn busy(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| p.control != Control::Status)
    }

    fn can_start(&self) -> bool {
        self.checked
            && !self.busy()
            && self.session.as_ref().is_none_or(|s| {
                matches!(s.state, State::Stopped | State::Failed)
                    || (s.mode == Mode::Background && s.state == State::Serving)
            })
    }

    fn begin(&mut self, control: Control) -> Option<u64> {
        if self.busy() || (control == Control::Status && self.pending.is_some()) {
            return None;
        }
        let allowed = match &control {
            Control::Status => true,
            Control::Start { previous, .. } => {
                self.can_start()
                    && *previous == self.owner()
                    && self
                        .session
                        .as_ref()
                        .is_none_or(|s| s.state != State::Serving)
            }
            Control::Stop { owner, .. } | Control::Logs(owner) => {
                self.checked
                    && self.session.as_ref().is_some_and(|s| {
                        s.mode == Mode::Background
                            && s.identity() == *owner
                            && (s.state == State::Serving
                                || (s.state == State::Unresponsive
                                    && matches!(
                                        control,
                                        Control::Stop {
                                            switch_to: None,
                                            ..
                                        }
                                    ))
                                || (s.state == State::Failed
                                    && matches!(control, Control::Logs(_))))
                    })
            }
        };
        if !allowed {
            return None;
        }
        // An action supersedes a poll, never another action.
        self.sequence = self.sequence.wrapping_add(1);
        self.pending = Some(Pending {
            id: self.sequence,
            control,
            revision: self.revision,
        });
        Some(self.sequence)
    }
}

impl Pending {
    fn accepts(&self, report: &Report) -> bool {
        match (&self.control, report) {
            (Control::Status, Report::Status(_)) => true,
            (Control::Logs(expected), Report::Logs { owner, .. }) => expected == owner,
            (
                Control::Stop {
                    owner: expected,
                    switch_to: Some(target),
                },
                Report::SwitchBusy { owner, request, .. },
            ) => owner == expected && request == target,
            (
                Control::Stop {
                    owner: expected, ..
                },
                Report::Status(Some(s)),
            ) => {
                s.identity() == *expected && s.mode == Mode::Background && s.state == State::Stopped
            }
            (Control::Start { request, previous }, Report::Status(Some(s))) => {
                s.mode == Mode::Background
                    && s.project == request.project
                    && previous.as_ref().is_none_or(|old| old.id != s.id)
                    && match s.state {
                        State::Serving => s.address.is_some_and(|address| {
                            request.port.is_none_or(|p| p.get() == address.port())
                        }),
                        State::Failed => s.requested_port == request.port,
                        State::Stopped => true,
                        _ => false,
                    }
            }
            _ => false,
        }
    }
}

impl Workbench {
    pub(super) fn refresh_serve_aliases(&mut self) {
        let Some(active) = self
            .serve
            .session
            .as_ref()
            .filter(|s| s.state == State::Serving)
        else {
            return;
        };
        let Some(root) = &self.project else { return };
        let project = active.project.clone();
        // A slow filesystem lookup may span several inspections. Leave the
        // last matches visible and let that lookup finish before refreshing.
        let Some(id) = self.serve.begin_aliases() else {
            return;
        };
        let mut files = self.serve.files.clone();
        let default = root.join(rproj_core::build::PROJECT_FILE);
        if !files.contains(&default) {
            files.push(default);
        }
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            files.retain(|file| rproj_core::serve::same_project(&project, file));
            let _ = sender.send(Event::ServeAliases(id, files));
        });
    }

    pub(super) fn poll_serve(&mut self) {
        if cfg!(windows) {
            self.queue_serve(Control::Status);
        }
    }

    fn send_serve(&mut self, control: Control, cx: &mut Context<Self>) -> bool {
        if self.teardown_uncertain()
            && let Control::Start { request, .. }
            | Control::Stop {
                switch_to: Some(request),
                ..
            } = &control
        {
            self.serve_activity(Some(&request.project), "Cannot start Serve. Confirm earlier processes have stopped before reopening Desktop.", true, cx);
            return false;
        }
        self.queue_serve(control)
    }

    fn queue_serve(&mut self, control: Control) -> bool {
        let Some(client) = self.client.clone() else {
            return false;
        };
        let Some(id) = self.serve.begin(control.clone()) else {
            return false;
        };
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = client.serve(&control).map_err(|error| format!("{error:#}"));
            let _ = sender.send(Event::Serve(id, result));
        });
        true
    }

    fn serve_activity(
        &mut self,
        project: Option<&Path>,
        text: &str,
        failure: bool,
        cx: &mut Context<Self>,
    ) {
        let origin = project
            .map(|p| format!("{} · Serve", p.display()))
            .unwrap_or_else(|| "Serve".into());
        let summary = if failure {
            "Serve needs attention. Check Activity.".to_owned()
        } else {
            self.serve
                .session
                .as_ref()
                .and_then(|s| {
                    s.address.map(|address| {
                        let state = if s.state == State::Serving {
                            "Serving"
                        } else {
                            "Serve stopped"
                        };
                        format!("{state} · {address}")
                    })
                })
                .unwrap_or_else(|| "Serve stopped".into())
        };
        self.read_activity(origin, summary, text, failure);
        if failure {
            self.show_activity_tail(cx);
        } else if self.operations.expanded && self.filter.read(cx).value().is_empty() {
            self.activity_scroll.scroll_to_item(
                self.activity.lines.len().saturating_sub(1),
                ScrollStrategy::Bottom,
            );
        }
    }

    pub(super) fn receive_serve(
        &mut self,
        id: u64,
        result: Result<Report, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(pending) = self.serve.pending.take_if(|p| p.id == id) else {
            return;
        };
        let report = match result {
            Ok(report) if pending.accepts(&report) => report,
            other => {
                let message = other
                    .err()
                    .unwrap_or_else(|| "The worker returned a different Serve session.".into());
                let mut message =
                    format!("{message}\nCheck \"rproj serve status\" before retrying.");
                let project = match &pending.control {
                    Control::Status => None,
                    Control::Stop {
                        owner,
                        switch_to: Some(request),
                    } => {
                        message = format!(
                            "Cannot switch Serve from \"{}\" to \"{}\".\n{message}",
                            overview::display_path(&owner.project),
                            overview::display_path(&request.project)
                        );
                        Some(request.project.as_path())
                    }
                    Control::Logs(owner) | Control::Stop { owner, .. } => {
                        Some(owner.project.as_path())
                    }
                    Control::Start { request, .. } => Some(request.project.as_path()),
                };
                if self.serve.problem.as_ref() != Some(&message) || project.is_some() {
                    self.serve_activity(project, &message, true, cx);
                }
                self.serve.checked = false;
                self.serve.problem = Some(message);
                if pending.control != Control::Status {
                    self.poll_serve();
                }
                return;
            }
        };
        let session = match report {
            Report::SwitchBusy {
                owner,
                request,
                port,
                suggested,
            } => {
                let message = format!(
                    "Port {port} is busy for \"{}\". Serve did not stop the current server. Retry or use another port.",
                    overview::display_path(&request.project)
                );
                self.serve_activity(Some(&request.project), &message, true, cx);
                let recovery = Recovery {
                    owner,
                    switch_to: Some(request),
                    revision: pending.revision,
                };
                let view = cx.entity().downgrade();
                let handle = self.window;
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if recovery.current(&this.serve) && this.section == Section::Overview {
                                this.choose_port(recovery, suggested, Some(port), window, cx);
                            }
                        });
                    });
                });
                return;
            }
            Report::Logs { owner, text } => {
                self.show_serve_logs(owner, text, cx);
                return;
            }
            Report::Status(session) => session,
        };
        self.serve.problem = None;
        self.serve.checked = true;
        if self.serve.session != session {
            if self.serve.owner() != session.as_ref().map(Session::identity)
                || session.as_ref().is_none_or(|s| s.state != State::Serving)
            {
                self.serve.invalidate_aliases();
            }
            self.serve.session = session.clone();
            self.refresh_serve_aliases();
            if let Some(s) = &session {
                let state = match s.state {
                    State::Serving => Some("Serving"),
                    State::Stopped => Some("Serve stopped"),
                    State::Failed => Some("Serve failed"),
                    State::Unresponsive => Some("Serve is unresponsive"),
                    _ => None,
                };
                if let Some(state) = state {
                    let endpoint = s.address.map(|a| format!(" on {a}")).unwrap_or_default();
                    let mut text = format!(
                        "{state} \"{}\"{endpoint} ({:?}).",
                        overview::display_path(&s.project),
                        s.mode
                    );
                    if !s.message.is_empty() {
                        text.push('\n');
                        text.push_str(&s.message);
                    }
                    if s.state == State::Failed && s.mode == Mode::Background {
                        text.push_str("\nView logs, correct the problem and select Retry.");
                    }
                    self.serve_activity(
                        Some(&s.project),
                        &text,
                        matches!(s.state, State::Failed | State::Unresponsive),
                        cx,
                    );
                }
            }
        }
        if let Control::Stop {
            switch_to: Some(request),
            ..
        } = pending.control
        {
            // Only a matching Stop report can carry a continuation. Leaving the
            // selected project while Stop was pending cancels the second step.
            if pending.revision == self.serve.revision && self.section == Section::Overview {
                self.send_serve(
                    Control::Start {
                        request,
                        previous: self.serve.owner(),
                    },
                    cx,
                );
            } else {
                self.serve_activity(
                    Some(&request.project),
                    "The project changed. Start Serve again to finish switching.",
                    true,
                    cx,
                );
            }
        }
    }
}
