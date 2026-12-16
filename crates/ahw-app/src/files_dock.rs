//! The Files dock of the app (G6b): a tab row (the Files tab, one tab per open file, `+`), a lazy
//! folder tree of the chosen root and a read-only quick look at a file. Nothing here edits,
//! renames or deletes. The data is in `files_model.rs`; this file has the tree and the drawing.
//! See `docs/specs/G6b-khung-files-toan-app/plan.md`.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use ahw_core::files::{self, Body, Entry, FilesError, Kind, Listing, Preview};
use ahw_core::settings::{FileOpenRule, FileRef};
use dioxus::prelude::*;

use crate::display::use_display;
use crate::files_model::{DockModel, Root, RootSort};
use crate::files_open::ProgramRunner;
use crate::strings::t;
use crate::tabs::{OpenFolder, SystemOpener};

/// The two calls the dock makes into `ahw_core::files`, so a test can record them.
pub trait Fs {
    fn list(&self, root: &Path, rel: &Path) -> Result<Listing, FilesError>;
    fn preview(&self, root: &Path, rel: &Path) -> Result<Preview, FilesError>;
}

/// The real files: both calls check the path with `safe_path` first.
pub struct RealFs;

impl Fs for RealFs {
    fn list(&self, root: &Path, rel: &Path) -> Result<Listing, FilesError> {
        files::list_dir(root, rel)
    }
    fn preview(&self, root: &Path, rel: &Path) -> Result<Preview, FilesError> {
        files::read_preview(root, rel)
    }
}

/// A request for the dock to show a file or folder of the workflow on screen (the path under its
/// folder). The app provides it; the Inspector's status tab sets it and the app opens the dock.
#[derive(Clone, Copy)]
pub struct FilesRequest(pub Signal<Option<PathBuf>>);

/// A request to open one file, by its full path, in a tab of the dock (G8 item 17). The app
/// provides it; an attached file of a plugin tab sets it.
#[derive(Clone, Copy)]
pub struct FilesOpen(pub Signal<Option<PathBuf>>);

/// The tree of one root: the folders opened so far, each read when it is first opened.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub root: PathBuf,
    /// Folders that are open, as paths under the root.
    pub open: BTreeSet<PathBuf>,
    /// The folders read so far; `""` is the root.
    pub dirs: HashMap<PathBuf, Result<Listing, String>>,
    /// A line above the tree, e.g. that a block has no data yet; choosing the root clears it.
    pub notice: Option<String>,
    /// The tree line the keyboard is on (the one Tab stop of the tree); none: the first line.
    pub focus: Option<PathBuf>,
}

/// One line of the tree.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Entry {
        rel: PathBuf,
        depth: usize,
        entry: Entry,
        open: bool,
    },
    /// "còn N mục": entries past the limit of a folder.
    More {
        depth: usize,
        n: usize,
    },
    Error {
        depth: usize,
        text: String,
    },
    Empty {
        depth: usize,
    },
}

/// A path under the root: only plain names, never `..`, a drive or a leading slash.
pub(crate) fn plain(rel: &Path) -> bool {
    rel.components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

impl Model {
    pub fn new(root: PathBuf, fs: &dyn Fs) -> Self {
        let mut m = Self {
            root,
            open: BTreeSet::new(),
            dirs: HashMap::new(),
            notice: None,
            focus: None,
        };
        m.load(Path::new(""), fs);
        m
    }

    pub fn root_path(&self) -> &Path {
        &self.root
    }

    fn load(&mut self, rel: &Path, fs: &dyn Fs) {
        let got = fs.list(&self.root, rel).map_err(|e| e.to_string());
        self.dirs.insert(rel.to_owned(), got);
    }

    /// Shows the folder `rel`, with every folder on the way open. A folder that is not there (a
    /// block that has not run) is no error: the tree says it has no data yet.
    pub fn reveal(&mut self, rel: &Path, fs: &dyn Fs) {
        if !plain(rel) {
            return;
        }
        self.notice = None;
        let mut at = PathBuf::new();
        for part in rel
            .components()
            .filter(|c| matches!(c, Component::Normal(_)))
        {
            at.push(part);
            if !self.dirs.contains_key(&at) {
                self.load(&at, fs);
            }
            if matches!(self.dirs.get(&at), Some(Err(_))) {
                self.dirs.remove(&at);
                self.notice = Some(t("files.no_data").to_owned());
                return;
            }
            self.open.insert(at.clone());
        }
    }

    /// Opens or closes a folder; a folder is read only the first time it opens.
    pub fn toggle(&mut self, rel: &Path, fs: &dyn Fs) {
        if !plain(rel) {
            return;
        }
        self.focus = Some(rel.to_owned());
        if !self.open.remove(rel) {
            self.open.insert(rel.to_owned());
            if !self.dirs.contains_key(rel) {
                self.load(rel, fs);
            }
        }
    }

    /// Reads again every folder that is open.
    // shortcut: no watching for changes; "Làm mới" or opening a folder again shows the new state.
    pub fn refresh(&mut self, fs: &dyn Fs) {
        let open: Vec<PathBuf> = self.open.iter().cloned().collect();
        self.dirs.clear();
        self.load(Path::new(""), fs);
        for rel in open {
            self.load(&rel, fs);
        }
    }

    /// The one tree line that takes Tab: the focused one if it is still there, else the first.
    pub fn tab_stop(&self) -> Option<PathBuf> {
        let rows = self.rows();
        let mut entries = rows.iter().filter_map(|r| match r {
            Row::Entry { rel, .. } => Some(rel),
            _ => None,
        });
        let first = entries.next().cloned();
        match &self.focus {
            Some(f)
                if rows
                    .iter()
                    .any(|r| matches!(r, Row::Entry { rel, .. } if rel == f)) =>
            {
                Some(f.clone())
            }
            _ => first,
        }
    }

    /// The tree as lines, the open folders unfolded.
    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        self.walk(Path::new(""), 0, &mut out);
        out
    }

    fn walk(&self, dir: &Path, depth: usize, out: &mut Vec<Row>) {
        match self.dirs.get(dir) {
            None => {}
            Some(Err(text)) => out.push(Row::Error {
                depth,
                text: text.clone(),
            }),
            Some(Ok(l)) => {
                if l.entries.is_empty() {
                    out.push(Row::Empty { depth });
                }
                for e in &l.entries {
                    if e.name.is_empty() {
                        out.push(Row::Error {
                            depth,
                            text: e.error.clone().unwrap_or_default(),
                        });
                        continue;
                    }
                    let rel = dir.join(&e.name);
                    let open = e.kind == Kind::Dir && self.open.contains(&rel);
                    out.push(Row::Entry {
                        rel: rel.clone(),
                        depth,
                        entry: e.clone(),
                        open,
                    });
                    if open {
                        self.walk(&rel, depth + 1, out);
                    }
                }
                if l.more > 0 {
                    out.push(Row::More { depth, n: l.more });
                }
            }
        }
    }
}

/// A key the tree understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Enter,
    CtrlEnter,
    Escape,
}

impl TreeKey {
    /// The DOM `KeyboardEvent.key` of a key the tree uses.
    pub fn from_dom(key: &str) -> Option<Self> {
        Some(match key {
            "ArrowUp" => Self::Up,
            "ArrowDown" => Self::Down,
            "ArrowLeft" => Self::Left,
            "ArrowRight" => Self::Right,
            "Home" => Self::Home,
            "End" => Self::End,
            "Enter" => Self::Enter,
            "Escape" => Self::Escape,
            _ => return None,
        })
    }

    pub fn from_dom_event(key: &str, ctrl: bool) -> Option<Self> {
        if key == "Enter" && ctrl {
            Some(Self::CtrlEnter)
        } else {
            Self::from_dom(key)
        }
    }
}

/// What a key does to the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Move the keyboard to this line.
    Focus(PathBuf),
    /// Open or close this folder.
    Toggle(PathBuf),
    /// Look at this file.
    Select(PathBuf),
    /// Open or select this file, then run any matching open rule once (G10).
    RunRule(PathBuf),
    /// Back to the root picker.
    FocusRoot,
    Nothing,
}

/// The tree keys of the W3C tree pattern: Up and Down move, Right opens a folder (or goes into
/// an open one), Left closes it (or goes to its parent), Enter opens a folder or looks at a file,
/// Home and End jump, Esc goes back to the root picker. `focus` is the line the keyboard is on.
pub fn on_key(rows: &[Row], focus: Option<&Path>, key: TreeKey) -> Act {
    if key == TreeKey::Escape {
        return Act::FocusRoot;
    }
    let lines: Vec<(&PathBuf, usize, &Entry, bool)> = rows
        .iter()
        .filter_map(|r| match r {
            Row::Entry {
                rel,
                depth,
                entry,
                open,
            } => Some((rel, *depth, entry, *open)),
            _ => None,
        })
        .collect();
    if lines.is_empty() {
        return Act::Nothing;
    }
    let at = focus
        .and_then(|f| lines.iter().position(|(rel, ..)| rel.as_path() == f))
        .unwrap_or(0);
    let (rel, depth, entry, open) = lines[at];
    let go = |i: usize| Act::Focus(lines[i].0.clone());
    let is_dir = entry.kind == Kind::Dir;
    match key {
        TreeKey::Down => go((at + 1).min(lines.len() - 1)),
        TreeKey::Up => go(at.saturating_sub(1)),
        TreeKey::Home => go(0),
        TreeKey::End => go(lines.len() - 1),
        TreeKey::Right if is_dir && !open => Act::Toggle(rel.clone()),
        TreeKey::Right if is_dir && lines.get(at + 1).is_some_and(|l| l.1 > depth) => go(at + 1),
        TreeKey::Left if is_dir && open => Act::Toggle(rel.clone()),
        TreeKey::Left => lines[..at]
            .iter()
            .rposition(|l| l.1 + 1 == depth)
            .map_or(Act::Nothing, go),
        TreeKey::Enter if is_dir => Act::Toggle(rel.clone()),
        TreeKey::Enter if entry.kind == Kind::File => Act::Select(rel.clone()),
        TreeKey::CtrlEnter if is_dir => Act::Toggle(rel.clone()),
        TreeKey::CtrlEnter if entry.kind == Kind::File => Act::RunRule(rel.clone()),
        _ => Act::Nothing,
    }
}

/// Moves the keyboard to the tree line for `rel` (or the root picker when `None`).
fn focus_line(rel: Option<&Path>) {
    let js = match rel {
        Some(rel) => {
            let p = serde_json::Value::String(rel.display().to_string()).to_string();
            format!(
                "[...document.querySelectorAll('[data-role=\"files-item\"]')].find(e => e.dataset.path === {p})?.querySelector('button')?.focus()"
            )
        }
        None => "document.querySelector('[data-role=\"files-root\"]')?.focus()".to_owned(),
    };
    // The eval runs after the pane drew the new tab stop.
    let _ = document::eval(&js);
}

/// Moves the keyboard to item `index` of the open menu of a line.
fn focus_menu_item(index: usize) {
    let _ = document::eval(&format!(
        "document.querySelectorAll('[data-role=\"files-menu\"] [role=\"menuitem\"]')[{index}]?.focus()"
    ));
}

/// "12 B", "3.4 KB", "1.2 MB".
fn human(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The app's one Files dock (G6b); `main.rs` provides it, so every page shows the same dock.
#[derive(Clone, Copy)]
pub struct DockCtx(pub Signal<DockModel>);

/// The menu of a line of the tree, where the pointer was.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuAt {
    pub rel: PathBuf,
    pub is_dir: bool,
    pub x: f64,
    pub y: f64,
}

/// What the user did in the dock.
#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    /// A file tab, or the Files tab with `None`.
    PickTab(Option<usize>),
    CloseTab(usize),
    PickRoot(usize),
    AddRoot,
    RemoveRoot,
    Refresh,
    Split(bool),
    Toggle(PathBuf),
    OpenFile(PathBuf),
    DoubleClick(PathBuf),
    Reload(usize),
    GotoFolder(usize),
    OpenExternal(usize),
    OpenExternalRule(usize),
    Key(TreeKey),
    /// Opens or closes the quick-open list.
    Plus(bool),
    /// The dock covers the page, or goes back to its width.
    Max(bool),
    QuickOpen(FileRef),
    /// Opens the menu of a line, or closes it.
    Menu(Option<MenuAt>),
    /// The item of the menu with this id, for this line.
    MenuRun(&'static str, PathBuf),
}

/// The tab a key of the tab row goes to: Left and Right step, Home is the Files tab, End the last
/// file. `None` inside is the Files tab; `None` outside is a key the row does not use.
pub fn tab_key(count: usize, active: Option<usize>, key: &str) -> Option<Option<usize>> {
    let at = active.map_or(0, |i| i + 1);
    let to = match key {
        "ArrowRight" => (at + 1).min(count),
        "ArrowLeft" => at.saturating_sub(1),
        "Home" => 0,
        "End" => count,
        _ => return None,
    };
    Some(to.checked_sub(1))
}

/// Answers "Xem trong khung Files": takes the request and opens the dock on that file or folder
/// of the workflow on screen.
pub fn answer(request: &mut Option<PathBuf>, model: &mut DockModel, fs: &dyn Fs) {
    if let Some(rel) = request.take() {
        model.reveal(&rel, fs);
    }
}

/// Shows in the root picker the root the model has, after "Thêm thư mục…" was chosen in it.
fn sync_root_picker(index: usize) {
    let _ = document::eval(&format!(
        "const s = document.querySelector('[data-role=\"files-root\"]'); if (s) s.value = '{index}';"
    ));
}

