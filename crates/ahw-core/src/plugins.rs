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
use crate::plugin::{self, PluginError, PluginInfo};
use crate::retention::Remover;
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
        let mut info = self.try_load(src)?;
        info.id = name;
        Ok(info)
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

    /// The settings of plugin `id` as its processes get them (`AHW_SETTING_*`), read now, with
    /// the secret values to hide. A plugin that declares none, or is not there, gets nothing.
    pub fn process_env(&self, id: &str) -> Result<crate::plugin_settings::ProcessEnv, String> {
        let decls = self.info(id).map(|i| i.settings).unwrap_or_default();
        let store = crate::secrets::store(&self.ctx);
        crate::plugin_settings::env_for(&self.plugin_dir(id), &decls, store.as_deref())
    }

    /// The folder of plugin `id`, where its `settings.json` lives.
    pub fn plugin_dir(&self, id: &str) -> PathBuf {
        self.plugins_dir.join(id)
    }

    fn scratch(&self, name: &str) -> PathBuf {
        self.data_dir.join("plugins.tmp").join(name)
    }

    fn install_from(&self, src: &Path, folder_name: &str) -> Result<String, InstallError> {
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
        let tried = self.try_load(&tmp).and_then(|_| {
            fs::create_dir_all(&self.plugins_dir)?;
            fs::rename(&tmp, &dest)?;
            Ok(())
        });
        if let Err(e) = tried {
            let _ = fs::remove_dir_all(&tmp);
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

    /// Loads `dir` and drops it again, to see whether it parses and fits beside the others.
    fn try_load(&self, dir: &Path) -> Result<PluginInfo, InstallError> {
        let loaded = plugin::load_info(&self.ctx, dir).map_err(InstallError::Load)?;
        // A plugin that is switched off holds no registrations, so look at what it declares.
        let inner = self.lock();
        for e in inner.entries.iter().filter(|e| !e.enabled) {
            let clash = |names: &[String], mine: &[String]| {
                mine.iter().find(|n| names.contains(n)).cloned()
            };
            if let Some(n) = clash(&e.info.blocks, &loaded.info.blocks)
                .or_else(|| clash(&e.info.tools, &loaded.info.tools))
            {
                return Err(InstallError::Clash {
                    name: n,
                    plugin: e.info.id.clone(),
                });
            }
        }
        Ok(loaded.info)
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
        let mut usage = Usage::default();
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
        let secrets: Vec<String> = {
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
                .map(|s| format!("plugin:{id}:{}", s.key))
                .collect()
        };
        if let Err(e) = remover.remove(&self.plugins_dir.join(id)) {
            self.reload();
            return Err(InstallError::Io(e));
        }
        for name in secrets {
            keys.delete(&name)?;
        }
        let mut state = self.state();
        if state.disabled.remove(id) {
            write_atomic(
                &self.state_file,
                &serde_json::to_vec_pretty(&state).map_err(io::Error::from)?,
            )?;
        }
        Ok(usage)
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

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("a plugin folder named `{0}` is already installed")]
    Exists(String),
    #[error("cannot use `{0}` as a plugin folder name: only a-z, 0-9, - and _ (spaces become -)")]
    BadName(String),
    #[error("{0} has no plugin.toml")]
    NoManifest(String),
    #[error("`{name}` is already provided by plugin `{plugin}`")]
    Clash { name: String, plugin: String },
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
