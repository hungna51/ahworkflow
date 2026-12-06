//! Workflow tabs: which workflows are open and which one is selected, the
//! workflow list in the left bar, and the empty and error screens (G2 V17).

use std::path::{Path, PathBuf};
use std::process::Command;

use ahw_core::catalog::Entry;
use dioxus::prelude::*;

use crate::run::WorkflowPane;
use crate::strings::t;

/// The open tabs, in opening order, and the selected one. Tabs are workflow folders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabs {
    open: Vec<PathBuf>,
    selected: Option<PathBuf>,
}

/// One tab as drawn: the catalog entry it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub entry: Entry,
    pub selected: bool,
}

impl Tabs {
    /// Selects the tab for `dir`, adding it only when it is not open yet.
    pub fn open(&mut self, dir: PathBuf) {
        if !self.open.contains(&dir) {
            self.open.push(dir.clone());
        }
        self.selected = Some(dir);
    }

    /// Closes the tab for `dir`. Closing the selected tab selects the one that
    /// took its place, or the last one when it was the rightmost.
    pub fn close(&mut self, dir: &Path) {
        let Some(i) = self.open.iter().position(|d| d == dir) else {
            return;
        };
        self.open.remove(i);
        if self.selected.as_deref() == Some(dir) {
            self.selected = self.open.get(i).or_else(|| self.open.last()).cloned();
        }
    }