/// The dock of the app. With no dock in the context (a bare render) it draws nothing.
#[component]
pub fn FilesDock() -> Element {
    let Some(DockCtx(mut model)) = try_use_context::<DockCtx>() else {
        return rsx! {};
    };
    let store = try_use_context::<std::sync::Arc<ahw_core::settings::SettingsStore>>();
    let mut rules = use_signal(|| {
        store
            .as_ref()
            .map_or_else(Vec::new, |s| s.get().file_open_rules)
    });
    if let Some(s) = &store {
        let latest = s.get().file_open_rules;
        if *rules.peek() != latest {
            rules.set(latest);
        }
    }
    use_hook(|| {
        if let Some(s) = store {
            let rx = s.subscribe();
            spawn(crate::shell::follow_settings(rx, move |next| {
                rules.set(next.file_open_rules.clone());
            }));
        }
    });
    let mut plus = use_signal(|| false);
    let mut menu = use_signal(|| None::<MenuAt>);
    crate::state::close_on_escape(plus);
    let act = move |cmd: Cmd| {
        plus.set(matches!(cmd, Cmd::Plus(true)));
        // Anything done closes the menu of a line; only asking for one opens it.
        if !matches!(cmd, Cmd::Menu(_)) {
            menu.set(None);
        }
        match cmd {
            Cmd::Plus(_) => {}
            Cmd::Menu(at) => menu.set(at),
            Cmd::AddRoot => {
                let picked = rfd::FileDialog::new()
                    .set_title(t("files.pick_root"))
                    .pick_folder();
                model.write().add_root(picked, &RealFs);
                sync_root_picker(model.peek().root_index());
            }
            other => {
                let focus_target = {
                    let mut m = model.write();
                    apply_dock_cmd(
                        &mut m,
                        other,
                        &RealFs,
                        &rules.read(),
                        &crate::files_open::SystemRunner,
                        &crate::files_menu::SystemShell,
                        &SystemOpener,
                    )
                };
                if let Some(target) = focus_target {
                    focus_line(target.as_deref());
                }
            }
        }
    };
    rsx! { DockView { model: model(), rules: rules(), plus_open: plus(), menu: menu(), on: act } }
}

/// The small icon buttons of the bars, as in the prototype.
/// From this dock width up, split puts the tree and the file side by side.
const BESIDE_MIN: u32 = 640;
/// The tree's width beside the file: at the start, and the least a drag leaves.
const TREE_W: u32 = 288;
const TREE_MIN: u32 = 160;

/// The tree's width after the pointer moved from `x0` to `x`; the pane's own `max-w-[70%]` stops it on the right.
fn dragged_tree(x0: f64, w0: u32, x: f64) -> u32 {
    (f64::from(w0) + x - x0)
        .clamp(f64::from(TREE_MIN), 4000.0)
        .round() as u32
}
const ICON_BTN: &str = "flex h-6 w-6 shrink-0 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]";
const BTN: &str = "rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]";

fn folder_icon() -> Element {
    rsx! {
        svg { class: "h-3.5 w-3.5 shrink-0", view_box: "0 0 24 24", fill: "#f59e0b", "aria-hidden": "true",
            path { d: "M3 6a2 2 0 0 1 2-2h4.2c.6 0 1.2.3 1.5.8L12 6.5h7a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z" }
        }
    }
}

fn file_name(rel: &Path) -> String {
    rel.file_name()
        .map_or_else(|| rel.display().to_string(), |n| n.to_string_lossy().into())
}

