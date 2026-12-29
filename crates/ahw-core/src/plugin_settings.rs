//! Plugin settings (G5b plan §3): the values of a plugin's `[[setting]]` tables. Plain kinds
//! live in `plugins/<name>/settings.json`; a `secret` lives in the key store (G5a) as
//! `plugin:<name>:<key>`, never in a file. Each block or tool process of the plugin gets
//! them as `AHW_SETTING_<KEY>`, read again on every run.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::cong_ty::{self, For};
use crate::context::WeakContext;
use crate::plugin::{SettingDecl, SettingKind};
use crate::secrets::{self, SecretStore};
use crate::store::write_atomic;

/// The file of a plugin's plain values, in the plugin folder.
pub const FILE: &str = "settings.json";

/// The key store name of a plugin's secret.
pub fn secret_name(plugin: &str, key: &str) -> String {
    format!("plugin:{plugin}:{key}")
}

/// The environment variable a setting reaches the plugin's processes as.
pub fn env_name(key: &str) -> String {
    format!("AHW_SETTING_{}", key.to_uppercase())
}

/// The reserved key of a listening plugin's ceiling in `settings.json` (G7 plan K15). The
/// dot keeps it apart from every declared key, and it never becomes an `AHW_SETTING_*`.
pub const CEILING_KEY: &str = "ahw.max_in_flight";
/// The ceiling of a plugin that has none saved (G7 spec item 25).
pub const DEFAULT_CEILING: usize = 3;

/// A limit as the user set it: a whole number from 1; anything else counts as 1 (G7
/// spec item 47).
pub fn limit_of(value: &Value) -> usize {
    value.as_u64().map_or(1, |n| n.max(1) as usize)
}

/// How many jobs from the plugin's source blocks may run at once, over every workflow.
pub fn ceiling(plugin_dir: &Path) -> usize {
    saved(plugin_dir)
        .get(CEILING_KEY)
        .map_or(DEFAULT_CEILING, limit_of)
}

/// Saves the plugin's ceiling.
pub fn set_ceiling(plugin_dir: &Path, ceiling: usize) -> Result<(), String> {
    let mut all = saved(plugin_dir);
    all.insert(CEILING_KEY.to_owned(), ceiling.max(1).into());
    let text = serde_json::to_string_pretty(&all).expect("a json map serializes");
    write_atomic(&plugin_dir.join(FILE), text.as_bytes())
        .map_err(|e| format!("không ghi được {FILE}: {e}"))
}

