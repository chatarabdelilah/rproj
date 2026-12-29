use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{button::*, tooltip::Tooltip};
use gpui_kit::prelude::FluentBuilder;
use rproj_core::{DiagnosticSeverity, FileState, operations::WatchState};
use std::path::Path;

#[derive(Default)]
pub(super) struct Details {
    diagnostics: bool,
    files: bool,
    actions: bool,
}

// Windows canonicalization adds a verbatim prefix. Keep the PathBuf for all IO,
// comparisons and persistence. Leave device and volume namespaces intact.
fn without_prefix(full: &str) -> Option<String> {
    let rest = full.strip_prefix(r"\\?\")?;
    if let Some(network) = rest.strip_prefix(r"UNC\") {
        return Some(format!(r"\\{network}"));
    }
    matches!(
        rest.as_bytes(),
        [b'a'..=b'z' | b'A'..=b'Z', b':', b'\\', ..]
    )
    .then(|| rest.to_owned())
}

pub(super) fn display_path(path: &Path) -> String {
    let full = path.to_string_lossy();
    without_prefix(&full).unwrap_or_else(|| full.into_owned())
}

pub(super) fn ordinary_path(root: &Path) -> Option<PathBuf> {
    let plain = without_prefix(root.to_str()?)?;
    // Win32 trims trailing dots and spaces in ordinary paths. Never conflate
    // those components with a literal name in the verbatim namespace.
    (!plain.split('\\').any(|part| part.ends_with(['.', ' ']))).then(|| plain.into())
}

pub(super) fn activity_label(owner: &str) -> String {
    // Shorten the path independently so a long operation name cannot hide the
    // parent folder or the project. Search and Copy keep the original string.
    let (path, operation) = owner.rsplit_once(" · ").unwrap_or((owner, ""));
    let path = display_path(Path::new(path));
    if operation.is_empty() {
        compact_path(&path, 38)
    } else {
        let limit = 35usize.saturating_sub(operation.chars().count()).max(24);
        format!("{} · {operation}", compact_path(&path, limit))
    }
}

pub(super) fn compact_path(full: &str, limit: usize) -> String {
    let limit = limit.max(3);
    if full.chars().count() <= limit {
        return full.to_owned();
    }
    let mut parts = full.split('\\');
    let head = parts
        .by_ref()
        .take(if full.starts_with(r"\\") { 4 } else { 2 })
        .collect::<Vec<_>>()
        .join("\\");
    let mut tail = String::new();
    for part in parts.rev() {
        let next = format!(r"\{part}{tail}");
        if head.chars().count() + 2 + next.chars().count() > limit {
            break;
        }
        tail = next;
    }
    if !tail.is_empty() {
        return format!(r"{head}\…{tail}");
    }
    let left = limit / 3;
    let suffix = full.char_indices().rev().nth(limit - left - 2).unwrap().0;
    format!(
        "{}…{}",
        full.chars().take(left).collect::<String>(),
        &full[suffix..]
    )
}

// Compare the entire collision group. More than one directory can be needed
// to distinguish e.g. Live/A, Live/B, Sandbox/A and Sandbox/B.
fn recent_labels(paths: &[String], limit: usize) -> Vec<String> {
    let labels: Vec<_> = paths.iter().map(|path| compact_path(path, limit)).collect();
    let mut result = labels.clone();
    for (i, label) in labels.iter().enumerate() {
        if labels[..i].contains(label) {
            continue;
        }
        let group: Vec<_> = (i..paths.len()).filter(|&j| labels[j] == *label).collect();
        if group.len() == 1 {
            continue;
        }
        let parts: Vec<Vec<_>> = group
            .iter()
            .map(|&j| paths[j].split('\\').collect())
            .collect();
        for (&j, path) in group.iter().zip(&parts) {
            let unique = path
                .iter()
                .enumerate()
                .filter_map(|(k, part)| {
                    parts
                        .iter()
                        .any(|other| other.get(k) != Some(part))
                        .then_some(*part)
                })
                .collect::<Vec<_>>()
                .join("\\…\\");
            result[j] = compact_path(&format!(r"…\{unique}"), limit);
        }
    }
    // Very long individual directory names can themselves require elision.
    // Keep a visible row identifier and the full path in the tooltip.
    result
        .iter()
        .enumerate()
        .map(|(i, label)| {
            if result.iter().filter(|other| *other == label).count() > 1 {
                format!("{} · {label}", i + 1)
            } else {
                label.clone()
            }
        })
        .collect()
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| display_path(path))
}

