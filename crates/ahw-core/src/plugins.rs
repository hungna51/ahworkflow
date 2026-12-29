//! Which plugins are installed, on or off, and their registrations. A switch
//! adds or drops only that plugin's block types and tools, so open workflows
//! and running jobs carry on. See `g5b-plan.md` D3, D8 and D9.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::cong_ty::For;
use crate::context::{Context, Registration};
use crate::plugin::{self, PluginError, PluginInfo};
use crate::plugin_limits::PluginLimits;
use crate::plugin_settings::{self, SettingsChanges};
use crate::registry::{self, DuplicateKind};
use crate::retention::Remover;
use crate::store::{EngineLock, StoreError, write_atomic};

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
    /// Secret keys whose deletion failed during a previous replace; retried on next replace or remove.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pending_secret_deletes: BTreeMap<String, Vec<String>>,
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
    data_dir: PathBuf,
    plugins_dir: PathBuf,
    state_file: PathBuf,
    inner: Mutex<Inner>,
}

impl PluginManager {
    /// Loads the plugins in `<data_dir>/plugins`, leaving off those named in `<data_dir>/plugins.json`.
    pub fn new(ctx: Context, data_dir: &Path) -> Self {
        let m = Self {
            ctx,
            data_dir: data_dir.to_owned(),
            plugins_dir: data_dir.join("plugins"),
            state_file: data_dir.join("plugins.json"),
            inner: Mutex::new(Inner::default()),
        };
        m.reload();
        m
    }

