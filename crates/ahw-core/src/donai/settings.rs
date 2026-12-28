//! The settings of the order sessions, `<data>/donai/settings.json`. The settings page (part 2)
//! writes them; a session reads them again at every send.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::intake::QuickCommand;
use super::{Rules, locked};
use crate::claude::guard::{Folder, folder_refusal};
use crate::store::write_atomic;

/// Someone the AI listens to (spec 40).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// The Teams user id.
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "Tự nhận và gửi đơn": off, every send waits for the PO.
    pub auto: bool,
    /// What the status column gets with a check request and with a finished order.
    pub check_status: String,
    pub done_status: String,
    /// The person told of a finished order, and asked, when the order names nobody in charge.
    pub owner: String,
    /// The Teams names of the short names in the column of the person in charge:
    /// `short = name; short = name` (item 46b).
    pub owner_names: String,
    pub rules: Rules,
    /// When the switch was last turned on; only what came after is taken.
    pub on_since_ms: Option<u64>,
    /// `None` until it is filled with the account of the workflow.
    pub allowed: Option<Vec<Person>>,
    pub commands: Vec<QuickCommand>,
    /// Keep the chat of an order that waits for a check warm (item 65).
    pub keep_warm: bool,
    /// Another AI looks at turns that work for long (G32); off until its cost is known.
    pub watch: bool,
    /// After this many minutes of work.
    pub watch_min: u32,
    /// The folders an order session may use besides the order's own (item 25).
    pub folders: Vec<Folder>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto: false,
            check_status: "Đang check".into(),
            done_status: "Đã hoàn thành".into(),
            owner: String::new(),
            owner_names: String::new(),
            rules: Rules::default(),
            on_since_ms: None,
            allowed: None,
            commands: QuickCommand::defaults(),
            keep_warm: true,
            watch: false,
            watch_min: 60,
            folders: Vec::new(),
        }
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("donai").join("settings.json")
}

impl Settings {
    /// A missing or damaged file is the default, with the switch off.
    pub fn load(data_dir: &Path) -> Self {
        Self::read(data_dir).unwrap_or_default()
    }

    /// A missing file is the default; one that cannot be read is an error.
    pub fn read(data_dir: &Path) -> Result<Self, String> {
        let path = path(data_dir);
        match fs::read(&path) {
            Ok(b) => {
                serde_json::from_slice(&b).map_err(|e| format!("{} bị hỏng: {e}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// The Teams name the settings give for `short`, or `short` itself.
    pub fn teams_name<'a>(&'a self, short: &'a str) -> &'a str {
        (self.owner_names.split([';', '\n']))
            .filter_map(|pair| pair.split_once('='))
            .map(|(a, b)| (a.trim(), b.trim()))
            .find(|(a, b)| *a == short && !b.is_empty())
            .map_or(short, |(_, b)| b)
    }

    /// Whether the AI listens to the person of this Teams id.
    pub fn allows(&self, id: &str) -> bool {
        (self.allowed.iter().flatten()).any(|p| p.id == id)
    }

    /// Reads, changes and saves under a lock, so two writers lose nothing.
    /// A damaged file is not written over: the switch does that.
    pub fn update(data_dir: &Path, change: impl FnOnce(&mut Self)) -> Result<Self, String> {
        Self::write(data_dir, Self::read, change)
    }

    fn write(
        data_dir: &Path,
        from: fn(&Path) -> Result<Self, String>,
        change: impl FnOnce(&mut Self),
    ) -> Result<Self, String> {
        let _lock = locked(&data_dir.join("donai").join("settings.lock"))?;
        let mut s = from(data_dir)?;
        change(&mut s);
        s.save(data_dir)?;
        Ok(s)
    }

    pub fn turn_on(data_dir: &Path, now_ms: u64) -> Result<Self, String> {
        Self::write(
            data_dir,
            |d| Ok(Self::load(d)),
            |s| {
                s.auto = true;
                s.on_since_ms = Some(now_ms);
            },
        )
    }

    pub fn turn_off(data_dir: &Path) -> Result<Self, String> {
        Self::write(
            data_dir,
            |d| Ok(Self::load(d)),
            |s| {
                s.auto = false;
                s.on_since_ms = None;
            },
        )
    }

    pub fn allow(data_dir: &Path, person: Person) -> Result<Self, String> {
        Self::update(data_dir, |s| {
            let list = s.allowed.get_or_insert_with(Vec::new);
            if !person.id.trim().is_empty() && !list.iter().any(|p| p.id == person.id) {
                list.push(person);
            }
        })
    }

    /// Adds a folder, or changes the mode of one that is there; refuses one too wide.
    pub fn add_folder(data_dir: &Path, folder: Folder) -> Result<Self, String> {
        if let Some(why) = folder_refusal(&folder.path, data_dir) {
            return Err(format!("{}: {why}", folder.path.display()));
        }
        Self::update(data_dir, |s| {
            match s.folders.iter_mut().find(|f| f.path == folder.path) {
                Some(old) => *old = folder,
                None => s.folders.push(folder),
            }
        })
    }

    pub fn set_folder(data_dir: &Path, path: &Path, write: bool) -> Result<Self, String> {
        Self::update(data_dir, |s| {
            for f in s.folders.iter_mut().filter(|f| f.path == path) {
                f.write = write;
            }
        })
    }

    pub fn drop_folder(data_dir: &Path, path: &Path) -> Result<Self, String> {
        Self::update(data_dir, |s| s.folders.retain(|f| f.path != path))
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = path(data_dir);
        let failed = |e: std::io::Error| format!("{}: {e}", path.display());
        fs::create_dir_all(data_dir.join("donai")).map_err(failed)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    }
}