pub(super) fn path_label(
    id: &'static str,
    path: &Path,
    compact: bool,
    cx: &App,
) -> impl IntoElement {
    limited_path_label(id, path, if compact { 57 } else { 86 }, cx)
}

pub(super) fn limited_path_label(
    id: &'static str,
    path: &Path,
    limit: usize,
    cx: &App,
) -> impl IntoElement {
    let full = display_path(path);
    let shown = compact_path(&full, limit);
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(full.clone())
        .test_support()
        .min_w_0()
        .truncate()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
        .child(shown)
}

pub(super) fn count(value: usize, noun: &str) -> String {
    format!("{value} {noun}{}", if value == 1 { "" } else { "s" })
}

pub(super) fn heading(title: String, compact: bool) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(if compact { 26. } else { 34. }))
        .font_weight(FontWeight::BOLD)
        .child(title)
}

pub(super) fn page(id: &'static str, compact: bool) -> Stateful<Div> {
    div()
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .px(px(if compact { 28. } else { 56. }))
        .py(px(if compact { 28. } else { 52. }))
}

fn action_height(compact: bool) -> Pixels {
    px(if compact { 44. } else { 52. })
}

impl Workbench {
    pub(super) fn project_name(&self) -> Option<String> {
        self.snapshot
            .as_ref()
            .and_then(|s| s.name.clone())
            .filter(|name| !name.trim().is_empty())
            .or_else(|| self.project.as_deref().map(folder_name))
    }

