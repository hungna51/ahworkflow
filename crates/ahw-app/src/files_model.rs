//! The app-wide Files dock as data (G6b, `docs/specs/G6b-khung-files-toan-app/plan.md` part 2):
//! the roots, the tree of the chosen root, one tab per open file, the files opened lately. It
//! only reads; nothing here edits, renames or deletes.

use std::path::{Path, PathBuf};

use ahw_core::files::{Kind, Preview};
use ahw_core::settings::{FileOpenRule, FileRef, FilesDockState, RECENT_FILES};

use crate::files_dock::{Fs, Model as Tree, plain};
use crate::files_open::{ProgramRunner, check_program, ext_of_filename, program_file_name};
use crate::tabs::OpenFolder;

/// The narrowest the dock gets when its edge is dragged.
pub const MIN_WIDTH: u32 = 280;

/// Lines of the quick-open list behind `+`.
pub const QUICK_OPEN: usize = 8;

/// Where a root comes from; also the order of the root picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootSort {
    /// The data folder of the app: always there.
    Data,
    /// The workflow on screen.
    Workflow,
    /// The folder of the plugin whose tab is on screen.
    Plugin,
    /// A folder the user added.
    User,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub sort: RootSort,
    /// The workflow or plugin name, or the folder name; empty for the data folder.
    pub name: String,
    pub path: PathBuf,
}

/// A workflow or plugin on screen: its name and its folder.
pub type Place = Option<(String, PathBuf)>;

/// One open file.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub file: FileRef,
    pub preview: Result<Preview, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DockModel {
    /// The dock is on screen.
    pub shown: bool,
    data: PathBuf,
    workflow: Place,
    plugin: Place,
    users: Vec<PathBuf>,
    chosen: RootSort,
    /// The tree of the chosen root.
    pub tree: Tree,
    pub tabs: Vec<Tab>,
    /// The chosen file tab; `None` is the Files tab.
    pub active: Option<usize>,
    /// The file tab used last: what a split Files tab shows beside the tree.
    last_file: Option<FileRef>,
    pub split: bool,
    /// Newest first, at most [`RECENT_FILES`].
    pub recent: Vec<FileRef>,
    /// Width in px while not maximised, never under [`MIN_WIDTH`].
    pub width: u32,
    /// The dock covers the page, up to the left bar.
    pub maxed: bool,
    /// Why the last open with a rule's program failed; an alert until the next action.
    pub open_error: Option<String>,
}

/// The rule for a file name: its last extension, without case (G10).
pub fn open_with_rule<'a>(rules: &'a [FileOpenRule], name: &str) -> Option<&'a FileOpenRule> {
    let ext = ext_of_filename(name)?;
    rules.iter().find(|r| r.ext == ext)
}

/// `path` is a real place under `root`: a link that leads out of it is not.
fn inside(root: &Path, path: &Path) -> bool {
    match (root.canonicalize(), path.canonicalize()) {
        (Ok(root), Ok(path)) => path.starts_with(root),
        _ => false,
    }
}

fn on_disk(file: &FileRef) -> bool {
    file.root.join(&file.rel).is_file()
}

impl DockModel {
    /// The dock as it was saved. Tabs and recent files that are no longer on disk are left out
    /// without an error; when the chosen tab is one of them the Files tab is chosen.
    pub fn new(data: PathBuf, state: FilesDockState, fs: &dyn Fs) -> Self {
        let mut users: Vec<PathBuf> = Vec::new();
        for root in state.roots {
            if !users.contains(&root) {
                users.push(root);
            }
        }
        let (chosen, root) = match state.root.filter(|r| users.contains(r)) {
            Some(r) => (RootSort::User, r),
            None => (RootSort::Data, data.clone()),
        };
        let mut active = None;
        let mut tabs = Vec::new();
        for (i, file) in state.tabs.into_iter().enumerate() {
            if !plain(&file.rel) || !on_disk(&file) {
                continue;
            }
            if state.active == Some(i) {
                active = Some(tabs.len());
            }
            let preview = fs.preview(&file.root, &file.rel).map_err(|e| e.to_string());
            tabs.push(Tab { file, preview });
        }
        let mut recent = state.recent;
        recent.truncate(RECENT_FILES);
        Self {
            shown: state.open,
            tree: Tree::new(root, fs),
            data,
            workflow: None,
            plugin: None,
            users,
            chosen,
            last_file: active.map(|i: usize| tabs[i].file.clone()),
            tabs,
            active,
            split: state.split,
            recent,
            width: state.width.max(MIN_WIDTH),
            maxed: state.max,
            open_error: None,
        }
    }

    /// What to write to `files-dock.json`. The tree (open folders, focus) is not part of it.
    pub fn to_state(&self) -> FilesDockState {
        FilesDockState {
            open: self.shown,
            tabs: self.tabs.iter().map(|t| t.file.clone()).collect(),
            active: self.active,
            split: self.split,
            roots: self.users.clone(),
            root: (self.chosen == RootSort::User).then(|| self.root_path().to_owned()),
            recent: self.recent.clone(),
            width: self.width,
            max: self.maxed,
        }
    }