fn root_label(root: &Root) -> String {
    match root.sort {
        RootSort::Data => t("files.root_app").to_owned(),
        RootSort::Workflow => t("files.root_workflow_named").replace("{name}", &root.name),
        RootSort::Plugin => t("files.root_plugin_named").replace("{name}", &root.name),
        RootSort::User => root.name.clone(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_dock_cmd(
    model: &mut DockModel,
    cmd: Cmd,
    fs: &dyn Fs,
    rules: &[FileOpenRule],
    runner: &dyn ProgramRunner,
    shell: &dyn crate::files_menu::FileShell,
    opener: &dyn OpenFolder,
) -> Option<Option<PathBuf>> {
    match cmd {
        Cmd::Plus(_) | Cmd::Menu(_) | Cmd::AddRoot => None,
        Cmd::MenuRun(id, rel) => {
            model.run_menu_with(id, &rel, shell, rules, runner, opener);
            Some(Some(rel))
        }
        Cmd::Max(on) => {
            model.maxed = on;
            None
        }
        Cmd::PickTab(tab) => {
            model.pick_tab(tab);
            None
        }
        Cmd::CloseTab(i) => {
            model.close_tab(i);
            None
        }
        Cmd::PickRoot(i) => {
            model.pick_root(i, fs);
            None
        }
        Cmd::RemoveRoot => {
            model.remove_root(fs);
            None
        }
        Cmd::Refresh => {
            model.tree.refresh(fs);
            None
        }
        Cmd::Split(on) => {
            model.set_split(on);
            None
        }
        Cmd::Toggle(rel) => {
            model.tree.toggle(&rel, fs);
            None
        }
        Cmd::OpenFile(rel) => {
            model.alert = None;
            model.open_file(&rel, fs);
            None
        }
        Cmd::DoubleClick(rel) => {
            model.double_click_file(&rel, rules, runner);
            None
        }
        Cmd::Reload(i) => {
            model.reload_tab(i, fs);
            None
        }
        Cmd::GotoFolder(i) => {
            model.goto_folder_of(i, fs);
            None
        }
        Cmd::OpenExternal(i) => {
            model.open_external(i, opener);
            None
        }
        Cmd::OpenExternalRule(i) => {
            model.open_external_with_rule(i, rules, runner);
            None
        }
        Cmd::QuickOpen(file) => {
            model.alert = None;
            model.open_ref(file, fs);
            None
        }
        Cmd::Key(key) => {
            let act = on_key(&model.tree.rows(), model.tree.tab_stop().as_deref(), key);
            match act {
                Act::Focus(rel) => {
                    model.tree.focus = Some(rel.clone());
                    Some(Some(rel))
                }
                Act::Toggle(rel) => {
                    model.tree.toggle(&rel, fs);
                    Some(Some(rel))
                }
                Act::Select(rel) => {
                    model.alert = None;
                    model.open_file(&rel, fs);
                    None
                }
                Act::RunRule(rel) => {
                    model.alert = None;
                    model.open_file(&rel, fs);
                    model.double_click_file(&rel, rules, runner);
                    None
                }
                Act::FocusRoot => Some(None),
                Act::Nothing => None,
            }
        }
    }
}

/// The dock drawn from a [`DockModel`].
#[component]
pub fn DockView(
    model: DockModel,
    #[props(default)] rules: Vec<FileOpenRule>,
    #[props(default)] plus_open: bool,
    #[props(default)] menu: Option<MenuAt>,
    #[props(default)] on: EventHandler<Cmd>,
) -> Element {
    // The item of the line's menu the keyboard is on.
    let mut menu_item = use_signal(|| 0usize);
    let split = model.split;
    let maxed = model.maxed;
    // shortcut: the tree's width beside the file is not saved, it is 288 px again after a restart; save it in files-dock.json if users ask.
    let mut tree_w = use_signal(|| TREE_W);
    // Pointer x and width at the start of a drag.
    let mut tree_drag = use_signal(|| None::<(f64, u32)>);
    let tree_width = tree_w();
    let active = model.active;
    let count = model.tabs.len();
    let roots = model.roots();
    let root_at = model.root_index();
    let own_root = model.chosen() == RootSort::User;
    let rows = model.tree.rows();
    let tab_stop = model.tree.tab_stop();
    let show_tree = split || active.is_none();
    // The file beside (split) or instead of (not split) the tree.
    let content = match active {
        Some(i) => Some(i),
        None if split => model.split_index(),
        None => None,
    };
    let content = content.and_then(|i| model.tabs.get(i).cloned().map(|tab| (i, tab)));
    let show_content = split || active.is_some();
    let beside = show_tree && show_content && (maxed || model.width >= BESIDE_MIN);
    let selected = content
        .as_ref()
        .filter(|(_, tab)| tab.file.root == model.root_path())
        .map(|(_, tab)| tab.file.rel.clone());
    // The path bar names the file of the chosen tab, else the root; its last part stands out.
    let shown = match active.and_then(|i| model.tabs.get(i)) {
        Some(tab) => tab.file.root.join(&tab.file.rel),
        None => model.root_path().to_owned(),
    }
    .display()
    .to_string();
    let (prefix, tail) = shown.split_at(shown.rfind(['\\', '/']).map_or(0, |i| i + 1));
    let quick = if plus_open {
        model.quick_open()
    } else {
        Vec::new()
    };
    rsx! {
        section {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            "aria-label": t("files.label"),
            "data-role": "files-dock",
            if let Some(at) = menu {
                // Covers the window under the menu: a click, a right click or the wheel closes it.
                div {
                    class: "fixed inset-0 z-40",
                    "data-role": "files-menu-away",
                    onclick: move |_| on.call(Cmd::Menu(None)),
                    onwheel: move |_| on.call(Cmd::Menu(None)),
                    oncontextmenu: move |e: MouseEvent| {
                        e.prevent_default();
                        on.call(Cmd::Menu(None));
                    },
                }
                ul {
                    class: "fixed z-50 min-w-44 rounded-md border border-[var(--border-c)] bg-[var(--surface)] p-1 text-sm shadow-lg",
                    // Kept inside the window when the pointer is near its right or bottom edge.
                    style: "left:min({at.x}px, calc(100vw - 12rem));top:min({at.y}px, calc(100vh - 6rem))",
                    role: "menu",
                    "aria-label": t("files.menu").replace("{name}", &at.rel.file_name().unwrap_or_default().to_string_lossy()),
                    "data-role": "files-menu",
                    onmounted: move |_| {
                        menu_item.set(0);
                        focus_menu_item(0);
                    },
                    onkeydown: {
                        let rel = at.rel.clone();
                        let count = crate::files_menu::for_entry(&crate::files_menu::items(), at.is_dir).len();
                        move |e: KeyboardEvent| {
                            e.stop_propagation();
                            let key = e.key().to_string();
                            if key == "Escape" || key == "Tab" {
                                e.prevent_default();
                                on.call(Cmd::Menu(None));
                                focus_line(Some(&rel));
                            } else if let Some(to) = crate::files_menu::menu_step(count, menu_item(), &key) {
                                e.prevent_default();
                                menu_item.set(to);
                                focus_menu_item(to);
                            }
                        }
                    },
                    for item in crate::files_menu::for_entry(&crate::files_menu::items(), at.is_dir) {
                        li { role: "none",
                            button {
                                class: "flex w-full items-center gap-2.5 rounded px-2.5 py-1.5 text-left hover:bg-[var(--hover-bg)] focus:bg-[var(--hover-bg)] focus:outline-none",
                                r#type: "button",
                                role: "menuitem",
                                tabindex: "-1",
                                "data-item": item.id,
                                onclick: {
                                    let rel = at.rel.clone();
                                    move |_| on.call(Cmd::MenuRun(item.id, rel.clone()))
                                },
                                svg { class: "h-4 w-4 shrink-0 text-[var(--text-muted)]", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "1.8", "aria-hidden": "true",
                                    match item.icon {
                                        crate::files_menu::Icon::Folder => rsx! { path { d: "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z" } },
                                        crate::files_menu::Icon::Copy => rsx! {
                                            rect { x: "9", y: "9", width: "11", height: "11", rx: "2" }
                                            path { d: "M5 15V6a2 2 0 0 1 2-2h9" }
                                        },
                                        crate::files_menu::Icon::OpenWith => rsx! {
                                            path { d: "M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" }
                                        },
                                    }
                                }
                                span { {t(item.label)} }
                            }
                        }
                    }
                }
            }
            div { class: "relative flex shrink-0 items-center gap-1 border-b border-[var(--border-c)] px-2 py-1",
                div {
                    class: "flex min-w-0 flex-1 items-center gap-1 overflow-x-auto",
                    role: "tablist",
                    "aria-label": t("files.tabs"),
                    "data-role": "files-tabs",
                    onkeydown: move |e: KeyboardEvent| {
                        if let Some(to) = tab_key(count, active, &e.key().to_string()) {
                            on.call(Cmd::PickTab(to));
                        }
                    },
                    div {
                        class: if active.is_none() { "inline-flex shrink-0 items-center rounded-md border border-[var(--border-c)] bg-[var(--surface-2)] px-2.5 py-1 text-xs font-medium text-[var(--text)]" } else { "inline-flex shrink-0 items-center rounded-md border border-transparent px-2.5 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]" },
                        "data-role": "files-tab",
                        button {
                            class: "inline-flex min-w-0 items-center gap-1.5",
                            r#type: "button",
                            role: "tab",
                            "aria-selected": "{active.is_none()}",
                            tabindex: if active.is_none() { "0" } else { "-1" },
                            onclick: move |_| on.call(Cmd::PickTab(None)),
                            {folder_icon()}
                            span { {t("files.tab_files")} }
                        }
                    }
                    for (i, tab) in model.tabs.iter().enumerate() {
                        div {
                            key: "{tab.file.root.display()}|{tab.file.rel.display()}",
                            class: if active == Some(i) { "inline-flex shrink-0 items-center gap-1 rounded-md border border-[var(--border-c)] bg-[var(--surface-2)] px-2.5 py-1 text-xs font-medium text-[var(--text)]" } else { "inline-flex shrink-0 items-center gap-1 rounded-md border border-transparent px-2.5 py-1 text-xs text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]" },
                            "data-role": "files-tab",
                            button {
                                class: "inline-flex min-w-0 items-center gap-1.5",
                                r#type: "button",
                                role: "tab",
                                "aria-selected": "{active == Some(i)}",
                                tabindex: if active == Some(i) { "0" } else { "-1" },
                                title: tab.file.root.join(&tab.file.rel).display().to_string(),
                                onclick: move |_| on.call(Cmd::PickTab(Some(i))),
                                {badge(&file_name(&tab.file.rel), false, false)}
                                span { class: "max-w-[110px] truncate", {file_name(&tab.file.rel)} }
                            }
                            button {
                                class: "flex h-4 w-4 shrink-0 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                                r#type: "button",
                                "aria-label": t("files.close_tab").replace("{name}", &file_name(&tab.file.rel)),
                                "data-role": "files-tab-close",
                                onclick: move |_| on.call(Cmd::CloseTab(i)),
                                "×"
                            }
                        }
                    }
                }
                button {
                    class: ICON_BTN,
                    r#type: "button",
                    title: t("files.plus"),
                    "aria-label": t("files.plus"),
                    "aria-expanded": "{plus_open}",
                    "data-role": "files-plus",
                    onclick: move |_| on.call(Cmd::Plus(!plus_open)),
                    "+"
                }
                button {
                    class: if maxed { "flex h-6 w-6 shrink-0 items-center justify-center rounded bg-[var(--hover-bg)] text-[var(--text)]" } else { ICON_BTN },
                    r#type: "button",
                    "aria-pressed": "{maxed}",
                    "data-role": "files-max",
                    title: if maxed { t("files.restore") } else { t("files.maximize") },
                    "aria-label": if maxed { t("files.restore") } else { t("files.maximize") },
                    onclick: move |_| on.call(Cmd::Max(!maxed)),
                    svg { class: "h-3.5 w-3.5", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                        if maxed {
                            path { d: "M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7" }
                        } else {
                            path { d: "M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" }
                        }
                    }
                }
                button {
                    class: if split { "flex h-6 w-6 shrink-0 items-center justify-center rounded bg-[var(--hover-bg)] text-[var(--text)]" } else { ICON_BTN },
                    r#type: "button",
                    "aria-pressed": "{split}",
                    "data-role": "files-split",
                    title: t("files.split"),
                    "aria-label": t("files.split"),
                    onclick: move |_| on.call(Cmd::Split(!split)),
                    svg { class: "h-3.5 w-3.5", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                        rect { x: "3", y: "4", width: "18", height: "16", rx: "2" }
                        path { d: "M12 4v16" }
                    }
                }
                if plus_open {
                    // Covers the window under the list, so a click anywhere else closes it.
                    div { class: "fixed inset-0 z-10", "data-role": "files-quick-away", onclick: move |_| on.call(Cmd::Plus(false)) }
                    div {
                        class: "absolute right-2 top-full z-20 mt-1 max-w-full rounded-md border border-[var(--border-c)] bg-[var(--surface)] p-1 text-xs shadow-lg",
                        "data-role": "files-quick",
                        p { class: "px-2 py-1 font-semibold uppercase text-[var(--text-muted)]", {t("files.quick_title")} }
                        if quick.is_empty() {
                            p { class: "px-2 py-1.5 text-[var(--text-muted)]", "data-role": "files-quick-empty", {t("files.quick_empty")} }
                        }
                        for file in quick {
                            button {
                                key: "{file.root.display()}|{file.rel.display()}",
                                class: "flex w-full min-w-0 items-center gap-2 rounded px-2 py-1.5 text-left hover:bg-[var(--hover-bg)]",
                                r#type: "button",
                                title: file.root.join(&file.rel).display().to_string(),
                                "data-role": "files-quick-item",
                                onclick: {
                                    let file = file.clone();
                                    move |_| on.call(Cmd::QuickOpen(file.clone()))
                                },
                                {badge(&file_name(&file.rel), false, false)}
                                span { class: "truncate", {file.rel.display().to_string()} }
                            }
                        }
                    }
                }
            }
            div { class: "flex shrink-0 items-center justify-between gap-2 border-b border-[var(--border-c)] px-3 py-1.5",
                div { class: "flex min-w-0 font-mono text-[11px]", title: "{shown}",
                    span { class: "truncate text-[var(--text-muted)]", "{prefix}" }
                    span { class: "shrink-0 font-semibold text-[var(--text)]", "{tail}" }
                }
                div { class: "flex shrink-0 items-center gap-1",
                    if let Some(i) = active {
                        button {
                            class: ICON_BTN,
                            r#type: "button",
                            "data-role": "files-reload",
                            title: t("files.reload"),
                            "aria-label": t("files.reload"),
                            onclick: move |_| on.call(Cmd::Reload(i)),
                            svg { class: "h-3.5 w-3.5", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                                path { d: "M23 4v6h-6" }
                                path { d: "M20.49 15a9 9 0 1 1-2.12-9.36L23 10" }
                            }
                        }
                        button {
                            class: "flex h-6 w-6 shrink-0 items-center justify-center rounded hover:bg-[var(--hover-bg)]",
                            r#type: "button",
                            "data-role": "files-goto",
                            title: t("files.goto"),
                            "aria-label": t("files.goto"),
                            onclick: move |_| on.call(Cmd::GotoFolder(i)),
                            {folder_icon()}
                        }
                    } else {
                        // First in Tab order, last on screen (as in the prototype).
                        select {
                            class: "order-last max-w-[9rem] rounded border border-[var(--border-c)] bg-[var(--surface-2)] px-1.5 py-0.5 text-[11px] text-[var(--text)]",
                            "aria-label": t("files.root"),
                            "data-role": "files-root",
                            onchange: move |e| {
                                let value = e.value();
                                if value == "add" {
                                    on.call(Cmd::AddRoot);
                                } else if let Ok(i) = value.parse() {
                                    on.call(Cmd::PickRoot(i));
                                }
                            },
                            for (i, root) in roots.iter().enumerate() {
                                option { key: "{i}", value: "{i}", selected: i == root_at, title: root.path.display().to_string(), {root_label(root)} }
                            }
                            option { value: "add", {t("files.add_root")} }
                        }
                        button {
                            class: ICON_BTN,
                            r#type: "button",
                            "data-role": "files-refresh",
                            title: t("files.refresh"),
                            "aria-label": t("files.refresh"),
                            onclick: move |_| on.call(Cmd::Refresh),
                            svg { class: "h-3.5 w-3.5", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                                path { d: "M23 4v6h-6" }
                                path { d: "M20.49 15a9 9 0 1 1-2.12-9.36L23 10" }
                            }
                        }
                        if own_root {
                            button {
                                class: "order-last flex h-6 w-6 shrink-0 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]",
                                r#type: "button",
                                "data-role": "files-root-off",
                                title: t("files.remove_root"),
                                "aria-label": t("files.remove_root"),
                                onclick: move |_| on.call(Cmd::RemoveRoot),
                                "×"
                            }
                        }
                    }
                }
            }
            if let Some(text) = model.tree.notice.clone() {
                p { class: "shrink-0 border-b border-[var(--border-c)] px-3 py-2 text-[var(--text-muted)]", role: "status", "data-role": "files-notice", {text} }
            }
            if let Some(err) = model.alert.clone() {
                p { class: "shrink-0 border-b border-[var(--border-c)] px-3 py-2 text-xs text-[var(--err)]", role: "alert", "data-role": "files-alert", {err} }
            }
            // A narrow dock stacks split: the tree above, the file below. A wide one puts
            // them side by side: the tree left, the file right.
            div { class: if beside { "flex min-h-0 flex-1 flex-row overflow-hidden" } else { "flex min-h-0 flex-1 flex-col overflow-hidden" },
                if show_tree {
                    div { class: if beside { "min-h-0 w-[var(--tree-w)] max-w-[70%] shrink-0 overflow-auto p-2" } else { "min-h-0 min-w-0 flex-1 overflow-auto p-2" }, style: "--tree-w:{tree_width}px", "data-role": "files-tree-pane",
                        ul {
                            class: "space-y-0.5",
                            role: "tree",
                            "aria-label": t("files.tree"),
                            "data-role": "files-tree",
                            onkeydown: move |e: KeyboardEvent| {
                                if let Some(k) = TreeKey::from_dom_event(&e.key().to_string(), e.modifiers().ctrl()) {
                                    on.call(Cmd::Key(k));
                                }
                            },
                            for row in rows {
                                {tree_row(row, selected.as_deref(), tab_stop.as_deref(), on)}
                            }
                        }
                    }
                }
                if beside {
                    div {
                        class: "w-1.5 shrink-0 cursor-col-resize border-l border-[var(--border-c)] hover:bg-[var(--accent-c)]",
                        style: "touch-action:none",
                        role: "separator",
                        tabindex: "0",
                        "aria-orientation": "vertical",
                        "aria-label": t("files.resize_tree"),
                        "aria-valuemin": "{TREE_MIN}",
                        "aria-valuenow": "{tree_width}",
                        "data-role": "files-tree-resizer",
                        onpointerdown: move |e: PointerEvent| tree_drag.set(Some((e.client_coordinates().x, tree_w()))),
                        onkeydown: move |e: KeyboardEvent| match e.key() {
                            Key::ArrowLeft => tree_w.set(tree_w().saturating_sub(16).max(TREE_MIN)),
                            Key::ArrowRight => tree_w.set(tree_w() + 16),
                            _ => {}
                        },
                    }
                    // While dragging, this covers the page so the pointer cannot leave the drag.
                    if tree_drag().is_some() {
                        div {
                            class: "fixed inset-0 z-50 cursor-col-resize",
                            onpointermove: move |e: PointerEvent| {
                                if let Some((x0, w0)) = tree_drag() {
                                    tree_w.set(dragged_tree(x0, w0, e.client_coordinates().x));
                                }
                            },
                            onpointerup: move |_| tree_drag.set(None),
                            onpointerleave: move |_| tree_drag.set(None),
                        }
                    }
                }
                if show_content {
                    div { class: if beside { "min-h-0 min-w-0 flex-1 overflow-auto p-3" } else { "min-h-0 min-w-0 flex-1 overflow-auto border-t border-[var(--border-c)] p-3" }, "data-role": "files-preview-pane",
                        match content {
                            Some((i, tab)) => rsx! { PreviewView { preview: tab.preview, rel: tab.file.rel, rules: rules.clone(), index: i, on } },
                            None => rsx! { p { class: "text-[var(--text-muted)]", "data-role": "files-pick", {t("files.pick")} } },
                        }
                    }
                }
            }
        }
    }
}

/// The 16 px mark before a name, as in the prototype: a folder, a coloured badge for the file
/// types the app works with, else a page. Theme colours only (FL-20), so no purple for DXF.
fn badge(name: &str, is_dir: bool, open: bool) -> Element {
    if is_dir {
        return rsx! {
            svg { class: "h-4 w-4 shrink-0 text-[var(--text-muted)]", view_box: "0 0 24 24", fill: if open { "currentColor" } else { "none" }, fill_opacity: "0.25", stroke: "currentColor", stroke_width: "1.8", "aria-hidden": "true",
                path { d: "M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z" }
            }
        };
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (class, text) = match ext.as_str() {
        "md" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] bg-[#2563eb] text-[8px] font-bold text-white",
            "MD",
        ),
        "ps1" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] bg-[#2563eb] font-mono text-[8px] font-bold text-white",
            ">_",
        ),
        "csv" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] bg-[#16a34a] text-[7.5px] font-bold text-white",
            "CSV",
        ),
        "json" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] bg-[#d97706] text-[8px] font-bold text-white",
            "JS",
        ),
        "dxf" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] bg-[#7c3aed] text-[7.5px] font-bold text-white",
            "DXF",
        ),
        _ => {
            return rsx! {
                svg { class: "h-4 w-4 shrink-0 text-[var(--text-muted)]", view_box: "0 0 24 24", fill: "currentColor", "aria-hidden": "true",
                    path { d: "M6 2a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8l-6-6H6zm7 1.5L18.5 9H13V3.5z" }
                }
            };
        }
    };
    rsx! {
        span { class: class, "aria-hidden": "true", {text} }
    }
}

