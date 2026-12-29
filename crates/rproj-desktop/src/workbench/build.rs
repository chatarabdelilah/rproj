use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{button::*, dialog::DialogFooter, menu::PopupMenuItem};
use gpui_kit::prelude::FluentBuilder;
use rproj_core::{build::Format, operations::WatchState};
use std::path::Path;

impl Workbench {
    pub(super) fn build_blocker(&self) -> Option<&'static str> {
        if self.teardown_uncertain() {
            Some(
                "Processes may still be running. Check Activity and confirm they stopped before reopening Desktop.",
            )
        } else if self.running.is_some() {
            Some("Wait for the current operation to finish before building.")
        } else if self.client.is_none() {
            Some("Build needs the matching CLI. Check the connection and retry.")
        } else if !self.watch.as_ref().is_some_and(|watch| {
            matches!(
                watch.state,
                WatchState::Stopped | WatchState::Watching | WatchState::Failed
            )
        }) {
            Some("Run only trusted projects. Retry Build when Watch is ready.")
        } else {
            None
        }
    }

    pub(super) fn build_button(
        &self,
        height: Pixels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let project = self.project.clone();
        DropdownButton::new("place-build")
            .flex_1()
            .with_size(height)
            .disabled(self.build_blocker().is_some())
            .button(
                Button::new("build-place")
                    .flex_1()
                    .h(height)
                    .accessibility_label("Build")
                    .when(!compact, |button| {
                        button.child(Icon::new(IconName::Package).small())
                    })
                    .child("Build")
                    .tooltip(
                        "Build the saved default.project.json as a binary place (.rbxl) in build/.",
                    )
                    .on_click(
                        cx.listener(|this, _, _, cx| {
                            this.start(Operation::Build(Format::Rbxl), cx)
                        }),
                    ),
            )
            .menu_accessibility_label("Build options")
            .dropdown_menu(move |menu, _, _| {
                let owner = owner.clone();
                let project = project.clone();
                menu.item(
                    PopupMenuItem::new("Build XML (.rbxlx)").on_click(move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            if this.project == project && this.section == Section::Overview {
                                this.start(Operation::Build(Format::Rbxlx), cx);
                            }
                        });
                    }),
                )
            })
    }

    pub(super) fn build_progress(
        &mut self,
        id: u64,
        event: OperationEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(run) = self
            .operations
            .latest
            .as_mut()
            .filter(|r| matches!(r.operation, Operation::Build(_)))
        else {
            return;
        };
        match event {
            OperationEvent::ReviewBuild { path, approve }
                if run.status == RunStatus::Running
                    && self.project.as_ref() == Some(&run.project) =>
            {
                self.build_review = Some((id, approve));
                self.review_place(id, path, cx);
            }
            OperationEvent::Saving => run.status = RunStatus::Saving,
            OperationEvent::Saved(saved) if run.status == RunStatus::Saving => {
                run.saved = Some(saved)
            }
            _ => {}
        }
    }

    fn review_place(&self, id: u64, path: PathBuf, cx: &mut Context<Self>) {
        let handle = self.window;
        let owner = cx.entity().downgrade();
        let project = self.project.clone();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                window.open_alert_dialog(cx, move |dialog, _, _| {
                    let accept = owner.clone();
                    let project = project.clone();
                    let keep = owner.clone();
                    let dismiss = owner.clone();
                    dialog.title("Replace this place?")
                        .child("This file is unfamiliar or has changed since the last build. Replacing it discards its current contents.")
                        .child(div().text_sm().child(overview::display_path(&path)))
                        .footer(DialogFooter::new()
                            .child(Button::new("keep-place").primary().label("Keep file")
                                .on_click(move |_, window, cx| {
                                    let _ = keep.update(cx, |this, _| {
                                        this.build_review.take_if(|(run, _)| *run == id);
                                    });
                                    window.close_dialog(cx);
                                }))
                            .child(Button::new("replace-place").label("Replace")
                                .on_click(move |_, window, cx| {
                                    let _ = accept.update(cx, |this, _| {
                                        if let Some((_, approve)) = this.build_review.take_if(|(run, _)| *run == id)
                                            && this.project == project && this.operations.accepts(id)
                                        {
                                            let _ = approve.try_send(());
                                        }
                                    });
                                    window.close_dialog(cx);
                                })))
                        .on_close(move |_, _, cx| {
                            let _ = dismiss.update(cx, |this, _| {
                                this.build_review.take_if(|(run, _)| *run == id);
                            });
                        })
                });
            });
        });
    }

    pub(super) fn finish_build(&mut self, cx: &mut Context<Self>) {
        let Some(run) = self
            .operations
            .latest
            .as_ref()
            .filter(|r| matches!(r.operation, Operation::Build(_)))
        else {
            return;
        };
        self.build_review = None;
        if let Some(saved) = &run.saved
            && run.status == RunStatus::Succeeded
        {
            self.activity
                .append(&format!("Saved place \"{}\".", saved.path.display()));
            if let Some(warning) = &saved.warning {
                self.activity.append(&format!("Warning » {warning}"));
            }
        }
        if matches!(run.status, RunStatus::Failed(_)) {
            self.activity
                .append("Check the output and project files before retrying Build.");
            self.show_activity_tail(cx);
        }
    }

    pub(super) fn show_activity_tail(&mut self, cx: &mut Context<Self>) {
        self.operations.expanded = true;
        self.activity_scroll.scroll_to_item(
            self.activity.lines.len().saturating_sub(1),
            ScrollStrategy::Bottom,
        );
        let filter = self.filter.clone();
        let handle = self.window;
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                filter.update(cx, |field, cx| field.set_value("", window, cx));
            });
        });
    }

    pub(super) fn reveal_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        let run = self.operations.latest.as_ref()?;
        if run.status != RunStatus::Succeeded || self.project.as_ref() != Some(&run.project) {
            return None;
        }
        let path = run.saved.as_ref()?.path.clone();
        let id = run.id;
        Some(
            Button::new("show-place")
                .label("Show in Explorer")
                .tooltip(overview::display_path(&path))
                .on_click(cx.listener(move |this, _, _, _| {
                    let path = path.clone();
                    let sender = this.sender.clone();
                    std::thread::spawn(move || {
                        if let Err(error) = reveal(&path) {
                            let _ =
                                sender.send(Event::RevealFailed(id, path, format!("{error:#}")));
                        }
                    });
                })),
        )
    }
}

fn reveal(path: &Path) -> anyhow::Result<()> {
    anyhow::ensure!(
        path.symlink_metadata().is_ok_and(|m| m.is_file()),
        "The saved place moved or is unavailable."
    );
    #[cfg(windows)]
    {
        use windows::{
            Win32::{
                System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
                UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems},
            },
            core::HSTRING,
        };
        let name = HSTRING::from(path);
        // A single absolute item ID asks Explorer to open its parent and select it.
        // Keep the list alive for the call and balance COM on this dedicated thread.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let item = ILCreateFromPathW(&name);
            let result = if item.is_null() {
                Err(anyhow::anyhow!(
                    "Explorer could not locate the saved place."
                ))
            } else {
                let result = SHOpenFolderAndSelectItems(item, None, 0);
                ILFree(Some(item));
                result.map_err(Into::into)
            };
            CoUninitialize();
            result
        }
    }
    #[cfg(not(windows))]
    anyhow::bail!("Explorer requires Windows.")
}
