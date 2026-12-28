//! One order as the AI's session knows it, and where its files and its chat live.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::assistant::session::Sessions;
use crate::store::write_atomic;

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct OrderRef {
    /// The id of the Teams plugin.
    pub plugin: String,
    pub source: String,
    /// The id of the item on Lists, not the order code.
    pub id: String,
}

/// `text` as one folder name. A name that had to change carries a hash, so two never meet.
pub(crate) fn safe_part(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = kept.trim();
    let device = matches!(
        name.to_ascii_lowercase().as_str(),
        "" | "con" | "prn" | "aux" | "nul"
    ) || (name.len() == 4
        && (name.to_ascii_lowercase().starts_with("com")
            || name.to_ascii_lowercase().starts_with("lpt")));
    if name == text && !device {
        return name.to_owned();
    }
    let hash = Sha256::digest(text.as_bytes());
    let hex: String = hash.iter().take(4).map(|b| format!("{b:02x}")).collect();
    format!("{name}-{hex}")
}

#[derive(Serialize, Deserialize)]
struct Chat {
    chat: String,
}

impl OrderRef {
    /// What names the order in the outbox and on the board.
    pub fn key(&self) -> String {
        serde_json::json!([self.plugin, self.source, self.id]).to_string()
    }

    pub fn from_key(key: &str) -> Option<Self> {
        let (plugin, source, id) = serde_json::from_str(key).ok()?;
        Some(Self { plugin, source, id })
    }

    fn below(&self, root: PathBuf) -> PathBuf {
        [&self.plugin, &self.source, &self.id]
            .into_iter()
            .fold(root, |dir, part| dir.join(safe_part(part)))
    }

    /// The only folder the session works in, with the order's files.
    pub fn folder(&self, data_dir: &Path) -> PathBuf {
        self.below(data_dir.join("don"))
    }

    /// Where the chat of the order lives: a root of its own, so no list of the assistant's
    /// chats has it and nothing but the order runner can carry it on.
    pub fn chat_root(&self, data_dir: &Path) -> PathBuf {
        self.below(data_dir.join("donai").join("chats"))
    }
}

/// The chat of the order, if it has one.
pub fn chat_of(data_dir: &Path, order: &OrderRef) -> Option<String> {
    let root = order.chat_root(data_dir);
    let bytes = fs::read(root.join("chat.json")).ok()?;
    let chat: Chat = serde_json::from_slice(&bytes).ok()?;
    Sessions::new(&root).open(&chat.chat).ok()?;
    Some(chat.chat)
}

/// The order has no chat any more; the file that named it is kept beside.
pub(crate) fn leave_chat(data_dir: &Path, order: &OrderRef) -> Result<(), String> {
    let root = order.chat_root(data_dir);
    let Some(chat) = chat_of(data_dir, order) else {
        return Ok(());
    };
    let old = root.join(format!("chat-{}.json", safe_part(&chat)));
    fs::rename(root.join("chat.json"), old).map_err(|e| e.to_string())
}

/// The chat of the order, made on first use: one order, one chat.
pub fn ensure_chat(data_dir: &Path, order: &OrderRef) -> Result<String, String> {
    if let Some(id) = chat_of(data_dir, order) {
        return Ok(id);
    }
    let root = order.chat_root(data_dir);
    let log = Sessions::new(&root).create().map_err(|e| e.to_string())?;
    let id = log.id().to_owned();
    fs::create_dir_all(log.dir()).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(&Chat { chat: id.clone() }).map_err(|e| e.to_string())?;
    write_atomic(&root.join("chat.json"), &bytes).map_err(|e| e.to_string())?;
    Ok(id)
}
