//! The order sessions of the AI (G19 batch 3): the one gate every send of the AI goes
//! through, the outbox that sends, intake of tag messages and the board of sessions.

pub mod board;
pub mod coordinator;
pub mod inbox;
pub mod intake;
pub mod lists;
pub mod order;
pub mod outbox;
pub mod settings;
pub mod status;
pub mod teams;
pub mod tools;
pub mod watchdog;

use std::fs::{self, File};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The strictest difficulty, used for anything that cannot be read.
const STRICTEST: u8 = 5;

/// What is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SendKind {
    /// A check request or a corrected drawing.
    Check,
    /// The order handed in as done.
    Submit,
    /// A question to the person in charge; it has the rights of a check.
    Question,
    /// The AI cannot do the order; it has the rights of a check.
    Unable,
}

/// What the gate says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Goes now.
    Send,
    /// Waits for the PO.
    Approve,
}

/// Who answers a question of the session (spec 46).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    Decide,
    Po,
    Owner,
}

/// The rights of one difficulty level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelRule {
    pub question: Ask,
    pub check_auto: bool,
    pub submit_auto: bool,
}

/// The rights of levels 1 to 5, editable in the settings; the default is the table of spec 45.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub levels: [LevelRule; 5],
}

impl Default for Rules {
    fn default() -> Self {
        let rule = |question, check_auto, submit_auto| LevelRule {
            question,
            check_auto,
            submit_auto,
        };
        let middle = rule(Ask::Po, true, false);
        let hard = rule(Ask::Po, false, false);
        Self {
            levels: [rule(Ask::Decide, true, true), middle, middle, hard, hard],
        }
    }
}

impl Rules {
    /// A number outside 1 to 5 has the rights of level 5.
    fn level(&self, level: u8) -> LevelRule {
        let level = if (1..=STRICTEST).contains(&level) {
            level
        } else {
            STRICTEST
        };
        self.levels[usize::from(level - 1)]
    }
}

/// The difficulty of an order from the text of its column: exactly 1 to 5, else 5.
pub fn difficulty(text: &str) -> u8 {
    match text.trim() {
        "1" => 1,
        "2" => 2,
        "3" => 3,
        "4" => 4,
        _ => STRICTEST,
    }
}

/// Whether a send goes now or waits. With the switch off everything waits.
pub fn gate(kind: SendKind, level: u8, auto_on: bool, rules: &Rules) -> Verdict {
    let rule = rules.level(level);
    let auto = match kind {
        SendKind::Check | SendKind::Question | SendKind::Unable => rule.check_auto,
        SendKind::Submit => rule.submit_auto,
    };
    if auto_on && auto {
        Verdict::Send
    } else {
        Verdict::Approve
    }
}

pub fn question_policy(level: u8, rules: &Rules) -> Ask {
    rules.level(level).question
}

/// The right to call [`outbox::Sender::send`]. Only this module can make one, and only the
/// outbox does:
///
/// ```compile_fail
/// let permit = ahw_core::donai::Permit(());
/// ```
#[derive(Debug)]
pub struct Permit(());

fn lock_file(path: &Path) -> Result<File, String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The lock of `path`, held until dropped, against every thread and process.
pub(crate) fn locked(path: &Path) -> Result<File, String> {
    let file = lock_file(path)?;
    file.lock()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(file)
}