    pub(super) fn render_home(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let recent = &self.preferences.recent_projects;
        let draft = self.creation.draft.is_some();
        let unavailable = self.creation.context.is_none() && !draft;
        let height = action_height(compact);
        let paths: Vec<_> = recent.iter().map(|path| display_path(path)).collect();
        let labels = recent_labels(&paths, if compact { 49 } else { 76 });
        let mut rows = div()
            .v_flex()
            .border_t_1()
            .border_color(cx.theme().sidebar_border);
        for (index, path) in recent.iter().enumerate() {
            let watching = self.watch.as_ref().is_some_and(|s| {
                s.state == WatchState::Watching && s.project.as_ref() == Some(path)
            });
            let name = folder_name(path);
            let full = &paths[index];
            let shown = labels[index].clone();
            let target = path.clone();
            rows = rows.child(
                div()
                    .border_b_1()
                    .border_color(cx.theme().sidebar_border)
                    .child(
                        Button::new(SharedString::from(format!("recent-project-{index}")))
                            .ghost()
                            .w_full()
                            .h(px(if compact { 64. } else { 74. }))
                            .accessibility_label(format!("{name} · {full}"))
                            .tooltip(full.clone())
                            .icon(IconName::FolderOpen)
                            .child(
                                div()
                                    .v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .truncate()
                                            .child(shown),
                                    ),
                            )
                            .when(watching, |b| {
                                b.child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().success)
                                        .child("Watching"),
                                )
                            })
                            .child(Icon::new(IconName::ChevronRight).small())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_project(target.clone(), cx)
                            })),
                    ),
            );
        }
        page("home-page", compact).child(div().v_flex().gap(px(if compact { 20. } else { 32. }))
            .child(div().h_flex().child(heading("Home".into(), compact)))
            .child(div().h_flex().gap(px(10.))
                .child(Button::new("new-project").primary().flex_1().h(height).icon(IconName::FolderPlus)
                    .label(if draft { "Resume New Project" } else { "New Project" })
                    .disabled(unavailable)
                    .on_click(cx.listener(|this, _, window, cx| this.show_creation(window, cx))))
                .child(Button::new("open-project").flex_1().h(height).icon(IconName::FolderOpen)
                    .label("Open Project").on_click(cx.listener(|this, _, _, cx| this.choose_project(cx)))))
            .children(self.serve_details(compact, cx))
            .when_some(self.creation.error.clone(), |v, error| v.child(error))
            .children(self.resume_source(cx))
            .when(unavailable && !self.creation.loading, |v| v.child(div().h_flex().gap_2()
                .child(div().flex_1().text_sm().child("New Project needs a matching bundled CLI with creation support."))
                .child(Button::new("new-project-recheck").label("Recheck")
                    .disabled(self.client.is_none() || self.creation_running())
                    .on_click(cx.listener(|this, _, _, cx| this.load_creation_context(cx))))))
            .child(div().v_flex().gap_2()
                .child(div().h_flex().justify_between()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Recent projects"))
                    .child(self.browser_empty_entry(cx)))
                .child(rows.when(recent.is_empty(), |v| v.child(div().py_6()
                    .text_color(cx.theme().muted_foreground).child("No recent projects yet. Create a project or open a folder to get started."))))))
            .into_any_element()
    }

    pub(super) fn project_placeholder(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .v_flex()
            .gap_3()
            .child(if self.inspecting {
                "Reading project…"
            } else {
                "Project could not be read"
            })
            .when_some(self.error.clone(), |v, error| {
                v.child(div().text_color(cx.theme().danger).child(error))
            })
            .child(
                Button::new("choose-another")
                    .label("Open Project")
                    .icon(IconName::FolderOpen)
                    .on_click(cx.listener(|this, _, _, cx| this.choose_project(cx))),
            )
            .into_any_element()
    }

    pub(super) fn render_overview(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(path) = self.project.as_deref() else {
            return self.render_home(compact, cx);
        };
        // The clipboard must keep verbatim Windows semantics, including trailing dots.
        let full = path
            .to_str()
            .filter(|_| path.is_absolute())
            .map(str::to_owned);
        let title = self.project_name().unwrap_or_default();
        let identity = div()
            .v_flex()
            .gap_1()
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .h(px(42.))
                    .child(heading(title, compact))
                    .child(
                        Button::new("refresh")
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .tooltip("Refresh project")
                            .disabled(self.inspecting)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.inspect();
                                this.poll_status();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("project-actions")
                            .ghost()
                            .icon(IconName::Ellipsis)
                            .tooltip("Project actions")
                            .toggled(self.details.actions)
                            .selected(self.details.actions)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.details.actions = !this.details.actions;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .child(path_label("project-path", path, compact, cx))
                    .child(
                        Button::new("copy-path")
                            .ghost()
                            .icon(IconName::Copy)
                            .tooltip(if full.is_some() {
                                "Copy full path"
                            } else {
                                "The full path is unavailable."
                            })
                            .disabled(full.is_none())
                            .on_click(move |_, _, cx| {
                                if let Some(full) = &full {
                                    cx.write_to_clipboard(ClipboardItem::new_string(full.clone()));
                                }
                            }),
                    ),
            );
        let body = div()
            .v_flex()
            .gap(px(if compact { 18. } else { 32. }))
            .child(identity)
            .when(self.details.actions, |v| {
                v.child(
                    div()
                        .v_flex()
                        .bg(cx.theme().sidebar)
                        .rounded_md()
                        .child(self.composition_entry(cx))
                        .child(self.upgrade_entry(cx))
                        .child(self.source_entry(cx)),
                )
            });
        let page = page("overview-page", compact);
        let Some(snapshot) = &self.snapshot else {
            return page
                .child(
                    body.children(self.serve_details(compact, cx))
                        .child(self.project_placeholder(cx)),
                )
                .into_any_element();
        };
        let height = action_height(compact);
        let mut actions = div().h_flex().gap(px(10.));
        for (id, label, icon, availability, op) in [
            (
                "run-checks",
                "Check",
                IconName::CircleCheck,
                &snapshot.actions.check,
                Operation::Check,
            ),
            (
                "run-tests",
                "Test",
                IconName::FlaskConical,
                &snapshot.actions.test,
                Operation::Test,
            ),
        ] {
            actions = actions.child(
                Button::new(id)
                    .flex_1()
                    .h(height)
                    .when(!compact, |button| button.icon(icon))
                    .label(label)
                    .when(op == Operation::Check, |b| b.primary())
                    .disabled(self.actions_busy() || !availability.available)
                    .on_click(cx.listener(move |this, _, _, cx| this.start(op, cx))),
            );
        }
        let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
        for (name, action) in [
            ("Check", &snapshot.actions.check),
            ("Test", &snapshot.actions.test),
            ("Watch", &snapshot.actions.watch),
        ] {
            if let Some(reason) = action.reason.as_deref() {
                if let Some((_, names)) = reasons.iter_mut().find(|(text, _)| *text == reason) {
                    names.push(name);
                } else {
                    reasons.push((reason, vec![name]));
                }
            }
        }
        let actions = actions
            .child(self.watch_button(height, compact, cx))
            .child(self.build_button(height, compact, cx))
            .when(cfg!(windows), |row| {
                row.child(self.serve_button(height, compact, cx))
            });
        let controls = div()
            .v_flex()
            .gap_2()
            .child(actions)
            .children(self.serve_details(compact, cx))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.build_blocker().unwrap_or(
                    "Run trusted projects only. Watch and Serve keep running after Desktop closes.",
                )),
            )
            .children(reasons.into_iter().map(|(reason, names)| {
                div()
                    .text_sm()
                    .child(format!("{} · {reason}", names.join(" & ")))
            }));
        page.child(
            body.child(controls)
                .child(self.project_details(snapshot, compact, cx)),
        )
        .into_any_element()
    }

    fn project_details(
        &self,
        snapshot: &ProjectSnapshot,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let files = [
            &snapshot.files.rproj,
            &snapshot.files.rojo,
            &snapshot.files.wally,
            &snapshot.files.wally_lock,
            &snapshot.files.rokit,
            &snapshot.files.check_script,
        ];
        let diagnostics = &snapshot.diagnostics;
        let errors = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count();
        let warnings = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count();
        let muted = cx.theme().muted_foreground;
        let rule = cx.theme().sidebar_border;
        let height = px(if compact { 48. } else { 56. });
        let stats = div()
            .h_flex()
            .gap_2()
            .h(height)
            .border_b_1()
            .border_color(rule)
            .text_sm()
            .text_color(muted)
            .child(Icon::new(IconName::Package).small())
            .child(count(snapshot.packages.len(), "package"))
            .child(div().mx_1().w(px(1.)).h(px(14.)).bg(cx.theme().border))
            .child(Icon::new(IconName::Wrench).small())
            .child(count(snapshot.tools.len(), "tool pin"))
            .child(div().flex_1())
            .when(errors > 0, |v| {
                v.child(
                    div()
                        .text_color(cx.theme().danger)
                        .child(count(errors, "error")),
                )
            })
            .when(warnings > 0, |v| {
                v.child(
                    div()
                        .text_color(cx.theme().warning)
                        .child(count(warnings, "warning")),
                )
            })
            .when(
                errors + warnings == 0 && snapshot.kind == rproj_core::ProjectKind::Unrecognized,
                |v| v.child("Unrecognized folder"),
            )
            .when(
                errors + warnings == 0 && snapshot.kind != rproj_core::ProjectKind::Unrecognized,
                |v| v.child(div().text_color(cx.theme().success).child("Healthy")),
            );
        let mut details = div().v_flex().child(stats);
        for (id, title, icon, open, summary) in [
            (
                "diagnostics",
                "Diagnostics",
                IconName::ListChecks,
                self.details.diagnostics,
                if diagnostics.is_empty() {
                    "Clear".into()
                } else if errors + warnings == 0 {
                    count(diagnostics.len(), "note")
                } else {
                    count(errors + warnings, "issue")
                },
            ),
            (
                "configuration-files",
                "Configuration files",
                IconName::Files,
                self.details.files,
                format!(
                    "{} of {} present",
                    files
                        .iter()
                        .filter(|file| file.state != FileState::Missing)
                        .count(),
                    files.len()
                ),
            ),
        ] {
            let is_diagnostics = id == "diagnostics";
            let button = Button::new(id)
                .ghost()
                .w_full()
                .h(height)
                .icon(icon)
                .label(title)
                .toggled(open)
                .accessibility_label(format!("{title} · {summary}"))
                .child(div().flex_1())
                .child(div().text_sm().text_color(muted).child(summary))
                .child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .small(),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let flag = if is_diagnostics {
                        &mut this.details.diagnostics
                    } else {
                        &mut this.details.files
                    };
                    *flag = !*flag;
                    cx.notify();
                }));
            let mut group = div().v_flex().border_b_1().border_color(rule).child(button);
            if is_diagnostics {
                if open && diagnostics.is_empty() {
                    group = group.child(
                        div()
                            .p_2()
                            .text_sm()
                            .child("No configuration issues found."),
                    );
                }
                let preview = if errors > 0 {
                    DiagnosticSeverity::Error
                } else {
                    DiagnosticSeverity::Warning
                };
                for diagnostic in diagnostics.iter().filter(|d| open || d.severity == preview) {
                    let (icon, color) = match diagnostic.severity {
                        DiagnosticSeverity::Error => (IconName::CircleAlert, cx.theme().danger),
                        DiagnosticSeverity::Warning => {
                            (IconName::TriangleAlert, cx.theme().warning)
                        }
                        DiagnosticSeverity::Info => (IconName::FileText, muted),
                    };
                    group = group.child(
                        div()
                            .h_flex()
                            .items_start()
                            .gap_2()
                            .p_2()
                            .text_color(color)
                            .child(Icon::new(icon).small())
                            .child(
                                div()
                                    .v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(diagnostic.message.clone())
                                    .when(open, |v| {
                                        v.child(
                                            div().text_sm().text_color(muted).child(display_path(
                                                diagnostic
                                                    .path
                                                    .strip_prefix(&snapshot.root)
                                                    .unwrap_or(&diagnostic.path),
                                            )),
                                        )
                                    }),
                            ),
                    );
                    if !open {
                        break;
                    }
                }
            } else if open {
                for file in files {
                    let issue = matches!(file.state, FileState::Invalid | FileState::Unreadable);
                    let relative = file.path.strip_prefix(&snapshot.root).unwrap_or(&file.path);
                    group = group.child(
                        div()
                            .h_flex()
                            .gap_2()
                            .px_2()
                            .h(px(32.))
                            .text_sm()
                            .text_color(muted)
                            .child(file_symbol::icon(&relative.to_string_lossy(), cx))
                            .child(display_path(relative))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .when(issue, |v| v.text_color(cx.theme().danger))
                                    .child(format!("{:?}", file.state)),
                            ),
                    );
                }
            }
            details = details.child(group);
        }
        details
    }
}

