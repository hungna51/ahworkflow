//! Which plugins are installed, on or off, and their registrations. A switch
//! adds or drops only that plugin's block types and tools, so open workflows
//! and running jobs carry on. See `g5b-plan.md` D3, D8 and D9.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::context::{Context, Registration};
use crate::plugin::{self, PluginInfo};
use crate::store::write_atomic;

const DISABLED_KEY: &str = "plugin.disabled";

/// Block kinds of the plugins that are switched off, with the plugin that owns each.
#[derive(Default)]
pub struct DisabledKinds(HashMap<String, String>);

/// The plugin that owns `kind` if it is switched off, so the engine can say so.
pub fn disabled_owner(ctx: &Context, kind: &str) -> Option<String> {
    ctx.service::<DisabledKinds>(DISABLED_KEY)?
        .0
        .get(kind)
        .cloned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Enabled,
    Disabled,
    /// It did not load; the text says why.
    Error(String),
}

/// One line of the plugin list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub version: String,
    pub description: String,
    pub blocks: usize,
    pub tools: usize,
    pub tabs: usize,
    pub status: Status,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    #[serde(default)]
    disabled: BTreeSet<String>,
}

struct Entry {
    info: PluginInfo,
    /// Empty while the plugin is switched off.
    regs: Vec<Registration>,
    enabled: bool,
}

#[derive(Default)]
struct Inner {
    entries: Vec<Entry>,
    failed: Vec<(String, String)>,
    /// Keeps the [`DisabledKinds`] service registered.
    disabled_reg: Option<Registration>,
}

pub struct PluginManager {
    ctx: Context,
    plugins_dir: PathBuf,
    state_file: PathBuf,
    inner: Mutex<Inner>,
}

impl PluginManager {
    /// Loads the plugins in `<data_dir>/plugins`, leaving off those named in `<data_dir>/plugins.json`.
    pub fn new(ctx: Context, data_dir: &Path) -> Self {
        let m = Self {
            ctx,
            plugins_dir: data_dir.join("plugins"),
            state_file: data_dir.join("plugins.json"),
            inner: Mutex::new(Inner::default()),
        };
        m.reload();
        m
    }

    /// Reads every plugin folder again. Plugins that fail are listed with their error.
    pub fn reload(&self) {
        let disabled = self.state().disabled;
        let mut inner = self.lock();
        inner.entries.clear();
        inner.failed.clear();
        for dir in self.plugin_dirs() {
            let id = folder(&dir);
            match plugin::load_info(&self.ctx, &dir) {
                Ok(mut l) => {
                    let enabled = !disabled.contains(&id);
                    if !enabled {
                        l.regs.clear();
                    }
                    inner.entries.push(Entry {
                        info: l.info,
                        regs: l.regs,
                        enabled,
                    });
                }
                Err(e) => inner.failed.push((id, e.to_string())),
            }
        }
        self.publish_disabled(&mut inner);
    }

    /// Every plugin folder, by name.
    pub fn list(&self) -> Vec<Row> {
        let inner = self.lock();
        let mut rows: Vec<Row> = inner
            .entries
            .iter()
            .map(|e| Row {
                id: e.info.id.clone(),
                title: e.info.title.clone(),
                version: e.info.version.clone(),
                description: e.info.description.clone(),
                blocks: e.info.blocks.len(),
                tools: e.info.tools.len(),
                tabs: e.info.tabs.len(),
                status: if e.enabled {
                    Status::Enabled
                } else {
                    Status::Disabled
                },
            })
            .collect();
        rows.extend(inner.failed.iter().map(|(id, why)| Row {
            id: id.clone(),
            title: id.clone(),
            version: String::new(),
            description: String::new(),
            blocks: 0,
            tools: 0,
            tabs: 0,
            status: Status::Error(why.clone()),
        }));
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        rows
    }

    /// Switches one plugin on or off and remembers it in `plugins.json`. Nothing else changes.
    pub fn set_enabled(&self, id: &str, on: bool) -> io::Result<()> {
        let mut inner = self.lock();
        let at = inner
            .entries
            .iter()
            .position(|e| e.info.id == id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("no plugin `{id}`")))?;
        if inner.entries[at].enabled == on {
            return Ok(());
        }
        // Load first: if it no longer loads, nothing is written or changed.
        let regs = if on {
            plugin::load_info(&self.ctx, &self.plugins_dir.join(id))
                .map_err(|e| io::Error::other(e.to_string()))?
                .regs
        } else {
            Vec::new()
        };
        let mut state = self.state();
        if on {
            state.disabled.remove(id);
        } else {
            state.disabled.insert(id.to_owned());
        }
        write_atomic(&self.state_file, &serde_json::to_vec_pretty(&state)?)?;
        let entry = &mut inner.entries[at];
        entry.enabled = on;
        entry.regs = regs;
        self.publish_disabled(&mut inner);
        Ok(())
    }

    fn publish_disabled(&self, inner: &mut Inner) {
        let mut kinds = HashMap::new();
        for e in inner.entries.iter().filter(|e| !e.enabled) {
            for b in &e.info.blocks {
                kinds.insert(b.clone(), e.info.id.clone());
            }
        }
        inner.disabled_reg = Some(self.ctx.provide(DISABLED_KEY, DisabledKinds(kinds)));
    }

    /// A missing or broken `plugins.json` means every plugin is on.
    fn state(&self) -> State {
        fs::read(&self.state_file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn plugin_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&self.plugins_dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.join("plugin.toml").is_file())
            .collect();
        dirs.sort();
        dirs
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn folder(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
