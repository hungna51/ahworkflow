//! Workflow tabs: which workflows are open and which one is selected, the tab bar with its
//! + and ⋯ menus, and the empty and error screens (G2 V17, G2c).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use ahw_core::catalog::Entry;
use dioxus::prelude::*;

use ahw_core::context::Context;

use crate::model_cost::ModelCost;
use crate::run::{Hosts, PaneHost, WorkflowPane};
use crate::strings::t;

/// The open tabs, in opening order, and the selected one. Tabs are workflow folders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabs {
    open: Vec<PathBuf>,
    selected: Option<PathBuf>,
}

/// What a workflow tab shows (G4 spec C14).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Diagram,
    Models,
}

/// The view of each workflow tab; a workflow not listed is on its diagram.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Views(HashMap<PathBuf, View>);

impl Views {
    pub fn of(&self, dir: &Path) -> View {
        self.0.get(dir).copied().unwrap_or_default()
    }

    pub fn set(&mut self, dir: &Path, view: View) {
        self.0.insert(dir.to_owned(), view);
    }
}

/// The row under the workflow tabs: "Sơ đồ luồng" and "Model & Chi phí". No "Quản lý" tab and no
/// ••• button of the prototype: nothing stands behind them.
#[component]
pub fn ViewTabs(view: View, on_select: EventHandler<View>) -> Element {
    rsx! {
        div {
            class: "flex shrink-0 items-center gap-5 overflow-x-auto border-b border-[var(--border-c)] bg-[var(--surface)] px-3",
            role: "tablist",
            "aria-label": t("view.label"),
            "data-role": "view-tabs",
            for (this, name, key) in [(View::Diagram, "diagram", "view.diagram"), (View::Models, "models", "view.models")] {
                button {
                    key: "{name}",
                    class: if view == this {
                        "whitespace-nowrap border-b-2 border-[var(--accent-c)] py-2 text-xs font-medium text-[var(--accent-c)]"
                    } else {
                        "whitespace-nowrap border-b-2 border-transparent py-2 text-xs text-[var(--text-muted)] hover:text-[var(--text)]"
                    },
                    r#type: "button",
                    role: "tab",
                    "aria-selected": (view == this).to_string(),
                    "data-role": "view-tab",
                    "data-view": name,
                    onclick: move |_| on_select.call(this),
                    {t(key)}
                }
            }
        }
    }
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

    /// Opens a file with the program the system has for it. The system file manager does this
    /// for a file as it does for a folder, so that is the default.
    fn open_file(&self, path: &Path) {
        self.open_folder(path);
    }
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

/// The workflows of the catalog, one button each, with Create and Import above them: the body
/// of the tab bar's + menu. With `on_rename` and `on_delete`, each workflow also gets
/// a Rename and a Delete button.
#[component]
pub fn WorkflowList(
    entries: Vec<Entry>,
    on_open: EventHandler<PathBuf>,
    on_create: EventHandler<()>,
    on_import: EventHandler<()>,
    on_rename: Option<EventHandler<Entry>>,
    on_delete: Option<EventHandler<Entry>>,
) -> Element {
    let small = "rounded px-1 text-xs text-[var(--text-muted)] hover:text-[var(--text)]";
    let action = "block w-full whitespace-nowrap rounded px-2 py-1 text-left text-[var(--text)] hover:bg-[var(--hover-bg)]";
    rsx! {
        div { class: "border-b border-[var(--border-c)] pb-1",
            button { class: action, r#type: "button", "data-role": "list-create",
                onclick: move |_| on_create.call(()), "+ " {t("list.create")}
            }
            button { class: action, r#type: "button", "data-role": "list-import",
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
                        if let Some(on_rename) = on_rename {
                            button { class: small, r#type: "button", "data-role": "rename-workflow",
                                title: t("list.rename"),
                                "aria-label": format!("{} {}", t("list.rename"), e.name),
                                onclick: move |_| on_rename.call(for_rename.clone()),
                                svg { width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true", path { d: "M12 20h9" } path { d: "M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" } }
                            }
                        }
                        if let Some(on_delete) = on_delete {
                            button { class: small, r#type: "button", "data-role": "delete-workflow",
                                title: t("list.delete"),
                                "aria-label": format!("{} {}", t("list.delete"), e.name),
                                onclick: move |_| on_delete.call(for_delete.clone()),
                                svg { width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true", path { d: "M3 6h18" } path { d: "M8 6V4h8v2" } path { d: "M19 6l-1 14H6L5 6" } }
                            }
                        }
                    }
                }
            })}
        }
    }
}

