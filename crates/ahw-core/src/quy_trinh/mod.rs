//! The processes of the Workflow tab (G20). The AI runs a skill; a diagram beside the skill shows
//! it to people; conditions of this machine open its sessions. Description diagrams are documents
//! that nothing runs.

pub mod dieu_kien;
pub mod mo_ta;
pub mod skill;
pub mod so_do;
pub mod tro_ly;

use sha2::{Digest, Sha256};

/// The fingerprint of a text, the same for CRLF and LF line ends.
pub fn hash(text: &str) -> String {
    let digest = Sha256::digest(text.replace("\r\n", "\n").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// "20261224-170501", local: the name of a kept text.
pub fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// Whether `name` can name one file or folder and nothing outside of its parent.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && (name.chars()).all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}
