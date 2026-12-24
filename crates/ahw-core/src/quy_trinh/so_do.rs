//! The diagram of a skill, `so-do.json` beside its `SKILL.md`. The skill is the original: the
//! diagram only shows it, and says so when the skill changed after it was drawn.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::hash;
use crate::store::write_atomic;

pub const FILE: &str = "so-do.json";
const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Store {
    /// Kho tri thức.
    Knowledge,
    /// Kho dữ liệu.
    Data,
}

/// A part of a store that a step can read or write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub store: Store,
    /// Where it is, in words.
    pub at: &'static str,
}

const fn item(name: &'static str, store: Store, at: &'static str) -> Item {
    Item { name, store, at }
}

/// Orders in work are the order's folder: they enter the store only after the daily check.
pub const IN_WORK: &str = "Đơn đang làm";

pub const ITEMS: &[Item] = &[
    item("Từ ngữ", Store::Knowledge, "Tab Từ ngữ"),
    item("Công ty khách", Store::Knowledge, "Tab Khách, đơn"),
    item("Trường hợp đã gặp", Store::Knowledge, "Tab Khách, đơn"),
    item("Vật liệu", Store::Knowledge, "Tab Vật liệu, gia công"),
    item("Khuôn và số bẻ", Store::Knowledge, "Tab Vật liệu, gia công"),
    item("Lỗ gần đường bẻ", Store::Knowledge, "Tab Khách, đơn"),
    item("Giá", Store::Knowledge, "Tab Giá"),
    item("Luật", Store::Knowledge, "Tab Tổng quan 4 cấp"),
    item("Chờ xác nhận", Store::Knowledge, "Tab Từ ngữ"),
    item(IN_WORK, Store::Data, "Thư mục đơn, chưa vào kho"),
    item("Đơn hoàn thành", Store::Data, "DuckDB và thư mục KhoDon"),
    item("Đơn còn vấn đề", Store::Data, "Hôm sau kiểm lại"),
];

pub fn item_of(name: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.name == name)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The AI does it in the main session.
    #[default]
    Main,
    /// The session stops until the user answers.
    Wait,
    /// Done apart; its result comes back to the main session.
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dir {
    Read,
    Write,
}

/// One step reads or writes one item of a store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub item: String,
    pub dir: Dir,
    /// What is read or written.
    #[serde(default)]
    pub what: String,
    /// What the step does when the store has nothing.
    #[serde(default)]
    pub missing: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub work: String,
    /// The words on the arrow into this step; empty when it always runs.
    pub when: String,
    pub skills: Vec<String>,
    /// The piece of `SKILL.md` it was drawn from, word for word; empty when that is not clear.
    pub source: String,
    pub links: Vec<Link>,
    /// The description diagram opened from this step.
    pub doc: Option<String>,
    /// The step it goes back to when something is still wrong, and the words on that arrow.
    pub back: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diagram {
    pub version: u32,
    /// `SKILL.md` when this was drawn.
    pub skill_hash: String,
    pub steps: Vec<Step>,
}

/// How a piece of a skill stands in its text now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Once,
    /// The step does not say where it comes from, or its piece is gone.
    No,
    /// More than one place: it cannot be changed safely.
    Many,
}

/// Where `piece` is in `text`, line ends apart.
pub fn find(text: &str, piece: &str) -> Found {
    let (text, piece) = (text.replace("\r\n", "\n"), piece.replace("\r\n", "\n"));
    if piece.trim().is_empty() {
        return Found::No;
    }
    match text.matches(&piece).count() {
        0 => Found::No,
        1 => Found::Once,
        _ => Found::Many,
    }
}

impl Diagram {
    pub fn new(skill_text: &str, steps: Vec<Step>) -> Result<Self, String> {
        let made = Self {
            version: VERSION,
            skill_hash: hash(skill_text),
            steps,
        };
        made.check()?;
        Ok(made)
    }

    /// What makes a diagram impossible to draw or to turn into a skill.
    pub fn check(&self) -> Result<(), String> {
        if self.version > VERSION {
            return Err("Sơ đồ do bản AHW mới hơn ghi. Cập nhật AHW rồi mở lại.".into());
        }
        let mut ids = BTreeSet::new();
        for s in &self.steps {
            if s.id.is_empty() || !ids.insert(s.id.as_str()) {
                return Err(format!("Khối \"{}\" thiếu mã hoặc trùng mã.", s.title));
            }
            if s.title.trim().is_empty() {
                return Err("Có khối chưa có tên.".into());
            }
            for l in &s.links {
                if item_of(&l.item).is_none() {
                    return Err(format!(
                        "Khối \"{}\" nối tới \"{}\", kho không có mục đó.",
                        s.title, l.item
                    ));
                }
            }
        }
        for s in &self.steps {
            if let Some(back) = &s.back
                && !ids.contains(back.as_str())
            {
                return Err(format!("Khối \"{}\" quay về một khối không có.", s.title));
            }
        }
        Ok(())
    }

    /// The skill changed after this was drawn.
    pub fn stale(&self, skill_text: &str) -> bool {
        self.skill_hash != hash(skill_text)
    }

    /// `None`: the skill has no diagram yet.
    pub fn load(folder: &Path) -> Result<Option<Self>, String> {
        let path = folder.join(FILE);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let read: Self = serde_json::from_slice(&bytes)
            .map_err(|e| format!("{} bị hỏng: {e}", path.display()))?;
        read.check()?;
        Ok(Some(read))
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        self.check()?;
        let path = folder.join(FILE);
        let mut bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The step a session is at, by the skills and subagents it called, newest last.
    pub fn step_at(&self, called: &[String]) -> Option<&Step> {
        called.iter().rev().find_map(|c| {
            let name = c.rsplit(':').next().unwrap_or(c);
            self.steps
                .iter()
                .find(|s| s.skills.iter().any(|k| k == name))
        })
    }
}
