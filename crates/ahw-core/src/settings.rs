//! App settings (`settings.json`) and per-workflow view state
//! (`state/view.json`). Both are written atomically; settings changes are
//! broadcast on a `watch` channel so every window sees them.
//! See `docs/specs/G2-canvas/spec.md` stories 16 and 20.

use std::collections::HashSet;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::format::DateFormat;
use crate::store::{write_atomic, write_atomic_with};

/// Smallest and largest canvas zoom (25% to 300%).
pub const ZOOM_MIN: f64 = 0.25;
pub const ZOOM_MAX: f64 = 3.0;

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("cannot read {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// Size and position of the main window, in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LengthUnit {
    #[default]
    Mm,
    In,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOpenRule {
    pub ext: String,
    pub program: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtError {
    Empty,
    Space,
    InnerDot,
    Separator,
    TooLong,
}

impl ExtError {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Empty => "Đuôi tệp không được để trống.",
            Self::Space => "Đuôi tệp không được chứa khoảng trắng.",
            Self::InnerDot => "Đuôi tệp không được chứa dấu chấm ở giữa.",
            Self::Separator => "Đuôi tệp không được chứa ký tự \\, / hoặc :.",
            Self::TooLong => "Đuôi tệp không được dài quá 20 ký tự.",
        }
    }
}

impl fmt::Display for ExtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.reason())
    }
}

pub fn normalize_ext(raw: &str) -> Result<String, ExtError> {
    let trimmed = raw.trim();
    let body = trimmed.strip_prefix('.').unwrap_or(trimmed);
    if body.is_empty() {
        return Err(ExtError::Empty);
    }
    if body.chars().any(char::is_whitespace) {
        return Err(ExtError::Space);
    }
    if body.contains('.') {
        return Err(ExtError::InnerDot);
    }
    if body.chars().any(|c| matches!(c, '\\' | '/' | ':')) {
        return Err(ExtError::Separator);
    }
    if body.chars().count() > 20 {
        return Err(ExtError::TooLong);
    }
    Ok(body.to_ascii_lowercase())
}

fn deserialize_file_open_rules<'de, D>(deserializer: D) -> Result<Vec<FileOpenRule>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    let Some(items) = val.as_array() else {
        if !val.is_null() {
            eprintln!("settings.json: file_open_rules is not an array; ignoring broken value");
        }
        return Ok(Vec::new());
    };
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            eprintln!("settings.json: file_open_rules[{idx}] is not an object; skipping");
            continue;
        };
        let (Some(raw_ext), Some(program)) = (
            obj.get("ext").and_then(|v| v.as_str()),
            obj.get("program").and_then(|v| v.as_str()),
        ) else {
            eprintln!("settings.json: file_open_rules[{idx}] is missing ext or program; skipping");
            continue;
        };
        let ext = match normalize_ext(raw_ext) {
            Ok(e) => e,
            Err(reason) => {
                eprintln!(
                    "settings.json: file_open_rules[{idx}] has invalid ext {raw_ext:?} ({reason}); skipping"
                );
                continue;
            }
        };
        let trimmed_prog = program.trim();
        let has_exe = Path::new(trimmed_prog)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
        if trimmed_prog.is_empty() || !has_exe {
            eprintln!(
                "settings.json: file_open_rules[{idx}] has invalid program {program:?}; skipping"
            );
            continue;
        }
        if seen.insert(ext.clone()) {
            out.push(FileOpenRule {
                ext,
                program: trimmed_prog.to_owned(),
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// Accent colour name; the app maps it to `--accent-c`.
    pub accent: String,
    /// Show the canvas grid.
    pub grid: bool,
    /// `None` until the window was first closed.
    pub window: Option<WindowState>,
    /// Open workflow tabs, by workflow folder name, in tab order.
    pub open_tabs: Vec<String>,
    /// Width in px of the right-hand Inspector; the app keeps it within its own limits.
    pub inspector_width: u32,
    /// Fixed display offset from UTC in minutes; `None` follows the machine.
    pub utc_offset_min: Option<i32>,
    pub date_format: DateFormat,
    pub length_unit: LengthUnit,
    /// Finished jobs older than this many days may be cleaned; `None` keeps them forever.
    pub retention_days: Option<u32>,
    /// Look for a new version when the app starts (G6).
    pub auto_check_updates: bool,
    /// Latest version already announced in the bell; it is not announced again.
    pub last_notified_version: Option<String>,
    /// Version that ran last time, to say "updated to X" once.
    pub last_run_version: Option<String>,
    /// Most conversations the app keeps warm at once (G12 item 35).
    pub keepwarm_max: u32,
    /// Per-extension external program open rules (G10).
    #[serde(default, deserialize_with = "deserialize_file_open_rules")]
    pub file_open_rules: Vec<FileOpenRule>,
    /// Level 1 companies of the knowledge store whose level 2 companies are shown (G18e).
    pub open_companies: Vec<String>,
    /// How many of the newest records the map of the data store draws; 0 is all of them (G21).
    pub map_points: u32,
    /// The groups of that map have a colour each.
    pub map_color: bool,
    /// Name of the person at this machine, as they gave it: the knowledge store writes it down with
    /// each change (G18j). Empty until it was asked.
    pub person: String,
}

pub const DEFAULT_ACCENT: &str = "blue";
pub const DEFAULT_INSPECTOR_WIDTH: u32 = 360;

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            accent: DEFAULT_ACCENT.into(),
            grid: true,
            window: None,
            open_tabs: Vec::new(),
            inspector_width: DEFAULT_INSPECTOR_WIDTH,
            utc_offset_min: None,
            date_format: DateFormat::Dmy,
            length_unit: LengthUnit::Mm,
            retention_days: None,
            auto_check_updates: true,
            last_notified_version: None,
            last_run_version: None,
            keepwarm_max: 5,
            file_open_rules: Vec::new(),
            open_companies: Vec::new(),
            map_points: 0,
            map_color: true,
            person: String::new(),
        }
    }
}