    /// The roots of the picker, in its order: data, workflow, plugin, then the user's own.
    pub fn roots(&self) -> Vec<Root> {
        let folder_name = |p: &Path| {
            p.file_name()
                .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into())
        };
        let mut out = vec![Root {
            sort: RootSort::Data,
            name: String::new(),
            path: self.data.clone(),
        }];
        for (sort, at) in [
            (RootSort::Workflow, &self.workflow),
            (RootSort::Plugin, &self.plugin),
        ] {
            if let Some((name, path)) = at {
                out.push(Root {
                    sort,
                    name: name.clone(),
                    path: path.clone(),
                });
            }
        }
        out.extend(self.users.iter().map(|p| Root {
            sort: RootSort::User,
            name: folder_name(p),
            path: p.clone(),
        }));
        out
    }

    pub fn root_path(&self) -> &Path {
        self.tree.root_path()
    }

    /// The width after a drag of the edge.
    pub fn set_width(&mut self, px: u32) {
        self.width = px.max(MIN_WIDTH);
    }

    pub fn chosen(&self) -> RootSort {
        self.chosen
    }

    /// Where the chosen root is in [`Self::roots`].
    pub fn root_index(&self) -> usize {
        self.roots()
            .iter()
            .position(|r| r.sort == self.chosen && r.path == self.root_path())
            .unwrap_or(0)
    }

    /// The workflow and the plugin on screen, as [`Self::set_context`] last got them.
    pub fn context(&self) -> (&Place, &Place) {
        (&self.workflow, &self.plugin)
    }

    /// Opens the file of a tab with the program the system has for it.
    pub fn open_external(&self, index: usize, opener: &dyn OpenFolder) {
        if let Some(tab) = self.tabs.get(index) {
            opener.open_file(&tab.file.root.join(&tab.file.rel));
        }
    }

    /// Does the item `id` of the menu for the line `rel` of the tree, and leaves what came of
    /// it in the tree's notice.
    pub fn run_menu(&mut self, id: &str, rel: &Path, shell: &dyn crate::files_menu::FileShell) {
        use crate::files_menu::{COPY, SHOW};
        use crate::strings::t;
        if !crate::files_dock::plain(rel) || ![SHOW, COPY].contains(&id) {
            return;
        }
        // By its parts, so the path has the separators of the system.
        let path = self.root_path().join(rel.components().collect::<PathBuf>());
        let name = rel.display().to_string();
        if !path.exists() {
            self.tree.notice = Some(t("files.menu_gone").replace("{name}", &name));
        } else if id == COPY {
            shell.copy(&path.display().to_string());
            self.tree.notice = Some(t("files.copied").to_owned());
        } else if shell.reveal(&path).is_err() {
            self.tree.notice = Some(t("files.reveal_failed").replace("{name}", &name));
        } else if self.tree.notice.as_deref() == Some(t("files.copied")) {
            // "Copied" was about the item before this one.
            self.tree.notice = None;
        }
    }

    /// Runs the program of `rule` on `file` with its full path as the one argument, and leaves the
    /// reason in `open_error` when it cannot. The app does not wait for the program.
    fn run_rule(&mut self, file: &FileRef, rule: &FileOpenRule, runner: &dyn ProgramRunner) {
        use crate::strings::t;
        let path = file.root.join(file.rel.components().collect::<PathBuf>());
        if !plain(&file.rel) || (path.exists() && !inside(&file.root, &path)) {
            return;
        }
        let name = file.rel.display().to_string();
        let program = program_file_name(&rule.program);
        self.open_error = match check_program(Path::new(&rule.program)) {
            Err(_) => Some(
                t("files.open_rule_missing")
                    .replace("{program}", &program)
                    .replace("{ext}", &rule.ext),
            ),
            Ok(_) if !path.is_file() => Some(t("files.open_file_gone").replace("{name}", &name)),
            Ok(exe) => runner.run(&exe, &path).err().map(|e| {
                t("files.open_rule_failed")
                    .replace("{name}", &name)
                    .replace("{program}", &program)
                    .replace("{why}", &e.to_string())
            }),
        };
    }

    /// The button on the tab `index`: runs the rule of its file, if it has one.
    pub fn run_tab_rule(
        &mut self,
        index: usize,
        rules: &[FileOpenRule],
        runner: &dyn ProgramRunner,
    ) {
        self.open_error = None;
        let Some(file) = self.tabs.get(index).map(|t| t.file.clone()) else {
            return;
        };
        if let Some(rule) = open_with_rule(rules, &file.rel.to_string_lossy()) {
            self.run_rule(&file, rule, runner);
        }
    }

    /// The menu item "Mở bằng ứng dụng" on the file `rel` of the chosen root: the rule's
    /// program, else the system's own one (which fails without a word). Never opens a tab.
    pub fn run_open_with(
        &mut self,
        rel: &Path,
        rules: &[FileOpenRule],
        runner: &dyn ProgramRunner,
        opener: &dyn OpenFolder,
    ) {
        use crate::strings::t;
        self.open_error = None;
        let path = self.root_path().join(rel.components().collect::<PathBuf>());
        if !plain(rel) || path.is_dir() {
            return;
        }
        if !path.is_file() {
            self.open_error =
                Some(t("files.open_file_gone").replace("{name}", &rel.display().to_string()));
            return;
        }
        let file = FileRef {
            root: self.root_path().to_owned(),
            rel: rel.to_owned(),
        };
        match open_with_rule(rules, &rel.to_string_lossy()) {
            Some(rule) => self.run_rule(&file, rule, runner),
            None if inside(&file.root, &path) => opener.open_file(&path),
            None => {}
        }
    }

    /// A double click or Ctrl+Enter on a file line: its quick-look tab (one only), then the
    /// program of its rule when its extension has one.
    pub fn open_and_run(
        &mut self,
        rel: &Path,
        rules: &[FileOpenRule],
        runner: &dyn ProgramRunner,
        fs: &dyn Fs,
    ) {
        self.open_file(rel, fs);
        let file = FileRef {
            root: self.root_path().to_owned(),
            rel: rel.to_owned(),
        };
        if let Some(rule) = open_with_rule(rules, &rel.to_string_lossy()) {
            self.run_rule(&file, rule, runner);
        }
    }

    fn show(&mut self, sort: RootSort, path: PathBuf, fs: &dyn Fs) {
        if self.chosen != sort || self.root_path() != path {
            self.tree = Tree::new(path, fs);
        }
        self.chosen = sort;
    }

    /// Chooses the root at `index` of [`Self::roots`].
    pub fn pick_root(&mut self, index: usize, fs: &dyn Fs) {
        if let Some(root) = self.roots().into_iter().nth(index) {
            self.tree = Tree::new(root.path, fs);
            self.chosen = root.sort;
        }
    }

    /// The page on screen changed. The workflow and plugin roots follow it: a chosen one moves to
    /// the new workflow or plugin, or to the data folder when there is none. File tabs stay.
    pub fn set_context(&mut self, workflow: Place, plugin: Place, fs: &dyn Fs) {
        self.workflow = workflow;
        self.plugin = plugin;
        let now = match self.chosen {
            RootSort::Workflow => self.workflow.clone(),
            RootSort::Plugin => self.plugin.clone(),
            RootSort::Data | RootSort::User => return,
        };
        match now {
            Some((_, path)) => self.show(self.chosen, path, fs),
            None => self.show(RootSort::Data, self.data.clone(), fs),
        }
    }

    /// Adds the folder the user picked as a root and chooses it; `None` is a cancelled picker.
    /// A folder that is already a root is only chosen.
    // shortcut: paths are compared as written, so `D:\a` and `d:\A` are two roots.
    pub fn add_root(&mut self, picked: Option<PathBuf>, fs: &dyn Fs) {
        let Some(path) = picked else { return };
        if !self.users.contains(&path) {
            self.users.push(path.clone());
        }
        self.show(RootSort::User, path, fs);
    }

    /// Takes the chosen root off the list when it is one the user added: its tabs close, its
    /// recent files go, the data folder is chosen. Nothing on disk is touched. False when the
    /// chosen root is not the user's.
    pub fn remove_root(&mut self, fs: &dyn Fs) -> bool {
        if self.chosen != RootSort::User {
            return false;
        }
        let gone = self.root_path().to_owned();
        self.forget(&gone);
        self.show(RootSort::Data, self.data.clone(), fs);
        true
    }

    fn forget(&mut self, gone: &Path) {
        self.users.retain(|p| p != gone);
        let chosen_file = self.active.map(|i| self.tabs[i].file.clone());
        self.tabs.retain(|t| t.file.root != gone);
        self.active = chosen_file.and_then(|f| self.tabs.iter().position(|t| t.file == f));
        self.recent.retain(|f| f.root != gone);
        if self.last_file.as_ref().is_some_and(|f| f.root == gone) {
            self.last_file = None;
        }
    }

    /// Takes the root `path` off the list, whichever root is chosen. False when it is not one the
    /// user added.
    pub fn remove_user_root(&mut self, path: &Path, fs: &dyn Fs) -> bool {
        if self.chosen == RootSort::User && self.root_path() == path {
            return self.remove_root(fs);
        }
        let had = self.users.iter().any(|p| p == path);
        // Not looked at: it may be on a machine that no longer answers.
        self.forget(path);
        had
    }

    /// The file at the full path `path` under the deepest root that holds it, so its tab shows the
    /// shortest path.
    fn held(&self, path: &Path) -> Option<FileRef> {
        (self.roots().into_iter())
            .filter_map(|r| {
                let rel = path.strip_prefix(&r.path).ok()?.to_owned();
                Some(FileRef { root: r.path, rel })
            })
            .min_by_key(|f| f.rel.as_os_str().len())
    }

    /// Opens the file at the full path `path`, in one of the roots, as `run_open_with` does.
    pub fn open_outside(
        &mut self,
        path: &Path,
        rules: &[FileOpenRule],
        runner: &dyn ProgramRunner,
        opener: &dyn OpenFolder,
    ) -> Result<(), String> {
        use crate::strings::t;
        let held = self.held(path);
        let file = held.filter(|f| plain(&f.rel) && inside(&f.root, path));
        let file = file.ok_or_else(|| t("files.not_in_dock").to_owned())?;
        self.open_error = None;
        match open_with_rule(rules, &file.rel.to_string_lossy()) {
            Some(rule) => self.run_rule(&file, rule, runner),
            None if !ahw_core::order_window::safe_to_open(&path.to_string_lossy()) => {
                return Err(t("files.open_runs").into());
            }
            // By its parts: Explorer opens Documents for a path with both kinds of slash.
            None => opener.open_file(&path.components().collect::<PathBuf>()),
        }
        self.open_error.clone().map_or(Ok(()), Err)
    }

    /// Opens the file at the full path `path` in a tab and shows the dock (G8 item 17). A file
    /// under no root gets its folder added as one, as "Thêm thư mục…" does. False when there
    /// is no such file.
    pub fn open_path(&mut self, path: &Path, fs: &dyn Fs) -> bool {
        let (true, Some(dir), Some(name)) = (path.is_file(), path.parent(), path.file_name())
        else {
            return false;
        };
        let file = self.held(path).unwrap_or_else(|| {
            self.add_root(Some(dir.to_owned()), fs);
            FileRef {
                root: dir.to_owned(),
                rel: name.into(),
            }
        });
        self.shown = true;
        self.open_ref(file, fs);
        true
    }

    /// Opens the file `rel` of the chosen root in a tab.
    pub fn open_file(&mut self, rel: &Path, fs: &dyn Fs) {
        self.open_ref(
            FileRef {
                root: self.root_path().to_owned(),
                rel: rel.to_owned(),
            },
            fs,
        );
    }

    /// Opens `file` in a tab and chooses it. A file that has a tab is only chosen.
    pub fn open_ref(&mut self, file: FileRef, fs: &dyn Fs) {
        if !plain(&file.rel) {
            return;
        }
        let at = match self.tabs.iter().position(|t| t.file == file) {
            Some(at) => at,
            None => {
                let preview = fs.preview(&file.root, &file.rel).map_err(|e| e.to_string());
                self.tabs.push(Tab {
                    file: file.clone(),
                    preview,
                });
                self.tabs.len() - 1
            }
        };
        if file.root == self.root_path() {
            self.tree.focus = Some(file.rel.clone());
        }
        self.recent.retain(|f| *f != file);
        self.recent.insert(0, file);
        self.recent.truncate(RECENT_FILES);
        self.pick_tab(Some(at));
    }

    /// Chooses a file tab, or the Files tab with `None`.
    /// Turns split on or off. Off closes the preview: back to the tree alone, the file tabs
    /// stay in the row.
    pub fn set_split(&mut self, on: bool) {
        self.split = on;
        if !on {
            self.active = None;
        }
    }

    pub fn pick_tab(&mut self, tab: Option<usize>) {
        self.open_error = None;
        self.active = tab.filter(|i| *i < self.tabs.len());
        if let Some(i) = self.active {
            self.last_file = Some(self.tabs[i].file.clone());
        }
    }

    /// Closes a file tab. Closing the chosen one chooses the tab on its left (the Files tab when
    /// it was the first file).
    pub fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        self.active = match self.active {
            Some(a) if a == index => index.checked_sub(1),
            Some(a) if a > index => Some(a - 1),
            other => other,
        };
    }

    /// Reads the file of a tab again. A file that went away shows its error; the tab stays.
    pub fn reload_tab(&mut self, index: usize, fs: &dyn Fs) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.preview = fs
                .preview(&tab.file.root, &tab.file.rel)
                .map_err(|e| e.to_string());
        }
    }

    /// From a file tab to the Files tab, the tree open at the folder of that file. When the root
    /// of the file is no longer in the picker the tree stays where it is.
    pub fn goto_folder_of(&mut self, index: usize, fs: &dyn Fs) {
        let Some(file) = self.tabs.get(index).map(|t| t.file.clone()) else {
            return;
        };
        self.active = None;
        if let Some(root) = self.roots().into_iter().find(|r| r.path == file.root) {
            self.show(root.sort, root.path, fs);
            if let Some(folder) = file.rel.parent() {
                self.tree.reveal(folder, fs);
            }
        }
    }

    /// What shows beside the tree when the dock is split: the chosen file tab, else the file tab
    /// used last, else the first one.
    pub fn split_index(&self) -> Option<usize> {
        self.active.or_else(|| {
            self.last_file
                .as_ref()
                .and_then(|f| self.tabs.iter().position(|t| t.file == *f))
                .or(if self.tabs.is_empty() { None } else { Some(0) })
        })
    }

    #[cfg(test)]
    pub fn split_content(&self) -> Option<&Tab> {
        self.split_index().and_then(|i| self.tabs.get(i))
    }

    /// The list behind `+`: files opened lately that have no tab and are still on disk, newest
    /// first; when there are none, the files at the top of the chosen root.
    pub fn quick_open(&self) -> Vec<FileRef> {
        let has_tab = |f: &FileRef| self.tabs.iter().any(|t| t.file == *f);
        let recent: Vec<FileRef> = self
            .recent
            .iter()
            .filter(|f| !has_tab(f) && on_disk(f))
            .take(QUICK_OPEN)
            .cloned()
            .collect();
        if !recent.is_empty() {
            return recent;
        }
        let Some(Ok(top)) = self.tree.dirs.get(Path::new("")) else {
            return Vec::new();
        };
        top.entries
            .iter()
            .filter(|e| e.kind == Kind::File && !e.name.is_empty())
            .map(|e| FileRef {
                root: self.root_path().to_owned(),
                rel: PathBuf::from(&e.name),
            })
            .filter(|f| !has_tab(f))
            .take(QUICK_OPEN)
            .collect()
    }

    /// "Xem trong khung Files": opens the dock on `rel` of the workflow on screen. A file gets a
    /// tab; a folder shows in the tree with the folders on the way open; a folder that is not
    /// there yet leaves the tree's notice saying so.
    pub fn reveal(&mut self, rel: &Path, fs: &dyn Fs) {
        let Some((_, dir)) = self.workflow.clone() else {
            return;
        };
        if !plain(rel) {
            return;
        }
        self.shown = true;
        self.show(RootSort::Workflow, dir.clone(), fs);
        if dir.join(rel).is_file() {
            self.open_file(rel, fs);
        } else {
            self.active = None;
            self.tree.reveal(rel, fs);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ahw_core::files::Body;
    use ahw_core::settings::save_files_dock;

    use super::*;
    use crate::files_dock::{RealFs, Row};

    /// A data folder and a model over it, nothing saved.
    fn fresh() -> (tempfile::TempDir, DockModel) {
        let d = tempfile::tempdir().unwrap();
        let data = d.path().join("data");
        fs::create_dir_all(&data).unwrap();
        let m = DockModel::new(data, FilesDockState::default(), &RealFs);
        (d, m)
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn names(m: &DockModel) -> Vec<String> {
        m.tabs
            .iter()
            .map(|t| t.file.rel.display().to_string().replace('\\', "/"))
            .collect()
    }

    fn text(tab: &Tab) -> &str {
        match &tab.preview.as_ref().unwrap().body {
            Body::Text(s) => s,
            other => panic!("not text: {other:?}"),
        }
    }

    #[test]
    fn g6b_m1_a_file_opens_one_tab_and_opening_it_again_only_picks_it() {
        let (_d, mut m) = fresh();
        write(&m.root_path().join("a.txt"), "một");
        write(&m.root_path().join("b.txt"), "hai");
        m.open_file(Path::new("a.txt"), &RealFs);
        assert_eq!((names(&m), m.active), (vec!["a.txt".to_owned()], Some(0)));
        assert_eq!(text(&m.tabs[0]), "một");
        m.open_file(Path::new("b.txt"), &RealFs);
        assert_eq!(m.active, Some(1));
        m.open_file(Path::new("a.txt"), &RealFs);
        assert_eq!((m.tabs.len(), m.active), (2, Some(0)), "no second tab");
    }

    #[test]
    fn g6b_m2_closing_the_chosen_tab_picks_the_one_on_its_left() {
        let (_d, mut m) = fresh();
        for n in ["a.txt", "b.txt", "c.txt"] {
            write(&m.root_path().join(n), n);
            m.open_file(Path::new(n), &RealFs);
        }
        m.pick_tab(Some(1));
        m.close_tab(1);
        assert_eq!(
            (names(&m), m.active),
            (vec!["a.txt".into(), "c.txt".into()], Some(0))
        );
        m.close_tab(0);
        assert_eq!(m.active, None, "left of the first file is the Files tab");
        m.pick_tab(Some(0));
        m.close_tab(0);
        assert!(m.tabs.is_empty());
        assert_eq!(m.active, None, "the last file tab closed: the Files tab");
    }

    #[test]
    fn g6b_m3_closing_another_tab_keeps_the_chosen_one() {
        let (_d, mut m) = fresh();
        for n in ["a.txt", "b.txt", "c.txt"] {
            write(&m.root_path().join(n), n);
            m.open_file(Path::new(n), &RealFs);
        }
        m.close_tab(0);
        assert_eq!(m.active, Some(1));
        assert_eq!(m.tabs[1].file.rel, Path::new("c.txt"));
        m.pick_tab(Some(0));
        m.close_tab(1);
        assert_eq!(m.tabs[m.active.unwrap()].file.rel, Path::new("b.txt"));
    }

    #[test]
    fn g6b_m4_two_files_of_one_name_are_two_tabs() {
        let (_d, mut m) = fresh();
        write(&m.root_path().join("a").join("x.txt"), "của a");
        write(&m.root_path().join("b").join("x.txt"), "của b");
        m.open_file(Path::new("a/x.txt"), &RealFs);
        m.open_file(Path::new("b/x.txt"), &RealFs);
        assert_eq!(m.tabs.len(), 2);
        let full: Vec<PathBuf> = m
            .tabs
            .iter()
            .map(|t| t.file.root.join(&t.file.rel))
            .collect();
        assert_ne!(full[0], full[1]);
        assert_eq!((text(&m.tabs[0]), text(&m.tabs[1])), ("của a", "của b"));
    }

    #[test]
    fn g6b_m5_split_on_the_files_tab_shows_the_last_file_tab() {
        let (_d, mut m) = fresh();
        m.split = true;
        assert!(m.split_content().is_none(), "no file tab: nothing to show");
        for n in ["a.txt", "b.txt"] {
            write(&m.root_path().join(n), n);
            m.open_file(Path::new(n), &RealFs);
        }
        m.pick_tab(Some(0));
        m.pick_tab(None);
        assert_eq!(m.split_content().unwrap().file.rel, Path::new("a.txt"));
        m.pick_tab(Some(1));
        assert_eq!(m.split_content().unwrap().file.rel, Path::new("b.txt"));
    }

    #[test]
    fn g6b_m6_a_tab_whose_file_went_away_shows_an_error_and_stays() {
        let (_d, mut m) = fresh();
        let path = m.root_path().join("a.txt");
        write(&path, "x");
        m.open_file(Path::new("a.txt"), &RealFs);
        fs::remove_file(&path).unwrap();
        m.reload_tab(0, &RealFs);
        assert_eq!(m.tabs.len(), 1);
        assert!(m.tabs[0].preview.is_err());
    }

    #[test]
    fn g6b_m7_quick_open_lists_recent_files_without_a_tab_newest_first() {
        let (_d, mut m) = fresh();
        for i in 0..11 {
            let n = format!("f{i:02}.txt");
            write(&m.root_path().join(&n), "x");
            m.open_file(Path::new(&n), &RealFs);
        }
        // f10 keeps its tab; f09 is deleted; the rest are closed.
        while m.tabs.len() > 1 {
            m.close_tab(0);
        }
        fs::remove_file(m.root_path().join("f09.txt")).unwrap();
        let got: Vec<String> = m
            .quick_open()
            .iter()
            .map(|f| f.rel.display().to_string())
            .collect();
        let want: Vec<String> = (1..=8).rev().map(|i| format!("f{i:02}.txt")).collect();
        assert_eq!(
            got, want,
            "8 at most, newest first, no open tab, none that is gone"
        );
    }

    #[test]
    fn g6b_m8_quick_open_falls_back_to_the_files_of_the_root() {
        let (_d, mut m) = fresh();
        assert!(m.quick_open().is_empty(), "an empty root has nothing");
        for i in 0..10 {
            write(&m.root_path().join(format!("f{i}.txt")), "x");
        }
        fs::create_dir_all(m.root_path().join("sub")).unwrap();
        m.tree.refresh(&RealFs);
        let got = m.quick_open();
        assert_eq!(got.len(), QUICK_OPEN);
        assert!(got.iter().all(|f| f.rel != Path::new("sub")), "files only");
        assert!(got.iter().all(|f| f.root == m.root_path()));
    }

    #[test]
    fn g6b_m9_recent_keeps_twenty_and_no_duplicate() {
        let (_d, mut m) = fresh();
        for i in 0..25 {
            let n = format!("f{i:02}.txt");
            write(&m.root_path().join(&n), "x");
            m.open_file(Path::new(&n), &RealFs);
        }
        assert_eq!(m.recent.len(), RECENT_FILES);
        assert_eq!(m.recent[0].rel, Path::new("f24.txt"));
        m.open_file(Path::new("f10.txt"), &RealFs);
        assert_eq!(m.recent[0].rel, Path::new("f10.txt"));
        assert_eq!(m.recent.len(), RECENT_FILES);
        assert_eq!(
            m.recent
                .iter()
                .filter(|f| f.rel == Path::new("f10.txt"))
                .count(),
            1
        );
    }

    #[test]
    fn g6b_m10_roots_are_data_workflow_plugin_then_the_users_own() {
        let (d, mut m) = fresh();
        let sorts = |m: &DockModel| m.roots().iter().map(|r| r.sort).collect::<Vec<_>>();
        assert_eq!(sorts(&m), [RootSort::Data], "no workflow, no plugin");
        let (wf, pl, own) = (
            d.path().join("wf"),
            d.path().join("pl"),
            d.path().join("own"),
        );
        for p in [&wf, &pl, &own] {
            fs::create_dir_all(p).unwrap();
        }
        m.add_root(Some(own.clone()), &RealFs);
        m.set_context(
            Some(("Đơn A".into(), wf)),
            Some(("Cắt".into(), pl)),
            &RealFs,
        );
        assert_eq!(
            sorts(&m),
            [
                RootSort::Data,
                RootSort::Workflow,
                RootSort::Plugin,
                RootSort::User
            ]
        );
        let roots = m.roots();
        assert_eq!(
            (roots[1].name.as_str(), roots[2].name.as_str()),
            ("Đơn A", "Cắt")
        );
        assert_eq!((roots[3].name.as_str(), &roots[3].path), ("own", &own));
    }

    #[test]
    fn g6b_m11_adding_a_root_picks_it_and_never_adds_it_twice() {
        let (d, mut m) = fresh();
        let own = d.path().join("own");
        write(&own.join("in.txt"), "x");
        let before = m.clone();
        m.add_root(None, &RealFs);
        assert_eq!(m, before, "a cancelled picker changes nothing");
        m.add_root(Some(own.clone()), &RealFs);
        assert_eq!((m.chosen(), m.root_path()), (RootSort::User, own.as_path()));
        assert!(
            m.tree
                .rows()
                .iter()
                .any(|r| matches!(r, Row::Entry { entry, .. } if entry.name == "in.txt"))
        );
        m.pick_root(0, &RealFs);
        m.add_root(Some(own.clone()), &RealFs);
        assert_eq!(m.roots().len(), 2, "the same folder is not added twice");
        assert_eq!(m.root_path(), own, "but it is chosen");
    }

    #[test]
    fn g6b_m12_removing_a_root_closes_its_tabs_and_touches_nothing_on_disk() {
        let (d, mut m) = fresh();
        let data = m.root_path().to_owned();
        write(&data.join("keep.txt"), "x");
        assert!(!m.remove_root(&RealFs), "the data folder cannot be removed");
        m.open_file(Path::new("keep.txt"), &RealFs);
        let own = d.path().join("own");
        write(&own.join("a.txt"), "x");
        write(&own.join("b.txt"), "x");
        m.add_root(Some(own.clone()), &RealFs);
        m.open_file(Path::new("a.txt"), &RealFs);
        m.open_file(Path::new("b.txt"), &RealFs);
        assert!(m.remove_root(&RealFs));
        assert_eq!(names(&m), ["keep.txt"], "tabs of the other root stay");
        assert_eq!(m.active, None);
        assert_eq!(
            (m.chosen(), m.root_path()),
            (RootSort::Data, data.as_path())
        );
        assert_eq!(m.roots().len(), 1);
        assert!(m.recent.iter().all(|f| f.root != own));
        assert!(own.join("a.txt").is_file() && own.join("b.txt").is_file());

        let wf = d.path().join("wf");
        fs::create_dir_all(&wf).unwrap();
        m.set_context(Some(("wf".into(), wf)), None, &RealFs);
        m.pick_root(1, &RealFs);
        assert!(
            !m.remove_root(&RealFs),
            "the workflow root cannot be removed"
        );
    }

    #[test]
    fn g6b_m13_the_workflow_and_plugin_roots_follow_the_page() {
        let (d, mut m) = fresh();
        let (one, two) = (d.path().join("one"), d.path().join("two"));
        write(&one.join("in-one.txt"), "một");
        write(&two.join("in-two.txt"), "hai");
        m.set_context(Some(("one".into(), one.clone())), None, &RealFs);
        assert_eq!(
            m.chosen(),
            RootSort::Data,
            "showing a workflow does not move the tree"
        );
        m.pick_root(1, &RealFs);
        m.open_file(Path::new("in-one.txt"), &RealFs);

        m.set_context(Some(("two".into(), two.clone())), None, &RealFs);
        assert_eq!(
            (m.chosen(), m.root_path()),
            (RootSort::Workflow, two.as_path())
        );
        m.set_context(None, None, &RealFs);
        assert_eq!(m.chosen(), RootSort::Data);
        assert_eq!(m.roots().len(), 1);

        assert_eq!(names(&m), ["in-one.txt"], "the file tab stays");
        m.reload_tab(0, &RealFs);
        assert_eq!(text(&m.tabs[0]), "một", "and still reads");

        let pl = d.path().join("pl");
        fs::create_dir_all(&pl).unwrap();
        m.set_context(None, Some(("pl".into(), pl.clone())), &RealFs);
        m.pick_root(1, &RealFs);
        assert_eq!(
            (m.chosen(), m.root_path()),
            (RootSort::Plugin, pl.as_path())
        );
        m.set_context(None, None, &RealFs);
        assert_eq!(m.chosen(), RootSort::Data);
    }

    #[test]
    fn g6b_m14_a_users_root_that_is_gone_shows_an_error_line_and_can_be_removed() {
        let (d, mut m) = fresh();
        let own = d.path().join("own");
        fs::create_dir_all(&own).unwrap();
        m.add_root(Some(own.clone()), &RealFs);
        fs::remove_dir_all(&own).unwrap();
        m.tree.refresh(&RealFs);
        assert_eq!(m.roots().len(), 2, "still in the picker");
        assert!(matches!(m.tree.rows()[..], [Row::Error { .. }]));
        assert!(m.remove_root(&RealFs));
        assert_eq!(m.roots().len(), 1);
    }

    #[test]
    fn g6b_m15_restoring_drops_tabs_of_missing_files() {
        let (_d, mut m) = fresh();
        let data = m.root_path().to_owned();
        for n in ["a.txt", "b.txt", "c.txt"] {
            write(&data.join(n), n);
            m.open_file(Path::new(n), &RealFs);
        }
        m.split = true;
        m.shown = true;
        let saved = m.to_state();
        assert_eq!(saved.active, Some(2));

        let again = DockModel::new(data.clone(), saved.clone(), &RealFs);
        assert_eq!((names(&again), again.active), (names(&m), Some(2)));
        assert!(again.shown && again.split);

        fs::remove_file(data.join("a.txt")).unwrap();
        let moved = DockModel::new(data.clone(), saved.clone(), &RealFs);
        assert_eq!(names(&moved), ["b.txt", "c.txt"]);
        assert_eq!(moved.active, Some(1), "the chosen tab is still c.txt");

        fs::remove_file(data.join("c.txt")).unwrap();
        let lost = DockModel::new(data, saved, &RealFs);
        assert_eq!(
            (names(&lost), lost.active),
            (vec!["b.txt".to_owned()], None)
        );
        assert!(lost.tabs[0].preview.is_ok());
    }

    #[test]
    fn g6b_m16_a_request_for_a_file_opens_the_dock_and_a_tab() {
        let (d, mut m) = fresh();
        let before = m.clone();
        m.reveal(Path::new("workspaces/b1"), &RealFs);
        assert_eq!(m, before, "no workflow on screen: nothing to show");

        let wf = d.path().join("wf");
        write(&wf.join("workspaces").join("b1").join("out.txt"), "kết quả");
        m.set_context(Some(("wf".into(), wf.clone())), None, &RealFs);
        m.reveal(Path::new("workspaces/b1/out.txt"), &RealFs);
        assert!(m.shown);
        assert_eq!((m.chosen(), m.active), (RootSort::Workflow, Some(0)));
        assert_eq!(text(&m.tabs[0]), "kết quả");

        m.reveal(Path::new("workspaces/b1"), &RealFs);
        assert_eq!(m.active, None, "a folder shows in the Files tab");
        assert!(m.tree.open.contains(Path::new("workspaces/b1")));
        assert!(m.tree.notice.is_none());

        m.reveal(Path::new("workspaces/b2"), &RealFs);
        assert_eq!(
            m.tree.notice.as_deref(),
            Some(crate::strings::t("files.no_data"))
        );
        assert_eq!(m.tabs.len(), 1);

        m.reveal(Path::new("../outside"), &RealFs);
        assert_eq!(
            m.tabs.len(),
            1,
            "a path out of the workflow is not asked for"
        );
    }

    #[test]
    fn g6b_m17_a_link_out_of_a_users_root_cannot_be_opened() {
        let (d, mut m) = fresh();
        let own = d.path().join("own");
        fs::create_dir_all(&own).unwrap();
        write(&d.path().join("secret.txt"), "bí mật");
        m.add_root(Some(own), &RealFs);
        m.open_file(Path::new("../secret.txt"), &RealFs);
        assert!(m.tabs.is_empty(), "`..` is never asked for");
        m.open_ref(
            FileRef {
                root: m.root_path().to_owned(),
                rel: d.path().join("secret.txt"),
            },
            &RealFs,
        );
        assert!(m.tabs.is_empty(), "nor an absolute path");
    }

    #[test]
    fn g6b_m18_adding_a_root_changes_only_files_dock_json() {
        let (d, mut m) = fresh();
        let data = m.root_path().to_owned();
        let others = [
            data.join("settings.json"),
            data.join("plugins").join("p1").join("settings.json"),
            data.join("assistant").join("settings.json"),
            data.join("models.json"),
        ];
        for (i, p) in others.iter().enumerate() {
            write(p, &format!("{{\"n\":{i}}}"));
        }
        let read = |p: &Path| fs::read(p).unwrap();
        let before: Vec<Vec<u8>> = others.iter().map(|p| read(p)).collect();
        let listed = |dir: &Path| {
            let mut out: Vec<PathBuf> = Vec::new();
            let mut todo = vec![dir.to_owned()];
            while let Some(at) = todo.pop() {
                for e in fs::read_dir(at).unwrap().flatten() {
                    if e.path().is_dir() {
                        todo.push(e.path());
                    } else {
                        out.push(e.path());
                    }
                }
            }
            out.sort();
            out
        };
        let files_before = listed(&data);

        let own = d.path().join("own");
        write(&own.join("a.txt"), "x");
        m.add_root(Some(own), &RealFs);
        m.open_file(Path::new("a.txt"), &RealFs);
        let dock_file = data.join("files-dock.json");
        save_files_dock(&dock_file, &m.to_state()).unwrap();

        let after: Vec<Vec<u8>> = others.iter().map(|p| read(p)).collect();
        assert_eq!(
            before, after,
            "every other settings file is byte for byte the same"
        );
        let mut want = files_before;
        want.push(dock_file);
        want.sort();
        assert_eq!(listed(&data), want, "the one new file is files-dock.json");
    }

    /// A shell that only writes down what it was asked; `fail` makes `reveal` an error.
    #[derive(Default)]
    struct Shell {
        revealed: std::cell::RefCell<Vec<PathBuf>>,
        copied: std::cell::RefCell<Vec<String>>,
        fail: bool,
    }

    impl crate::files_menu::FileShell for Shell {
        fn reveal(&self, path: &Path) -> std::io::Result<()> {
            if self.fail {
                return Err(std::io::Error::other("explorer"));
            }
            self.revealed.borrow_mut().push(path.to_owned());
            Ok(())
        }
        fn copy(&self, text: &str) {
            self.copied.borrow_mut().push(text.to_owned());
        }
    }

    /// A model over a data folder with `note.txt` and `runs/a,b/out.txt`.
    fn with_files() -> (tempfile::TempDir, DockModel) {
        let (d, mut m) = fresh();
        write(&m.root_path().join("note.txt"), "x");
        write(&m.root_path().join("runs/a,b/out.txt"), "y");
        m.tree.refresh(&RealFs);
        (d, m)
    }

    #[test]
    fn g6c_c3_show_in_folder_reveals_the_full_path_of_a_file_or_a_folder() {
        use crate::files_menu::SHOW;
        let (_d, mut m) = with_files();
        let root = m.root_path().to_owned();
        let shell = Shell::default();
        m.run_menu(SHOW, Path::new("note.txt"), &shell);
        m.run_menu(SHOW, Path::new("runs/a,b"), &shell);
        assert_eq!(
            *shell.revealed.borrow(),
            [root.join("note.txt"), root.join("runs").join("a,b")]
        );
        assert!(shell.copied.borrow().is_empty());
        assert!(m.tree.notice.is_none(), "nothing to say when it worked");
    }

    #[test]
    fn g6c_c4_copy_path_copies_the_full_path_of_the_entry_itself_and_says_so() {
        use crate::files_menu::COPY;
        let (_d, mut m) = with_files();
        let root = m.root_path().to_owned();
        let shell = Shell::default();
        m.run_menu(COPY, Path::new("runs/a,b/out.txt"), &shell);
        m.run_menu(COPY, Path::new("runs"), &shell);
        let file = root.join("runs").join("a,b").join("out.txt");
        assert_eq!(
            *shell.copied.borrow(),
            [
                file.display().to_string(),
                root.join("runs").display().to_string()
            ]
        );
        assert!(shell.revealed.borrow().is_empty());
        assert_eq!(m.tree.notice.as_deref(), Some("Đã chép đường dẫn"));
    }

    #[test]
    fn g6c_c5_a_file_that_is_gone_or_an_explorer_that_fails_leaves_an_error_line() {
        use crate::files_menu::SHOW;
        let (_d, mut m) = with_files();
        fs::remove_file(m.root_path().join("note.txt")).unwrap();
        let shell = Shell::default();
        m.run_menu(SHOW, Path::new("note.txt"), &shell);
        assert!(shell.revealed.borrow().is_empty(), "nothing to show");
        assert!(
            m.tree
                .notice
                .as_deref()
                .is_some_and(|n| n.contains("note.txt"))
        );

        let (_d, mut m) = with_files();
        let broken = Shell {
            fail: true,
            ..Shell::default()
        };
        m.run_menu(SHOW, Path::new("note.txt"), &broken);
        assert!(
            m.tree
                .notice
                .as_deref()
                .is_some_and(|n| n.contains("note.txt"))
        );
    }

    #[test]
    fn g6c_c6_a_path_outside_the_root_does_nothing() {
        use crate::files_menu::{COPY, SHOW};
        let (_d, mut m) = with_files();
        let shell = Shell::default();
        m.run_menu(SHOW, Path::new("../data/note.txt"), &shell);
        m.run_menu(COPY, Path::new("../data/note.txt"), &shell);
        m.run_menu("no_such_item", Path::new("note.txt"), &shell);
        assert!(shell.revealed.borrow().is_empty() && shell.copied.borrow().is_empty());
        assert_ne!(m.tree.notice.as_deref(), Some("Đã chép đường dẫn"));
    }

    #[test]
    fn turning_split_off_closes_the_preview_and_keeps_the_tabs() {
        let (_d, mut m) = fresh();
        m.open_file(Path::new("plan.dxf"), &RealFs);
        m.set_split(true);
        assert_eq!(m.active, Some(0), "on: the file stays chosen");
        m.set_split(false);
        assert_eq!((m.split, m.active, m.tabs.len()), (false, None, 1));
    }

    #[test]
    fn g6b_m20_width_is_kept_at_280_or_more_and_saved_with_max() {
        let (_d, mut m) = fresh();
        assert_eq!((m.width, m.maxed), (360, false), "as a first run has it");
        m.set_width(100);
        assert_eq!(m.width, MIN_WIDTH);
        m.set_width(900);
        m.maxed = true;
        let saved = m.to_state();
        assert_eq!((saved.width, saved.max), (900, true));
        let again = DockModel::new(m.root_path().to_owned(), saved, &RealFs);
        assert_eq!((again.width, again.maxed), (900, true));
        // A file written by hand with a width that is too small.
        let small = FilesDockState {
            width: 10,
            ..FilesDockState::default()
        };
        let m = DockModel::new(m.root_path().to_owned(), small, &RealFs);
        assert_eq!(m.width, MIN_WIDTH);
    }

    #[test]
    fn g6b_m19_the_state_to_save_is_equal_when_nothing_saved_changed() {
        let (_d, mut m) = fresh();
        fs::create_dir_all(m.root_path().join("sub")).unwrap();
        m.tree.refresh(&RealFs);
        let before = m.to_state();
        m.tree.toggle(Path::new("sub"), &RealFs);
        m.tree.refresh(&RealFs);
        assert!(m.tree.open.contains(Path::new("sub")));
        assert_eq!(m.to_state(), before);
    }

    /// G8 B4, TB-37 (docs/specs/G8-tab-plugin-nhap-va-hien-thi/tests.md).
    #[test]
    fn tb_37_a_full_path_opens_a_tab_and_adds_its_folder_as_a_root_when_outside_all() {
        let (d, mut m) = fresh();
        let inside = d.path().join("data").join("a.txt");
        let other = d.path().join("khac");
        fs::create_dir_all(&other).unwrap();
        let outside = other.join("b.txt");
        fs::write(&inside, "a").unwrap();
        fs::write(&outside, "b").unwrap();
        // Under a root that is there: a tab, no new root.
        assert!(m.open_path(&inside, &RealFs));
        assert!(m.shown, "the dock opens");
        assert_eq!((m.tabs.len(), m.roots().len()), (1, 1));
        assert_eq!(m.tabs[0].file.rel, PathBuf::from("a.txt"));
        // Outside every root: its folder becomes a root and is chosen.
        assert!(m.open_path(&outside, &RealFs));
        assert_eq!((m.tabs.len(), m.roots().len()), (2, 2));
        assert_eq!(m.root_path(), other);
        assert_eq!(m.active, Some(1));
        assert_eq!(text(&m.tabs[1]), "b");
        // Again: neither a second root nor a second tab.
        assert!(m.open_path(&outside, &RealFs));
        assert_eq!((m.tabs.len(), m.roots().len()), (2, 2));
        assert!(!m.open_path(&other.join("khong-co.txt"), &RealFs));
        assert_eq!(m.tabs.len(), 2);
    }

    // ---- G10 B2: open rules (FL-G10-18, 20 to 29, 31) ----

    use std::cell::RefCell;

    use ahw_core::settings::FileOpenRule;

    use crate::files_open::ProgramRunner;

    /// A runner that writes down `(program, file)`; `fail` makes `run` an error with that text.
    #[derive(Default)]
    struct Runs {
        calls: RefCell<Vec<(PathBuf, PathBuf)>>,
        fail: Option<&'static str>,
    }

    impl ProgramRunner for Runs {
        fn run(&self, program: &Path, file: &Path) -> std::io::Result<()> {
            if let Some(why) = self.fail {
                return Err(std::io::Error::other(why));
            }
            self.calls
                .borrow_mut()
                .push((program.to_owned(), file.to_owned()));
            Ok(())
        }
    }

    #[derive(Default)]
    struct Opens(RefCell<Vec<PathBuf>>);

    impl OpenFolder for Opens {
        fn open_folder(&self, dir: &Path) {
            self.0.borrow_mut().push(dir.to_owned());
        }
        fn open_file(&self, path: &Path) {
            self.0.borrow_mut().push(path.to_owned());
        }
    }

    /// A model over `note.txt`, `BANVE.DXF`, `t.csv`, and a fake `cad.exe` with the rules
    /// `txt -> cad.exe`, `dxf -> cad.exe`.
    fn with_rules() -> (tempfile::TempDir, DockModel, Vec<FileOpenRule>, PathBuf) {
        let (d, mut m) = fresh();
        for name in ["note.txt", "BANVE.DXF", "t.csv"] {
            write(&m.root_path().join(name), "x");
        }
        let exe = d.path().join("cad.exe");
        fs::write(&exe, "MZ").unwrap();
        let program = crate::files_open::check_program(&exe).unwrap();
        let rules = ["txt", "dxf"]
            .map(|ext| FileOpenRule {
                ext: ext.into(),
                program: program.display().to_string(),
            })
            .to_vec();
        m.tree.refresh(&RealFs);
        (d, m, rules, program)
    }

    #[test]
    fn fl_g10_18_the_tab_button_runs_the_rule_once_case_insensitively_and_not_the_default() {
        let (_d, mut m, rules, program) = with_rules();
        let (runs, opens) = (Runs::default(), Opens::default());
        m.open_file(Path::new("BANVE.DXF"), &RealFs);
        m.run_tab_rule(0, &rules, &runs);
        assert_eq!(
            *runs.calls.borrow(),
            [(program, m.root_path().join("BANVE.DXF"))]
        );
        assert!(opens.0.borrow().is_empty() && m.open_error.is_none());
    }

    #[test]
    fn fl_g10_20_open_with_runs_the_rule_or_the_default_and_never_opens_a_tab_or_a_folder() {
        use crate::files_menu::OPEN_WITH;
        let _ = OPEN_WITH;
        let (_d, mut m, rules, program) = with_rules();
        write(&m.root_path().join("dir/x.txt"), "x");
        let (runs, opens) = (Runs::default(), Opens::default());
        m.run_open_with(Path::new("note.txt"), &rules, &runs, &opens);
        assert_eq!(
            *runs.calls.borrow(),
            [(program, m.root_path().join("note.txt"))]
        );
        assert!(opens.0.borrow().is_empty());
        // No rule: the system's program, still no tab.
        m.run_open_with(Path::new("t.csv"), &rules, &runs, &opens);
        assert_eq!(*opens.0.borrow(), [m.root_path().join("t.csv")]);
        assert_eq!(runs.calls.borrow().len(), 1);
        // A folder: nothing.
        m.run_open_with(Path::new("dir"), &rules, &runs, &opens);
        assert_eq!((runs.calls.borrow().len(), opens.0.borrow().len()), (1, 1));
        assert!(m.tabs.is_empty() && m.open_error.is_none());
    }

    #[test]
    fn fl_g10_21_a_file_opened_from_a_module_button_or_quick_open_is_only_a_preview_tab() {
        let (d, mut m, rules, _) = with_rules();
        let runs = Runs::default();
        // `files_open_at` of a module and of a plugin tab goes through `open_path`; quick open
        // through `open_ref`.
        assert!(m.open_path(&m.root_path().join("note.txt"), &RealFs));
        m.open_ref(
            FileRef {
                root: m.root_path().to_owned(),
                rel: "BANVE.DXF".into(),
            },
            &RealFs,
        );
        assert_eq!(names(&m), ["note.txt", "BANVE.DXF"]);
        for tab in &m.tabs {
            let name = tab.file.rel.to_string_lossy().into_owned();
            assert!(open_with_rule(&rules, &name).is_some(), "{name}");
        }
        assert!(runs.calls.borrow().is_empty());
        drop(d);
    }

    #[test]
    fn fl_g10_22_double_click_runs_once_on_one_tab_and_a_single_click_never_runs() {
        let (_d, mut m, rules, program) = with_rules();
        let runs = Runs::default();
        m.open_file(Path::new("note.txt"), &RealFs);
        assert!(runs.calls.borrow().is_empty(), "one click");
        m.open_and_run(Path::new("note.txt"), &rules, &runs, &RealFs);
        assert_eq!((m.tabs.len(), m.active), (1, Some(0)));
        assert_eq!(
            *runs.calls.borrow(),
            [(program.clone(), m.root_path().join("note.txt"))]
        );
        m.open_and_run(Path::new("note.txt"), &rules, &runs, &RealFs);
        assert_eq!(m.tabs.len(), 1, "no second tab");
        assert_eq!(runs.calls.borrow().len(), 2);
    }

    #[test]
    fn fl_g10_23_double_click_on_a_file_without_a_rule_only_shows_the_preview() {
        let (_d, mut m, rules, _) = with_rules();
        let runs = Runs::default();
        m.open_and_run(Path::new("t.csv"), &rules, &runs, &RealFs);
        assert_eq!((m.tabs.len(), m.active), (1, Some(0)));
        assert!(runs.calls.borrow().is_empty() && m.open_error.is_none());
    }

    #[test]
    fn fl_g10_26_a_missing_program_runs_nothing_names_itself_and_keeps_the_tab() {
        let (d, mut m, rules, _) = with_rules();
        fs::remove_file(d.path().join("cad.exe")).unwrap();
        let (runs, opens) = (Runs::default(), Opens::default());
        m.open_file(Path::new("BANVE.DXF"), &RealFs);
        let said = |m: &DockModel| {
            let e = m.open_error.clone().expect("an error");
            assert!(e.contains("cad.exe") && e.contains(".dxf"), "{e}");
        };
        m.run_tab_rule(0, &rules, &runs);
        said(&m);
        m.open_error = None;
        m.run_open_with(Path::new("BANVE.DXF"), &rules, &runs, &opens);
        said(&m);
        m.open_error = None;
        m.open_and_run(Path::new("BANVE.DXF"), &rules, &runs, &RealFs);
        said(&m);
        assert!(runs.calls.borrow().is_empty() && opens.0.borrow().is_empty());
        assert_eq!(names(&m), ["BANVE.DXF"], "the preview tab stays");
    }

    #[test]
    fn fl_g10_27_a_runner_error_is_shown_with_the_system_reason_and_nothing_crashes() {
        let (_d, mut m, rules, _) = with_rules();
        let runs = Runs {
            fail: Some("Access is denied. (os error 5)"),
            ..Runs::default()
        };
        m.open_and_run(Path::new("note.txt"), &rules, &runs, &RealFs);
        let e = m.open_error.clone().expect("an error");
        assert!(e.contains("Access is denied. (os error 5)"), "{e}");
        assert_eq!(m.tabs.len(), 1);
    }

    #[test]
    fn fl_g10_28_a_file_gone_from_disk_is_an_error_and_the_runner_is_not_called() {
        let (_d, mut m, rules, _) = with_rules();
        let (runs, opens) = (Runs::default(), Opens::default());
        m.open_file(Path::new("note.txt"), &RealFs);
        fs::remove_file(m.root_path().join("note.txt")).unwrap();
        m.run_tab_rule(0, &rules, &runs);
        assert!(m.open_error.is_some());
        m.open_error = None;
        m.run_open_with(Path::new("note.txt"), &rules, &runs, &opens);
        assert!(m.open_error.is_some());
        assert!(runs.calls.borrow().is_empty() && opens.0.borrow().is_empty());
        // The default program on a file that is there says nothing new.
        m.run_open_with(Path::new("t.csv"), &rules, &runs, &opens);
        assert!(m.open_error.is_none() && m.tree.notice.is_none());
        assert_eq!(opens.0.borrow().len(), 1);
    }

    #[test]
    fn fl_g10_29_no_path_out_of_the_root_runs_and_nothing_is_written_to_the_root() {
        let (d, mut m, rules, _) = with_rules();
        write(&d.path().join("data").join("..").join("out.txt"), "x");
        let listing = |m: &DockModel| {
            let mut v: Vec<_> = fs::read_dir(m.root_path())
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            v.sort();
            v
        };
        let before = listing(&m);
        let (runs, opens) = (Runs::default(), Opens::default());
        let out = Path::new("..").join("out.txt");
        m.run_open_with(&out, &rules, &runs, &opens);
        m.open_and_run(&out, &rules, &runs, &RealFs);
        assert!(m.tabs.is_empty());
        // A link that points outside the root.
        let link = m.root_path().join("link.txt");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(d.path().join("out.txt"), &link);
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(d.path().join("out.txt"), &link);
        if made.is_ok() {
            let before = listing(&m);
            m.run_open_with(Path::new("link.txt"), &rules, &runs, &opens);
            m.open_and_run(Path::new("link.txt"), &rules, &runs, &RealFs);
            assert_eq!(listing(&m), before);
        }
        assert!(runs.calls.borrow().is_empty() && opens.0.borrow().is_empty());
        let after: Vec<_> = listing(&m)
            .into_iter()
            .filter(|n| n != "link.txt")
            .collect();
        assert_eq!(after, before);
    }

    #[test]
    fn fl_g10_31_with_no_rules_nothing_the_model_does_on_its_own_runs_a_program() {
        // The runner is only reachable through the explicit calls, so a bare model with no
        // rules has none to run: `open_with_rule` finds nothing for any name.
        let (_d, mut m, _rules, _) = with_rules();
        let none: Vec<FileOpenRule> = Vec::new();
        for name in ["note.txt", "BANVE.DXF", "t.csv", ".gitignore", "x."] {
            assert!(open_with_rule(&none, name).is_none(), "{name}");
        }
        let runs = Runs::default();
        m.open_and_run(Path::new("note.txt"), &none, &runs, &RealFs);
        m.run_tab_rule(0, &none, &runs);
        assert!(runs.calls.borrow().is_empty());
    }
}
