//! The settings of the order sessions, `<data>/donai/settings.json`. The settings page (part 2)
//! writes them; a session reads them again at every send.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Rules;
use crate::store::write_atomic;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "Tự nhận và gửi đơn": off, every send waits for the PO.
    pub auto: bool,
    /// What the status column gets with a check request and with a finished order.
    pub check_status: String,
    pub done_status: String,
    /// The person in charge, asked and told of a finished order; empty: the order's checker.
    pub owner: String,
    pub rules: Rules,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto: false,
            check_status: "Đang check".into(),
            done_status: "Đã hoàn thành".into(),
            owner: String::new(),
            rules: Rules::default(),
        }
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("donai").join("settings.json")
}

impl Settings {
    /// A missing or damaged file is the default, with the switch off.
    pub fn load(data_dir: &Path) -> Self {
        fs::read(path(data_dir))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        let path = path(data_dir);
        let failed = |e: std::io::Error| format!("{}: {e}", path.display());
        fs::create_dir_all(data_dir.join("donai")).map_err(failed)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
    }
}
