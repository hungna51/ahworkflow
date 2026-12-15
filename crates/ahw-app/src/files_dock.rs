//! The Files pane of the right column (G5c F4): a lazy folder tree and a read-only quick look at
//! the chosen file, one root at a time (the workflow folder or the data folder). Nothing here
//! edits, renames or deletes. See `docs/specs/G5-khung-plugin-tro-ly/g5c-plan.md` E2 to E6.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use ahw_core::files::{self, Body, Entry, FilesError, Kind, Listing, Preview};
use dioxus::prelude::*;

use crate::display::use_display;
use crate::strings::t;
use crate::tabs::{OpenFolder, SystemOpener};

/// The two calls the pane makes into `ahw_core::files`, so a test can record them.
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

/// The folder of the workflow whose canvas hosts the pane; the canvas provides it.
#[derive(Clone, Copy)]
pub struct WorkflowDir(pub Signal<PathBuf>);

/// A request for the Files pane to show a folder of the workflow (the path under its folder). The
/// canvas provides it; the Inspector's status tab sets it, the canvas switches to the Files tab
/// and the pane takes the request.
#[derive(Clone, Copy)]
pub struct FilesRequest(pub Signal<Option<PathBuf>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RootKind {
    /// The open workflow's folder.
    #[default]
    Workflow,
    /// The data folder: `workflows/`, `plugins/`, `models.json`...
    Data,
}

/// What the pane shows: the tree opened so far (each folder read when it is first opened) and
/// the file chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub workflow: PathBuf,
    pub data: PathBuf,
    pub root: RootKind,
    /// Folders that are open, as paths under the root.
    pub open: BTreeSet<PathBuf>,
    /// The folders read so far; `""` is the root.
    pub dirs: HashMap<PathBuf, Result<Listing, String>>,
    pub selected: Option<PathBuf>,
    pub preview: Option<Result<Preview, String>>,
    /// Tree and preview side by side.
    pub split: bool,
    /// Not split: the preview shows instead of the tree.
    pub viewing: bool,
    /// A line above the tree, e.g. that a block has no data yet; the next action clears it.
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
    pub fn new(workflow: PathBuf, data: PathBuf, split: bool, fs: &dyn Fs) -> Self {
        let mut m = Self {
            workflow,
            data,
            root: RootKind::Workflow,
            open: BTreeSet::new(),
            dirs: HashMap::new(),
            selected: None,
            preview: None,
            split,
            viewing: false,
            notice: None,
            focus: None,
        };
        m.load(Path::new(""), fs);
        m
    }

    pub fn root_path(&self) -> &Path {
        match self.root {
            RootKind::Workflow => &self.workflow,
            RootKind::Data => &self.data,
        }
    }

    pub fn full_path(&self, rel: &Path) -> PathBuf {
        self.root_path().join(rel)
    }

    fn load(&mut self, rel: &Path, fs: &dyn Fs) {
        let got = fs.list(self.root_path(), rel).map_err(|e| e.to_string());
        self.dirs.insert(rel.to_owned(), got);
    }

    /// Shows the folder `rel` of the workflow, with every folder on the way open. A folder that is
    /// not there (a block that has not run) is no error: the pane says it has no data yet.
    pub fn reveal(&mut self, rel: &Path, fs: &dyn Fs) {
        if !plain(rel) {
            return;
        }
        if self.root != RootKind::Workflow {
            self.set_root(RootKind::Workflow, fs);
        }
        self.notice = None;
        self.selected = None;
        self.preview = None;
        self.viewing = false;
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

    /// Changes the root: everything opened so far is forgotten.
    pub fn set_root(&mut self, root: RootKind, fs: &dyn Fs) {
        self.notice = None;
        self.root = root;
        self.open.clear();
        self.dirs.clear();
        self.selected = None;
        self.preview = None;
        self.viewing = false;
        self.load(Path::new(""), fs);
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

    /// Chooses a file to look at.
    pub fn select(&mut self, rel: &Path, fs: &dyn Fs) {
        if !plain(rel) {
            return;
        }
        self.focus = Some(rel.to_owned());
        self.preview = Some(fs.preview(self.root_path(), rel).map_err(|e| e.to_string()));
        self.selected = Some(rel.to_owned());
        self.viewing = !self.split;
    }

    /// Not split: from the preview back to the tree.
    pub fn back(&mut self) {
        self.viewing = false;
    }

    pub fn set_split(&mut self, on: bool) {
        self.split = on;
        self.viewing = false;
    }

    /// Reads again every folder that is open and the chosen file.
    // shortcut: no watching for changes; "Làm mới" or opening a folder again shows the new state.
    pub fn refresh(&mut self, fs: &dyn Fs) {
        let open: Vec<PathBuf> = self.open.iter().cloned().collect();
        self.dirs.clear();
        self.load(Path::new(""), fs);
        for rel in open {
            self.load(&rel, fs);
        }
        if let Some(rel) = self.selected.clone() {
            self.preview = Some(
                fs.preview(self.root_path(), &rel)
                    .map_err(|e| e.to_string()),
            );
        }
    }

    /// Opens the chosen file with the program the system has for it.
    pub fn open_external(&self, opener: &dyn OpenFolder) {
        if let Some(rel) = &self.selected {
            opener.open_file(&self.full_path(rel));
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

/// "12 B", "3.4 KB", "1.2 MB".
fn human(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The pane in a workflow's canvas. With no workflow (a bare render) it says so.
#[component]
pub fn FilesDock() -> Element {
    let dir = try_use_context::<WorkflowDir>().map(|d| d.0.read().clone());
    match dir {
        Some(dir) => rsx! { Loaded { key: "{dir.display()}", dir } },
        None => rsx! {
            section {
                class: "min-h-0 min-w-0 flex-1 overflow-y-auto p-3 text-[var(--text-muted)]",
                "aria-label": t("files.label"),
                "data-role": "files-dock",
                p { {t("files.no_workflow")} }
            }
        },
    }
}

#[component]
fn Loaded(dir: PathBuf) -> Element {
    let mut model = use_signal(|| {
        let split = crate::dock::saved_split(&dir);
        Model::new(dir.clone(), crate::data_dir(), split, &RealFs)
    });
    let split_dir = dir.clone();
    // A request from the Inspector ("Xem trong khung Files") is answered once, as soon as it is there.
    let request = try_use_context::<FilesRequest>();
    use_effect(move || {
        if let Some(mut req) = request {
            let asked = req.0.read().clone();
            if let Some(rel) = asked {
                model.write().reveal(&rel, &RealFs);
                req.0.set(None);
            }
        }
    });
    rsx! {
        FilesView {
            model: model(),
            on_root: move |r| model.write().set_root(r, &RealFs),
            on_refresh: move |()| model.write().refresh(&RealFs),
            on_split: move |on: bool| {
                model.write().set_split(on);
                crate::dock::save_split(&split_dir, on);
            },
            on_toggle: move |rel: PathBuf| model.write().toggle(&rel, &RealFs),
            on_select: move |rel: PathBuf| model.write().select(&rel, &RealFs),
            on_back: move |()| model.write().back(),
            on_open_external: move |()| model.read().open_external(&SystemOpener),
            on_key: move |key: TreeKey| {
                let act = {
                    let m = model.read();
                    on_key(&m.rows(), m.tab_stop().as_deref(), key)
                };
                match act {
                    Act::Focus(rel) => {
                        model.write().focus = Some(rel.clone());
                        focus_line(Some(&rel));
                    }
                    Act::Toggle(rel) => {
                        model.write().toggle(&rel, &RealFs);
                        focus_line(Some(&rel));
                    }
                    Act::Select(rel) => model.write().select(&rel, &RealFs),
                    Act::FocusRoot => focus_line(None),
                    Act::Nothing => {}
                }
            },
        }
    }
}

const BTN: &str = "rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]";
/// The small icon buttons of the path bar, as in the prototype.
const ICON_BTN: &str = "flex h-6 w-6 items-center justify-center rounded text-[var(--text-muted)] hover:bg-[var(--hover-bg)] hover:text-[var(--text)]";

/// The pane drawn from a [`Model`].
#[component]
pub fn FilesView(
    model: Model,
    on_root: EventHandler<RootKind>,
    on_refresh: EventHandler<()>,
    on_split: EventHandler<bool>,
    on_toggle: EventHandler<PathBuf>,
    on_select: EventHandler<PathBuf>,
    on_back: EventHandler<()>,
    on_open_external: EventHandler<()>,
    #[props(default)] on_key: EventHandler<TreeKey>,
) -> Element {
    let tab_stop = model.tab_stop();
    let show_tree = model.split || !model.viewing;
    let show_preview = model.split || model.viewing;
    let split = model.split;
    let root = model.root;
    let rows = model.rows();
    let selected = model.selected.clone();
    // The path bar names the file on show, else the root folder; its last part stands out.
    let shown = match &selected {
        Some(rel) if model.viewing && !split => model.full_path(rel),
        _ => model.root_path().to_owned(),
    }
    .display()
    .to_string();
    let (prefix, tail) = shown.split_at(shown.rfind(['\\', '/']).map_or(0, |i| i + 1));
    rsx! {
        section {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            "aria-label": t("files.label"),
            "data-role": "files-dock",
            div { class: "flex shrink-0 items-center justify-between gap-2 border-b border-[var(--border-c)] px-3 py-1.5",
                div { class: "flex min-w-0 font-mono text-[11px]", title: "{shown}",
                    span { class: "truncate text-[var(--text-muted)]", "{prefix}" }
                    span { class: "shrink-0 font-semibold text-[var(--text)]", "{tail}" }
                }
                div { class: "flex shrink-0 items-center gap-1",
                    // First in Tab order, last on screen (as in the prototype).
                    select {
                        class: "order-last rounded border border-[var(--border-c)] bg-[var(--surface-2)] px-1.5 py-0.5 text-[11px] text-[var(--text)]",
                        "aria-label": t("files.root"),
                        "data-role": "files-root",
                        onchange: move |e| on_root.call(if e.value() == "data" { RootKind::Data } else { RootKind::Workflow }),
                        option { value: "workflow", selected: root == RootKind::Workflow, {t("files.root_workflow")} }
                        option { value: "data", selected: root == RootKind::Data, {t("files.root_data")} }
                    }
                    button {
                        class: ICON_BTN,
                        r#type: "button",
                        "data-role": "files-refresh",
                        title: t("files.refresh"),
                        "aria-label": t("files.refresh"),
                        onclick: move |_| on_refresh.call(()),
                        svg { class: "h-3.5 w-3.5", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                            path { d: "M23 4v6h-6" }
                            path { d: "M20.49 15a9 9 0 1 1-2.12-9.36L23 10" }
                        }
                    }
                    button {
                        class: if split { "flex h-6 w-6 items-center justify-center rounded bg-[var(--hover-bg)] text-[var(--text)]" } else { ICON_BTN },
                        r#type: "button",
                        "aria-pressed": "{split}",
                        "data-role": "files-split",
                        title: t("files.split"),
                        "aria-label": t("files.split"),
                        onclick: move |_| on_split.call(!split),
                        svg { class: "h-3.5 w-3.5", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", "aria-hidden": "true",
                            rect { x: "3", y: "4", width: "18", height: "16", rx: "2" }
                            path { d: "M12 4v16" }
                        }
                    }
                    if show_preview && !split {
                        button {
                            class: "flex h-6 w-6 items-center justify-center rounded hover:bg-[var(--hover-bg)]",
                            r#type: "button",
                            "data-role": "files-back",
                            title: t("files.back"),
                            "aria-label": t("files.back"),
                            onclick: move |_| on_back.call(()),
                            svg { class: "h-3.5 w-3.5 text-[var(--warn)]", view_box: "0 0 24 24", fill: "currentColor", "aria-hidden": "true",
                                path { d: "M3 6a2 2 0 0 1 2-2h4.2c.6 0 1.2.3 1.5.8L12 6.5h7a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z" }
                            }
                        }
                    }
                }
            }
            if let Some(text) = model.notice.clone() {
                p { class: "shrink-0 border-b border-[var(--border-c)] px-3 py-2 text-[var(--text-muted)]", role: "status", "data-role": "files-notice", {text} }
            }
            div { class: "flex min-h-0 flex-1 flex-col overflow-hidden sm:flex-row",
                if show_tree {
                    div { class: "min-h-0 min-w-0 flex-1 overflow-auto p-2", "data-role": "files-tree-pane",
                        ul {
                            class: "space-y-0.5",
                            role: "tree",
                            "aria-label": t("files.tree"),
                            "data-role": "files-tree",
                            onkeydown: move |e: KeyboardEvent| {
                                if let Some(k) = TreeKey::from_dom(&e.key().to_string()) {
                                    on_key.call(k);
                                }
                            },
                            for row in rows {
                                {tree_row(row, selected.as_deref(), tab_stop.as_deref(), on_toggle, on_select)}
                            }
                        }
                    }
                }
                if show_preview {
                    div { class: "min-h-0 min-w-0 flex-1 overflow-auto border-t border-[var(--border-c)] p-3 sm:border-l sm:border-t-0", "data-role": "files-preview-pane",
                        match model.preview.clone() {
                            Some(p) => rsx! { PreviewView { preview: p, on_open: on_open_external } },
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
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] font-bold text-[var(--accent-fg)] bg-[var(--accent-c)] text-[8px]",
            "MD",
        ),
        "ps1" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] font-bold text-[var(--accent-fg)] bg-[var(--accent-c)] font-mono text-[8px]",
            ">_",
        ),
        "csv" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] font-bold text-[var(--accent-fg)] bg-[var(--ok)] text-[7.5px]",
            "CSV",
        ),
        "json" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] font-bold text-[var(--accent-fg)] bg-[var(--warn)] text-[8px]",
            "JS",
        ),
        "dxf" => (
            "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] font-bold text-[var(--accent-fg)] bg-[var(--text-muted)] text-[7.5px]",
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
    on_toggle: EventHandler<PathBuf>,
    on_select: EventHandler<PathBuf>,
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
                            onclick: {
                                let rel = rel.clone();
                                move |_| if is_dir { on_toggle.call(rel.clone()) } else { on_select.call(rel.clone()) }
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
fn PreviewView(preview: Result<Preview, String>, on_open: EventHandler<()>) -> Element {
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
    let open = rsx! {
        button {
            class: BTN,
            r#type: "button",
            "data-role": "files-open-external",
            onclick: move |_| on_open.call(()),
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
                    pre { class: "max-w-full overflow-x-auto whitespace-pre-wrap break-words font-mono text-[11.5px] leading-relaxed", "data-role": "files-text", {s.as_str()} }
                },
                Body::Table { rows, more_rows } => rsx! {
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
                    img { class: "max-w-full rounded border border-[var(--border-c)]", src: "{url}", alt: p.name.clone(), "data-role": "files-image" }
                },
                Body::ImageTooBig { bytes } => rsx! {
                    p { "data-role": "files-too-big", {t("files.image_big").replace("{size}", &human(*bytes))} }
                    {open}
                },
                Body::Binary | Body::Other => rsx! {
                    p { class: "text-[var(--text-muted)]", "data-role": "files-no-preview", {t("files.no_preview")} }
                    {open}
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

    use ahw_core::settings;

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

    fn model(d: &tempfile::TempDir, fs: &dyn Fs) -> Model {
        Model::new(d.path().to_owned(), d.path().join("data"), false, fs)
    }

    fn render(m: &Model) -> String {
        #[component]
        fn Page(m: Model) -> Element {
            rsx! {
                FilesView {
                    model: m,
                    on_root: |_| {},
                    on_refresh: |_| {},
                    on_split: |_| {},
                    on_toggle: |_| {},
                    on_select: |_| {},
                    on_back: |_| {},
                    on_open_external: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(Page, PageProps { m: m.clone() });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The text of the tag with `data-role="<role>"` up to the next tag of the same kind.
    fn after<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!(r#"data-role="{role}""#))
            .unwrap_or_else(|| panic!("no {role}: {html}"));
        &html[at..]
    }

    #[test]
    fn fl13_the_pane_has_a_root_picker_a_refresh_button_a_split_button_and_the_roots_content() {
        let d = fixture();
        let m = model(&d, &RealFs);
        let h = render(&m);
        assert!(h.contains(r#"data-role="files-dock""#) && h.contains(r#"role="tree""#));
        let root = after(&h, "files-root");
        assert!(root.contains(t("files.root_workflow")) && root.contains(t("files.root_data")));
        assert!(root.contains("selected") && root.find("selected") < root.find("value=\"data\""));
        assert!(
            h.contains(r#"data-role="files-refresh""#) && h.contains(r#"data-role="files-split""#)
        );
        // Folders first, then files, each by name; nothing of the folders inside.
        let names: Vec<_> = m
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
        let mut m = Model::new(d.path().to_owned(), data.path().to_owned(), false, &RealFs);
        let h = render(&m);
        assert_eq!(h.matches(r#"data-role="files-item""#).count(), 500);
        assert!(after(&h, "files-more").contains("còn 100 mục"), "{h}");
        m.set_root(RootKind::Data, &RealFs);
        let h = render(&m);
        assert!(h.contains("plugins") && !h.contains("f000.txt"));
        assert!(after(&h, "files-root").contains("selected"));
    }

    fn picked(name: &str) -> String {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        m.select(Path::new(name), &RealFs);
        render(&m)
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
            let mut m = model(&d, &RealFs);
            m.select(Path::new(name), &RealFs);
            let h = render(&m);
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
            m.open_external(&opener);
            assert_eq!(*opener.0.borrow(), [d.path().join(name)]);
        }
    }

    #[test]
    fn fl14_a_missing_file_is_an_error_card_not_a_panic() {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        fs::remove_file(d.path().join("note.txt")).unwrap();
        m.select(Path::new("note.txt"), &RealFs);
        assert!(render(&m).contains("files-preview-error"));
    }

    #[test]
    fn fl15_the_pane_only_reads_and_has_no_edit_rename_or_delete_control() {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        m.select(Path::new("plan.dxf"), &RealFs);
        let h = render(&m);
        let allowed = [
            "files-dock",
            "files-root",
            "files-refresh",
            "files-split",
            "files-tree-pane",
            "files-tree",
            "files-item",
            "files-preview-pane",
            "files-back",
            "files-preview",
            "files-preview-name",
            "files-preview-meta",
            "files-no-preview",
            "files-open-external",
        ];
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
            h.matches("<textarea").count() + h.matches("type=\"text\"").count(),
            0
        );
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn fl15_a_path_outside_the_root_is_never_asked_for() {
        let d = fixture();
        let rec = Rec::default();
        let mut m = model(&d, &rec);
        let asked = rec.calls().len();
        for bad in [
            "../secret",
            "..",
            "a/../../b",
            "/etc/passwd",
            "C:\\Windows",
            "workspaces/../..",
        ] {
            m.toggle(Path::new(bad), &rec);
            m.select(Path::new(bad), &rec);
        }
        assert_eq!(rec.calls().len(), asked, "{:?}", rec.calls());
        assert!(m.selected.is_none() && m.preview.is_none() && m.open.is_empty());
        // What the real files do with such a path anyway: refuse.
        assert!(RealFs.list(d.path(), Path::new("..")).is_err());
    }

    #[test]
    fn fl16_split_shows_tree_and_preview_together_and_off_the_preview_replaces_the_tree() {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        m.set_split(true);
        m.select(Path::new("note.txt"), &RealFs);
        let h = render(&m);
        assert!(
            h.contains(r#"data-role="files-tree""#) && h.contains(r#"data-role="files-preview""#)
        );
        assert!(!h.contains(r#"data-role="files-back""#));
        assert!(
            after(&h, "files-split").contains(r#"aria-pressed="true""#)
                || h.contains(r#"aria-pressed="true""#)
        );

        m.set_split(false);
        m.select(Path::new("note.txt"), &RealFs);
        let h = render(&m);
        assert!(!h.contains(r#"data-role="files-tree""#), "{h}");
        assert!(h.contains(r#"data-role="files-preview""#));
        assert!(after(&h, "files-back").contains("Quay lại cây"));
        m.back();
        let h = render(&m);
        assert!(
            h.contains(r#"data-role="files-tree""#) && !h.contains(r#"data-role="files-preview""#)
        );
        // Nothing chosen and split: the preview side says to choose.
        let mut fresh = model(&d, &RealFs);
        fresh.set_split(true);
        assert!(render(&fresh).contains(r#"data-role="files-pick""#));
    }

    #[test]
    fn fl16_the_split_is_kept_in_view_json_beside_the_pan_zoom_and_tab() {
        let d = tempfile::tempdir().unwrap();
        let wf = d.path();
        assert!(!crate::dock::saved_split(wf));
        settings::save_view(
            wf,
            &settings::View {
                pan_x: 4.0,
                zoom: 2.0,
                ..settings::View::default()
            },
        )
        .unwrap();
        crate::dock::save_dock(wf, settings::Dock::Files);
        crate::dock::save_split(wf, true);
        assert!(crate::dock::saved_split(wf));
        let v = settings::load_view(wf).unwrap();
        assert!(v.files_split && v.dock == settings::Dock::Files);
        assert_eq!((v.pan_x, v.zoom), (4.0, 2.0));
        crate::dock::save_split(wf, false);
        assert!(!crate::dock::saved_split(wf));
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
        let mut m = model(&d, &rec);
        m.select(Path::new("note.txt"), &rec);
        m.reveal(Path::new("workspaces/src"), &rec);
        assert_eq!(m.root, RootKind::Workflow);
        assert!(
            m.open.contains(Path::new("workspaces"))
                && m.open.contains(Path::new("workspaces/src"))
        );
        // Only the folders on the way were read; the job folder inside is not.
        let calls = rec.calls();
        assert!(calls.contains(&("list", "workspaces/src".to_owned())));
        assert!(!calls.contains(&("list", "workspaces/src/job1".to_owned())));
        assert!(m.selected.is_none() && m.notice.is_none());
        let h = render(&m);
        assert!(h.contains("job1") && !h.contains("files-notice"), "{h}");
        // From the data root too: the pane goes back to the workflow's own folder.
        m.set_root(RootKind::Data, &rec);
        m.reveal(Path::new("workspaces/src"), &rec);
        assert_eq!(m.root, RootKind::Workflow);
        assert!(m.open.contains(Path::new("workspaces/src")));
    }

    #[test]
    fn fl18_a_block_with_no_workspace_gets_a_line_saying_so_not_an_error() {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        m.reveal(Path::new("workspaces/ghost"), &RealFs);
        assert_eq!(m.notice.as_deref(), Some("Module này chưa có dữ liệu"));
        let h = render(&m);
        assert!(
            after(&h, "files-notice").contains("Module này chưa có dữ liệu"),
            "{h}"
        );
        assert!(!h.contains("files-error"), "{h}");
        // `workspaces` itself is there and open; the missing folder is not listed as a failed one.
        assert!(
            m.open.contains(Path::new("workspaces"))
                && !m.open.contains(Path::new("workspaces/ghost"))
        );
        // The next action clears the line.
        m.refresh(&RealFs);
        m.toggle(Path::new("runs"), &RealFs);
        m.set_root(RootKind::Workflow, &RealFs);
        assert!(m.notice.is_none());
        // A path that leaves the root is never asked for.
        let rec = Rec::default();
        let mut m = model(&d, &rec);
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
        let (_d, mut m) = opened();
        // Opening folders moved the keyboard there; start from nothing focused.
        m.focus = None;
        let h = render(&m);
        assert!(h.contains(r#"role="tree""#) && h.contains(r#"aria-label="Cây thư mục""#));
        assert_eq!(h.matches(r#"role="treeitem""#).count(), lines(&m).len());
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
        assert_eq!(h.matches(r#"tabindex="-1""#).count(), lines(&m).len() - 1);
        assert_eq!(m.tab_stop(), Some("runs".into()));
        m.focus = Some("note.txt".into());
        let h2 = render(&m);
        assert_eq!(stops(&h2), 1);
        let at = h2.find(r#"data-path="note.txt""#).unwrap();
        assert!(
            h2[at..]
                .split("<li")
                .next()
                .unwrap()
                .contains(r#"tabindex="0""#)
        );
        // A line that is gone (its folder closed) hands the stop back to the first line.
        m.focus = Some("workspaces/a/out.txt".into());
        m.toggle(Path::new("workspaces"), &RealFs);
        m.focus = Some("workspaces/a/out.txt".into());
        assert_eq!(m.tab_stop(), Some("runs".into()));
        // Clicking sets it too.
        m.select(Path::new("note.txt"), &RealFs);
        assert_eq!(m.tab_stop(), Some("note.txt".into()));
    }

    #[test]
    fn fl20_the_pane_fits_any_window_uses_theme_colours_and_scrolls_wide_content_inside() {
        let d = fixture();
        let mut m = model(&d, &RealFs);
        m.select(Path::new("table.csv"), &RealFs);
        let h = render(&m);
        // The root is a flex child that may shrink; nothing sizes itself to the screen or in fixed px.
        let root = &h[h.find("<section").unwrap()..];
        assert!(
            root.split('>').next().unwrap().contains("min-h-0"),
            "{root}"
        );
        for bad in [
            "h-screen", "w-screen", "h-[", "w-[", "max-h-[", "min-w-[", "min-h-[", "100vh", "100vw",
        ] {
            assert!(!h.contains(bad), "{bad}");
        }
        // Narrow: tree above, preview below (a column); wide: side by side.
        let body = &h[h
            .find("flex min-h-0 flex-1 flex-col overflow-hidden")
            .unwrap()..];
        assert!(body.split('>').next().unwrap().contains("sm:flex-row"));
        // Wide content scrolls in its own box; pictures never exceed the pane.
        let at = h.find("files-table-scroll").unwrap();
        let card = &h[h[..at].rfind('<').unwrap()..at];
        assert!(card.contains("overflow-x-auto"), "{card}");
        let mut m = model(&d, &RealFs);
        m.select(Path::new("pixel.png"), &RealFs);
        assert!(render(&m).contains("max-w-full"));
        // Colours come from theme variables only.
        for hard in [
            "#",
            "rgb(",
            "rgba(",
            "text-white",
            "bg-white",
            "text-black",
            "bg-black",
            "style=\"color",
            "style=\"background",
        ] {
            assert!(
                !h.replace("&#", "").contains(hard),
                "hard-coded colour {hard}"
            );
        }
        assert!(h.contains("var(--"));
    }

    #[test]
    fn fl13_with_no_workflow_the_pane_says_so() {
        fn app() -> Element {
            rsx! { FilesDock {} }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains(r#"data-role="files-dock""#) && h.contains("Chưa mở workflow nào"));
    }
}
