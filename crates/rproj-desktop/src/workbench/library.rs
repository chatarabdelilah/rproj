use super::*;
use gpui_kit::base::text::TextViewState;
use rproj_core::catalog::browser::{self, Entry, EntryId, Guide, Kind};
use std::collections::BTreeMap;

mod luau;
mod registry;
#[cfg(test)]
mod tests;
mod view;

const HISTORY_LIMIT: usize = 30;

struct Bookmark {
    selected: EntryId,
    query: String,
    scope: Option<Kind>,
    list_offset: Point<Pixels>,
    guide_offset: Point<Pixels>,
    reading: bool,
    focus: FocusHandle,
}

pub(super) struct Library {
    pub(super) visible: bool,
    origin: Option<(PathBuf, String, EntryId)>,
    pub(super) example_focus: FocusHandle,
    reading: bool,
    entries: Vec<Entry>,
    indices: Vec<usize>,
    query: Entity<InputState>,
    query_text: String,
    registry: registry::Search,
    registry_request: Option<Task<()>>,
    scope: Option<Kind>,
    selected: EntryId,
    guide: Option<Guide>,
    title: Entity<TextViewState>,
    description: Entity<TextViewState>,
    examples: Vec<Entity<TextViewState>>,
    text: Entity<TextViewState>,
    scroll: UniformListScrollHandle,
    guide_scroll: ScrollHandle,
    results_focus: FocusHandle,
    guide_focus: FocusHandle,
    focus: FocusHandle,
    rows_focus: FocusHandle,
    related_focus: BTreeMap<EntryId, FocusHandle>,
    history: VecDeque<Bookmark>,
    copied: Option<usize>,
    _subscriptions: [Subscription; 2],
}

impl Library {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Workbench>) -> Self {
        let entries = browser::entries();
        let selected = EntryId::new(Kind::Package, "scribe");
        let guide = browser::guide(&selected);
        let (name, summary) = header_markdown(guide.as_ref());
        let title = cx.new(|cx| TextViewState::markdown(&name, cx));
        let description = cx.new(|cx| TextViewState::markdown(&summary, cx));
        let examples = example_views(guide.as_ref(), cx);
        let markdown = guide.as_ref().map(guide_markdown).unwrap_or_default();
        let text = cx.new(|cx| TextViewState::markdown(&markdown, cx));
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search guides"));
        let subscription = cx.subscribe(&query, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                let query = input.read(cx).value().to_string();
                // Back restores the model before replacing input text. Its queued
                // Change event must not reset the restored scroll position.
                if this.library.query_text != query {
                    this.library.registry = registry::Search::default();
                    this.library.query_text = query;
                    this.library.filter();
                    cx.notify();
                }
            }
        });
        let rows_focus = cx.focus_handle().tab_stop(true);
        let reveal = cx.on_focus(&rows_focus, window, |this, _, cx| {
            this.library.reveal_result();
            cx.notify();
        });
        let related_focus = entries
            .iter()
            .map(|entry| (entry.id.clone(), cx.focus_handle().tab_stop(true)))
            .collect();
        Self {
            visible: false,
            origin: None,
            example_focus: cx.focus_handle().tab_stop(true),
            reading: false,
            indices: (0..entries.len()).collect(),
            entries,
            query,
            query_text: String::new(),
            registry: registry::Search::default(),
            registry_request: None,
            scope: None,
            selected,
            guide,
            title,
            description,
            examples,
            text,
            scroll: UniformListScrollHandle::new(),
            guide_scroll: ScrollHandle::default(),
            results_focus: cx.focus_handle(),
            guide_focus: cx.focus_handle().tab_stop(true),
            focus: cx.focus_handle(),
            rows_focus,
            related_focus,
            history: VecDeque::new(),
            copied: None,
            _subscriptions: [subscription, reveal],
        }
    }

    fn filter(&mut self) {
        self.reading = false;
        let query = self.query_text.trim().to_ascii_lowercase();
        self.indices = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                self.scope.is_none_or(|kind| kind == entry.id.kind)
                    && (entry.matches(&query)
                        || package_source(entry)
                            .is_some_and(|s| s.to_ascii_lowercase().contains(&query)))
            })
            .map(|(i, _)| i)
            .collect();
        self.scroll
            .0
            .borrow()
            .base_handle
            .set_offset(Point::default());
    }

    fn at(&self, index: usize) -> Option<&Entry> {
        self.entries.get(*self.indices.get(index)?)
    }

    fn selected_index(&self) -> Option<usize> {
        self.indices
            .iter()
            .position(|&i| self.entries[i].id == self.selected)
    }

    fn reveal_result(&self) {
        if !self.indices.is_empty() {
            self.scroll
                .scroll_to_item(self.selected_index().unwrap_or(0), ScrollStrategy::Nearest);
        }
    }

    fn bookmark(&self, focus: FocusHandle) -> Bookmark {
        Bookmark {
            selected: self.selected.clone(),
            query: self.query_text.clone(),
            scope: self.scope,
            list_offset: self.scroll.0.borrow().base_handle.offset(),
            guide_offset: self.guide_scroll.offset(),
            reading: self.reading,
            focus,
        }
    }

    fn load(&mut self, id: EntryId, cx: &mut Context<Workbench>) {
        self.selected = id;
        self.guide = browser::guide(&self.selected);
        let (name, summary) = header_markdown(self.guide.as_ref());
        self.title.update(cx, |text, cx| text.set_text(&name, cx));
        self.description
            .update(cx, |text, cx| text.set_text(&summary, cx));
        self.examples = example_views(self.guide.as_ref(), cx);
        let markdown = self.guide.as_ref().map(guide_markdown).unwrap_or_default();
        self.text
            .update(cx, |text, cx| text.set_text(&markdown, cx));
        self.guide_scroll.set_offset(Point::default());
        self.copied = None;
    }

    pub(super) fn project_changed(&mut self) {
        self.registry = registry::Search::default();
        if self.origin.take().is_some() {
            self.history.clear();
        }
    }
}