#[cfg(test)]
mod tests {
    use super::{activity_label, compact_path, display_path, ordinary_path, recent_labels};
    use std::path::Path;

    #[test]
    fn windows_paths_hide_only_drive_and_unc_verbatim_prefixes() {
        for (original, display) in [
            (r"\\?\D:\Games\Live\Orbit", r"D:\Games\Live\Orbit"),
            (r"\\?\UNC\server\share\Orbit", r"\\server\share\Orbit"),
            (r"\\server\share\Orbit", r"\\server\share\Orbit"),
            (r"\\?\Volume{example}\Orbit", r"\\?\Volume{example}\Orbit"),
        ] {
            assert_eq!(display_path(Path::new(original)), display);
        }
    }

    #[test]
    fn verbatim_names_that_cannot_round_trip_do_not_replace_recent_folders() {
        assert_eq!(ordinary_path(Path::new(r"\\?\C:\Games.\Orbit")), None);
        assert_eq!(ordinary_path(Path::new(r"\\?\C:\Games\Orbit ")), None);
        assert_eq!(ordinary_path(Path::new(r"\\?\Volume{example}\Orbit")), None);
    }

    #[test]
    fn activity_distinguishes_matching_folders_even_with_long_command_names() {
        for folder in ["Live", "Sandbox"] {
            let owner = format!(
                r"\\?\D:\Games\Experiments\Seasonal events\{folder}\Orbit · Running tests with arguments"
            );
            let label = activity_label(&owner);
            assert!(!label.contains(r"\\?\"));
            assert!(label.ends_with(&format!(r"{folder}\Orbit · Running tests with arguments")));
        }
    }

    #[test]
    fn recent_paths_preserve_distinguishing_segments_and_unicode() {
        let paths = ["Live", "Sandbox"].map(|folder| {
            format!(
                r"D:\Games\Experiments\{folder}\{}\Seasonal events\Orbit",
                "界".repeat(90)
            )
        });
        for limit in [49, 76] {
            let labels = recent_labels(&paths, limit);
            assert!(labels[0].contains("Live"));
            assert!(labels[1].contains("Sandbox"));
            assert!(labels.iter().all(|label| label.chars().count() <= limit));
        }
        let grouped = ["Live", "Sandbox"]
            .into_iter()
            .flat_map(|group| {
                ["A", "B"].map(|slot| {
                    format!(
                        r"D:\Games\{group}\SharedFolderName\{slot}\{}\Orbit",
                        "x".repeat(100)
                    )
                })
            })
            .collect::<Vec<_>>();
        let names = recent_labels(&grouped, 49);
        assert_eq!(
            names,
            [
                r"…\Live\…\A",
                r"…\Live\…\B",
                r"…\Sandbox\…\A",
                r"…\Sandbox\…\B"
            ]
        );
        let long = format!(r"\\server\share\{}\Sandbox\Orbit", "宇宙".repeat(40));
        assert_eq!(compact_path(&long, 49), r"\\server\share\…\Sandbox\Orbit");
        assert_eq!(compact_path(&"界".repeat(50), 24).chars().count(), 24);
    }
}