/// Reads `path`; a missing file gives the defaults.
pub fn load_settings(path: &Path) -> Result<Settings, SettingsError> {
    read_json(path)
}

/// The numbers of points the map of the data store can be set to.
pub const MAP_POINTS: [u32; 4] = [0, 260, 1000, 2000];

/// The accents that have a name; the app has their colours.
pub const ACCENTS: [&str; 5] = ["blue", "teal", "indigo", "purple", "pink"];

impl Settings {
    /// Whether every value is one the settings pages can give.
    pub fn valid(&self) -> bool {
        let free = self.accent.strip_prefix('#');
        (ACCENTS.contains(&self.accent.as_str())
            || free.is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())))
            && (self.utc_offset_min).is_none_or(|m| (-12 * 60..=14 * 60).contains(&m))
            && (self.retention_days).is_none_or(|d| crate::retention::CHOICES.contains(&d))
            && self.keepwarm_max >= 1
            && MAP_POINTS.contains(&self.map_points)
    }
}

/// The app's `settings.json` plus a `watch` channel carrying its current value.
#[derive(Debug)]
pub struct SettingsStore {
    path: PathBuf,
    tx: watch::Sender<Settings>,
    updating: std::sync::Mutex<()>,
}

impl SettingsStore {
    /// Opens `path`. A broken file never stops the app: the store starts from
    /// the defaults and the error comes back for the caller to report.
    pub fn open(path: impl Into<PathBuf>) -> (Self, Option<SettingsError>) {
        let path = path.into();
        let (settings, err) = match load_settings(&path) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(e)),
        };
        let (tx, _) = watch::channel(settings);
        let updating = std::sync::Mutex::default();
        (Self { path, tx, updating }, err)
    }

    pub fn get(&self) -> Settings {
        self.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<Settings> {
        self.tx.subscribe()
    }

    /// Changes what is there now: two of these at once lose nothing.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let _one = (self.updating.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        let old = self.get();
        let mut new = old.clone();
        change(&mut new);
        if new == old { Ok(()) } else { self.save(new) }
    }

    /// Writes `settings` and, once it is on disk, sends it to every listener.
    pub fn save(&self, settings: Settings) -> io::Result<()> {
        self.save_with(settings, |f, bytes| f.write_all(bytes))
    }

    /// Like [`Self::save`], but `write` puts the bytes into the temp file
    /// (lets tests fail mid-write). On error the old file and value stay.
    pub fn save_with(
        &self,
        settings: Settings,
        write: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let bytes = serde_json::to_vec_pretty(&settings)?;
        write_atomic_with(&self.path, |f| write(f, &bytes))?;
        self.tx.send_replace(settings);
        Ok(())
    }
}

/// The tab shown in the right column of a workflow's canvas (G5c). G5d adds the assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dock {
    #[default]
    Inspector,
    Files,
}

