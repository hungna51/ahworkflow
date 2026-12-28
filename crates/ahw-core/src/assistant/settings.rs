use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::claude::Mode;
use crate::store::write_atomic;

/// Tools that always ask first; their level cannot be lowered (plan.md H4). Tools of a
/// plugin that declares `irreversible` are checked where the tool table is built (D2).
pub const ALWAYS_ASK: &[&str] = &[
    "purge",
    "delete_workflow",
    "delete_workspace",
    "install_plugin",
    "remove_plugin",
    "set_key",
    "delete_key",
];

/// The narrowest the assistant panel may be made, in pixels.
pub const PANEL_MIN_WIDTH: u32 = 320;

/// The most the page lets the user choose.
pub const MAX_STEPS: u32 = 50;
pub const MAX_LEARN: u32 = 50;
pub const MAX_WARM_HOURS: u32 = 24;
pub const MAX_WARM_CHATS: u32 = 10;

/// How much a tool may do without asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Read,
    Direct,
    Undoable,
    Ask,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("cannot read or write {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} is not valid: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("công cụ `{0}` luôn hỏi trước, không hạ mức được")]
    AlwaysAsk(String),
}

/// `assistant/settings.json` in the data directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantSettings {
    /// A model id of the G4 list; `None` until the user picks one.
    pub model: Option<String>,
    /// `vi`, or `user` to answer in the language the user writes.
    pub language: String,
    pub bubble: bool,
    /// Whether the assistant panel on the right is shown, and how wide.
    pub panel_open: bool,
    pub panel_width: u32,
    pub max_steps: u32,
    pub skills: Vec<String>,
    /// Levels the user changed, by tool name.
    pub levels: BTreeMap<String, Level>,
    /// Claude Code's permission mode, effort and the folders added by hand (G19).
    pub claude_mode: Mode,
    /// With `claude::ULTRA` at its end when Ultracode is on.
    pub claude_effort: Option<String>,
    pub claude_dirs: Vec<String>,
    /// How long after its last turn a chat may be kept warm, and how many at once.
    pub warm_hours: u32,
    pub warm_max: u32,
    /// Whether a corrected order is read for lessons once it is handed in, and how often a day (G31).
    pub learn: bool,
    pub learn_max: u32,
    /// The most turns of a goal, before the user changes them on its card (G31).
    pub goal_turns: u32,
}

impl Default for AssistantSettings {
    fn default() -> Self {
        Self {
            model: None,
            language: "vi".into(),
            bubble: true,
            panel_open: true,
            panel_width: 420,
            max_steps: 15,
            skills: Vec::new(),
            levels: BTreeMap::new(),
            claude_mode: Mode::Auto,
            claude_effort: None,
            claude_dirs: Vec::new(),
            warm_hours: 8,
            warm_max: 5,
            learn: false,
            learn_max: 10,
            goal_turns: 10,
        }
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("assistant").join("settings.json")
}

impl AssistantSettings {
    /// The effort of the Claude Code sessions; "medium" for someone who has not chosen one.
    pub fn effort(&self) -> String {
        self.claude_effort
            .clone()
            .unwrap_or_else(|| "medium".into())
    }

    /// The defaults when the file does not exist.
    pub fn load(data_dir: &Path) -> Result<Self, SettingsError> {
        let path = path(data_dir);
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|source| SettingsError::Parse { path, source }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(SettingsError::Io { path, source }),
        }
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), SettingsError> {
        let path = path(data_dir);
        let bytes = serde_json::to_vec_pretty(self).expect("settings serialize");
        std::fs::create_dir_all(path.parent().expect("has a parent"))
            .and_then(|()| write_atomic(&path, &bytes))
            .map_err(|source| SettingsError::Io { path, source })
    }

    /// Saves one tool's level. An always-ask tool stays at `Ask`; otherwise the file is
    /// not touched.
    pub fn set_level(data_dir: &Path, tool: &str, level: Level) -> Result<(), SettingsError> {
        if level != Level::Ask && ALWAYS_ASK.contains(&tool) {
            return Err(SettingsError::AlwaysAsk(tool.to_owned()));
        }
        let mut s = Self::load(data_dir)?;
        s.levels.insert(tool.to_owned(), level);
        s.save(data_dir)
    }
}
