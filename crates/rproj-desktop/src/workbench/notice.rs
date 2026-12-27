use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{button::*, tooltip::Tooltip};
use std::path::Path;

pub(super) struct Focus {
    group: FocusHandle,
    previous: Option<FocusHandle>,
}

impl Focus {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            group: cx.focus_handle(),
            previous: None,
        }
    }
}

fn label(name: Option<&str>, path: &Path, recent: &[PathBuf]) -> String {
    let folder = path.file_name().unwrap_or_default().to_string_lossy();
    let owner = name.filter(|s| !s.is_empty()).unwrap_or(&folder);
    if folder.is_empty() {
        return overview::display_path(path);
    }
    // Include enough of the parent path to distinguish matching recent folders.
    let mut suffix = PathBuf::from(folder.as_ref());
    for parent in path.ancestors().skip(1) {
        if (owner != folder || suffix.components().count() > 1)
            && !recent
                .iter()
                .any(|other| other != path && other.ends_with(&suffix))
        {
            break;
        }
        let Some(part) = parent.file_name() else {
            break;
        };
        suffix = Path::new(part).join(suffix);
    }
    if owner == folder {
        suffix.pop();
    }
    if suffix.as_os_str().is_empty() {
        return owner.to_owned();
    }
    format!(
        "{owner} / {}",
        overview::compact_path(&suffix.to_string_lossy(), 24)
    )
}

impl Workbench {
    pub(super) fn begin_project_run(&mut self, operation: Operation, project: PathBuf) -> u64 {
        let name = self
            .snapshot
            .as_ref()
            .filter(|s| s.root == project)
            .and_then(|s| s.name.clone())
            .or_else(|| {
                (operation == Operation::CustomTest
                    && self.test_args.project.as_ref() == Some(&project))
                .then(|| self.test_args.name())
            });
        let id = self.operations.begin(operation, project);
        self.operations.latest.as_mut().unwrap().project_name = name;
        id
    }

    pub(super) fn render_success_notice(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.operations.expanded || !self.preferences.success_notices {
            self.operations.notice_until = None;
        }
        let focused = self.notice.group.contains_focused(window, cx);
        if self.operations.notice_until.is_none() {
            if let Some(previous) = self.notice.previous.take()
                && focused
            {
                previous.focus(window, cx);
            }
            return None;
        }
        if !focused {
            self.notice.previous = window.focused(cx);
        }
        let run = self.operations.latest.as_ref()?;
        let id = run.id;
        let action = match run.operation {
            Operation::Build(_) if self.project.as_ref() != Some(&run.project) => return None,
            Operation::Build(_) if run.saved.as_ref()?.warning.is_some() => "Saved with a warning",
            Operation::Build(_) => "Place saved",
            Operation::Check => "Check passed",
            _ => "Test passed",
        };
        let project = label(
            run.project_name.as_deref(),
            &run.project,
            &self.preferences.recent_projects,
        );
        let full = overview::display_path(&run.project);
        let close = |expand| {
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                if this
                    .operations
                    .latest
                    .as_ref()
                    .is_some_and(|run| run.id == id)
                    && this.operations.notice_until.take().is_some()
                {
                    if expand {
                        this.operations.expanded = true;
                        this.filter
                            .update(cx, |field, cx| field.set_value("", window, cx));
                        this.activity_scroll.scroll_to_item(
                            this.activity.lines.len().saturating_sub(1),
                            ScrollStrategy::Bottom,
                        );
                    }
                    cx.notify();
                }
            })
        };
        let view = close(true);
        let dismiss = close(false);
        Some(
            div()
                .id("success-notice")
                .role(Role::Status)
                .aria_label(format!("{action} · {project} · {full}"))
                .test_support()
                .track_focus(&self.notice.group)
                .absolute()
                .bottom(px(16.))
                .right(px(16.))
                .occlude()
                .w(px(452.))
                .h(px(84.))
                .h_flex()
                .gap_3()
                .px_4()
                .rounded_lg()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().popover)
                .text_color(cx.theme().popover_foreground)
                .child(Icon::new(IconName::CircleCheck).text_color(cx.theme().success))
                .child(
                    div()
                        .id("notice-project")
                        .v_flex()
                        .gap_1()
                        .min_w_0()
                        .flex_1()
                        .text_sm()
                        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(project),
                        )
                        .child(div().text_color(cx.theme().muted_foreground).child(action)),
                )
                .child(
                    Button::new("notice-activity")
                        .ghost()
                        .label("View Activity")
                        .child(Icon::new(IconName::ChevronRight).small())
                        .on_click(view),
                )
                .child(
                    Button::new("notice-dismiss")
                        .ghost()
                        .icon(IconName::X)
                        .accessibility_label("Dismiss success notice")
                        .on_click(dismiss),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{PathBuf, label};

    #[test]
    fn matching_folders_with_the_same_parent_keep_distinct_labels() {
        let paths = [
            PathBuf::from("Live/games/Orbit"),
            PathBuf::from("Sandbox/games/Orbit"),
        ];
        for name in [Some("Orbit"), Some("Example"), None] {
            assert!(label(name, &paths[0], &paths).contains("Live"));
            assert!(label(name, &paths[1], &paths).contains("Sandbox"));
        }
    }
}