/// Which menu of the tab bar is open: the + menu, or the ⋯ menu of one tab. Never both.
#[derive(Debug, Clone, Default, PartialEq)]
enum Menu {
    #[default]
    Closed,
    Add,
    Tab(PathBuf),
}

impl Menu {
    /// The menu after its button is pressed: pressing it again closes it, another one replaces it.
    fn toggled(self, pressed: Menu) -> Menu {
        if self == pressed {
            Menu::Closed
        } else {
            pressed
        }
    }

    /// The menu after a key press; `key` is the DOM `KeyboardEvent.key`.
    fn on_key(self, key: &str) -> Menu {
        if key == "Escape" { Menu::Closed } else { self }
    }
}

/// The ⋯ menu of one tab: Rename and Delete (Delete asks first, then moves the folder to the
/// Recycle Bin: dialogs.rs).
#[component]
fn TabMenu(
    entry: Entry,
    on_rename: EventHandler<Entry>,
    on_delete: EventHandler<Entry>,
) -> Element {
    let item = "block w-full rounded px-2 py-1 text-left hover:bg-[var(--hover-bg)]";
    let (for_rename, for_delete) = (entry.clone(), entry.clone());
    rsx! {
        div {
            class: "absolute left-0 top-full z-20 mt-1 min-w-32 focus-visible:outline-none rounded border border-[var(--border-c)] bg-[var(--surface)] p-1 text-sm shadow",
            role: "menu",
            tabindex: "-1",
            "data-role": "tab-menu",
            onmounted: move |e| async move {
                // So Esc reaches the tab bar even when the pointer opened the menu.
                let _ = e.set_focus(true).await;
            },
            button { class: item, r#type: "button", role: "menuitem", "data-role": "rename-workflow",
                "aria-label": format!("{} {}", t("list.rename"), entry.name),
                onclick: move |_| on_rename.call(for_rename.clone()),
                {t("list.rename")}
            }
            button { class: item, r#type: "button", role: "menuitem", "data-role": "delete-workflow",
                "aria-label": format!("{} {}", t("list.delete"), entry.name),
                onclick: move |_| on_delete.call(for_delete.clone()),
                {t("list.delete")}
            }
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
    on_rename: Option<EventHandler<Entry>>,
    on_delete: Option<EventHandler<Entry>>,
    /// The views the tabs start on (the app starts with none).
    #[props(default)]
    views: Views,
) -> Element {
    let mut menu = use_signal(Menu::default);
    let mut views = use_signal(|| views);
    if entries.is_empty() {
        return rsx! { NoWorkflows { on_create, on_import } };
    }
    let list = tabs.list(&entries);
    let selected = list
        .iter()
        .find(|tab| tab.selected)
        .map(|tab| tab.entry.clone());
    let dot = "rounded p-0.5 text-[var(--text-muted)] hover:text-[var(--text)]";
    // Every choice in a menu closes it first.
    let then_close = move |f: EventHandler<Entry>| {
        move |e: Entry| {
            menu.set(Menu::Closed);
            f.call(e);
        }
    };
    rsx! {
        div {
            class: "relative z-10 flex shrink-0 flex-wrap items-end gap-1 border-b border-[var(--border-c)] bg-[var(--bg)] px-3 pt-2",
            onkeydown: move |e| {
                let next = menu().on_key(&e.key().to_string());
                if next != *menu.peek() {
                    menu.set(next);
                }
            },
            div { class: "flex flex-wrap items-end gap-1", role: "tablist", "aria-label": t("tabs.label"),
                {list.iter().map(|tab| {
                    let (open_dir, close_dir) = (tab.entry.dir.clone(), tab.entry.dir.clone());
                    let (more_dir, shown_dir) = (tab.entry.dir.clone(), tab.entry.dir.clone());
                    let chosen = if tab.selected { "true" } else { "false" };
                    let is_open = menu() == Menu::Tab(shown_dir);
                    let card_style = if tab.selected {
                        "margin-bottom:-1px; border-bottom:1px solid var(--surface);"
                    } else {
                        ""
                    };
                    rsx! {
                        div {
                            key: "{tab.entry.dir.display()}",
                            class: if tab.selected {
                                "relative z-20 inline-flex items-center gap-1 rounded-t-lg border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-2 text-[var(--text)] transition-colors"
                            } else {
                                "relative inline-flex items-center gap-1 rounded-t-lg border border-b-0 border-[var(--border-c)] bg-[var(--surface-2)] px-2.5 py-1.5 text-[var(--text-muted)] transition-colors hover:text-[var(--text)]"
                            },
                            style: "{card_style}",
                            button {
                                class: if tab.selected { "whitespace-nowrap pl-1 pr-1 text-xs font-semibold" } else { "whitespace-nowrap pl-1 pr-1 text-xs font-medium" },
                                r#type: "button",
                                role: "tab",
                                "aria-selected": chosen,
                                "data-role": "tab",
                                onclick: move |_| on_open.call(open_dir.clone()),
                                {tab.entry.name.as_str()}
                            }
                            button {
                                class: dot,
                                r#type: "button",
                                title: t("tab.more"),
                                "aria-label": format!("{} {}", t("tab.more"), tab.entry.name),
                                "aria-haspopup": "menu",
                                "aria-expanded": is_open.to_string(),
                                "data-role": "tab-more",
                                onclick: move |_| {
                                    let now = menu();
                                    menu.set(now.toggled(Menu::Tab(more_dir.clone())));
                                },
                                svg { width: "14", height: "14", view_box: "0 0 24 24", fill: "currentColor", "aria-hidden": "true",
                                    circle { cx: "5", cy: "12", r: "1.8" }
                                    circle { cx: "12", cy: "12", r: "1.8" }
                                    circle { cx: "19", cy: "12", r: "1.8" }
                                }
                            }
                            button {
                                class: "pr-1 text-xs text-[var(--text-muted)] hover:text-[var(--err)]",
                                r#type: "button",
                                title: t("tab.close"),
                                "aria-label": format!("{} {}", t("tab.close"), tab.entry.name),
                                "data-role": "tab-close",
                                onclick: move |_| on_close.call(close_dir.clone()),
                                "×"
                            }
                            if is_open {
                                div {
                                    class: "fixed inset-0 z-10",
                                    "data-role": "menu-backdrop",
                                    onclick: move |_| menu.set(Menu::Closed),
                                }
                                TabMenu {
                                    entry: tab.entry.clone(),
                                    on_rename: then_close(on_rename.unwrap_or_default()),
                                    on_delete: then_close(on_delete.unwrap_or_default()),
                                }
                            }
                        }
                    }
                })}
            }
            div { class: "relative mb-1 ml-1 flex shrink-0 items-center",
                button {
                    class: "flex h-7 w-7 items-center justify-center rounded-md border border-[var(--border-c)] bg-[var(--surface-2)] text-sm font-medium text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                    r#type: "button",
                    title: t("tab.add"),
                    "aria-label": t("tab.add"),
                    "aria-haspopup": "menu",
                    "aria-expanded": (menu() == Menu::Add).to_string(),
                    "data-role": "tab-add",
                    onclick: move |_| {
                        let now = menu();
                        menu.set(now.toggled(Menu::Add));
                    },
                    svg { width: "14", height: "14", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", "aria-hidden": "true",
                        path { d: "M12 5v14M5 12h14" }
                    }
                }
                if menu() == Menu::Add {
                    div {
                        class: "fixed inset-0 z-10",
                        "data-role": "menu-backdrop",
                        onclick: move |_| menu.set(Menu::Closed),
                    }
                    div {
                        class: "absolute left-0 top-full z-20 mt-1 min-w-48 max-h-96 overflow-y-auto focus-visible:outline-none rounded border border-[var(--border-c)] bg-[var(--surface)] p-1 text-sm shadow",
                        tabindex: "-1",
                        "data-role": "add-menu",
                        onmounted: move |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        WorkflowList {
                            entries: entries.clone(),
                            on_open: move |dir| {
                                menu.set(Menu::Closed);
                                on_open.call(dir);
                            },
                            on_create: move |()| {
                                menu.set(Menu::Closed);
                                on_create.call(());
                            },
                            on_import: move |()| {
                                menu.set(Menu::Closed);
                                on_import.call(());
                            },
                        }
                    }
                }
            }
        }
        match selected {
            Some(entry) if entry.error.is_some() => rsx! { ErrorCard { entry } },
            Some(entry) => {
                let view = views.read().of(&entry.dir);
                let dir = entry.dir.clone();
                rsx! {
                    Screen {
                        key: "{entry.dir.display()}",
                        dir: entry.dir,
                        grid,
                        name: entry.name,
                        view,
                        on_select: move |v| views.write().set(&dir, v),
                    }
                }
            }
            None => rsx! {
                div { class: "flex flex-1 items-center justify-center text-[var(--text-muted)]",
                    {t("workspace.empty")}
                }
            },
        }
    }
}

/// An open workflow: the view row, then the diagram or the "Model & Chi phí" tab. It takes
/// the workflow's host first, as the pane does: the tab refuses a change while another process
/// runs the workflow.
#[component]
fn Screen(
    dir: PathBuf,
    grid: bool,
    name: String,
    view: View,
    on_select: EventHandler<View>,
) -> Element {
    let hosts = use_context::<Hosts>();
    let ctx = use_context::<Context>();
    let host = use_hook(|| hosts.get(&dir, ctx));
    use_context_provider(|| PaneHost(host));
    rsx! {
        ViewTabs { view, on_select }
        match view {
            View::Diagram => rsx! { WorkflowPane { dir, grid, name } },
            View::Models => rsx! { ModelCost { dir } },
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

    /// The body of the + menu, as the menu draws it.
    #[component]
    fn List(entries: Vec<Entry>) -> Element {
        rsx! {
            WorkflowList { entries, on_open: |_| {}, on_create: |_| {}, on_import: |_| {} }
        }
    }

    /// The ⋯ menu of the first catalog entry.
    #[component]
    fn One(entry: Entry) -> Element {
        rsx! {
            TabMenu { entry, on_rename: |_| {}, on_delete: |_| {} }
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

    /// G2c: the list lives in the + menu of the tab bar, no longer in the left bar.
    #[test]
    fn v17_01_the_left_bar_lists_every_catalog_workflow() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let h = render(List, ListProps { entries });
        assert_eq!(h.matches("data-role=\"catalog-item\"").count(), 2);
        assert!(h.contains("Alpha") && h.contains("Beta"));
    }

    /// G2c: Create and Import are in the + menu; Rename and Delete are in the ⋯ menu of each tab.
    #[test]
    fn v18_the_left_bar_offers_create_import_and_per_workflow_rename_delete() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let h = render(
            List,
            ListProps {
                entries: entries.clone(),
            },
        );
        assert_eq!(h.matches("data-role=\"list-create\"").count(), 1);
        assert_eq!(h.matches("data-role=\"list-import\"").count(), 1);
        assert!(h.contains(t("list.create")) && h.contains(t("list.import")));
        // Rename and Delete are not in the + menu.
        assert!(!h.contains("rename-workflow") && !h.contains("delete-workflow"));

        for name in ["Alpha", "Beta"] {
            let entry = entries.iter().find(|e| e.name == name).unwrap().clone();
            let h = render(One, OneProps { entry });
            assert!(h.contains("role=\"menu\""));
            assert_eq!(h.matches("data-role=\"rename-workflow\"").count(), 1);
            assert_eq!(h.matches("data-role=\"delete-workflow\"").count(), 1);
            let rename = format!("aria-label=\"{} {name}\"", t("list.rename"));
            let delete = format!("aria-label=\"{} {name}\"", t("list.delete"));
            assert!(h.contains(&rename) && h.contains(&delete), "{name}");
            assert!(!h.contains('✎') && !h.contains('🗑'));
        }
    }

    /// T-07: the tab bar ends with a named + button; the menu is closed until it is pressed.
    #[test]
    fn t07_the_tab_bar_has_a_named_add_button_with_a_closed_menu() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let mut tabs = Tabs::default();
        tabs.open(entries[0].dir.clone());
        let h = html(entries, tabs);
        let at = h.find("data-role=\"tab-add\"").expect("+ button");
        let button = &h[h[..at].rfind("<button").expect("a button")..at];
        assert!(button.contains(&format!("aria-label=\"{}\"", t("tab.add"))));
        assert!(button.contains("aria-expanded=\"false\""));
        // After the last tab, and not itself a tab.
        assert!(h.rfind("data-role=\"tab\"").unwrap() < at);
        assert_eq!(h.matches(" role=\"tab\"").count(), 1);
        assert!(!h.contains("data-role=\"add-menu\"") && !h.contains("menu-backdrop"));
        // The menu offers what the left bar used to.
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let menu = render(List, ListProps { entries });
        for want in ["Alpha", "Beta", t("list.create"), t("list.import")] {
            assert!(menu.contains(want), "{want}");
        }
    }

    /// T-07: pressing + opens the menu, pressing it again, Esc, or a click outside closes it.
    #[test]
    fn t07_add_menu_opens_and_closes_on_press_esc_and_outside_click() {
        let alpha = PathBuf::from("alpha");
        assert_eq!(Menu::Closed.toggled(Menu::Add), Menu::Add);
        assert_eq!(Menu::Add.toggled(Menu::Add), Menu::Closed);
        assert_eq!(Menu::Add.on_key("Escape"), Menu::Closed);
        assert_eq!(Menu::Add.on_key("a"), Menu::Add);
        assert_eq!(Menu::Closed.on_key("Escape"), Menu::Closed);
        // One menu at a time.
        assert_eq!(
            Menu::Add.toggled(Menu::Tab(alpha.clone())),
            Menu::Tab(alpha)
        );
    }

    /// T-08: the menu's Create and Import are the very buttons the left bar had (same roles,
    /// same handlers: main.rs passes the same `create` and `import` to the menu and the empty screen).
    #[test]
    fn t08_create_and_import_in_the_menu_keep_the_roles_of_the_old_buttons() {
        let (_dir, entries) = catalog_of(&["Alpha"]);
        let h = render(List, ListProps { entries });
        for (role, label) in [
            ("list-create", t("list.create")),
            ("list-import", t("list.import")),
        ] {
            let at = h.find(&format!("data-role=\"{role}\"")).expect(role);
            assert!(h[..at].rfind("<button").is_some(), "{role} is a button");
            assert!(h[at..].contains(label), "{role} says {label}");
        }
    }

    /// T-09: every tab has a ⋯ button naming its workflow; its menu has Rename and Delete.
    #[test]
    fn t09_every_tab_has_a_more_button_with_rename_and_delete() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let mut tabs = Tabs::default();
        for e in &entries {
            tabs.open(e.dir.clone());
        }
        let h = html(entries.clone(), tabs);
        assert_eq!(h.matches("data-role=\"tab-more\"").count(), 2);
        for name in ["Alpha", "Beta"] {
            assert!(
                h.contains(&format!("aria-label=\"{} {name}\"", t("tab.more"))),
                "{name}"
            );
        }
        assert_eq!(
            h.matches("aria-expanded=\"false\"").count(),
            3,
            "2 tabs and +"
        );
        // ⋯ is an icon, as DESIGN.md wants, not a text glyph.
        assert!(!h.contains('⋯') && !h.contains("..."));

        let menu = render(
            One,
            OneProps {
                entry: entries[0].clone(),
            },
        );
        let delete = &menu[menu.find("data-role=\"delete-workflow\"").unwrap()..];
        assert!(delete.contains(t("list.delete")));
        assert!(menu.contains(t("list.rename")));
    }

    /// T-09: opening ⋯ on one tab closes the one of another tab; the menu knows which tab it is.
    #[test]
    fn t09_one_tab_menu_at_a_time() {
        let (a, b) = (PathBuf::from("a"), PathBuf::from("b"));
        let open = Menu::Closed.toggled(Menu::Tab(a.clone()));
        assert_eq!(open.clone().toggled(Menu::Tab(b.clone())), Menu::Tab(b));
        assert_eq!(open.toggled(Menu::Tab(a)), Menu::Closed);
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

    /// QA gap: the + menu lists every workflow, so on a 640 px window with many workflows it
    /// must scroll inside itself. The left bar's list used to (`overflow-auto`); a menu that
    /// grows past the window pushes the page up and hides the last workflows.
    #[test]
    fn qa_the_add_menu_scrolls_inside_itself_when_the_catalog_is_long() {
        let src = include_str!("tabs.rs");
        let at = src.find("\"data-role\": \"add-menu\"").expect("add menu");
        let class = src[..at].rsplit("class: \"").next().unwrap();
        let class = &class[..class.find('"').unwrap()];
        assert!(class.contains("overflow-y-auto"), "menu class: {class}");
        assert!(class.contains("max-h-"), "menu class: {class}");
    }

    // G4 T15 (A-22): the row under the workflow tabs that switches a workflow between its
    // diagram and its "Model & Chi phí" tab.

    #[component]
    fn ViewRow(view: View) -> Element {
        rsx! { ViewTabs { view, on_select: |_| {} } }
    }

    fn row(view: View) -> String {
        render(ViewRow, ViewRowProps { view })
    }

    #[test]
    fn a22_01_the_row_has_the_two_tabs_and_marks_the_selected_one() {
        for (view, on) in [(View::Diagram, "diagram"), (View::Models, "models")] {
            let h = row(view);
            assert!(h.contains("role=\"tablist\""), "{h}");
            assert!(
                h.contains("Sơ đồ luồng") && h.contains("Model &#38; Chi phí"),
                "{h}"
            );
            assert_eq!(h.matches("data-role=\"view-tab\"").count(), 2, "{h}");
            assert_eq!(h.matches("aria-selected=\"true\"").count(), 1, "{h}");
            let selected = &h[..h.find("aria-selected=\"true\"").unwrap()];
            let from = selected.rfind("<button").unwrap();
            let tab = &h[from..from + h[from..].find("</button>").unwrap()];
            assert!(tab.contains(&format!("data-view=\"{on}\"")), "{tab}");
        }
    }

    #[test]
    fn a22_02_there_is_no_manage_tab_and_no_dots_button() {
        // The prototype's "Quản lý" tab and its ••• button have no feature behind them.
        let h = row(View::Diagram);
        for fake in ["Quản lý", "•••", "…", "..."] {
            assert!(!h.contains(fake), "{fake} in {h}");
        }
        assert_eq!(h.matches("<button").count(), 2, "{h}");
    }

    #[test]
    fn a22_03_each_workflow_tab_remembers_its_own_view() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let (a, b) = (entries[0].dir.clone(), entries[1].dir.clone());
        let mut views = Views::default();
        assert_eq!(
            views.of(&a),
            View::Diagram,
            "a workflow starts on its diagram"
        );
        views.set(&a, View::Models);
        assert_eq!((views.of(&a), views.of(&b)), (View::Models, View::Diagram));
        views.set(&b, View::Models);
        views.set(&a, View::Diagram);
        assert_eq!((views.of(&a), views.of(&b)), (View::Diagram, View::Models));
    }

    #[component]
    fn WithViews(entries: Vec<Entry>, tabs: Tabs, views: Views) -> Element {
        use_context_provider(crate::run::Hosts::default);
        use_context_provider(ahw_core::context::Context::new);
        rsx! {
            Workspace { entries, tabs, grid: true, views, on_open: |_| {}, on_close: |_| {}, on_create: |_| {}, on_import: |_| {} }
        }
    }

    #[test]
    fn a22_04_the_selected_tab_shows_the_view_it_remembers() {
        let (_dir, entries) = catalog_of(&["Alpha", "Beta"]);
        let (a, b) = (entries[0].dir.clone(), entries[1].dir.clone());
        let mut tabs = Tabs::default();
        tabs.open(a.clone());
        tabs.open(b.clone());
        let mut views = Views::default();
        views.set(&a, View::Models);
        let page = |tabs: &Tabs| {
            let props = WithViewsProps {
                entries: entries.clone(),
                tabs: tabs.clone(),
                views: views.clone(),
            };
            render(WithViews, props)
        };
        // Beta is selected and on its diagram: the run bar, not the cost tab.
        let h = page(&tabs);
        assert!(
            h.contains("data-role=\"workflow-header\"") && !h.contains("data-role=\"model-cost\"")
        );
        // Switching to Alpha, which was left on the cost tab, shows that.
        tabs.open(a);
        let h = page(&tabs);
        assert!(
            h.contains("data-role=\"model-cost\"") && !h.contains("data-role=\"workflow-header\"")
        );
        // The row sits above the pane, so the pane itself still holds nothing of it.
        assert!(
            h.find("data-role=\"view-tab\"").unwrap() < h.find("data-role=\"model-cost\"").unwrap()
        );
        let diagram = page(&{
            let mut t = Tabs::default();
            t.open(b);
            t
        });
        assert!(
            diagram.find("data-role=\"view-tab\"").unwrap()
                < diagram.find("data-role=\"workflow-header\"").unwrap()
        );
    }

    #[test]
    fn a22_05_no_row_when_no_workflow_is_open_or_the_open_one_is_broken() {
        assert!(!html(Vec::new(), Tabs::default()).contains("view-tab"));
        let (_dir, entries) = catalog_of(&["Alpha"]);
        assert!(!html(entries, Tabs::default()).contains("view-tab"));
    }
}