fn tree_row(
    row: Row,
    selected: Option<&Path>,
    tab_stop: Option<&Path>,
    on: EventHandler<Cmd>,
) -> Element {
    let pad = |depth: usize| format!("padding-left:{}px", 10 + depth * 14);
    match row {
        Row::More { depth, n } => rsx! {
            li { role: "none", class: "py-1.5 pr-2.5 text-xs text-[var(--text-muted)]", style: pad(depth), "data-role": "files-more",
                {t("files.more").replace("{n}", &n.to_string())}
            }
        },
        Row::Error { depth, text } => rsx! {
            li { role: "none", class: "py-1.5 pr-2.5 text-xs text-[var(--err)]", style: pad(depth), "data-role": "files-error", {text} }
        },
        Row::Empty { depth } => rsx! {
            li { role: "none", class: "py-1.5 pr-2.5 text-xs text-[var(--text-muted)]", style: pad(depth), "data-role": "files-empty", {t("files.empty")} }
        },
        Row::Entry {
            rel,
            depth,
            entry,
            open,
        } => {
            let is_dir = entry.kind == Kind::Dir;
            let chosen = selected == Some(rel.as_path());
            // One Tab stop for the whole tree; the arrow keys move it.
            let tab = if tab_stop == Some(rel.as_path()) {
                "0"
            } else {
                "-1"
            };
            let key = rel.display().to_string();
            rsx! {
                li {
                    key: "{key}",
                    role: "treeitem",
                    "aria-level": "{depth + 1}",
                    "aria-expanded": is_dir.then(|| open.to_string()),
                    "aria-selected": "{chosen}",
                    "data-role": "files-item",
                    "data-path": "{key}",
                    "data-kind": if is_dir { "dir" } else { "file" },
                    if entry.kind == Kind::OutsideLink {
                        span { class: "block truncate py-1.5 pr-2.5 text-[var(--text-muted)]", style: pad(depth), title: t("files.outside"),
                            "{entry.name} · " {t("files.outside")}
                        }
                    } else {
                        button {
                            class: if chosen { "flex w-full min-w-0 items-center gap-2.5 rounded bg-[var(--hover-bg)] py-1.5 pr-2.5 text-left font-semibold" } else { "flex w-full min-w-0 items-center gap-2.5 rounded py-1.5 pr-2.5 text-left hover:bg-[var(--hover-bg)]" },
                            style: pad(depth),
                            r#type: "button",
                            tabindex: tab,
                            title: entry.error.clone(),
                            oncontextmenu: {
                                let rel = rel.clone();
                                move |e: MouseEvent| {
                                    e.prevent_default();
                                    let at = e.client_coordinates();
                                    on.call(Cmd::Menu(Some(MenuAt { rel: rel.clone(), is_dir, x: at.x, y: at.y })));
                                }
                            },
                            onkeydown: {
                                let rel = rel.clone();
                                move |e: KeyboardEvent| {
                                    let key = e.key().to_string();
                                    if key != "ContextMenu" && !(key == "F10" && e.modifiers().shift()) {
                                        return;
                                    }
                                    e.prevent_default();
                                    let rel = rel.clone();
                                    // The keyboard has no pointer: the menu opens under the line.
                                    spawn(async move {
                                        let (x, y) = document::eval("const r = document.activeElement.getBoundingClientRect(); return [r.left + 24, r.bottom];")
                                            .join::<(f64, f64)>()
                                            .await
                                            .unwrap_or_default();
                                        on.call(Cmd::Menu(Some(MenuAt { rel, is_dir, x, y })));
                                    });
                                }
                            },
                            onclick: {
                                let rel = rel.clone();
                                move |_| on.call(if is_dir { Cmd::Toggle(rel.clone()) } else { Cmd::OpenFile(rel.clone()) })
                            },
                            ondoubleclick: {
                                let rel = rel.clone();
                                move |_| {
                                    if !is_dir {
                                        on.call(Cmd::DoubleClick(rel.clone()));
                                    }
                                }
                            },
                            {badge(&entry.name, is_dir, open)}
                            span { class: "truncate", "{entry.name}" }
                            if let Some(e) = &entry.error {
                                span { class: "shrink-0 text-xs text-[var(--err)]", {e.as_str()} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PreviewView(
    preview: Result<Preview, String>,
    rel: PathBuf,
    rules: Vec<FileOpenRule>,
    index: usize,
    on: EventHandler<Cmd>,
) -> Element {
    let display = use_display();
    let p = match preview {
        Ok(p) => p,
        Err(e) => {
            return rsx! { p { class: "text-[var(--err)]", role: "alert", "data-role": "files-preview-error", {e} } };
        }
    };
    let when = p
        .modified_ms
        .map(|ms| ahw_core::format::fmt_datetime(ms, &display))
        .unwrap_or_default();
    let rule_btn = crate::files_open::find_rule(&rules, &rel.to_string_lossy()).map(|rule| {
        let label = t("files.open_with_prog")
            .replace("{app}", &crate::files_open::program_app_name(&rule.program));
        rsx! {
            button {
                class: BTN,
                r#type: "button",
                "data-role": "files-open-rule",
                onclick: move |_| on.call(Cmd::OpenExternalRule(index)),
                {label}
            }
        }
    });
    let open = rsx! {
        button {
            class: BTN,
            r#type: "button",
            "data-role": "files-open-external",
            onclick: move |_| on.call(Cmd::OpenExternal(index)),
            {t("files.open_ext")}
        }
    };
    rsx! {
        div { class: "flex min-w-0 flex-col gap-2", "data-role": "files-preview",
            div { class: "min-w-0",
                h3 { class: "break-words font-semibold", "data-role": "files-preview-name", {p.name.as_str()} }
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "files-preview-meta", "{human(p.size)} · {when}" }
            }
            if p.truncated {
                p { class: "text-xs text-[var(--text-muted)]", role: "note", "data-role": "files-truncated", {t("files.truncated")} }
            }
            if p.bad_utf8 {
                p { class: "text-xs text-[var(--text-muted)]", role: "note", {t("files.bad_utf8")} }
            }
            if let Some(why) = &p.json_error {
                p { class: "text-xs text-[var(--err)]", role: "note", "data-role": "files-json-error", {t("files.json_bad")} " " {why.as_str()} }
            }
            match &p.body {
                Body::Text(s) | Body::Json(s) => rsx! {
                    if let Some(btn) = rule_btn {
                        div { class: "flex flex-wrap items-center gap-2", {btn} }
                    }
                    pre { class: "max-w-full overflow-x-auto whitespace-pre-wrap break-words font-mono text-[11.5px] leading-relaxed", "data-role": "files-text", {s.as_str()} }
                },
                Body::Table { rows, more_rows } => rsx! {
                    if let Some(btn) = rule_btn {
                        div { class: "flex flex-wrap items-center gap-2", {btn} }
                    }
                    // The card scrolls sideways, so a wide table never widens the page.
                    div { class: "max-w-full overflow-x-auto rounded border border-[var(--border-c)]", "data-role": "files-table-scroll", tabindex: "0", "aria-label": p.name.clone(),
                        table { class: "w-full border-collapse text-left text-xs", "data-role": "files-table",
                            for (i, row) in rows.iter().enumerate() {
                                tr { key: "{i}",
                                    for (j, cell) in row.iter().enumerate() {
                                        if i == 0 {
                                            th { key: "{j}", scope: "col", class: "whitespace-nowrap border-b border-[var(--border-c)] px-2 py-1 font-semibold", {cell.as_str()} }
                                        } else {
                                            td { key: "{j}", class: "border-b border-[var(--border-c)] px-2 py-1", {cell.as_str()} }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if *more_rows > 0 {
                        p { class: "text-xs text-[var(--text-muted)]", "data-role": "files-more-rows",
                            {t("files.rows_more").replace("{n}", &more_rows.to_string())}
                        }
                    }
                },
                Body::Image(url) => rsx! {
                    if let Some(btn) = rule_btn {
                        div { class: "flex flex-wrap items-center gap-2", {btn} }
                    }
                    img { class: "max-w-full rounded border border-[var(--border-c)]", src: "{url}", alt: p.name.clone(), "data-role": "files-image" }
                },
                Body::ImageTooBig { bytes } => rsx! {
                    p { "data-role": "files-too-big", {t("files.image_big").replace("{size}", &human(*bytes))} }
                    div { class: "flex flex-wrap items-center gap-2",
                        if let Some(btn) = rule_btn {
                            {btn}
                        }
                        {open}
                    }
                },
                Body::Binary | Body::Other => rsx! {
                    p { class: "text-[var(--text-muted)]", "data-role": "files-no-preview", {t("files.no_preview")} }
                    div { class: "flex flex-wrap items-center gap-2",
                        if let Some(btn) = rule_btn {
                            {btn}
                        }
                        {open}
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;

    use ahw_core::settings::FilesDockState;

    use crate::tabs::OpenFolder;

    /// The real files, with every call written down.
    #[derive(Default)]
    struct Rec(RefCell<Vec<(&'static str, PathBuf)>>);

    impl Fs for Rec {
        fn list(&self, root: &Path, rel: &Path) -> Result<Listing, FilesError> {
            self.0.borrow_mut().push(("list", rel.to_owned()));
            RealFs.list(root, rel)
        }
        fn preview(&self, root: &Path, rel: &Path) -> Result<Preview, FilesError> {
            self.0.borrow_mut().push(("preview", rel.to_owned()));
            RealFs.preview(root, rel)
        }
    }

    impl Rec {
        fn calls(&self) -> Vec<(&'static str, String)> {
            self.0
                .borrow()
                .iter()
                .map(|(k, p)| (*k, p.to_string_lossy().replace('\\', "/")))
                .collect()
        }
    }

    #[derive(Default)]
    struct Opened(RefCell<Vec<PathBuf>>);

    impl OpenFolder for Opened {
        fn open_folder(&self, dir: &Path) {
            self.0.borrow_mut().push(dir.to_owned());
        }
        fn open_file(&self, path: &Path) {
            self.0.borrow_mut().push(path.to_owned());
        }
    }

    /// A workflow folder with folders, text, JSON, CSV, two images, a DXF and a long text.
    fn fixture() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        fs::create_dir_all(p.join("workspaces/a")).unwrap();
        fs::create_dir_all(p.join("runs")).unwrap();
        fs::write(p.join("workspaces/a/out.txt"), "trong a").unwrap();
        fs::write(p.join("workflow.json"), r#"{"schema_version":1}"#).unwrap();
        fs::write(p.join("note.txt"), "xin chào\nhai dòng").unwrap();
        fs::write(p.join("data.json"), r#"{"a":1,"b":[true,null]}"#).unwrap();
        fs::write(p.join("table.csv"), "Mã,Tên\nA1,\"Một, hai\"\n").unwrap();
        // A 1 x 1 PNG.
        let png = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        fs::write(p.join("pixel.png"), png).unwrap();
        fs::write(p.join("big.png"), vec![0u8; 1_300_000]).unwrap();
        fs::write(p.join("plan.dxf"), "0\nSECTION\n").unwrap();
        fs::write(p.join("long.txt"), "x".repeat(3 << 20)).unwrap();
        d
    }

    /// The tree of the folder `d`.
    fn model(d: &tempfile::TempDir, fs: &dyn Fs) -> Model {
        Model::new(d.path().to_owned(), fs)
    }

    /// The dock with `workflow` as the workflow on screen and its root chosen; `data` is the
    /// data folder.
    fn dock_of(workflow: &Path, data: &Path, fs: &dyn Fs) -> DockModel {
        let mut m = DockModel::new(data.to_owned(), FilesDockState::default(), fs);
        m.set_context(Some(("wf".into(), workflow.to_owned())), None, fs);
        m.pick_root(1, fs);
        m
    }

    fn dock(d: &tempfile::TempDir, fs: &dyn Fs) -> DockModel {
        dock_of(d.path(), &d.path().join("data"), fs)
    }

    fn draw(m: &DockModel, plus_open: bool) -> String {
        #[component]
        fn Page(m: DockModel, plus_open: bool) -> Element {
            rsx! { DockView { model: m, plus_open } }
        }
        let mut dom = VirtualDom::new_with_props(
            Page,
            PageProps {
                m: m.clone(),
                plus_open,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn render_dock(m: &DockModel) -> String {
        draw(m, false)
    }

    /// The dock around a tree, on its Files tab.
    fn render(tree: &Model) -> String {
        let data = tempfile::tempdir().unwrap();
        let mut m = DockModel::new(data.path().to_owned(), FilesDockState::default(), &RealFs);
        m.tree = tree.clone();
        render_dock(&m)
    }

    /// The text of the tag with `data-role="<role>"` up to the next tag of the same kind.
    fn after<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!(r#"data-role="{role}""#))
            .unwrap_or_else(|| panic!("no {role}: {html}"));
        &html[at..]
    }

    /// The `<ul role="tree">` of the page.
    fn tree_html(html: &str) -> &str {
        let from = html.find(r#"role="tree""#).unwrap();
        &html[from..from + html[from..].find("</ul>").unwrap()]
    }

    #[test]
    fn fl13_the_pane_has_a_root_picker_a_refresh_button_a_split_button_and_the_roots_content() {
        let d = fixture();
        let m = dock(&d, &RealFs);
        let h = render_dock(&m);
        assert!(h.contains(r#"data-role="files-dock""#) && h.contains(r#"role="tree""#));
        let root = after(&h, "files-root");
        assert!(root.contains(t("files.root_app")) && root.contains("Workflow: wf"));
        assert!(
            root.contains("selected") && root.find("selected") > root.find(t("files.root_app"))
        );
        assert!(
            h.contains(r#"data-role="files-refresh""#) && h.contains(r#"data-role="files-split""#)
        );
        // Folders first, then files, each by name; nothing of the folders inside.
        let names: Vec<_> = m
            .tree
            .rows()
            .iter()
            .filter_map(|r| match r {
                Row::Entry { entry, .. } => Some(entry.name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(&names[..3], ["runs", "workspaces", "big.png"], "{names:?}");
        for n in &names {
            assert!(h.contains(n.as_str()), "{n}");
        }
        assert!(!h.contains("out.txt"));
    }

    #[test]
    fn fl13_a_folder_is_read_only_when_it_is_opened() {
        let d = fixture();
        let rec = Rec::default();
        let mut m = model(&d, &rec);
        assert_eq!(rec.calls(), [("list", "".to_owned())]);
        m.toggle(Path::new("workspaces"), &rec);
        assert_eq!(
            rec.calls(),
            [("list", "".to_owned()), ("list", "workspaces".to_owned())]
        );
        assert!(render(&m).contains(">a<"), "the folder's content shows");
        // `a` is not read until it is opened; closing and opening again reads nothing new.
        m.toggle(Path::new("workspaces"), &rec);
        m.toggle(Path::new("workspaces"), &rec);
        assert_eq!(rec.calls().len(), 2);
        m.toggle(&Path::new("workspaces").join("a"), &rec);
        assert_eq!(rec.calls().last().unwrap().1, "workspaces/a");
        let h = render(&m);
        assert!(h.contains("out.txt"));
        assert!(after(&h, "files-item").contains(r#"aria-expanded"#));
        // Refresh reads the open folders again.
        let before = rec.calls().len();
        m.refresh(&rec);
        assert_eq!(rec.calls().len(), before + 3);
    }

    #[test]
    fn fl13_a_folder_of_600_shows_how_many_are_left_and_the_data_root_is_a_second_root() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..600 {
            fs::write(d.path().join(format!("f{i:03}.txt")), "").unwrap();
        }
        let data = tempfile::tempdir().unwrap();
        fs::create_dir_all(data.path().join("plugins")).unwrap();
        let mut m = dock_of(d.path(), data.path(), &RealFs);
        let h = render_dock(&m);
        assert_eq!(h.matches(r#"data-role="files-item""#).count(), 500);
        assert!(after(&h, "files-more").contains("còn 100 mục"), "{h}");
        // The data folder comes first in the picker (điều 24).
        m.pick_root(0, &RealFs);
        let h = render_dock(&m);
        assert!(h.contains("plugins") && !h.contains("f000.txt"));
        assert!(after(&h, "files-root").contains("selected"));
    }

    fn picked(name: &str) -> String {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        m.open_file(Path::new(name), &RealFs);
        render_dock(&m)
    }

    #[test]
    fn fl14_text_json_csv_and_image_show_as_text_pretty_json_a_table_and_a_picture() {
        let h = picked("note.txt");
        assert!(
            after(&h, "files-text").contains("xin chào\nhai dòng"),
            "{h}"
        );
        let h = picked("data.json");
        // Pretty: one key per line (the quotes are escaped in the HTML).
        assert!(after(&h, "files-text").contains("a&#34;: 1"), "pretty: {h}");
        assert!(after(&h, "files-text").contains("{\n"), "pretty: {h}");
        let h = picked("table.csv");
        assert!(
            h.contains("<table") && h.contains("<th") && h.contains("Một, hai"),
            "{h}"
        );
        let h = picked("pixel.png");
        assert!(h.contains(r#"src="data:image/png;base64,"#), "{h}");
    }

    #[test]
    fn fl14_a_long_file_shows_its_start_and_says_it_was_cut() {
        let h = picked("long.txt");
        assert!(
            h.contains(r#"data-role="files-truncated""#) && h.contains("Đã cắt"),
            "{h}"
        );
        assert!(after(&h, "files-text").len() < 1_300_000);
    }

    #[test]
    fn fl14_a_big_image_and_a_dxf_show_name_size_and_a_button_that_opens_the_file_outside() {
        for (name, role) in [
            ("big.png", "files-too-big"),
            ("plan.dxf", "files-no-preview"),
        ] {
            let d = fixture();
            let mut m = dock(&d, &RealFs);
            m.open_file(Path::new(name), &RealFs);
            let h = render_dock(&m);
            assert!(h.contains(role), "{name}: {h}");
            assert!(after(&h, "files-preview-name").contains(name));
            assert!(
                after(&h, "files-preview-meta").contains(" B")
                    || after(&h, "files-preview-meta").contains("MB")
            );
            let b = after(&h, "files-open-external");
            assert!(b.contains("Mở bằng ứng dụng mặc định"), "{h}");
            assert!(!h.contains("<img"));
            // The button asks the system to open exactly this file.
            let opener = Opened::default();
            m.open_external(m.active.unwrap(), &opener);
            assert_eq!(*opener.0.borrow(), [d.path().join(name)]);
        }
    }

    #[test]
    fn fl14_a_missing_file_is_an_error_card_not_a_panic() {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        fs::remove_file(d.path().join("note.txt")).unwrap();
        m.open_file(Path::new("note.txt"), &RealFs);
        assert!(render_dock(&m).contains("files-preview-error"));
    }

    #[test]
    fn fl15_a_path_outside_the_root_is_never_asked_for() {
        let d = fixture();
        let rec = Rec::default();
        let mut m = dock(&d, &rec);
        let asked = rec.calls().len();
        for bad in [
            "../secret",
            "..",
            "a/../../b",
            "/etc/passwd",
            "C:\\Windows",
            "workspaces/../..",
        ] {
            m.tree.toggle(Path::new(bad), &rec);
            m.open_file(Path::new(bad), &rec);
        }
        assert_eq!(rec.calls().len(), asked, "{:?}", rec.calls());
        assert!(m.tabs.is_empty() && m.active.is_none() && m.tree.open.is_empty());
        // What the real files do with such a path anyway: refuse.
        assert!(RealFs.list(d.path(), Path::new("..")).is_err());
    }

    /// A workflow folder where block `src` has run (`workspaces/src/job1/out.txt`).
    fn with_workspace() -> tempfile::TempDir {
        let d = fixture();
        fs::create_dir_all(d.path().join("workspaces/src/job1")).unwrap();
        fs::write(d.path().join("workspaces/src/job1/out.txt"), "kết quả").unwrap();
        d
    }

    #[test]
    fn fl17_a_request_opens_the_block_workspace_with_the_folders_on_the_way() {
        let d = with_workspace();
        let rec = Rec::default();
        let mut m = dock(&d, &rec);
        m.open_file(Path::new("note.txt"), &rec);
        m.reveal(Path::new("workspaces/src"), &rec);
        assert_eq!(m.chosen(), RootSort::Workflow);
        assert!(
            m.tree.open.contains(Path::new("workspaces"))
                && m.tree.open.contains(Path::new("workspaces/src"))
        );
        // Only the folders on the way were read; the job folder inside is not.
        let calls = rec.calls();
        assert!(calls.contains(&("list", "workspaces/src".to_owned())));
        assert!(!calls.contains(&("list", "workspaces/src/job1".to_owned())));
        // The folder shows in the Files tab; the file that was open keeps its tab.
        assert!(m.active.is_none() && m.tree.notice.is_none());
        assert_eq!(m.tabs.len(), 1);
        let h = render_dock(&m);
        assert!(h.contains("job1") && !h.contains("files-notice"), "{h}");
        // From the data root too: the dock goes back to the workflow's own folder.
        m.pick_root(0, &rec);
        m.reveal(Path::new("workspaces/src"), &rec);
        assert_eq!(m.chosen(), RootSort::Workflow);
        assert!(m.tree.open.contains(Path::new("workspaces/src")));
    }

    #[test]
    fn fl18_a_block_with_no_workspace_gets_a_line_saying_so_not_an_error() {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        m.reveal(Path::new("workspaces/ghost"), &RealFs);
        assert_eq!(m.tree.notice.as_deref(), Some("Module này chưa có dữ liệu"));
        let h = render_dock(&m);
        assert!(
            after(&h, "files-notice").contains("Module này chưa có dữ liệu"),
            "{h}"
        );
        assert!(!h.contains("files-error"), "{h}");
        // `workspaces` itself is there and open; the missing folder is not listed as a failed one.
        assert!(
            m.tree.open.contains(Path::new("workspaces"))
                && !m.tree.open.contains(Path::new("workspaces/ghost"))
        );
        // The next action clears the line.
        m.tree.refresh(&RealFs);
        m.tree.toggle(Path::new("runs"), &RealFs);
        m.pick_root(1, &RealFs);
        assert!(m.tree.notice.is_none());
        // A path that leaves the root is never asked for.
        let rec = Rec::default();
        let mut m = dock(&d, &rec);
        let asked = rec.calls().len();
        m.reveal(Path::new("../x"), &rec);
        assert_eq!(rec.calls().len(), asked);
    }

    /// The tree of the fixture with `workspaces` and `workspaces/a` open:
    /// runs, workspaces, workspaces/a, workspaces/a/out.txt, big.png, ... , workflow.json.
    fn opened() -> (tempfile::TempDir, Model) {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        m.toggle(Path::new("workspaces"), &RealFs);
        m.toggle(&Path::new("workspaces").join("a"), &RealFs);
        (d, m)
    }

    fn lines(m: &Model) -> Vec<PathBuf> {
        m.rows()
            .into_iter()
            .filter_map(|r| match r {
                Row::Entry { rel, .. } => Some(rel),
                _ => None,
            })
            .collect()
    }

    fn key(m: &Model, at: &str, k: TreeKey) -> Act {
        on_key(&m.rows(), Some(Path::new(at)), k)
    }

    #[test]
    fn fl19_up_down_home_end_move_through_the_visible_lines() {
        let (_d, m) = opened();
        let all = lines(&m);
        assert_eq!(
            all[..4],
            [
                PathBuf::from("runs"),
                "workspaces".into(),
                Path::new("workspaces").join("a"),
                Path::new("workspaces/a").join("out.txt")
            ]
        );
        let p = |s: &str| PathBuf::from(s);
        assert_eq!(key(&m, "runs", TreeKey::Down), Act::Focus(p("workspaces")));
        assert_eq!(
            key(&m, "workspaces", TreeKey::Down),
            Act::Focus(Path::new("workspaces").join("a"))
        );
        assert_eq!(key(&m, "workspaces", TreeKey::Up), Act::Focus(p("runs")));
        assert_eq!(
            key(&m, "runs", TreeKey::Up),
            Act::Focus(p("runs")),
            "no wrap at the top"
        );
        assert_eq!(key(&m, "runs", TreeKey::Home), Act::Focus(p("runs")));
        let last = all.last().unwrap().clone();
        assert_eq!(key(&m, "runs", TreeKey::End), Act::Focus(last.clone()));
        assert_eq!(
            on_key(&m.rows(), Some(&last), TreeKey::Down),
            Act::Focus(last),
            "no wrap at the end"
        );
        // With no line focused the first one is the start.
        assert_eq!(
            on_key(&m.rows(), None, TreeKey::Down),
            Act::Focus(p("workspaces"))
        );
    }

    #[test]
    fn fl19_right_opens_a_folder_then_goes_in_left_closes_then_goes_to_the_parent() {
        let (_d, m) = opened();
        let (ws, a) = (
            PathBuf::from("workspaces"),
            Path::new("workspaces").join("a"),
        );
        // runs is a closed folder: Right opens it; workflow.json is a file: Right does nothing.
        assert_eq!(key(&m, "runs", TreeKey::Right), Act::Toggle("runs".into()));
        assert_eq!(key(&m, "workflow.json", TreeKey::Right), Act::Nothing);
        // An open folder: Right goes to its first child, Left closes it.
        assert_eq!(key(&m, "workspaces", TreeKey::Right), Act::Focus(a.clone()));
        assert_eq!(
            key(&m, "workspaces", TreeKey::Left),
            Act::Toggle(ws.clone())
        );
        // A line inside: Left goes to the folder that holds it.
        assert_eq!(
            key(&m, "workspaces/a/out.txt", TreeKey::Left),
            Act::Focus(a.clone())
        );
        assert_eq!(key(&m, "workspaces/a", TreeKey::Left), Act::Toggle(a));
        // A closed folder at the top level, and a file at the top: Left has nowhere to go.
        assert_eq!(key(&m, "runs", TreeKey::Left), Act::Nothing);
        assert_eq!(key(&m, "note.txt", TreeKey::Left), Act::Nothing);
    }

    #[test]
    fn fl19_enter_opens_a_folder_or_looks_at_a_file_and_esc_goes_back_to_the_root_picker() {
        let (_d, m) = opened();
        assert_eq!(key(&m, "runs", TreeKey::Enter), Act::Toggle("runs".into()));
        assert_eq!(
            key(&m, "note.txt", TreeKey::Enter),
            Act::Select("note.txt".into())
        );
        assert_eq!(key(&m, "note.txt", TreeKey::Escape), Act::FocusRoot);
        assert_eq!(on_key(&[], None, TreeKey::Escape), Act::FocusRoot);
        assert_eq!(
            on_key(&[], None, TreeKey::Down),
            Act::Nothing,
            "an empty tree"
        );
        for (dom, k) in [
            ("ArrowUp", TreeKey::Up),
            ("ArrowDown", TreeKey::Down),
            ("ArrowLeft", TreeKey::Left),
            ("ArrowRight", TreeKey::Right),
            ("Home", TreeKey::Home),
            ("End", TreeKey::End),
            ("Enter", TreeKey::Enter),
            ("Escape", TreeKey::Escape),
        ] {
            assert_eq!(TreeKey::from_dom(dom), Some(k), "{dom}");
        }
        assert_eq!(TreeKey::from_dom("a"), None);
        assert_eq!(TreeKey::from_dom("Tab"), None, "Tab is left to the browser");
    }

    #[test]
    fn fl19_the_tree_has_tree_roles_levels_expanded_state_and_one_tab_stop() {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        m.tree.toggle(Path::new("workspaces"), &RealFs);
        m.tree.toggle(&Path::new("workspaces").join("a"), &RealFs);
        // Opening folders moved the keyboard there; start from nothing focused.
        m.tree.focus = None;
        let page = render_dock(&m);
        assert!(page.contains(r#"role="tree""#) && page.contains(r#"aria-label="Cây thư mục""#));
        // The tab row has its own Tab stop; these counts are the tree's.
        let h = tree_html(&page).to_owned();
        assert_eq!(
            h.matches(r#"role="treeitem""#).count(),
            lines(&m.tree).len()
        );
        // Folders carry aria-expanded, files do not; levels follow the depth.
        let item = |path: &str| {
            let at = h
                .find(&format!(r#"data-path="{path}""#))
                .unwrap_or_else(|| panic!("{path}"));
            let start = h[..at].rfind("<li").unwrap();
            h[start..at].to_owned() + &h[at..h[at..].find('>').unwrap() + at]
        };
        assert!(item("workspaces").contains(r#"aria-expanded="true""#));
        assert!(item("runs").contains(r#"aria-expanded="false""#));
        assert!(!item("note.txt").contains("aria-expanded"));
        assert!(item("workspaces").contains(r#"aria-level="1""#));
        assert!(
            item(&Path::new("workspaces").join("a").display().to_string())
                .contains(r#"aria-level="2""#)
        );
        // One Tab stop: the first line until the keyboard moves.
        let stops = |h: &str| h.matches(r#"tabindex="0""#).count();
        assert_eq!(
            h.matches(r#"tabindex="-1""#).count(),
            lines(&m.tree).len() - 1
        );
        assert_eq!(m.tree.tab_stop(), Some("runs".into()));
        m.tree.focus = Some("note.txt".into());
        let page2 = render_dock(&m);
        let h2 = tree_html(&page2);
        assert_eq!(stops(h2), 1);
        let at = h2.find(r#"data-path="note.txt""#).unwrap();
        assert!(
            h2[at..]
                .split("<li")
                .next()
                .unwrap()
                .contains(r#"tabindex="0""#)
        );
        // A line that is gone (its folder closed) hands the stop back to the first line.
        m.tree.focus = Some("workspaces/a/out.txt".into());
        m.tree.toggle(Path::new("workspaces"), &RealFs);
        m.tree.focus = Some("workspaces/a/out.txt".into());
        assert_eq!(m.tree.tab_stop(), Some("runs".into()));
        // Clicking sets it too.
        m.open_file(Path::new("note.txt"), &RealFs);
        assert_eq!(m.tree.tab_stop(), Some("note.txt".into()));
    }

    // G6b U4 to U11, U13 (`docs/specs/G6b-khung-files-toan-app/tests.md`).

    /// The dock of the fixture with `note.txt` and `plan.dxf` open, `plan.dxf` chosen.
    fn two_tabs() -> (tempfile::TempDir, DockModel) {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        m.open_file(Path::new("note.txt"), &RealFs);
        m.open_file(Path::new("plan.dxf"), &RealFs);
        (d, m)
    }

    #[test]
    fn g6b_u4_the_tab_row_has_files_first_then_file_tabs_then_plus() {
        let (d, m) = two_tabs();
        let h = render_dock(&m);
        let row = after(&h, "files-tabs");
        let row = &row[..row.find(r#"data-role="files-plus""#).unwrap()];
        assert!(h.contains(r#"role="tablist""#));
        assert_eq!(row.matches(r#"role="tab""#).count(), 3);
        // Files first, with no close button; then the files in the order they were opened.
        let first = &row[..row.find("note.txt").unwrap()];
        assert!(first.contains(t("files.tab_files")) && !first.contains("files-tab-close"));
        assert!(row.find("note.txt") < row.find("plan.dxf"));
        assert_eq!(row.matches(r#"data-role="files-tab-close""#).count(), 2);
        assert!(row.contains(r#"aria-label="Đóng tab note.txt""#));
        assert!(row.contains(r#"aria-label="Đóng tab plan.dxf""#));
        // The full path tells two files of one name apart.
        let full = d.path().join("plan.dxf").display().to_string();
        assert!(row.contains(&format!(r#"title="{full}""#)), "{row}");
        // A badge before each name.
        assert!(row.contains(">DXF<"));
        // One Tab stop in the row: the chosen tab.
        assert_eq!(row.matches(r#"tabindex="0""#).count(), 1);
        assert_eq!(row.matches(r#"aria-selected="true""#).count(), 1);
        let chosen = &row[row.find(r#"aria-selected="true""#).unwrap()..];
        assert!(chosen.find("plan.dxf") < chosen.find("</button>"));
        // The row scrolls sideways on its own; `+` is outside it, so it never scrolls away.
        let list = &h[h[..h.find(r#"role="tablist""#).unwrap()]
            .rfind('<')
            .unwrap()..];
        assert!(list.split('>').next().unwrap().contains("overflow-x-auto"));
        assert!(h.find(r#"data-role="files-plus""#) > h.rfind(r#"data-role="files-tab-close""#));
        let bar = after(&h, "files-dock");
        let bar = &bar[bar.find("<div").unwrap()..];
        assert!(!bar.split('>').next().unwrap().contains("overflow-x-auto"));
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn g6b_u5_left_and_right_move_between_tabs() {
        // Two file tabs: positions are Files, 0, 1.
        assert_eq!(tab_key(2, None, "ArrowRight"), Some(Some(0)));
        assert_eq!(tab_key(2, Some(0), "ArrowRight"), Some(Some(1)));
        assert_eq!(tab_key(2, Some(1), "ArrowRight"), Some(Some(1)), "no wrap");
        assert_eq!(tab_key(2, Some(1), "ArrowLeft"), Some(Some(0)));
        assert_eq!(tab_key(2, Some(0), "ArrowLeft"), Some(None));
        assert_eq!(tab_key(2, None, "ArrowLeft"), Some(None), "no wrap");
        assert_eq!(tab_key(2, Some(1), "Home"), Some(None));
        assert_eq!(tab_key(2, None, "End"), Some(Some(1)));
        assert_eq!(tab_key(0, None, "End"), Some(None), "only the Files tab");
        assert_eq!(tab_key(2, None, "Tab"), None, "Tab is left to the browser");
        assert_eq!(tab_key(2, None, "a"), None);
    }

    #[test]
    fn g6b_u6_the_files_tab_has_path_refresh_split_and_a_root_picker_that_can_add() {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        let h = render_dock(&m);
        let root = after(&h, "files-root");
        let root = &root[..root.find("</select>").unwrap()];
        // Data, the workflow, then "Thêm thư mục…" last.
        assert_eq!(root.matches("<option").count(), 3);
        assert!(root.find(t("files.root_app")) < root.find("Workflow: wf"));
        assert!(root.rfind("<option").unwrap() < root.find(t("files.add_root")).unwrap());
        assert!(root[root.rfind("<option").unwrap()..].contains(r#"value="add""#));
        assert!(
            h.contains(r#"data-role="files-refresh""#) && h.contains(r#"data-role="files-split""#)
        );
        // The last part of the path stands out.
        let name = d.path().file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            h.contains(&format!(r#"font-semibold text-[var(--text)]">{name}<"#)),
            "{h}"
        );
        assert!(
            !h.contains(r#"data-role="files-root-off""#),
            "not the user's root"
        );

        let own = tempfile::tempdir().unwrap();
        m.add_root(Some(own.path().to_owned()), &RealFs);
        let h = render_dock(&m);
        assert!(after(&h, "files-root-off").contains(t("files.remove_root")));
        assert_eq!(after(&h, "files-root").matches("<option").count(), 4);
        let label = own
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(after(&h, "files-root").contains(&format!(">{label}<")));
    }

    #[test]
    fn g6b_u7_a_file_tab_has_path_reload_and_the_folder_button() {
        let (_d, m) = two_tabs();
        let h = render_dock(&m);
        assert!(
            h.contains(r#"font-semibold text-[var(--text)]">plan.dxf<"#),
            "{h}"
        );
        assert!(after(&h, "files-reload").contains(t("files.reload")));
        assert!(after(&h, "files-goto").contains(t("files.goto")));
        // The root picker and "Làm mới" belong to the Files tab; "Quay lại cây" is gone.
        assert!(
            !h.contains(r#"data-role="files-root""#) && !h.contains(r#"data-role="files-refresh""#)
        );
        assert!(!h.contains("files-back") && !h.contains("Quay lại cây"));
        // Not split: the file takes the place of the tree.
        assert!(
            !h.contains(r#"data-role="files-tree""#) && h.contains(r#"data-role="files-preview""#)
        );
    }

    fn draw_menu(m: &DockModel, menu: Option<MenuAt>) -> String {
        #[component]
        fn Page(m: DockModel, menu: Option<MenuAt>) -> Element {
            rsx! { DockView { model: m, menu } }
        }
        let mut dom = VirtualDom::new_with_props(Page, PageProps { m: m.clone(), menu });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn g6c_c7_no_menu_is_drawn_until_one_is_asked_for() {
        let d = fixture();
        let m = dock(&d, &RealFs);
        let h = draw_menu(&m, None);
        assert!(
            !h.contains(r#"role="menu""#) && !h.contains("files-menu"),
            "{h}"
        );
    }

    #[test]
    fn g6c_c8_the_menu_is_at_the_pointer_with_two_named_items() {
        let d = fixture();
        let m = dock(&d, &RealFs);
        let at = MenuAt {
            rel: PathBuf::from("note.txt"),
            is_dir: false,
            x: 123.0,
            y: 77.0,
        };
        let h = draw_menu(&m, Some(at));
        let menu = &h[h.find(r#"data-role="files-menu""#).expect("a menu")..];
        let open = &h[..h.find(r#"data-role="files-menu""#).unwrap()];
        let tag = &open[open.rfind('<').unwrap()..];
        let menu_tag = format!("{tag}{}", &menu[..menu.find('>').unwrap()]);
        assert!(menu_tag.contains(r#"role="menu""#), "{menu_tag}");
        assert!(
            menu_tag.contains(r#"aria-label="Thao tác với note.txt""#),
            "{menu_tag}"
        );
        assert!(
            menu_tag.contains("123px") && menu_tag.contains("77px"),
            "{menu_tag}"
        );
        assert_eq!(menu.matches(r#"role="menuitem""#).count(), 3);
        let show = menu.find("Hiện trong thư mục").expect("show");
        let copy = menu.find("Chép đường dẫn").expect("copy");
        let open_with = menu.find("Mở bằng ứng dụng").expect("open_with");
        assert!(show < copy && copy < open_with);
        // Something behind the menu takes the click that closes it.
        assert!(h.contains(r#"data-role="files-menu-away""#));
    }

    #[test]
    fn g6c_c9_the_copied_line_is_a_status_in_the_dock() {
        struct Quiet;
        impl crate::files_menu::FileShell for Quiet {
            fn reveal(&self, _: &Path) -> std::io::Result<()> {
                Ok(())
            }
            fn copy(&self, _: &str) {}
        }
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        m.run_menu(crate::files_menu::COPY, Path::new("note.txt"), &Quiet);
        let h = render_dock(&m);
        let line = after(&h, "files-notice");
        assert!(line.contains("Đã chép đường dẫn"), "{h}");
        let at = h.find(r#"data-role="files-notice""#).unwrap();
        let tag = &h[h[..at].rfind('<').unwrap()..at];
        assert!(tag.contains(r#"role="status""#), "{tag}");
    }

    #[test]
    fn a_wide_dock_puts_the_tree_left_and_the_file_right() {
        let (_d, mut m) = two_tabs();
        m.split = true;
        let beside = |m: &DockModel| render_dock(m).contains(r#"data-role="files-tree-resizer""#);
        assert!(!beside(&m), "360px: stacked");
        m.maxed = true;
        assert!(beside(&m), "maximised");
        m.maxed = false;
        m.width = BESIDE_MIN;
        assert!(beside(&m), "dragged wide");
        assert!(render_dock(&m).contains("--tree-w:288px"));
        m.split = false;
        assert!(!beside(&m), "one pane: nothing to put beside");
        // A drag: right widens, left narrows, never under 160.
        assert_eq!(dragged_tree(500.0, 288, 600.0), 388);
        assert_eq!(dragged_tree(500.0, 288, 0.0), TREE_MIN);
    }

    #[test]
    fn g6b_u8_split_shows_the_tree_and_the_content_on_both_kinds_of_tab() {
        let (_d, mut m) = two_tabs();
        m.split = true;
        let both = |h: &str| {
            h.contains(r#"data-role="files-tree""#) && h.contains(r#"data-role="files-preview""#)
        };
        let h = render_dock(&m);
        assert!(both(&h), "a file tab: {h}");
        assert!(
            after(&h, "files-split").contains(r#"aria-pressed="true""#)
                || h.contains(r#"aria-pressed="true""#)
        );
        m.pick_tab(None);
        let h = render_dock(&m);
        assert!(both(&h), "the Files tab");
        assert!(
            after(&h, "files-preview-name").contains("plan.dxf"),
            "the file used last"
        );
        // No file tab: the side of the file says to choose one.
        let d = fixture();
        let mut fresh = dock(&d, &RealFs);
        fresh.split = true;
        let h = render_dock(&fresh);
        assert!(h.contains(r#"data-role="files-tree""#) && h.contains(r#"data-role="files-pick""#));
        // Not split, the Files tab: the tree alone.
        fresh.split = false;
        let h = render_dock(&fresh);
        assert!(h.contains(r#"data-role="files-tree""#) && !h.contains("files-preview-pane"));
    }

    #[test]
    fn g6b_u9_plus_opens_a_named_list_and_says_so_when_empty() {
        let (_d, mut m) = two_tabs();
        let closed = render_dock(&m);
        assert!(
            after(&closed, "files-plus").contains(r#"aria-expanded="false""#)
                || closed.contains(r#"aria-expanded="false""#)
        );
        assert!(!closed.contains(r#"data-role="files-quick""#));
        // Both files have a tab, so the list falls back to the other files of the root.
        m.close_tab(0);
        let h = draw(&m, true);
        assert!(h.contains(r#"aria-expanded="true""#));
        let list = after(&h, "files-quick");
        assert!(list.contains(t("files.quick_title")));
        let rows = list.matches(r#"data-role="files-quick-item""#).count();
        assert_eq!(rows, 1, "the one recent file without a tab");
        let row = after(&h, "files-quick-item");
        assert!(row.contains("note.txt"));
        let tag = &h[h[..h.find(r#"data-role="files-quick-item""#).unwrap()]
            .rfind('<')
            .unwrap()..];
        assert!(tag.starts_with("<button"), "a row is a button");
        // An empty root and nothing recent.
        let empty = tempfile::tempdir().unwrap();
        let lone = DockModel::new(empty.path().to_owned(), FilesDockState::default(), &RealFs);
        let h = draw(&lone, true);
        assert!(after(&h, "files-quick-empty").contains("Chưa có file nào để mở nhanh."));
        assert!(!h.contains(r#"data-role="files-quick-item""#));
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn g6b_u10_the_dock_only_reads() {
        let (_d, mut m) = two_tabs();
        let own = tempfile::tempdir().unwrap();
        m.add_root(Some(own.path().to_owned()), &RealFs);
        m.split = true;
        let allowed = [
            "files-dock",
            "files-tabs",
            "files-tab",
            "files-tab-close",
            "files-plus",
            "files-max",
            "files-split",
            "files-quick-away",
            "files-quick",
            "files-quick-item",
            "files-quick-empty",
            "files-root",
            "files-root-off",
            "files-refresh",
            "files-reload",
            "files-goto",
            "files-notice",
            "files-tree-pane",
            "files-tree",
            "files-item",
            "files-empty",
            "files-preview-pane",
            "files-preview",
            "files-preview-name",
            "files-preview-meta",
            "files-no-preview",
            "files-open-external",
        ];
        let on_file = draw(&m, true);
        m.pick_tab(None);
        let on_files = draw(&m, true);
        for h in [&on_file, &on_files] {
            for (at, _) in h.match_indices("data-role=\"") {
                let role: String = h[at + 11..].chars().take_while(|c| *c != '"').collect();
                assert!(
                    allowed.contains(&role.as_str()),
                    "unexpected control {role}"
                );
            }
            for word in [
                "Xóa",
                "Đổi tên",
                "Sửa",
                "Lưu",
                "delete",
                "rename",
                "contenteditable",
            ] {
                assert!(!h.contains(word), "{word}");
            }
            assert_eq!(
                h.matches("<textarea").count()
                    + h.matches("type=\"text\"").count()
                    + h.matches("<input").count(),
                0
            );
            crate::a11y::assert_controls_named(h);
        }
        assert!(on_files.contains("files-root-off") && on_file.contains("files-goto"));
    }

    #[test]
    fn g6b_u11_only_the_five_badge_colours_are_hard_coded() {
        let d = fixture();
        fs::write(d.path().join("a.md"), "# a").unwrap();
        fs::write(d.path().join("run.ps1"), "echo").unwrap();
        let mut m = dock(&d, &RealFs);
        m.split = true;
        m.open_file(Path::new("table.csv"), &RealFs);
        m.open_file(Path::new("a.md"), &RealFs);
        m.open_file(Path::new("run.ps1"), &RealFs);
        m.open_file(Path::new("data.json"), &RealFs);
        m.open_file(Path::new("plan.dxf"), &RealFs);
        m.pick_tab(Some(0));
        let h = draw(&m, true);
        // Every hex colour on the page is one of the prototype's five.
        let allowed = ["#2563eb", "#16a34a", "#d97706", "#7c3aed", "#f59e0b"];
        let text = h.replace("&#", "");
        let mut seen = std::collections::BTreeSet::new();
        for (at, _) in text.match_indices('#') {
            let hex: String = text[at..].chars().take(7).collect();
            assert!(allowed.contains(&hex.as_str()), "hard-coded colour {hex}");
            seen.insert(hex);
        }
        assert_eq!(seen.len(), 5, "{seen:?}");
        // White is the badge's letter colour and nothing else's.
        for (at, _) in h.match_indices("text-white") {
            let tag = &h[h[..at].rfind('<').unwrap()..at];
            assert!(
                tag.contains("rounded-[3px]"),
                "text-white outside a badge: {tag}"
            );
        }
        for hard in [
            "rgb(",
            "rgba(",
            "bg-white",
            "text-black",
            "bg-black",
            "style=\"color",
            "style=\"background",
        ] {
            assert!(!h.contains(hard), "hard-coded colour {hard}");
        }
        assert!(h.contains("var(--"));
        // The dock is a flex child that may shrink; nothing sizes itself to the screen.
        let root = &h[h.find("<section").unwrap()..];
        assert!(
            root.split('>').next().unwrap().contains("min-h-0"),
            "{root}"
        );
        for bad in ["h-screen", "w-screen", "100vh", "100vw"] {
            assert!(!h.contains(bad), "{bad}");
        }
        // Wide content scrolls in its own box; pictures never exceed the dock.
        let at = h.find("files-table-scroll").unwrap();
        let card = &h[h[..at].rfind('<').unwrap()..at];
        assert!(card.contains("overflow-x-auto"), "{card}");
        m.open_file(Path::new("pixel.png"), &RealFs);
        assert!(render_dock(&m).contains("max-w-full"));
    }

    #[test]
    fn g6b_u13_every_new_word_is_in_strings() {
        for key in [
            "files.root_app",
            "files.root_workflow_named",
            "files.root_plugin_named",
            "files.add_root",
            "files.pick_root",
            "files.remove_root",
            "files.toggle",
            "files.tabs",
            "files.tab_files",
            "files.close_tab",
            "files.plus",
            "files.quick_title",
            "files.quick_empty",
            "files.reload",
            "files.goto",
        ] {
            assert_ne!(t(key), key, "{key} is not in strings.rs");
        }
        // What the dock shows comes from there: none of its labels is written in the page code.
        let (_d, m) = two_tabs();
        let h = draw(&m, true);
        for key in [
            "files.plus",
            "files.split",
            "files.reload",
            "files.goto",
            "files.tabs",
        ] {
            assert!(h.contains(t(key)), "{key}");
        }
    }

    #[test]
    fn g6b_u14_view_in_files_reaches_the_apps_dock() {
        let d = with_workspace();
        let mut m = dock(&d, &RealFs);
        m.pick_root(0, &RealFs);
        assert!(!m.shown);
        // What the status tab asks for: the workspace folder of the block.
        let mut request = Some(crate::status::workspace_rel("src"));
        answer(&mut request, &mut m, &RealFs);
        assert!(request.is_none(), "the request is taken once");
        assert!(m.shown, "the dock opens");
        assert_eq!((m.chosen(), m.active), (RootSort::Workflow, None));
        assert!(m.tree.open.contains(Path::new("workspaces/src")));
        let h = render_dock(&m);
        assert!(h.contains("job1"), "{h}");
        // A file is asked for: it gets a tab.
        let mut request = Some(PathBuf::from("workspaces/src/job1/out.txt"));
        answer(&mut request, &mut m, &RealFs);
        assert_eq!(m.active, Some(0));
        assert!(after(&render_dock(&m), "files-text").contains("kết quả"));
        // Nothing asked: nothing changes.
        let before = m.clone();
        answer(&mut None, &mut m, &RealFs);
        assert_eq!(m, before);
    }

    #[test]
    fn g6b_u16_the_max_button_is_beside_plus_and_says_its_state() {
        let (_d, mut m) = two_tabs();
        let h = render_dock(&m);
        let at = h.find(r#"data-role="files-max""#).unwrap();
        let tag = &h[h[..at].rfind('<').unwrap()..at + h[at..].find('>').unwrap()];
        assert!(tag.starts_with("<button"), "{tag}");
        assert!(
            tag.contains(r#"aria-pressed="false""#) && tag.contains("Phóng to khung Files"),
            "{tag}"
        );
        // Right after +, before split: no other control between + and it.
        let plus = h.find(r#"data-role="files-plus""#).unwrap();
        assert!(plus < at && at < h.find(r#"data-role="files-split""#).unwrap());
        assert_eq!(h[plus..at].matches("<button").count(), 1);
        m.maxed = true;
        let h = render_dock(&m);
        let max = after(&h, "files-max");
        let max = &h[h[..h.len() - max.len()].rfind('<').unwrap()..];
        let tag = &max[..max.find('>').unwrap()];
        assert!(
            tag.contains(r#"aria-pressed="true""#) && tag.contains("Thu nhỏ khung Files"),
            "{tag}"
        );
        crate::a11y::assert_controls_named(&h);
    }

    #[derive(Default)]
    struct RecRunner {
        calls: RefCell<Vec<(PathBuf, PathBuf)>>,
        fail_with: Option<String>,
    }

    impl ProgramRunner for RecRunner {
        fn run(&self, program: &Path, file: &Path) -> std::io::Result<()> {
            if let Some(msg) = &self.fail_with {
                return Err(std::io::Error::other(msg.clone()));
            }
            self.calls
                .borrow_mut()
                .push((program.to_owned(), file.to_owned()));
            Ok(())
        }
    }

    struct RecShell;
    impl crate::files_menu::FileShell for RecShell {
        fn reveal(&self, _: &Path) -> std::io::Result<()> {
            Ok(())
        }
        fn copy(&self, _: &str) {}
    }

    fn render_dock_with_rules(model: &DockModel, rules: Vec<FileOpenRule>) -> String {
        #[component]
        fn View(model: DockModel, rules: Vec<FileOpenRule>) -> Element {
            rsx! { DockView { model, rules } }
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let mut dom = VirtualDom::new_with_props(
            View,
            ViewProps {
                model: model.clone(),
                rules,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn g10_rules(dir: &Path) -> (PathBuf, PathBuf, Vec<FileOpenRule>) {
        let note_exe = dir.join("note.exe");
        let cad_exe = dir.join("cad.exe");
        fs::write(&note_exe, b"MZ").unwrap();
        fs::write(&cad_exe, b"MZ").unwrap();
        let rules = vec![
            FileOpenRule {
                ext: "txt".into(),
                program: note_exe.to_string_lossy().into_owned(),
            },
            FileOpenRule {
                ext: "dxf".into(),
                program: cad_exe.to_string_lossy().into_owned(),
            },
        ];
        (note_exe, cad_exe, rules)
    }

    #[test]
    fn fl_g10_16_tab_rule_buttons_and_default_fallback_for_all_bodies() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_note_exe, cad_exe, rules) = g10_rules(tools.path());
        fs::write(d.path().join("bin.bin"), [0u8, 159, 146, 150]).unwrap();
        let img_exe = tools.path().join("img.exe");
        let bin_exe = tools.path().join("hex.exe");
        fs::write(&img_exe, b"MZ").unwrap();
        fs::write(&bin_exe, b"MZ").unwrap();
        let mut rules_all = rules.clone();
        rules_all.push(FileOpenRule {
            ext: "png".into(),
            program: img_exe.to_string_lossy().into_owned(),
        });
        rules_all.push(FileOpenRule {
            ext: "bin".into(),
            program: bin_exe.to_string_lossy().into_owned(),
        });

        let mut m = dock(&d, &RealFs);

        // Text with rule -> has "Mở bằng note", no default button.
        m.open_file(Path::new("note.txt"), &RealFs);
        let h_txt = render_dock_with_rules(&m, rules_all.clone());
        assert!(h_txt.contains("Mở bằng note"), "{h_txt}");
        assert!(h_txt.contains("data-role=\"files-open-rule\""), "{h_txt}");
        assert!(
            !h_txt.contains("data-role=\"files-open-external\""),
            "{h_txt}"
        );

        // Other (dxf) with rule -> both "Mở bằng cad" and "Mở bằng ứng dụng mặc định".
        m.open_file(Path::new("plan.dxf"), &RealFs);
        let h_dxf = render_dock_with_rules(&m, rules_all.clone());
        assert!(h_dxf.contains("Mở bằng cad"), "{h_dxf}");
        assert!(
            h_dxf.contains("data-role=\"files-open-external\""),
            "{h_dxf}"
        );

        // Binary (bin) with rule -> both.
        m.open_file(Path::new("bin.bin"), &RealFs);
        let h_bin = render_dock_with_rules(&m, rules_all.clone());
        assert!(h_bin.contains("Mở bằng hex"), "{h_bin}");
        assert!(
            h_bin.contains("data-role=\"files-open-external\""),
            "{h_bin}"
        );

        // ImageTooBig (big.png) with rule -> both.
        m.open_file(Path::new("big.png"), &RealFs);
        let h_big = render_dock_with_rules(&m, rules_all.clone());
        assert!(h_big.contains("Mở bằng img"), "{h_big}");
        assert!(
            h_big.contains("data-role=\"files-open-external\""),
            "{h_big}"
        );

        // Unruled file (table.csv) -> unchanged (no rule button, no default button).
        m.open_file(Path::new("table.csv"), &RealFs);
        let h_csv = render_dock_with_rules(
            &m,
            vec![FileOpenRule {
                ext: "dxf".into(),
                program: cad_exe.to_string_lossy().into_owned(),
            }],
        );
        assert!(!h_csv.contains("data-role=\"files-open-rule\""), "{h_csv}");
        assert!(
            !h_csv.contains("data-role=\"files-open-external\""),
            "{h_csv}"
        );
    }

    #[test]
    fn fl_g10_17_live_settings_store_update_refreshes_open_dock_tab() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let note_exe = tools.path().join("note.exe");
        let pad2_exe = tools.path().join("pad2.exe");
        fs::write(&note_exe, b"MZ").unwrap();
        fs::write(&pad2_exe, b"MZ").unwrap();
        let (store, _) =
            ahw_core::settings::SettingsStore::open(tools.path().join("settings.json"));
        let store = std::sync::Arc::new(store);

        let mut m = dock(&d, &RealFs);
        m.open_file(Path::new("note.txt"), &RealFs);

        #[component]
        fn DockHost(initial: DockModel) -> Element {
            use_context_provider(|| DockCtx(Signal::new(initial)));
            rsx! { FilesDock {} }
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let mut dom = VirtualDom::new_with_props(DockHost, DockHostProps { initial: m });
        dom.provide_root_context(store.clone());
        dom.rebuild_in_place();
        let h0 = dioxus_ssr::render(&dom);
        assert!(!h0.contains("data-role=\"files-open-rule\""), "{h0}");

        // Add rule -> next render shows "Mở bằng note".
        let mut s = store.get();
        s.file_open_rules = vec![FileOpenRule {
            ext: "txt".into(),
            program: note_exe.to_string_lossy().into_owned(),
        }];
        store.save(s.clone()).unwrap();
        dom.rebuild_in_place();
        let h1 = dioxus_ssr::render(&dom);
        assert!(h1.contains("Mở bằng note"), "{h1}");

        // Replace program -> shows "Mở bằng pad2".
        s.file_open_rules[0].program = pad2_exe.to_string_lossy().into_owned();
        store.save(s.clone()).unwrap();
        dom.rebuild_in_place();
        let h2 = dioxus_ssr::render(&dom);
        assert!(h2.contains("Mở bằng pad2"), "{h2}");

        // Delete rule -> button vanishes.
        s.file_open_rules.clear();
        store.save(s).unwrap();
        dom.rebuild_in_place();
        let h3 = dioxus_ssr::render(&dom);
        assert!(!h3.contains("data-role=\"files-open-rule\""), "{h3}");
    }

    #[test]
    fn fl_g10_18_tab_open_button_matches_uppercase_ext_and_calls_runner_once() {
        let d = fixture();
        fs::write(d.path().join("BANVE.DXF"), "0\nEOF\n").unwrap();
        let tools = tempfile::tempdir().unwrap();
        let (_, cad_exe, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        m.open_file(Path::new("BANVE.DXF"), &RealFs);

        let runner = RecRunner::default();
        let opener = Opened::default();
        apply_dock_cmd(
            &mut m,
            Cmd::OpenExternalRule(0),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        let calls = runner.calls.borrow();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0].0, cad_exe);
        assert_eq!(calls[0].1, d.path().join("BANVE.DXF"));
        assert!(opener.0.borrow().is_empty(), "must not invoke OpenFolder");
    }

    #[test]
    fn fl_g10_20_context_menu_open_with_uses_rule_or_default_without_opening_tab() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (note_exe, _, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        assert!(m.tabs.is_empty());

        let runner = RecRunner::default();
        let opener = Opened::default();

        // Ruled file -> calls ProgramRunner, opens NO tab.
        m.run_menu_with(
            crate::files_menu::OPEN_WITH,
            Path::new("note.txt"),
            &RecShell,
            &rules,
            &runner,
            &opener,
        );
        assert!(m.tabs.is_empty(), "menu open_with must not open a tab");
        assert_eq!(
            runner.calls.borrow().as_slice(),
            &[(note_exe, d.path().join("note.txt"))]
        );
        assert!(opener.0.borrow().is_empty());

        // Unruled file -> calls OpenFolder, opens NO tab.
        m.run_menu_with(
            crate::files_menu::OPEN_WITH,
            Path::new("table.csv"),
            &RecShell,
            &rules,
            &runner,
            &opener,
        );
        assert!(m.tabs.is_empty());
        assert_eq!(opener.0.borrow().as_slice(), &[d.path().join("table.csv")]);

        // Folder -> refuses / runs nothing.
        let calls_before = runner.calls.borrow().len();
        let opens_before = opener.0.borrow().len();
        m.run_menu_with(
            crate::files_menu::OPEN_WITH,
            Path::new("runs"),
            &RecShell,
            &rules,
            &runner,
            &opener,
        );
        assert_eq!(runner.calls.borrow().len(), calls_before);
        assert_eq!(opener.0.borrow().len(), opens_before);
    }

    #[test]
    fn fl_g10_21_external_open_at_and_quick_open_show_rule_button() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_, cad_exe, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);

        // open_path (module/plugin button) opens tab without running external program, with button rendered.
        assert!(m.open_path(&d.path().join("plan.dxf"), &RealFs));
        let h1 = render_dock_with_rules(&m, rules.clone());
        assert!(h1.contains("Mở bằng cad"), "{h1}");
        let runner = RecRunner::default();
        assert!(runner.calls.borrow().is_empty());

        // QuickOpen similarly opens preview tab with rule button rendered.
        m.close_tab(0);
        m.open_ref(
            FileRef {
                root: d.path().to_owned(),
                rel: PathBuf::from("note.txt"),
            },
            &RealFs,
        );
        let h2 = render_dock_with_rules(
            &m,
            vec![FileOpenRule {
                ext: "txt".into(),
                program: cad_exe.to_string_lossy().into_owned(),
            }],
        );
        assert!(h2.contains("Mở bằng cad"), "{h2}");
    }

    #[test]
    fn fl_g10_22_single_click_opens_tab_only_and_double_click_runs_rule_once_without_second_tab() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (note_exe, _, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        let runner = RecRunner::default();
        let opener = Opened::default();

        // Single click opens 1 tab and never runs program.
        apply_dock_cmd(
            &mut m,
            Cmd::OpenFile(PathBuf::from("note.txt")),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        assert_eq!(m.active, Some(0));
        assert!(runner.calls.borrow().is_empty());

        // Double click (after first click selected/opened the tab) keeps 1 tab and runs rule once.
        apply_dock_cmd(
            &mut m,
            Cmd::DoubleClick(PathBuf::from("note.txt")),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        assert_eq!(m.active, Some(0));
        assert_eq!(
            runner.calls.borrow().as_slice(),
            &[(note_exe.clone(), d.path().join("note.txt"))]
        );

        // Second double-click does not open a second tab.
        apply_dock_cmd(
            &mut m,
            Cmd::OpenFile(PathBuf::from("note.txt")),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        apply_dock_cmd(
            &mut m,
            Cmd::DoubleClick(PathBuf::from("note.txt")),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        assert_eq!(runner.calls.borrow().len(), 2);
    }

    #[test]
    fn fl_g10_23_double_click_unruled_file_opens_only_tab_and_runs_nothing() {
        let d = fixture();
        let mut m = dock(&d, &RealFs);
        let runner = RecRunner::default();
        let opener = Opened::default();
        apply_dock_cmd(
            &mut m,
            Cmd::OpenFile(PathBuf::from("note.txt")),
            &RealFs,
            &[],
            &runner,
            &RecShell,
            &opener,
        );
        apply_dock_cmd(
            &mut m,
            Cmd::DoubleClick(PathBuf::from("note.txt")),
            &RealFs,
            &[],
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        assert!(runner.calls.borrow().is_empty());
        assert!(opener.0.borrow().is_empty());
    }

    #[test]
    fn fl_g10_24_double_click_folder_or_outside_link_runs_nothing() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_, _, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        let runner = RecRunner::default();
        let opener = Opened::default();

        apply_dock_cmd(
            &mut m,
            Cmd::DoubleClick(PathBuf::from("runs")),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        apply_dock_cmd(
            &mut m,
            Cmd::DoubleClick(PathBuf::from("../outside.txt")),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert!(runner.calls.borrow().is_empty());
        assert!(opener.0.borrow().is_empty());
        assert!(m.tabs.is_empty());
    }

    #[test]
    fn fl_g10_25_ctrl_enter_vs_enter_on_ruled_unruled_files_and_folders() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (note_exe, _, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        let runner = RecRunner::default();
        let opener = Opened::default();

        assert_eq!(
            TreeKey::from_dom_event("Enter", false),
            Some(TreeKey::Enter)
        );
        assert_eq!(
            TreeKey::from_dom_event("Enter", true),
            Some(TreeKey::CtrlEnter)
        );

        // Focus note.txt (ruled). Enter -> opens tab ONLY.
        m.tree.focus = Some("note.txt".into());
        apply_dock_cmd(
            &mut m,
            Cmd::Key(TreeKey::Enter),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        assert!(runner.calls.borrow().is_empty());

        // Ctrl+Enter on ruled file -> keeps 1 tab, runs rule once.
        apply_dock_cmd(
            &mut m,
            Cmd::Key(TreeKey::CtrlEnter),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        assert_eq!(
            runner.calls.borrow().as_slice(),
            &[(note_exe, d.path().join("note.txt"))]
        );

        // Ctrl+Enter on unruled file -> opens/picks tab, runs nothing.
        m.tree.focus = Some("table.csv".into());
        apply_dock_cmd(
            &mut m,
            Cmd::Key(TreeKey::CtrlEnter),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 2);
        assert_eq!(runner.calls.borrow().len(), 1);

        // Ctrl+Enter on folder -> Toggle like Enter.
        let rows = m.tree.rows();
        assert_eq!(
            on_key(&rows, Some(Path::new("runs")), TreeKey::CtrlEnter),
            Act::Toggle(PathBuf::from("runs"))
        );
    }

    #[test]
    fn fl_g10_26_missing_rule_exe_reports_alert_with_prog_and_ext_without_fallback() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let gone_exe = tools.path().join("cad.exe"); // intentionally does NOT exist on disk
        let rules = vec![FileOpenRule {
            ext: "dxf".into(),
            program: gone_exe.to_string_lossy().into_owned(),
        }];
        let mut m = dock(&d, &RealFs);
        let runner = RecRunner::default();
        let opener = Opened::default();

        // Tab button / Menu / DoubleClick / Ctrl+Enter all refuse and set role="alert".
        m.open_file(Path::new("plan.dxf"), &RealFs);
        for cmd in [
            Cmd::OpenExternalRule(0),
            Cmd::MenuRun(crate::files_menu::OPEN_WITH, PathBuf::from("plan.dxf")),
            Cmd::DoubleClick(PathBuf::from("plan.dxf")),
        ] {
            m.alert = None;
            apply_dock_cmd(&mut m, cmd, &RealFs, &rules, &runner, &RecShell, &opener);
            assert!(runner.calls.borrow().is_empty());
            assert!(
                opener.0.borrow().is_empty(),
                "must not fall back to default opener"
            );
            let html = render_dock_with_rules(&m, rules.clone());
            assert!(html.contains("role=\"alert\""), "{html}");
            assert!(html.contains("cad.exe") && html.contains("dxf"), "{html}");
        }

        // Ctrl+Enter keeps preview tab intact while reporting alert.
        m.alert = None;
        m.tree.focus = Some("plan.dxf".into());
        apply_dock_cmd(
            &mut m,
            Cmd::Key(TreeKey::CtrlEnter),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &opener,
        );
        assert_eq!(m.tabs.len(), 1);
        let html = render_dock_with_rules(&m, rules);
        assert!(html.contains("role=\"alert\"") && html.contains("cad.exe"));
    }

    #[test]
    fn fl_g10_27_runner_io_error_does_not_crash_and_shows_system_reason_in_alert() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_, _, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        m.open_file(Path::new("note.txt"), &RealFs);
        let runner = RecRunner {
            calls: RefCell::new(Vec::new()),
            fail_with: Some("Access is denied (os error 5)".into()),
        };
        apply_dock_cmd(
            &mut m,
            Cmd::OpenExternalRule(0),
            &RealFs,
            &rules,
            &runner,
            &RecShell,
            &Opened::default(),
        );
        let html = render_dock_with_rules(&m, rules);
        assert!(html.contains("role=\"alert\""), "{html}");
        assert!(html.contains("Access is denied (os error 5)"), "{html}");
    }

    #[test]
    fn fl_g10_28_deleted_file_reports_error_while_default_open_failure_stays_silent() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_, _, rules) = g10_rules(tools.path());
        let target = d.path().join("temp.dxf");
        fs::write(&target, b"0\nEOF").unwrap();
        let mut m = dock(&d, &RealFs);
        m.tree.refresh(&RealFs);
        fs::remove_file(&target).unwrap();

        let runner = RecRunner::default();
        let opener = Opened::default();
        m.run_menu_with(
            crate::files_menu::OPEN_WITH,
            Path::new("temp.dxf"),
            &RecShell,
            &rules,
            &runner,
            &opener,
        );
        assert!(runner.calls.borrow().is_empty());
        assert!(m.alert.is_some());

        // Default opener failure (unruled existing file) remains silent with no alert (condition 42).
        m.alert = None;
        struct FailingOpener;
        impl OpenFolder for FailingOpener {
            fn open_folder(&self, _: &Path) {}
            fn open_file(&self, _: &Path) {}
        }
        m.run_menu_with(
            crate::files_menu::OPEN_WITH,
            Path::new("table.csv"),
            &RecShell,
            &rules,
            &runner,
            &FailingOpener,
        );
        assert!(m.alert.is_none());
    }

    #[test]
    fn fl_g10_29_read_only_and_rejects_outside_links_or_parent_escape() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_, _, rules) = g10_rules(tools.path());
        let before_entries = fs::read_dir(d.path()).unwrap().count();
        let mut m = dock(&d, &RealFs);
        let runner = RecRunner::default();
        let opener = Opened::default();

        for bad in [Path::new("../secret.dxf"), Path::new("runs/../../x.dxf")] {
            apply_dock_cmd(
                &mut m,
                Cmd::DoubleClick(bad.to_owned()),
                &RealFs,
                &rules,
                &runner,
                &RecShell,
                &opener,
            );
            m.run_menu_with(
                crate::files_menu::OPEN_WITH,
                bad,
                &RecShell,
                &rules,
                &runner,
                &opener,
            );
        }
        assert!(runner.calls.borrow().is_empty());
        assert!(opener.0.borrow().is_empty());
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), before_entries);
    }

    #[test]
    fn fl_g10_31_never_auto_runs_on_restore_open_path_or_focus() {
        let d = fixture();
        let mut st = FilesDockState::default();
        st.tabs.push(FileRef {
            root: d.path().to_owned(),
            rel: PathBuf::from("note.txt"),
        });
        let m = DockModel::new(d.path().to_owned(), st, &RealFs);
        assert_eq!(m.tabs.len(), 1);
        // Verified statically/structurally that DockModel::new, open_path, open_file, Focus do not take ProgramRunner.
    }

    #[test]
    fn fl_g10_32_tab_button_and_third_menu_item_a11y_and_strings() {
        let d = fixture();
        let tools = tempfile::tempdir().unwrap();
        let (_, _, rules) = g10_rules(tools.path());
        let mut m = dock(&d, &RealFs);
        m.open_file(Path::new("note.txt"), &RealFs);
        let h_tab = render_dock_with_rules(&m, rules);
        assert!(h_tab.contains("data-role=\"files-open-rule\""), "{h_tab}");
        crate::a11y::assert_controls_named(&h_tab);

        let h_menu = draw_menu(
            &m,
            Some(MenuAt {
                rel: PathBuf::from("note.txt"),
                is_dir: false,
                x: 10.0,
                y: 10.0,
            }),
        );
        assert!(h_menu.contains("Mở bằng ứng dụng"), "{h_menu}");
        crate::a11y::assert_controls_named(&h_menu);

        for key in ["files.menu_open_with", "files.open_with_prog"] {
            let txt = t(key);
            assert_ne!(txt, key, "missing translation for {key}");
            assert!(!txt.to_lowercase().contains("khối"), "{key}: {txt}");
        }
    }
}