/// Pan and zoom of one workflow's canvas, and its right column. Kept out of
/// `workflow.json` so moving the view never creates a revision.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub pan_x: f64,
    pub pan_y: f64,
    pub zoom: f64,
    pub dock: Dock,
    /// The Files pane shows the tree and the preview side by side.
    pub files_split: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            dock: Dock::Inspector,
            files_split: false,
        }
    }
}

fn view_path(workflow_dir: &Path) -> PathBuf {
    workflow_dir.join("state").join("view.json")
}

/// Reads `state/view.json` of the workflow in `workflow_dir`; missing gives
/// the default view. Zoom is clamped to 25%..300%.
pub fn load_view(workflow_dir: &Path) -> Result<View, SettingsError> {
    let mut view: View = read_json(&view_path(workflow_dir))?;
    view.zoom = if view.zoom.is_finite() {
        view.zoom.clamp(ZOOM_MIN, ZOOM_MAX)
    } else {
        1.0
    };
    Ok(view)
}

pub fn save_view(workflow_dir: &Path, view: &View) -> io::Result<()> {
    let path = view_path(workflow_dir);
    fs::create_dir_all(workflow_dir.join("state"))?;
    write_atomic(&path, &serde_json::to_vec_pretty(view)?)
}

/// A file the app-wide Files dock knows: the root folder it was opened from and its path under it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FileRef {
    pub root: PathBuf,
    pub rel: PathBuf,
}

/// Files of [`FilesDockState::recent`] that are kept.
pub const RECENT_FILES: usize = 20;

/// What the app-wide Files dock remembers (G6b), in `files-dock.json` of the data folder. Its own
/// file, so a broken one never takes `settings.json` with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilesDockState {
    pub open: bool,
    /// The file tabs, in order.
    pub tabs: Vec<FileRef>,
    /// The chosen file tab; `None` is the Files tab.
    pub active: Option<usize>,
    /// Tree and content side by side.
    pub split: bool,
    /// The folders the user added as roots.
    pub roots: Vec<PathBuf>,
    /// The chosen root when it is one of `roots`; `None` is the data folder.
    pub root: Option<PathBuf>,
    /// Files opened lately, newest first, at most [`RECENT_FILES`].
    pub recent: Vec<FileRef>,
    /// Width in px while the dock is not maximised; the app keeps it within its own limits.
    pub width: u32,
    /// The dock covers the page, up to the left bar.
    pub max: bool,
}

pub const DEFAULT_FILES_WIDTH: u32 = 360;

impl Default for FilesDockState {
    fn default() -> Self {
        Self {
            open: false,
            tabs: Vec::new(),
            active: None,
            split: false,
            roots: Vec::new(),
            root: None,
            recent: Vec::new(),
            width: DEFAULT_FILES_WIDTH,
            max: false,
        }
    }
}

/// Reads `path`; a missing file gives a closed dock with nothing in it.
pub fn load_files_dock(path: &Path) -> Result<FilesDockState, SettingsError> {
    read_json(path)
}

/// As [`load_files_dock`], but a file that cannot be read never stops the app: the dock starts
/// from the defaults and the error comes back for the log.
pub fn load_files_dock_or_default(path: &Path) -> (FilesDockState, Option<SettingsError>) {
    match load_files_dock(path) {
        Ok(state) => (state, None),
        Err(e) => (FilesDockState::default(), Some(e)),
    }
}

pub fn save_files_dock(path: &Path, state: &FilesDockState) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_atomic(path, &serde_json::to_vec_pretty(state)?)
}

/// Panels a workflow's canvas hides, in `state/panels.json`, beside the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Panels {
    pub inspector_hidden: bool,
}

fn panels_path(workflow_dir: &Path) -> PathBuf {
    workflow_dir.join("state").join("panels.json")
}

/// Reads `state/panels.json`; missing gives every panel shown.
pub fn load_panels(workflow_dir: &Path) -> Result<Panels, SettingsError> {
    read_json(&panels_path(workflow_dir))
}

pub fn save_panels(workflow_dir: &Path, panels: &Panels) -> io::Result<()> {
    fs::create_dir_all(workflow_dir.join("state"))?;
    write_atomic(
        &panels_path(workflow_dir),
        &serde_json::to_vec_pretty(panels)?,
    )
}

fn read_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> Result<T, SettingsError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|source| SettingsError::Parse {
            path: path.into(),
            source,
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(source) => Err(SettingsError::Io {
            path: path.into(),
            source,
        }),
    }
}