fn plugin_id(plugin_dir: &Path) -> String {
    plugin_dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn saved(plugin_dir: &Path) -> Map<String, Value> {
    fs::read_to_string(plugin_dir.join(FILE))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// The saved plain value of `key`, declared or not.
pub(crate) fn load_plain(plugin_dir: &Path, key: &str) -> Option<Value> {
    saved(plugin_dir).remove(key)
}

/// Takes the saved plain value of `key` out of the file.
pub(crate) fn forget(plugin_dir: &Path, key: &str) -> Result<(), String> {
    let mut all = saved(plugin_dir);
    if all.remove(key).is_none() {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&all).expect("a json map serializes");
    write_atomic(&plugin_dir.join(FILE), text.as_bytes())
        .map_err(|e| format!("`{key}`: không ghi được {FILE}: {e}"))
}

/// The value of every plain setting: the saved one, else its declared default. A setting
/// with neither is left out; so is every `secret`.
pub fn load_values(plugin_dir: &Path, decls: &[SettingDecl]) -> Map<String, Value> {
    let mut saved = saved(plugin_dir);
    decls
        .iter()
        .filter(|d| d.kind != SettingKind::Secret)
        .filter_map(|d| {
            let v = saved.remove(&d.key).or_else(|| d.default.clone())?;
            Some((d.key.clone(), v))
        })
        .collect()
}

/// Checks `value` against the declaration of `key` and saves it: a `secret` into `store`
/// (an empty string deletes it), anything else into `settings.json`. A refused value names
/// the key and changes nothing; an error never holds a secret.
pub fn save_value(
    plugin_dir: &Path,
    decls: &[SettingDecl],
    key: &str,
    value: &Value,
    store: Option<&dyn SecretStore>,
) -> Result<(), String> {
    let decl = decls
        .iter()
        .find(|d| d.key == key)
        .ok_or_else(|| format!("plugin không khai báo cài đặt `{key}`"))?;
    check(decl, value)?;
    if decl.kind == SettingKind::Secret {
        let store = store.ok_or_else(|| format!("`{key}`: chưa có kho khóa để lưu khóa"))?;
        let name = secret_name(&plugin_id(plugin_dir), key);
        let done = match value.as_str() {
            Some("") => store.delete(&name).map(drop),
            _ => store.set(&name, value.as_str().unwrap_or_default()),
        };
        return done.map_err(|e| format!("`{key}`: {e}"));
    }
    let mut all = saved(plugin_dir);
    all.insert(key.to_owned(), value.clone());
    let text = serde_json::to_string_pretty(&all).expect("a json map serializes");
    write_atomic(&plugin_dir.join(FILE), text.as_bytes())
        .map_err(|e| format!("`{key}`: không ghi được {FILE}: {e}"))
}

fn check(d: &SettingDecl, value: &Value) -> Result<(), String> {
    let key = &d.key;
    let ok = match d.kind {
        SettingKind::Text | SettingKind::Dir | SettingKind::Secret => value.is_string(),
        SettingKind::Bool => value.is_boolean(),
        SettingKind::Choice => value
            .as_str()
            .is_some_and(|v| d.choices.iter().any(|c| c == v)),
        SettingKind::Number => {
            let Some(n) = value.as_f64() else {
                return Err(format!("`{key}` phải là số"));
            };
            if d.min.is_some_and(|m| n < m) || d.max.is_some_and(|m| n > m) {
                let bound = |b: Option<f64>| b.map_or("…".to_owned(), |b| b.to_string());
                return Err(format!(
                    "`{key}` phải trong khoảng {} đến {}",
                    bound(d.min),
                    bound(d.max)
                ));
            }
            true
        }
    };
    if ok {
        return Ok(());
    }
    Err(match d.kind {
        SettingKind::Bool => format!("`{key}` phải là bật hoặc tắt"),
        SettingKind::Choice => format!("`{key}` phải là một trong: {}", d.choices.join(", ")),
        _ => format!("`{key}` phải là chữ"),
    })
}

/// Settings changes reported when replacing a plugin with a new manifest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsChanges {
    pub reset_settings: Vec<String>,
    pub removed_secrets: Vec<String>,
}

/// Computes which saved settings will be reset and which old secret keys will be deleted
/// without modifying `settings.json` or reading/modifying the key store.
pub fn preview_reconcile(
    plugin_dir: &Path,
    old_decls: Option<&[SettingDecl]>,
    new_decls: &[SettingDecl],
) -> SettingsChanges {
    let mut removed_secrets = Vec::new();
    if let Some(old) = old_decls {
        for d in old.iter().filter(|d| d.kind == SettingKind::Secret) {
            let kept = new_decls
                .iter()
                .find(|n| n.key == d.key)
                .is_some_and(|n| n.kind == SettingKind::Secret);
            if !kept {
                removed_secrets.push(d.key.clone());
            }
        }
    }
    removed_secrets.sort();

    let mut reset_settings = Vec::new();
    for (k, v) in saved(plugin_dir) {
        if k == CEILING_KEY {
            continue;
        }
        if let Some(decl) = new_decls.iter().find(|n| n.key == k)
            && (decl.kind == SettingKind::Secret || check(decl, &v).is_err())
        {
            reset_settings.push(k);
        }
    }
    reset_settings.sort();

    SettingsChanges {
        reset_settings,
        removed_secrets,
    }
}

/// Result of applying [`reconcile`] after a replace has already swapped the folders.
/// Partial cleanup failures are recorded instead of aborting registration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReconcileOutcome {
    pub changes: SettingsChanges,
    /// Secret keys whose deletion failed; kept so a future replace or remove can retry.
    pub failed_secrets: Vec<String>,
    /// Human-readable warnings for unfinished cleanup steps (never contains secret values).
    pub warnings: Vec<String>,
}