fn package_source(entry: &Entry) -> Option<&'static str> {
    if entry.id.kind != Kind::Package {
        return None;
    }
    let spec = rproj_core::catalog::wally_packages::find(&entry.id.key)?;
    Some(spec.source.split_once('@')?.0)
}

// Guidance is structured plain text. Escape Markdown punctuation instead of
// treating descriptions as executable links, images or markup.
fn literal(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "\\`*_{}[]<>()#+-.!|~".contains(c) {
            out.push('\\');
        }
        if c == '\n' {
            out.push_str("  ");
        }
        out.push(c);
    }
    out
}

fn header_markdown(guide: Option<&Guide>) -> (String, String) {
    guide
        .map(|g| (literal(&g.entry.name), literal(&g.entry.description)))
        .unwrap_or_default()
}

fn example_views(guide: Option<&Guide>, cx: &mut Context<Workbench>) -> Vec<Entity<TextViewState>> {
    guide
        .into_iter()
        .flat_map(|g| &g.examples)
        .map(|example| {
            let markdown = example_markdown(&example.code);
            cx.new(|cx| TextViewState::markdown(&markdown, cx))
        })
        .collect()
}

fn example_markdown(code: &str) -> String {
    // Keep bundled examples literal even if they contain Markdown delimiters.
    let longest = code.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(3.max(longest + 1));
    format!("{fence}\n{code}\n{fence}")
}

fn guide_markdown(guide: &Guide) -> String {
    let mut out = String::new();
    for section in &guide.sections {
        out.push_str(&format!(
            "**{}**\n\n{}\n\n",
            literal(&section.heading),
            literal(&section.text)
        ));
    }
    out
}

impl Workbench {
    pub(super) fn show_catalog(
        &mut self,
        id: Option<EntryId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.browser.leave();
        self.template.visible = false;
        self.saved.visible = false;
        self.setup.visible = false;
        self.settings.visible = false;
        self.project_tool.visible = false;
        self.test_args.visible = false;
        self.upgrade.visible = false;
        self.composition.visible = false;
        self.creation.visible = false;
        self.source.visible = false;
        self.library.visible = true;
        self.package_editor = None;
        self.library.registry = registry::Search::default();
        self.library.origin = None;
        self.library.reading = false;
        self.library.history.clear();
        if let Some(id) = id {
            if let (Some(root), Some(key)) = (&self.project, &self.selected_package) {
                self.library.origin = Some((root.clone(), key.clone(), id.clone()));
            }
            self.library.load(id, cx);
            if let Some(index) = self.library.selected_index() {
                self.library
                    .scroll
                    .scroll_to_item(index, ScrollStrategy::Nearest);
            }
            self.library.reading = true;
            self.library.guide_focus.focus(window, cx);
        } else {
            self.library
                .query
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
        }
        cx.notify();
    }