    /// The open tabs as `settings.json` keeps them: folder names, in tab order.
    pub fn folders(&self) -> Vec<String> {
        self.open
            .iter()
            .filter_map(|d| d.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect()
    }

    /// Reopens the tabs saved as `folders` under `root`, in order, skipping workflows the
    /// catalog no longer lists. The first one is selected (G2 V37).
    pub fn restore(root: &Path, folders: &[String], catalog: &[Entry]) -> Self {
        let mut tabs = Self::default();
        for dir in folders.iter().map(|f| root.join(f)) {
            if catalog.iter().any(|e| e.dir == dir) {
                tabs.open(dir);
            }
        }
        tabs.selected = tabs.open.first().cloned();
        tabs
    }

    /// The open tabs that the catalog still lists, named as the catalog names them.
    pub fn list(&self, catalog: &[Entry]) -> Vec<Tab> {
        self.open
            .iter()
            .filter_map(|d| catalog.iter().find(|e| &e.dir == d))
            .map(|e| Tab {
                entry: e.clone(),
                selected: self.selected.as_ref() == Some(&e.dir),
            })
            .collect()
    }
}

/// Opens a folder for the user; tests pass a fake.
pub trait OpenFolder {
    fn open_folder(&self, dir: &Path);
}

/// The system file manager.
pub struct SystemOpener;

impl OpenFolder for SystemOpener {
    fn open_folder(&self, dir: &Path) {
        open_folder(dir);
    }
}

/// Opens `dir` in the system file manager.
pub fn open_folder(dir: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = Command::new(program).arg(dir).spawn() {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("{program} {}: {e}", dir.display());
    }
}

/// The workflows of the catalog, one button each, under the left bar's Workflow item.
#[component]
pub fn WorkflowList(
    entries: Vec<Entry>,
    on_open: EventHandler<PathBuf>,
    on_create: EventHandler<()>,
    on_import: EventHandler<()>,
    on_rename: EventHandler<Entry>,
    on_delete: EventHandler<Entry>,
) -> Element {
    let small = "rounded px-1 text-xs text-[var(--text-muted)] hover:text-[var(--text)]";
    rsx! {
        div { class: "mt-1 flex gap-1",
            button { class: small, r#type: "button", "data-role": "list-create",
                onclick: move |_| on_create.call(()), "+ " {t("list.create")}
            }
            button { class: small, r#type: "button", "data-role": "list-import",
                onclick: move |_| on_import.call(()), {t("list.import")}
            }
        }
        ul { class: "mt-1 space-y-0.5", "aria-label": t("workflow.list.label"),
            {entries.iter().map(|e| {
                let dir = e.dir.clone();
                let (for_rename, for_delete) = (e.clone(), e.clone());
                rsx! {
                    li { key: "{e.dir.display()}", class: "flex items-center",
                        button {
                            class: "min-w-0 flex-1 truncate rounded px-2 py-1 text-left text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                            r#type: "button",
                            "data-role": "catalog-item",
                            onclick: move |_| on_open.call(dir.clone()),
                            {e.name.as_str()}
                        }
                        button { class: small, r#type: "button", "data-role": "rename-workflow",
                            title: t("list.rename"),
                            "aria-label": format!("{} {}", t("list.rename"), e.name),
                            onclick: move |_| on_rename.call(for_rename.clone()),
                            svg { width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true", path { d: "M12 20h9" } path { d: "M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" } }
                        }
                        button { class: small, r#type: "button", "data-role": "delete-workflow",
                            title: t("list.delete"),
                            "aria-label": format!("{} {}", t("list.delete"), e.name),
                            onclick: move |_| on_delete.call(for_delete.clone()),
                            svg { width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true", path { d: "M3 6h18" } path { d: "M8 6V4h8v2" } path { d: "M19 6l-1 14H6L5 6" } }
                        }
                    }
                }
            })}
        }
    }
}

/// The workspace: tab bar and the selected tab's content, or the empty screen
/// when the catalog has no workflow.
#[component]
pub fn Workspace(
    entries: Vec<Entry>,
    tabs: Tabs,
    grid: bool,
    on_open: EventHandler<PathBuf>,
    on_close: EventHandler<PathBuf>,
    on_create: EventHandler<()>,
    on_import: EventHandler<()>,
) -> Element {
    if entries.is_empty() {
        return rsx! { NoWorkflows { on_create, on_import } };
    }
    let list = tabs.list(&entries);
    let selected = list
        .iter()
        .find(|tab| tab.selected)
        .map(|tab| tab.entry.clone());
    rsx! {
        div {
            class: "flex h-9 shrink-0 border-b border-[var(--border-c)] bg-[var(--surface)]",
            role: "tablist",
            "aria-label": t("tabs.label"),
            {list.iter().map(|tab| {
                let (open_dir, close_dir) = (tab.entry.dir.clone(), tab.entry.dir.clone());
                let chosen = if tab.selected { "true" } else { "false" };
                rsx! {
                    div {
                        key: "{tab.entry.dir.display()}",
                        class: "flex items-center border-r border-[var(--border-c)] text-sm",
                        button {
                            class: "px-3 py-1.5 text-[var(--text)]",
                            r#type: "button",
                            role: "tab",
                            "aria-selected": chosen,
                            "data-role": "tab",
                            onclick: move |_| on_open.call(open_dir.clone()),
                            {tab.entry.name.as_str()}
                        }
                        button {
                            class: "rounded p-1 text-[var(--text-muted)] hover:text-[var(--text)]",
                            r#type: "button",
                            title: t("tab.close"),
                            "aria-label": format!("{} {}", t("tab.close"), tab.entry.name),
                            "data-role": "tab-close",
                            onclick: move |_| on_close.call(close_dir.clone()),
                            "×"
                        }
                    }
                }
            })}
        }
        match selected {
            Some(entry) if entry.error.is_some() => rsx! { ErrorCard { entry } },
            Some(entry) => rsx! {
                WorkflowPane { key: "{entry.dir.display()}", dir: entry.dir, grid }
            },
            None => rsx! {
                div { class: "flex flex-1 items-center justify-center text-[var(--text-muted)]",
                    {t("workspace.empty")}
                }
            },
        }
    }
}

/// No workflow in the catalog yet.
#[component]
fn NoWorkflows(on_create: EventHandler<()>, on_import: EventHandler<()>) -> Element {
    rsx! {
        div {
            class: "flex flex-1 flex-col items-center justify-center gap-3",
            "data-role": "no-workflows",
            p { class: "text-[var(--text-muted)]", {t("empty.title")} }
            div { class: "flex gap-2",
                button {
                    class: "rounded bg-[var(--accent-c)] px-3 py-1.5 text-sm text-[var(--accent-fg)]",
                    r#type: "button",
                    "data-role": "create-workflow",
                    onclick: move |_| on_create.call(()),
                    {t("empty.create")}
                }
                button {
                    class: "rounded border border-[var(--border-c)] px-3 py-1.5 text-sm hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "import-workflow",
                    onclick: move |_| on_import.call(()),
                    {t("empty.import")}
                }
            }
        }
    }
}

/// A workflow that cannot be opened: why, where, and a way to the folder. No Run button.
#[component]
fn ErrorCard(entry: Entry) -> Element {
    let dir = entry.dir.clone();
    rsx! {
        div { class: "flex flex-1 items-center justify-center p-6",
            div {
                class: "w-full max-w-xl rounded border border-[var(--err)] bg-[var(--surface)] p-4 text-sm",
                role: "alert",
                "data-role": "error-card",
                h2 { class: "mb-2 font-semibold text-[var(--err)]", {t("error.title")} }
                p { "data-role": "error-reason",
                    span { class: "text-[var(--text-muted)]", {t("error.reason")} ": " }
                    {entry.error.as_deref().unwrap_or_default()}
                }
                p { class: "mt-1", "data-role": "error-path",
                    span { class: "text-[var(--text-muted)]", {t("error.path")} ": " }
                    {entry.dir.display().to_string()}
                }
                button {
                    class: "mt-3 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "open-folder",
                    onclick: move |_| open_folder(&dir),
                    {t("error.open_folder")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::catalog;

    /// A catalog on disk with workflows named `names`, in that order.
    fn catalog_of(names: &[&str]) -> (tempfile::TempDir, Vec<Entry>) {
        let dir = tempfile::tempdir().unwrap();
        for n in names {
            catalog::create(dir.path(), n).unwrap();
        }
        let entries = catalog::list(dir.path()).unwrap();
        (dir, entries)
    }

    fn names(tabs: &Tabs, entries: &[Entry]) -> Vec<(String, bool)> {
        tabs.list(entries)
            .into_iter()
            .map(|t| (t.entry.name, t.selected))
            .collect()
    }

    // Event handlers can only be built inside a runtime, so the parts render under a VirtualDom.
    #[component]
    fn Page(entries: Vec<Entry>, tabs: Tabs) -> Element {
        rsx! {
            Workspace { entries, tabs, grid: true, on_open: |_| {}, on_close: |_| {}, on_create: |_| {}, on_import: |_| {} }
        }
    }

    #[component]
    fn List(entries: Vec<Entry>) -> Element {
        rsx! {
            WorkflowList {
                entries,
                on_open: |_| {},
                on_create: |_| {},
                on_import: |_| {},
                on_rename: |_| {},
                on_delete: |_| {},
            }
        }
    }

    fn render<P: Clone + 'static>(app: fn(P) -> Element, props: P) -> String {
        let mut dom = VirtualDom::new_with_props(app, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn html(entries: Vec<Entry>, tabs: Tabs) -> String {
        render(Page, PageProps { entries, tabs })
    }

    #[test]
    fn v17_01_tabs_are_named_by_the_catalog_open_selects_close_picks_a_neighbour() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta", "Gamma"]);
        let dir = |i: usize| entries[i].dir.clone();
        let mut tabs = Tabs::default();
        assert!(names(&tabs, &entries).is_empty());

        for i in 0..3 {
            tabs.open(dir(i));
        }
        assert_eq!(
            names(&tabs, &entries),
            [
                ("Alpha".into(), false),
                ("Beta".into(), false),
                ("Gamma".into(), true)
            ]
        );

        // Opening an open workflow selects it (V17-04 covers the count).
        tabs.open(dir(0));
        assert_eq!(names(&tabs, &entries)[0], ("Alpha".into(), true));

        // Closing a tab that is not selected keeps the selection.
        tabs.close(&dir(2));
        assert_eq!(
            names(&tabs, &entries),
            [("Alpha".into(), true), ("Beta".into(), false)]
        );

        // Closing the selected tab selects the one that took its place.
        tabs.close(&dir(0));
        assert_eq!(names(&tabs, &entries), [("Beta".into(), true)]);

        // The rightmost one falls back to its left neighbour.
        tabs.open(dir(2));
        tabs.close(&dir(2));
        assert_eq!(names(&tabs, &entries), [("Beta".into(), true)]);

        tabs.close(&dir(1));
        assert!(names(&tabs, &entries).is_empty());
        tabs.close(&dir(1)); // closing a closed tab does nothing
    }

    #[test]
    fn v17_01_the_left_bar_lists_every_catalog_workflow() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let h = render(List, ListProps { entries });
        assert_eq!(h.matches("data-role=\"catalog-item\"").count(), 2);
        assert!(h.contains("Alpha") && h.contains("Beta"));
    }

    #[test]
    fn v18_the_left_bar_offers_create_import_and_per_workflow_rename_delete() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let h = render(List, ListProps { entries });
        assert_eq!(h.matches("data-role=\"list-create\"").count(), 1);
        assert_eq!(h.matches("data-role=\"list-import\"").count(), 1);
        assert_eq!(h.matches("data-role=\"rename-workflow\"").count(), 2);
        assert_eq!(h.matches("data-role=\"delete-workflow\"").count(), 2);
        for name in ["Alpha", "Beta"] {
            let rename = format!("aria-label=\"{} {name}\"", t("list.rename"));
            let delete = format!("aria-label=\"{} {name}\"", t("list.delete"));
            assert!(h.contains(&rename) && h.contains(&delete), "{name}");
        }
        // DESIGN.md: thin inline icons, not text glyphs or emoji.
        assert_eq!(h.matches("<svg").count(), 4);
        assert!(!h.contains('✎') && !h.contains('🗑'));
    }

    #[test]
    fn v17_01_the_tab_bar_marks_the_selected_tab_and_labels_each_close_button() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let mut tabs = Tabs::default();
        tabs.open(entries[0].dir.clone());
        tabs.open(entries[1].dir.clone());
        let h = html(entries, tabs);
        assert!(h.contains("role=\"tablist\""));
        assert_eq!(h.matches(" role=\"tab\"").count(), 2);
        assert_eq!(h.matches("aria-selected=\"true\"").count(), 1);
        assert!(h.contains(&format!("aria-label=\"{} Beta\"", t("tab.close"))));
    }

    #[test]
    fn v17_02_no_workflow_shows_create_and_import_buttons() {
        let h = html(Vec::new(), Tabs::default());
        for role in ["create-workflow", "import-workflow"] {
            let at = h.find(&format!("data-role=\"{role}\"")).expect(role);
            assert!(h[..at].rfind("<button").is_some(), "{role} is a button");
        }
        assert!(h.contains(t("empty.create")) && h.contains(t("empty.import")));
        assert!(!h.contains("role=\"tablist\""));
    }

    #[test]
    fn v17_03_a_broken_workflow_shows_reason_path_open_folder_and_no_run_button() {
        let broken = Entry {
            dir: PathBuf::from("workflows/broken"),
            name: "broken".into(),
            blocks: 0,
            error: Some("schema_version 99 is newer than 1".into()),
        };
        let mut tabs = Tabs::default();
        tabs.open(broken.dir.clone());
        let h = html(vec![broken.clone()], tabs);

        let card = &h[h.find("data-role=\"error-card\"").expect("error card")..];
        assert!(card.contains("schema_version 99 is newer than 1"), "reason");
        assert!(card.contains(&broken.dir.display().to_string()), "path");
        assert!(card.contains("data-role=\"open-folder\""));
        assert!(card.contains(t("error.open_folder")));
        assert!(
            !h.contains("data-role=\"run\"") && !h.contains("Chạy"),
            "no Run"
        );
    }

    #[test]
    fn v17_04_opening_the_same_workflow_twice_keeps_one_tab() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let mut tabs = Tabs::default();
        for i in [0, 1, 0, 0] {
            tabs.open(entries[i].dir.clone());
        }
        assert_eq!(
            names(&tabs, &entries),
            [("Alpha".into(), true), ("Beta".into(), false)]
        );
    }

    #[test]
    fn v37_03_tabs_come_back_in_order_and_a_deleted_workflow_is_skipped() {
        let (dir, entries) = catalog_of(&["Alpha", "Beta", "Gamma"]);
        let mut tabs = Tabs::default();
        for i in [2, 0, 1] {
            tabs.open(entries[i].dir.clone());
        }
        let saved = tabs.folders();
        assert_eq!(saved.len(), 3);

        // Beta is deleted while the app is closed.
        std::fs::remove_dir_all(&entries[1].dir).unwrap();
        let entries = catalog::list(dir.path()).unwrap();
        let back = Tabs::restore(dir.path(), &saved, &entries);
        assert_eq!(
            names(&back, &entries),
            [("Gamma".into(), true), ("Alpha".into(), false)]
        );
        assert_eq!(back.folders(), [saved[0].clone(), saved[1].clone()]);
        assert_eq!(Tabs::restore(dir.path(), &[], &entries), Tabs::default());
    }
}