/// Applies [`preview_reconcile`] to `settings.json` and `keys` after a replace succeeds.
/// Never touches [`CEILING_KEY`] and never reads secret values. Continues past individual
/// failures so the already-installed new plugin remains usable.
pub fn reconcile(
    plugin_dir: &Path,
    id: &str,
    old_decls: Option<&[SettingDecl]>,
    new_decls: &[SettingDecl],
    keys: &dyn crate::plugins::Keys,
    pending_secrets: &[String],
) -> ReconcileOutcome {
    let changes = preview_reconcile(plugin_dir, old_decls, new_decls);
    let mut to_delete = changes.removed_secrets.clone();
    for k in pending_secrets {
        let reused_as_secret = new_decls
            .iter()
            .any(|n| n.key == *k && n.kind == SettingKind::Secret);
        if !reused_as_secret && !to_delete.contains(k) {
            to_delete.push(k.clone());
        }
    }
    to_delete.sort();

    let mut failed_secrets = Vec::new();
    let mut warnings = Vec::new();
    for k in to_delete {
        if let Err(e) = keys.delete(&secret_name(id, &k)) {
            warnings.push(format!("could not delete removed secret `{k}`: {e}"));
            failed_secrets.push(k);
        }
    }
    if !changes.reset_settings.is_empty() {
        let mut all = saved(plugin_dir);
        for k in &changes.reset_settings {
            all.remove(k);
        }
        let text = serde_json::to_string_pretty(&all).expect("a json map serializes");
        if let Err(e) = write_atomic(&plugin_dir.join(FILE), text.as_bytes()) {
            warnings.push(format!("could not update `{FILE}`: {e}"));
        }
    }
    ReconcileOutcome {
        changes,
        failed_secrets,
        warnings,
    }
}

/// What a plugin process gets from the plugin's settings. No `Debug`: it holds secrets.
#[derive(Default)]
pub struct ProcessEnv {
    pub vars: Vec<(String, String)>,
    /// Secret values, hidden as `***` in everything the run logs or returns.
    pub secrets: Vec<String>,
}

/// The `AHW_SETTING_<KEY>` variables of the plugin in `plugin_dir`; a `bool` is `1` or
/// `0`. A secret comes from `store`; one that is not set (or no store) is left out.
pub fn env_for(
    plugin_dir: &Path,
    decls: &[SettingDecl],
    store: Option<&dyn SecretStore>,
) -> Result<ProcessEnv, String> {
    let mut env = ProcessEnv::default();
    for (key, v) in load_values(plugin_dir, decls) {
        let text = match v {
            Value::Bool(b) => if b { "1" } else { "0" }.to_owned(),
            Value::String(s) => s,
            Value::Null => continue,
            other => other.to_string(),
        };
        env.vars.push((env_name(&key), text));
    }
    let secret_keys = decls.iter().filter(|d| d.kind == SettingKind::Secret);
    for d in secret_keys {
        let Some(store) = store else { break };
        let name = secret_name(&plugin_id(plugin_dir), &d.key);
        let value = store.get(&name).map_err(|e| e.to_string())?;
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            env.vars.push((env_name(&d.key), v.clone()));
            env.secrets.push(v);
        }
    }
    Ok(env)
}

/// The settings of one plugin as its processes need them at run time: the key store is
/// looked up in the context on each run (held weakly, as the context holds this).
pub struct PluginEnv {
    pub dir: PathBuf,
    pub decls: Arc<Vec<SettingDecl>>,
    pub ctx: WeakContext,
}

impl PluginEnv {
    /// For a store plugin: of the only company there is (G30).
    pub fn resolve(&self) -> Result<ProcessEnv, String> {
        self.resolve_for(For::Named(None)).map(|(env, _)| env)
    }

    /// The settings for `who`, and the name of the company when there is one.
    pub fn resolve_for(&self, who: For<'_>) -> Result<(ProcessEnv, Option<String>), String> {
        let store = self.ctx.upgrade().and_then(|c| secrets::store(&c));
        cong_ty::env_for(&self.dir, &self.decls, store.as_deref(), who)
    }

    /// Every secret one of its processes may get, to be hidden.
    pub(crate) fn secrets(&self) -> Vec<String> {
        let store = self.ctx.upgrade().and_then(|c| secrets::store(&c));
        let mut all = env_for(&self.dir, &self.decls, store.as_deref())
            .map(|e| e.secrets)
            .unwrap_or_default();
        let data = self.dir.parent().and_then(Path::parent);
        if let (true, Some(data), Some(s)) = (self.is_store(), data, store) {
            all.extend(cong_ty::keys(data, &*s));
        }
        all
    }

    pub fn is_store(&self) -> bool {
        cong_ty::is_store_plugin(&self.decls)
    }
}