    fn select_catalog(&mut self, id: EntryId, return_focus: FocusHandle, cx: &mut Context<Self>) {
        if self.library.selected != id || !self.library.reading {
            let bookmark = self.library.bookmark(return_focus);
            self.library.history.push_back(bookmark);
            while self.library.history.len() > HISTORY_LIMIT {
                self.library.history.pop_front();
                self.library.registry.trim_history();
            }
            if id != self.library.selected {
                self.library.load(id, cx);
            }
            self.library.reading = true;
        }
        cx.notify();
    }

    fn catalog_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.package_editor.take().is_some() {
            self.library
                .query
                .read(cx)
                .focus_handle(cx)
                .focus(window, cx);
            cx.notify();
            return;
        }
        if self.registry_back(window, cx) {
            return;
        }
        let Some(bookmark) = self.library.history.pop_back() else {
            if self.library.origin.is_some() {
                self.leave_catalog(Section::Dependencies, window, cx);
            } else if self.library.reading {
                self.library.reading = false;
                self.library.rows_focus.focus(window, cx);
                self.library.reveal_result();
                cx.notify();
            } else {
                self.leave_catalog(self.section, window, cx);
            }
            return;
        };
        self.library.query_text = bookmark.query.clone();
        self.library.scope = bookmark.scope;
        self.library.filter();
        self.library.query.update(cx, |input, cx| {
            input.replace_all(&bookmark.query, window, cx)
        });
        self.library.load(bookmark.selected.clone(), cx);
        // Handles belong to the session, so the returning controls reuse them.
        // Restore synchronously with the selection instead of queuing a callback
        // which could steal focus or overwrite a later user scroll.
        bookmark.focus.focus(window, cx);
        self.library
            .scroll
            .0
            .borrow()
            .base_handle
            .set_offset(bookmark.list_offset);
        // A shorter viewport can put the bookmarked row below the fold. The
        // unmounted list cannot receive a focus event until it is drawn again.
        if bookmark.focus == self.library.rows_focus {
            self.library.reveal_result();
        }
        self.library.guide_scroll.set_offset(bookmark.guide_offset);
        self.library.reading = bookmark.reading;
        cx.notify();
    }

    fn leave_catalog(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(section);
        self.focus.focus(window, cx);
        let origin = self.library.origin.take();
        if let Some((root, key, id)) = origin
            && self.project.as_ref() == Some(&root)
        {
            // A refresh may have reassigned the same realm and alias.
            self.selected_package = None;
            if let Some(snapshot) = self.snapshot.as_ref().filter(|s| s.root == root)
                && let Some(index) = snapshot.packages.iter().position(|p| {
                    workspace::package_key(p) == key
                        && self.catalog_package(p).as_ref() == Some(&id)
                })
            {
                self.selected_package = Some(key);
                if section == Section::Dependencies {
                    self.package_list.reset(snapshot.packages.len());
                    self.package_list.scroll_to(ListOffset {
                        item_ix: index,
                        offset_in_item: px(0.),
                    });
                    self.library.example_focus.focus(window, cx);
                }
            }
        }
        cx.notify();
    }

    fn copy_catalog_example(&mut self, id: &EntryId, index: usize, cx: &mut Context<Self>) {
        if let Some(guide) = &self.library.guide
            && &guide.entry.id == id
            && let Some(example) = guide.examples.get(index)
        {
            cx.write_to_clipboard(ClipboardItem::new_string(example.code.clone()));
            self.library.copied = Some(index);
            cx.notify();
        }
    }

    fn open_catalog_docs(&self, id: &EntryId, index: usize, cx: &App) {
        if let Some(guide) = &self.library.guide
            && &guide.entry.id == id
            && let Some(link) = guide.links.get(index)
        {
            cx.open_url(&link.url);
        }
    }

    pub(super) fn catalog_package(
        &self,
        package: &rproj_core::PackageDependency,
    ) -> Option<EntryId> {
        self.catalog
            .iter()
            .find(|entry| package.package.as_deref() == Some(entry.package.as_str()))
            .map(|entry| EntryId::new(Kind::Package, &entry.key))
    }
}