    /// Reads every plugin folder again. Plugins that fail are listed with their error.
    pub fn reload(&self) {
        self.recover_pending_backups();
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

    /// Copies the plugin folder `src` into `plugins/<name>` and registers it. It is tried in a
    /// scratch folder first, so a plugin that clashes with another or does not parse leaves nothing behind.
    /// Returns the plugin's id.
    pub fn install_dir(&self, src: &Path) -> Result<String, InstallError> {
        self.install_from(src, &folder(src))
    }

    /// Unpacks a `.zip` (the plugin at its root or in one folder) and installs it as [`Self::install_dir`] does.
    /// Refuses a zip with a path that leaves the folder, over [`MAX_ZIP_ENTRIES`] entries or [`MAX_ZIP_BYTES`] unpacked.
    pub fn install_zip(&self, file: &Path) -> Result<String, InstallError> {
        self.with_unpacked(file, |root, name| self.install_from(root, name))
    }

    /// What installing the folder `src` would add, without installing it: the same checks as
    /// [`Self::install_dir`] (name, clash, parse). The id is the folder it would get.
    pub fn preview_dir(&self, src: &Path) -> Result<PluginInfo, InstallError> {
        self.preview_from(src, &folder(src))
    }

    /// [`Self::preview_dir`] for a `.zip`; it is unpacked to a scratch folder that is deleted again.
    pub fn preview_zip(&self, file: &Path) -> Result<PluginInfo, InstallError> {
        self.with_unpacked(file, |root, name| self.preview_from(root, name))
    }

    /// Previews replacing (or installing if absent) the plugin folder `src`, without changing disk.
    pub fn preview_replace_dir(&self, src: &Path) -> Result<ReplacePreview, InstallError> {
        self.preview_replace_from(src, &folder(src))
    }

    /// [`Self::preview_replace_dir`] for a `.zip`.
    pub fn preview_replace_zip(&self, file: &Path) -> Result<ReplacePreview, InstallError> {
        self.with_unpacked(file, |root, name| self.preview_replace_from(root, name))
    }

    /// Replaces the installed plugin (or installs if absent) from folder `src`, keeping
    /// `settings.json`, secrets and enabled/disabled state, and sending the old folder to `remover`.
    pub fn replace_dir(
        &self,
        src: &Path,
        remover: &dyn Remover,
        keys: &dyn Keys,
    ) -> Result<ReplaceReport, InstallError> {
        self.replace_from(src, &folder(src), remover, keys)
    }

    /// [`Self::replace_dir`] for a `.zip`.
    pub fn replace_zip(
        &self,
        file: &Path,
        remover: &dyn Remover,
        keys: &dyn Keys,
    ) -> Result<ReplaceReport, InstallError> {
        self.with_unpacked(file, |root, name| {
            self.replace_from(root, name, remover, keys)
        })
    }

    /// Unpacks `file` to a scratch folder, runs `then` on the plugin in it and the name it would
    /// get, and deletes the scratch folder.
    fn with_unpacked<T>(
        &self,
        file: &Path,
        then: impl FnOnce(&Path, &str) -> Result<T, InstallError>,
    ) -> Result<T, InstallError> {
        let stem = file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let name = dest_name(&stem)?;
        let work = self.scratch(&format!("{name}.zip"));
        let result = unpack(file, &work).and_then(|root| then(&root, &name));
        let _ = fs::remove_dir_all(&work);
        self.remove_empty_tmp_root();
        result
    }

    fn preview_from(&self, src: &Path, folder_name: &str) -> Result<PluginInfo, InstallError> {
        let name = dest_name(folder_name)?;
        if self.plugins_dir.join(&name).exists() {
            return Err(InstallError::Exists(name));
        }
        if !src.join("plugin.toml").is_file() {
            return Err(InstallError::NoManifest(src.display().to_string()));
        }
        let mut info = self.try_load_checked(src, None, None)?;
        info.id = name;
        Ok(info)
    }

    fn preview_replace_from(
        &self,
        src: &Path,
        folder_name: &str,
    ) -> Result<ReplacePreview, InstallError> {
        let name = dest_name(folder_name)?;
        let dest = self.plugins_dir.join(&name);
        if !dest.exists() {
            if !src.join("plugin.toml").is_file() {
                return Err(InstallError::NoManifest(src.display().to_string()));
            }
            let mut info = self.try_load_checked(src, None, None)?;
            info.id = name;
            return Ok(ReplacePreview {
                info,
                already_installed: false,
                old_version: None,
                removed_blocks: Vec::new(),
                removed_tools: Vec::new(),
                removed_usage: Usage::default(),
                settings: SettingsChanges::default(),
            });
        }
        let running = self.running_workflows(&name);
        if !running.is_empty() {
            return Err(InstallError::Busy {
                id: name,
                workflows: running,
            });
        }
        if !src.join("plugin.toml").is_file() {
            return Err(InstallError::NoManifest(src.display().to_string()));
        }
        let old_info = self.info(&name);
        let mut info = self.try_load_checked(src, Some(&name), old_info.as_ref())?;
        info.id = name.clone();
        let (removed_blocks, removed_tools) = diff_declared(old_info.as_ref(), &info);
        let removed_usage = self.usage_of_kinds(&removed_blocks);
        let settings = {
            let mut s = plugin_settings::preview_reconcile(
                &dest,
                old_info.as_ref().map(|i| i.settings.as_slice()),
                &info.settings,
            );
            if let Some(pending) = self.state().pending_secret_deletes.get(&name) {
                for k in pending {
                    let reused = info
                        .settings
                        .iter()
                        .any(|n| n.key == *k && n.kind == crate::plugin::SettingKind::Secret);
                    if !reused && !s.removed_secrets.contains(k) {
                        s.removed_secrets.push(k.clone());
                    }
                }
                s.removed_secrets.sort();
            }
            s
        };
        Ok(ReplacePreview {
            info,
            already_installed: true,
            old_version: old_info.map(|i| i.version),
            removed_blocks,
            removed_tools,
            removed_usage,
            settings,
        })
    }

    /// What plugin `id` declares, on or off.
    pub fn info(&self, id: &str) -> Option<PluginInfo> {
        let inner = self.lock();
        let e = inner.entries.iter().find(|e| e.info.id == id)?;
        Some(e.info.clone())
    }

    /// What every plugin that loaded declares, by id.
    pub fn infos(&self) -> Vec<PluginInfo> {
        self.lock().entries.iter().map(|e| e.info.clone()).collect()
    }

    /// Every `[[lesson]]` of the plugins that are on, with the id of its plugin.
    pub fn lessons(&self) -> Vec<(String, plugin::LessonDecl)> {
        let inner = self.lock();
        (inner.entries.iter().filter(|e| e.enabled))
            .flat_map(|e| (e.info.lessons.iter()).map(|l| (e.info.id.clone(), l.clone())))
            .collect()
    }

    /// Every `[[file_menu]]` item from enabled plugins, with relative commands resolved against
    /// each plugin folder.
    pub fn file_menus(&self) -> Vec<plugin::PluginFileMenu> {
        let inner = self.lock();
        let mut out = Vec::new();
        for e in inner.entries.iter().filter(|e| e.enabled) {
            let dir = self.plugins_dir.join(&e.info.id);
            for fm in &e.info.file_menus {
                let mut command = fm.command.clone();
                for (i, part) in command.iter_mut().enumerate() {
                    let local = dir.join(&*part);
                    if Path::new(part).is_relative()
                        && (i == 0 && local.exists() || local.is_file())
                    {
                        *part = local.to_string_lossy().into_owned();
                    }
                }
                out.push(plugin::PluginFileMenu {
                    plugin_id: e.info.id.clone(),
                    name: fm.name.clone(),
                    title: fm.title.clone(),
                    icon: fm.icon.clone(),
                    on: fm.on,
                    command,
                    plugin_dir: dir.clone(),
                });
            }
        }
        out
    }

    /// The settings of plugin `id` as its processes get them (`AHW_SETTING_*`), read now, with
    /// the secret values to hide. A plugin that declares none, or is not there, gets nothing.
    /// A store plugin gets the connection of the company on the store tabs (G30).
    pub fn process_env(&self, id: &str) -> Result<crate::plugin_settings::ProcessEnv, String> {
        self.env_of(id, For::Shown)
    }

    /// [`Self::process_env`] of a store plugin for the company `ma`; `None`: with no connection.
    pub fn process_env_for(
        &self,
        id: &str,
        ma: Option<&str>,
    ) -> Result<crate::plugin_settings::ProcessEnv, String> {
        self.env_of(id, For::One(ma))
    }

    fn env_of(&self, id: &str, who: For<'_>) -> Result<crate::plugin_settings::ProcessEnv, String> {
        let decls = self.info(id).map(|i| i.settings).unwrap_or_default();
        let store = crate::secrets::store(&self.ctx);
        crate::cong_ty::env_for(&self.plugin_dir(id), &decls, store.as_deref(), who).map(|e| e.0)
    }

    /// The folder of plugin `id`, where its `settings.json` lives.
    pub fn plugin_dir(&self, id: &str) -> PathBuf {
        self.plugins_dir.join(id)
    }

    fn scratch(&self, name: &str) -> PathBuf {
        self.tmp_root().join(name)
    }

    fn tmp_root(&self) -> PathBuf {
        self.data_dir.join("plugins.tmp")
    }

    fn remove_empty_tmp_root(&self) {
        let root = self.tmp_root();
        if fs::read_dir(&root).is_ok_and(|mut d| d.next().is_none()) {
            let _ = fs::remove_dir(root);
        }
    }

    /// Acquires an exclusive per-plugin lock so concurrent replaces on `<name>` (or recovery
    /// during an active replace) serialize safely without touching other plugins' backups.
    fn acquire_replace_lock(&self, name: &str) -> Result<Option<ReplaceGuard>, InstallError> {
        let key = (
            fs::canonicalize(&self.data_dir).unwrap_or_else(|_| self.data_dir.clone()),
            name.to_owned(),
        );
        {
            let mut active = active_replaces()
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !active.insert(key.clone()) {
                return Err(InstallError::Io(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!("plugin `{name}` is already being replaced"),
                )));
            }
        }
        let lock_dir = self.state_file.parent().unwrap_or(&self.data_dir);
        if let Err(e) = fs::create_dir_all(lock_dir) {
            active_replaces()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&key);
            return Err(InstallError::Io(e));
        }
        let lock_path = lock_dir.join(format!("plugin-replace-{name}.lock"));
        let file = match File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
        {
            Ok(f) => f,
            Err(e) => {
                active_replaces()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
                return Err(InstallError::Io(e));
            }
        };
        match file.try_lock() {
            Ok(()) => Ok(Some(ReplaceGuard { key, _file: file })),
            Err(TryLockError::WouldBlock) => {
                drop(file);
                active_replaces()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
                Err(InstallError::Io(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!("plugin `{name}` is already being replaced"),
                )))
            }
            Err(TryLockError::Error(e)) => {
                drop(file);
                active_replaces()
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&key);
                Err(InstallError::Io(e))
            }
        }
    }

    /// Recovers any interrupted backup left between the two renames (`dest -> backup`, `tmp -> dest`).
    /// Never deletes backups when `plugins/<id>` already exists or is locked by an active replace.
    fn recover_pending_backups(&self) {
        let root = self.tmp_root();
        let Ok(entries) = fs::read_dir(&root) else {
            return;
        };
        let mut ids = BTreeSet::new();
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().into_owned();
            if let Some(id) = backup_id_from_dir(&fname) {
                ids.insert(id.to_owned());
            } else if fname == "old"
                && entry.path().is_dir()
                && let Ok(legacy) = fs::read_dir(entry.path())
            {
                for sub in legacy.flatten() {
                    ids.insert(sub.file_name().to_string_lossy().into_owned());
                }
            }
        }
        for id in ids {
            if let Ok(Some(_guard)) = self.acquire_replace_lock(&id) {
                self.recover_backup_for(&id);
            }
        }
        self.remove_empty_tmp_root();
    }

    fn backup_candidates_for(&self, id: &str) -> Vec<PathBuf> {
        let root = self.tmp_root();
        let Ok(entries) = fs::read_dir(&root) else {
            return Vec::new();
        };
        let mut backup_parents: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let name = folder(p);
                backup_id_from_dir(&name) == Some(id) && p.join(id).is_dir()
            })
            .collect();
        backup_parents.sort_by_key(|p| backup_slot_key(folder(p)));
        let legacy_parent = root.join("old");
        if legacy_parent.join(id).is_dir() {
            backup_parents.push(legacy_parent);
        }
        backup_parents
    }

    fn find_unrecovered_backup(&self, id: &str) -> Option<PathBuf> {
        self.backup_candidates_for(id)
            .into_iter()
            .map(|p| p.join(id))
            .find(|c| c.join("plugin.toml").is_file())
    }

    fn recover_backup_for(&self, id: &str) {
        let dest = self.plugins_dir.join(id);
        let root = self.tmp_root();
        let legacy_parent = root.join("old");
        let backup_parents = self.backup_candidates_for(id);
        if !dest.exists() {
            for parent in &backup_parents {
                let candidate = parent.join(id);
                if candidate.join("plugin.toml").is_file() {
                    let _ = fs::create_dir_all(&self.plugins_dir);
                    if fs::rename(&candidate, &dest).is_ok() {
                        if *parent == legacy_parent {
                            if fs::read_dir(parent).is_ok_and(|mut d| d.next().is_none()) {
                                let _ = fs::remove_dir(parent);
                            }
                        } else {
                            let _ = fs::remove_dir_all(parent);
                        }
                    }
                    // Newest slot first: if it cannot be restored, never fall back to an older one.
                    break;
                }
            }
            if dest.exists() {
                let _ = fs::remove_dir_all(self.scratch(&format!("{id}.staging")));
            }
        }
    }

    /// Plain install: first restores a backup a crashed replace left, or refuses to install as
    /// new over one that cannot be restored (it would drop the old `settings.json`).
    fn install_from(&self, src: &Path, folder_name: &str) -> Result<String, InstallError> {
        let name = dest_name(folder_name)?;
        if self.plugins_dir.join(&name).exists() {
            return Err(InstallError::Exists(name));
        }
        let guard = self.acquire_replace_lock(&name)?;
        self.recover_backup_for(&name);
        let result = match self.find_unrecovered_backup(&name) {
            Some(leftover) if !self.plugins_dir.join(&name).exists() => {
                Err(unrecovered(&leftover, &name))
            }
            _ => self.install_new(src, folder_name),
        };
        drop(guard);
        self.remove_empty_tmp_root();
        result
    }

    fn install_new(&self, src: &Path, folder_name: &str) -> Result<String, InstallError> {
        let name = dest_name(folder_name)?;
        let dest = self.plugins_dir.join(&name);
        if dest.exists() {
            return Err(InstallError::Exists(name));
        }
        if !src.join("plugin.toml").is_file() {
            return Err(InstallError::NoManifest(src.display().to_string()));
        }
        let tmp = self.scratch(&name);
        let _ = fs::remove_dir_all(&tmp);
        copy_dir(src, &tmp)?;
        let tried = self.try_load_checked(&tmp, None, None).and_then(|_| {
            fs::create_dir_all(&self.plugins_dir)?;
            fs::rename(&tmp, &dest)?;
            Ok(())
        });
        if let Err(e) = tried {
            let _ = fs::remove_dir_all(&tmp);
            self.remove_empty_tmp_root();
            return Err(e);
        }
        // Loaded again from where it now lives: commands resolve to the final folder.
        match plugin::load_info(&self.ctx, &dest) {
            Ok(l) => {
                let mut inner = self.lock();
                inner.entries.push(Entry {
                    info: l.info,
                    regs: l.regs,
                    enabled: true,
                });
                inner.entries.sort_by(|a, b| a.info.id.cmp(&b.info.id));
                self.publish_disabled(&mut inner);
                Ok(name)
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&dest);
                Err(InstallError::Load(e))
            }
        }
    }

    /// Loads `dir` in a scratch context to check syntax and clashes against other plugins
    /// and built-ins. `skip_id` and `allow_old` let a replace keep its own existing names.
    fn try_load_checked(
        &self,
        dir: &Path,
        skip_id: Option<&str>,
        allow_old: Option<&PluginInfo>,
    ) -> Result<PluginInfo, InstallError> {
        let scratch_ctx = Context::new();
        let loaded = plugin::load_info(&scratch_ctx, dir).map_err(InstallError::Load)?;
        let mut clashes: Vec<(String, String)> = Vec::new();
        {
            let inner = self.lock();
            for e in &inner.entries {
                if Some(e.info.id.as_str()) == skip_id {
                    continue;
                }
                for name in loaded
                    .info
                    .blocks
                    .iter()
                    .filter(|n| e.info.blocks.contains(*n))
                    .chain(
                        loaded
                            .info
                            .tools
                            .iter()
                            .filter(|n| e.info.tools.contains(*n)),
                    )
                {
                    clashes.push((name.clone(), e.info.id.clone()));
                }
            }
        }
        if let Some((name, plugin)) = clashes.first().cloned() {
            let owners: BTreeSet<&str> = clashes.iter().map(|(_, p)| p.as_str()).collect();
            let rename_hint = (skip_id.is_none() && owners.len() == 1).then(|| plugin.clone());
            return Err(InstallError::Clash {
                name,
                plugin,
                rename_hint,
            });
        }
        for kind in &loaded.info.blocks {
            if registry::get(&self.ctx, kind).is_some()
                && !allow_old.is_some_and(|old| old.blocks.contains(kind))
            {
                return Err(InstallError::Load(PluginError::Duplicate(DuplicateKind(
                    kind.clone(),
                ))));
            }
        }
        for name in &loaded.info.tools {
            if crate::ai::tool::get(&self.ctx, name).is_some()
                && !allow_old.is_some_and(|old| old.tools.contains(name))
            {
                return Err(InstallError::Load(PluginError::Tool(format!(
                    "tool `{name}` is already registered"
                ))));
            }
        }
        Ok(loaded.info)
    }

    fn replace_from(
        &self,
        src: &Path,
        folder_name: &str,
        remover: &dyn Remover,
        keys: &dyn Keys,
    ) -> Result<ReplaceReport, InstallError> {
        let name = dest_name(folder_name)?;
        let guard = self.acquire_replace_lock(&name)?;
        let result = self.replace_from_locked(src, folder_name, &name, remover, keys);
        drop(guard);
        self.remove_empty_tmp_root();
        result
    }

    fn replace_from_locked(
        &self,
        src: &Path,
        folder_name: &str,
        name: &str,
        remover: &dyn Remover,
        keys: &dyn Keys,
    ) -> Result<ReplaceReport, InstallError> {
        self.recover_backup_for(name);

        let dest = self.plugins_dir.join(name);
        if !dest.exists() {
            if let Some(leftover) = self.find_unrecovered_backup(name) {
                return Err(unrecovered(&leftover, name));
            }
            self.install_new(src, folder_name)?;
            let info = self.info(name).ok_or_else(|| {
                InstallError::Io(io::Error::other(format!("installed `{name}` missing")))
            })?;
            let (warnings, failed_secrets) =
                self.retry_pending_secret_deletes(name, &info.settings, keys);
            return Ok(ReplaceReport {
                info,
                replaced: false,
                old_version: None,
                removed_blocks: Vec::new(),
                removed_tools: Vec::new(),
                removed_usage: Usage::default(),
                settings: SettingsChanges::default(),
                warnings,
                failed_secrets,
            });
        }
        let running = self.running_workflows(name);
        if !running.is_empty() {
            return Err(InstallError::Busy {
                id: name.to_owned(),
                workflows: running,
            });
        }
        if !src.join("plugin.toml").is_file() {
            return Err(InstallError::NoManifest(src.display().to_string()));
        }

        let old_info = self.info(name);
        let tmp = self.scratch(&format!("{name}.staging"));
        let _ = fs::remove_dir_all(&tmp);
        // Never overwrite an older preserved backup slot for the same id.
        let mut backup_parent = self.scratch(&format!("{name}.backup"));
        let mut slot = 1usize;
        while backup_parent.exists() {
            backup_parent = self.scratch(&format!("{name}.backup.{slot}"));
            slot += 1;
        }
        let backup = backup_parent.join(name);

        let prepare = || -> Result<PluginInfo, InstallError> {
            copy_dir(src, &tmp)?;
            let _ = fs::remove_file(tmp.join(plugin_settings::FILE));
            let old_settings = dest.join(plugin_settings::FILE);
            if old_settings.is_file() {
                fs::copy(&old_settings, tmp.join(plugin_settings::FILE))?;
            }
            self.try_load_checked(&tmp, Some(name), old_info.as_ref())
        };
        if let Err(e) = prepare() {
            let _ = fs::remove_dir_all(&tmp);
            return Err(e);
        }

        if let Err(e) = fs::create_dir_all(&backup_parent).and_then(|()| fs::rename(&dest, &backup))
        {
            if fs::read_dir(&backup_parent).is_ok_and(|mut d| d.next().is_none()) {
                let _ = fs::remove_dir(&backup_parent);
            }
            let _ = fs::remove_dir_all(&tmp);
            return Err(InstallError::Io(e));
        }
        if let Err(e) = fs::rename(&tmp, &dest) {
            return match fs::rename(&backup, &dest) {
                Ok(()) => {
                    let _ = fs::remove_dir_all(&backup_parent);
                    let _ = fs::remove_dir_all(&tmp);
                    Err(InstallError::Io(e))
                }
                Err(restore_err) => {
                    let _ = fs::remove_dir_all(&tmp);
                    Err(InstallError::Io(io::Error::new(
                        restore_err.kind(),
                        format!(
                            "{e}; failed to restore previous plugin from `{}` (backup preserved): {restore_err}",
                            backup.display()
                        ),
                    )))
                }
            };
        }

        let enabled = !self.state().disabled.contains(name);
        let old_entry = self.take_entry(name);
        let load_dest = || -> Result<plugin::Loaded, PluginError> {
            if enabled {
                plugin::load_info(&self.ctx, &dest)
            } else {
                let mut l = plugin::load_info(&Context::new(), &dest)?;
                l.regs.clear();
                Ok(l)
            }
        };
        let loaded = match load_dest() {
            Ok(l) => l,
            Err(e) => {
                return Err(self.rollback_after_swap(
                    name,
                    &dest,
                    &tmp,
                    &backup_parent,
                    &backup,
                    old_entry,
                    InstallError::Load(e),
                ));
            }
        };

        if let Err(e) = remover.remove(&backup) {
            drop(loaded);
            return Err(self.rollback_after_swap(
                name,
                &dest,
                &tmp,
                &backup_parent,
                &backup,
                old_entry,
                InstallError::Io(e),
            ));
        }
        let _ = fs::remove_dir_all(&tmp);
        let _ = fs::remove_dir_all(&backup_parent);

        // Point of no return: the old folder has gone to Trash and the new one is active, so it
        // must always stay registered even if setting/key cleanup reports warnings (A1).
        let (removed_blocks, removed_tools) = diff_declared(old_info.as_ref(), &loaded.info);
        let removed_usage = self.usage_of_kinds(&removed_blocks);
        let info = loaded.info.clone();
        {
            let mut inner = self.lock();
            inner.failed.retain(|(id, _)| id != name);
            inner.entries.push(Entry {
                info: loaded.info,
                regs: loaded.regs,
                enabled,
            });
            inner.entries.sort_by(|a, b| a.info.id.cmp(&b.info.id));
            self.publish_disabled(&mut inner);
        }

        let mut state = self.state();
        let pending = state
            .pending_secret_deletes
            .get(name)
            .cloned()
            .unwrap_or_default();
        let outcome = plugin_settings::reconcile(
            &dest,
            name,
            old_info.as_ref().map(|i| i.settings.as_slice()),
            &info.settings,
            keys,
            &pending,
        );
        let mut warnings = outcome.warnings;
        let failed_secrets = outcome.failed_secrets;
        let changed = if failed_secrets.is_empty() {
            state.pending_secret_deletes.remove(name).is_some()
        } else {
            let prev = state
                .pending_secret_deletes
                .insert(name.to_owned(), failed_secrets.clone());
            prev.as_deref() != state.pending_secret_deletes.get(name).map(Vec::as_slice)
        };
        if changed && let Err(e) = self.write_state(&state) {
            warnings.push(format!("could not update plugins.json cleanup state: {e}"));
        }
        Ok(ReplaceReport {
            info,
            replaced: true,
            old_version: old_info.map(|i| i.version),
            removed_blocks,
            removed_tools,
            removed_usage,
            settings: outcome.changes,
            warnings,
            failed_secrets,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn rollback_after_swap(
        &self,
        name: &str,
        dest: &Path,
        tmp: &Path,
        backup_parent: &Path,
        backup: &Path,
        old_entry: Option<(Entry, bool)>,
        orig_err: InstallError,
    ) -> InstallError {
        let _ = fs::remove_dir_all(tmp);
        if dest.exists()
            && let Err(move_err) = fs::rename(dest, tmp)
        {
            self.reload();
            return InstallError::Io(io::Error::new(
                move_err.kind(),
                format!(
                    "{orig_err}; could not move failed update aside while restoring from `{}` (backup preserved): {move_err}",
                    backup.display()
                ),
            ));
        }
        match fs::rename(backup, dest) {
            Ok(()) => {
                let _ = fs::remove_dir_all(backup_parent);
                let _ = fs::remove_dir_all(tmp);
                self.restore_old(name, old_entry);
                orig_err
            }
            Err(restore_err) => {
                // Keep `backup` intact at all costs; move `tmp` out if it held the failed new copy.
                let _ = fs::remove_dir_all(tmp);
                self.reload();
                InstallError::Io(io::Error::new(
                    restore_err.kind(),
                    format!(
                        "{orig_err}; failed to restore previous plugin from `{}` (backup preserved): {restore_err}",
                        backup.display()
                    ),
                ))
            }
        }
    }

    fn write_state(&self, state: &State) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(state).map_err(io::Error::from)?;
        write_atomic(&self.state_file, &bytes)
    }

    fn take_entry(&self, id: &str) -> Option<(Entry, bool)> {
        let mut inner = self.lock();
        if let Some(at) = inner.entries.iter().position(|e| e.info.id == id) {
            let mut e = inner.entries.remove(at);
            e.regs.clear();
            self.publish_disabled(&mut inner);
            return Some((e, false));
        }
        None
    }

    fn restore_old(&self, id: &str, old: Option<(Entry, bool)>) {
        let Some((old_entry, _)) = old else {
            self.reload();
            return;
        };
        let enabled = old_entry.enabled;
        let restored = if enabled {
            plugin::load_info(&self.ctx, &self.plugins_dir.join(id)).ok()
        } else {
            None
        };
        let mut inner = self.lock();
        match restored {
            Some(l) => inner.entries.push(Entry {
                info: l.info,
                regs: l.regs,
                enabled: true,
            }),
            None if !enabled => inner.entries.push(old_entry),
            None => {}
        }
        inner.entries.sort_by(|a, b| a.info.id.cmp(&b.info.id));
        self.publish_disabled(&mut inner);
    }

    /// Workflows that are currently running a block or listener of plugin `id`.
    pub fn running_workflows(&self, id: &str) -> Vec<String> {
        let mut out = BTreeSet::new();
        if let Some(limits) = self.ctx.service::<PluginLimits>("plugin.limits") {
            for wf in limits.listening(id) {
                if let Some(name) = wf.file_name().map(|s| s.to_string_lossy().into_owned()) {
                    out.insert(name);
                }
            }
        }
        for wf_name in self.usage(id).workflows {
            let wf_dir = self.data_dir.join("workflows").join(&wf_name);
            let locked = EngineLock::running_here(&wf_dir)
                || (wf_dir.join("state/engine.lock").exists()
                    && matches!(EngineLock::acquire(&wf_dir), Err(StoreError::Locked(_))));
            if locked {
                out.insert(wf_name);
            }
        }
        out.into_iter().collect()
    }

    /// How much of the workflows in `<data>/workflows` uses any block type in `kinds`.
    pub fn usage_of_kinds(&self, kinds: &[String]) -> Usage {
        let mut usage = Usage::default();
        if kinds.is_empty() {
            return usage;
        }
        for wf in fs::read_dir(self.data_dir.join("workflows"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(text) = fs::read_to_string(wf.path().join("workflow.json")) else {
                continue;
            };
            let Ok(doc) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let n = doc["blocks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|b| {
                    b["kind"]
                        .as_str()
                        .is_some_and(|k| kinds.iter().any(|x| x == k))
                })
                .count();
            if n > 0 {
                usage.blocks += n;
                usage
                    .workflows
                    .push(wf.file_name().to_string_lossy().into_owned());
            }
        }
        usage.workflows.sort();
        usage
    }

    /// How much of the workflows in `<data>/workflows` uses plugin `id`'s block types.
    pub fn usage(&self, id: &str) -> Usage {
        let kinds: Vec<String> = self
            .lock()
            .entries
            .iter()
            .find(|e| e.info.id == id)
            .map(|e| e.info.blocks.clone())
            .unwrap_or_default();
        self.usage_of_kinds(&kinds)
    }

    /// Unregisters plugin `id`, moves its folder (settings included) away through `remover`, and
    /// deletes its secret keys `plugin:<id>:<key>` through `keys`. Returns what the workflows used,
    /// counted before the removal, so a caller that asked first can show it.
    pub fn remove(
        &self,
        id: &str,
        remover: &dyn Remover,
        keys: &dyn Keys,
    ) -> Result<Usage, InstallError> {
        let usage = self.usage(id);
        let mut secret_keys: Vec<String> = {
            let mut inner = self.lock();
            let at = inner
                .entries
                .iter()
                .position(|e| e.info.id == id)
                .ok_or_else(|| {
                    InstallError::Io(io::Error::new(
                        io::ErrorKind::NotFound,
                        format!("no plugin `{id}`"),
                    ))
                })?;
            let gone = inner.entries.remove(at);
            self.publish_disabled(&mut inner);
            gone.info
                .settings
                .iter()
                .filter(|s| s.kind == plugin::SettingKind::Secret)
                .map(|s| s.key.clone())
                .collect()
        };
        if let Err(e) = remover.remove(&self.plugins_dir.join(id)) {
            self.reload();
            return Err(InstallError::Io(e));
        }
        let mut state = self.state();
        if let Some(pending) = state.pending_secret_deletes.get(id) {
            for k in pending {
                if !secret_keys.contains(k) {
                    secret_keys.push(k.clone());
                }
            }
        }
        let mut failed_keys = Vec::new();
        let mut first_err: Option<io::Error> = None;
        for raw_key in secret_keys {
            let sname = format!("plugin:{id}:{raw_key}");
            if let Err(e) = keys.delete(&sname) {
                failed_keys.push(raw_key);
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
        let disabled_changed = state.disabled.remove(id);
        let pending_changed = if failed_keys.is_empty() {
            state.pending_secret_deletes.remove(id).is_some()
        } else {
            let prev = state
                .pending_secret_deletes
                .insert(id.to_owned(), failed_keys.clone());
            prev.as_deref() != state.pending_secret_deletes.get(id).map(Vec::as_slice)
        };
        if (disabled_changed || pending_changed)
            && let Err(e) = self.write_state(&state)
        {
            let keys_note = match &first_err {
                Some(k) => format!(
                    "; secret key(s) {} also not deleted: {k}",
                    failed_keys.join(", ")
                ),
                None => String::new(),
            };
            return Err(InstallError::Io(io::Error::new(
                e.kind(),
                format!("could not update plugins.json: {e}{keys_note}"),
            )));
        }
        if let Some(err) = first_err {
            return Err(InstallError::Io(io::Error::new(
                err.kind(),
                format!(
                    "could not delete secret key(s) {}: {err}",
                    failed_keys.join(", ")
                ),
            )));
        }
        Ok(usage)
    }

    fn retry_pending_secret_deletes(
        &self,
        id: &str,
        new_decls: &[plugin::SettingDecl],
        keys: &dyn Keys,
    ) -> (Vec<String>, Vec<String>) {
        let mut state = self.state();
        let Some(pending) = state.pending_secret_deletes.get(id).cloned() else {
            return (Vec::new(), Vec::new());
        };
        let mut warnings = Vec::new();
        let mut still_failed = Vec::new();
        for k in pending {
            let reused_as_secret = new_decls
                .iter()
                .any(|n| n.key == k && n.kind == plugin::SettingKind::Secret);
            if reused_as_secret {
                continue;
            }
            if let Err(e) = keys.delete(&plugin_settings::secret_name(id, &k)) {
                warnings.push(format!("could not delete removed secret `{k}`: {e}"));
                still_failed.push(k);
            }
        }
        let changed = if still_failed.is_empty() {
            state.pending_secret_deletes.remove(id).is_some()
        } else {
            let prev = state
                .pending_secret_deletes
                .insert(id.to_owned(), still_failed.clone());
            prev.as_deref() != state.pending_secret_deletes.get(id).map(Vec::as_slice)
        };
        if changed && let Err(e) = self.write_state(&state) {
            warnings.push(format!("could not update plugins.json cleanup state: {e}"));
        }
        (warnings, still_failed)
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

fn unrecovered(leftover: &Path, name: &str) -> InstallError {
    InstallError::Io(io::Error::other(format!(
        "previous plugin backup at `{}` could not be restored; restore or move it manually before installing `{name}`",
        leftover.display()
    )))
}

fn folder(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Most entries a plugin zip may hold, and most bytes it may hold unpacked.
pub const MAX_ZIP_ENTRIES: usize = 1000;
pub const MAX_ZIP_BYTES: u64 = 50 << 20;

/// What a plugin removal needs from the key store: delete one key by name.
// shortcut: a one-method trait here until the key store of G5a T3 (`SecretStore`) is in `staging`; then an `impl` for it replaces test fakes.
pub trait Keys {
    fn delete(&self, name: &str) -> io::Result<()>;
}

/// [`Keys`] over the key store of the app or the command line; with no store there is nothing to delete.
pub struct StoreKeys(pub Option<std::sync::Arc<dyn crate::secrets::SecretStore>>);

impl Keys for StoreKeys {
    fn delete(&self, name: &str) -> io::Result<()> {
        match &self.0 {
            Some(s) => s.delete(name).map(drop).map_err(io::Error::other),
            None => Ok(()),
        }
    }
}

/// Blocks of a plugin's types that the workflows use, and in which workflows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    pub blocks: usize,
    pub workflows: Vec<String>,
}

fn diff_declared(old: Option<&PluginInfo>, new: &PluginInfo) -> (Vec<String>, Vec<String>) {
    let Some(old) = old else {
        return (Vec::new(), Vec::new());
    };
    let blocks = old
        .blocks
        .iter()
        .filter(|b| !new.blocks.contains(*b))
        .cloned()
        .collect();
    let tools = old
        .tools
        .iter()
        .filter(|t| !new.tools.contains(*t))
        .cloned()
        .collect();
    (blocks, tools)
}

/// Preview of replacing an installed plugin (or installing if absent).
#[derive(Debug, Clone, PartialEq)]
pub struct ReplacePreview {
    pub info: PluginInfo,
    pub already_installed: bool,
    pub old_version: Option<String>,
    pub removed_blocks: Vec<String>,
    pub removed_tools: Vec<String>,
    pub removed_usage: Usage,
    pub settings: SettingsChanges,
}

/// Result of replacing an installed plugin (or installing if absent).
#[derive(Debug, Clone, PartialEq)]
pub struct ReplaceReport {
    pub info: PluginInfo,
    pub replaced: bool,
    pub old_version: Option<String>,
    pub removed_blocks: Vec<String>,
    pub removed_tools: Vec<String>,
    pub removed_usage: Usage,
    pub settings: SettingsChanges,
    /// Unfinished setting/secret cleanup after the replace swapped folders (never contains secrets).
    pub warnings: Vec<String>,
    /// Secret keys whose deletion failed; kept in `plugins.json` and retried on the next replace or remove.
    pub failed_secrets: Vec<String>,
}

/// Derives the normalized plugin id a source directory or `.zip` path would install as.
pub fn target_id(src: &Path) -> Option<String> {
    let raw = if src
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        src.file_stem()?
    } else {
        src.file_name()?
    };
    dest_name(&raw.to_string_lossy()).ok()
}

fn active_replaces() -> &'static Mutex<BTreeSet<(PathBuf, String)>> {
    static ACTIVE: Mutex<BTreeSet<(PathBuf, String)>> = Mutex::new(BTreeSet::new());
    &ACTIVE
}

struct ReplaceGuard {
    key: (PathBuf, String),
    _file: File,
}

impl Drop for ReplaceGuard {
    fn drop(&mut self) {
        active_replaces()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.key);
    }
}

/// Orders backup slots newest-first numerically: `.backup.<n>` descending, then `.backup`.
fn backup_slot_key(fname: String) -> (u8, std::cmp::Reverse<usize>, String) {
    if fname.ends_with(".backup") {
        (0, std::cmp::Reverse(0), fname)
    } else if let Some((_, suffix)) = fname.rsplit_once(".backup.") {
        (0, std::cmp::Reverse(suffix.parse().unwrap_or(0)), fname)
    } else {
        (1, std::cmp::Reverse(0), fname)
    }
}

fn backup_id_from_dir(fname: &str) -> Option<&str> {
    if let Some(id) = fname.strip_suffix(".backup") {
        return (!id.is_empty()).then_some(id);
    }
    if let Some((prefix, suffix)) = fname.rsplit_once(".backup.")
        && !prefix.is_empty()
        && suffix.chars().all(|c| c.is_ascii_digit())
    {
        return Some(prefix);
    }
    None
}

fn format_clash(name: &str, plugin: &str, rename_hint: Option<&str>) -> String {
    match rename_hint {
        Some(target) => format!(
            "`{name}` is already provided by plugin `{plugin}`; rename the source to `{target}` to replace it"
        ),
        None => format!("`{name}` is already provided by plugin `{plugin}`"),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("a plugin folder named `{0}` is already installed")]
    Exists(String),
    #[error("cannot use `{0}` as a plugin folder name: only a-z, 0-9, - and _ (spaces become -)")]
    BadName(String),
    #[error("{0} has no plugin.toml")]
    NoManifest(String),
    #[error("{}", format_clash(name, plugin, rename_hint.as_deref()))]
    Clash {
        name: String,
        plugin: String,
        rename_hint: Option<String>,
    },
    #[error("stop running workflows using plugin `{id}` first: {}", workflows.join(", "))]
    Busy { id: String, workflows: Vec<String> },
    #[error("{0}")]
    Load(PluginError),
    #[error("the zip is not usable: {0}")]
    Zip(String),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// The folder name a plugin gets: lower case, spaces as `-`, nothing outside `a-z 0-9 - _`.
fn dest_name(name: &str) -> Result<String, InstallError> {
    let n: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == ' ' { '-' } else { c })
        .collect();
    let ok = !n.is_empty()
        && !n.starts_with('-')
        && n.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok {
        Ok(n)
    } else {
        Err(InstallError::BadName(name.to_owned()))
    }
}

fn copy_dir(src: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dest.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// Unpacks `file` into `work` and returns the folder that holds `plugin.toml`: `work` itself or its one subfolder.
fn unpack(file: &Path, work: &Path) -> Result<PathBuf, InstallError> {
    use std::io::Read;
    let bad = |m: String| InstallError::Zip(m);
    let mut zip = zip::ZipArchive::new(fs::File::open(file)?).map_err(|e| bad(e.to_string()))?;
    if zip.len() > MAX_ZIP_ENTRIES {
        return Err(bad(format!("more than {MAX_ZIP_ENTRIES} entries")));
    }
    // Look at every entry before writing anything.
    let mut total = 0u64;
    let mut names = Vec::new();
    for i in 0..zip.len() {
        let f = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
        let shown = f.name().map_or_else(|e| e.to_string(), |n| n.into_owned());
        // `enclosed_name` drops a leading `/`, so an absolute name is refused by looking at the raw one.
        let absolute = shown.starts_with(['/', '\\']) || shown.contains(':');
        let path = f
            .enclosed_name()
            .filter(|_| !absolute)
            .filter(|p| {
                !p.components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            })
            .ok_or_else(|| bad(format!("`{shown}` leaves the plugin folder")))?;
        if f.is_symlink() {
            return Err(bad(format!("`{shown}` is a link")));
        }
        total += f.size();
        names.push(path);
    }
    if total > MAX_ZIP_BYTES {
        return Err(bad(format!(
            "more than {} MB unpacked",
            MAX_ZIP_BYTES >> 20
        )));
    }
    let _ = fs::remove_dir_all(work);
    fs::create_dir_all(work)?;
    let mut written = 0u64;
    for (i, path) in names.iter().enumerate() {
        let mut f = zip.by_index(i).map_err(|e| bad(e.to_string()))?;
        let out = work.join(path);
        if f.is_dir() {
            fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(dir) = out.parent() {
            fs::create_dir_all(dir)?;
        }
        // The declared size can lie: stop at the limit whatever the data says.
        let mut out = fs::File::create(out)?;
        written += io::copy(&mut (&mut f).take(MAX_ZIP_BYTES - written + 1), &mut out)?;
        if written > MAX_ZIP_BYTES {
            return Err(bad(format!(
                "more than {} MB unpacked",
                MAX_ZIP_BYTES >> 20
            )));
        }
    }
    if work.join("plugin.toml").is_file() {
        return Ok(work.to_owned());
    }
    let mut subs = fs::read_dir(work)?.flatten().filter(|e| e.path().is_dir());
    match (subs.next(), subs.next()) {
        (Some(only), None) if only.path().join("plugin.toml").is_file() => Ok(only.path()),
        _ => Err(InstallError::NoManifest(file.display().to_string())),
    }
}
