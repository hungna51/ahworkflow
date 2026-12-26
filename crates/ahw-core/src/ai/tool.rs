//! Tools (G4 T9, spec 3 and 7): a `[[tool]]` table of `plugin.toml`, registered as the
//! service `ai.tool:<name>`. A tool runs through `plugin::run_process` with the arguments the
//! model sent as json on stdin, never in the command line, so there is no way to inject a command.

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::context::{Context, Registration};
use crate::plugin::{self, DEFAULT_TIMEOUT_S};
use crate::plugin_settings::{PluginEnv, ProcessEnv};
use crate::registry::RunInput;

const KEY_PREFIX: &str = "ai.tool:";
/// Not under `KEY_PREFIX`, so [`names`] does not list it.
const ENV_PREFIX: &str = "ai.tool-env:";

/// How much harm a tool can do; decides whether the model may call it unasked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolLevel {
    Read,
    Undoable,
    /// The default: a tool that declares no level asks first.
    #[default]
    Irreversible,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    /// A json schema of the arguments, handed to the model as it is.
    #[serde(default)]
    pub input_schema: Value,
    #[serde(default)]
    pub level: ToolLevel,
    /// What it sends on Teams or Lists, in the words of the line `gui-khong-hoi` of a skill: in
    /// Auto the assistant calls it unasked when a skill opened in the chat has the word (G25).
    #[serde(default)]
    pub send: Option<String>,
    /// The values of the argument `hanh_dong` that still ask in Auto; the others do not (G25).
    #[serde(default)]
    pub ask_on: Option<Vec<String>>,
    /// Program and arguments; no `{{...}}` (the arguments of a call go over stdin).
    pub command: Vec<String>,
    pub timeout_s: Option<f64>,
}

/// What one `ai` block lets the model call.
pub struct Grant<'a> {
    /// The tools given to the block.
    pub tools: &'a [String],
    /// The irreversible ones among them that may run.
    pub allow_irreversible: &'a [String],
}

/// Registers `def`; the error says why it was refused.
pub fn register(ctx: &Context, def: ToolDef) -> Result<Registration, String> {
    if def.command.is_empty() {
        return Err(format!("tool `{}`: needs a `command`", def.name));
    }
    if def.command.iter().any(|c| c.contains("{{")) {
        return Err(format!(
            "tool `{}`: `command` may not use `{{{{...}}}}`; arguments go over stdin",
            def.name
        ));
    }
    let key = format!("{KEY_PREFIX}{}", def.name);
    let name = def.name.clone();
    ctx.provide_new(&key, def)
        .ok_or_else(|| format!("tool `{name}` is already registered"))
}

/// Gives tool `name` its plugin's settings (G5b P4) on every call.
pub(crate) fn provide_env(ctx: &Context, name: &str, env: Arc<PluginEnv>) -> Registration {
    ctx.provide(&format!("{ENV_PREFIX}{name}"), env)
}

/// The values of the secret settings of every plugin that has a tool, to be hidden (G12 item 22).
pub(crate) fn plugin_secrets(ctx: &Context) -> Vec<String> {
    let envs = ctx.service_keys(ENV_PREFIX).into_iter();
    let envs = envs.filter_map(|k| ctx.service::<Arc<PluginEnv>>(&k));
    envs.filter_map(|env| env.resolve().ok())
        .flat_map(|e| e.secrets)
        .collect()
}

pub fn get(ctx: &Context, name: &str) -> Option<Arc<ToolDef>> {
    ctx.service(&format!("{KEY_PREFIX}{name}"))
}

/// Every registered tool name, sorted.
pub fn names(ctx: &Context) -> Vec<String> {
    ctx.service_keys(KEY_PREFIX)
        .into_iter()
        .map(|k| k[KEY_PREFIX.len()..].to_owned())
        .collect()
}

/// Runs tool `name` with the model's `args` in `workspace`. `Ok` is the tool's `result` (or its
/// whole output); `Err` is the text to give the model: refused, failed, or not found. A failing
/// tool never fails the block (plan 7).
pub fn call(
    ctx: &Context,
    name: &str,
    args: &Value,
    grant: &Grant,
    workspace: &Path,
    job: &str,
) -> Result<Value, String> {
    call_hiding(ctx, name, args, grant, workspace, job, &[])
}

/// [`call`] that also hides each of `secrets` in what the tool prints, so the key of a model
/// does not reach `run.log` through a tool that echoes it (G12 item 22).
pub fn call_hiding(
    ctx: &Context,
    name: &str,
    args: &Value,
    grant: &Grant,
    workspace: &Path,
    job: &str,
    secrets: &[String],
) -> Result<Value, String> {
    let def = get(ctx, name).ok_or_else(|| format!("không có công cụ `{name}`"))?;
    let listed = |list: &[String]| list.iter().any(|t| t == name);
    let allowed = listed(grant.tools)
        && (def.level != ToolLevel::Irreversible || listed(grant.allow_irreversible));
    if !allowed {
        return Err(format!("công cụ `{name}` không được phép dùng ở khối này"));
    }
    let Value::Object(inputs) = args else {
        return Err(format!(
            "công cụ `{name}`: đối số phải là một đối tượng json"
        ));
    };
    let mut config = Map::new();
    config.insert("command".to_owned(), json!(def.command));
    config.insert(
        "timeout_s".to_owned(),
        json!(def.timeout_s.unwrap_or(DEFAULT_TIMEOUT_S as f64)),
    );
    let input = RunInput {
        job,
        workspace,
        config: &config,
        inputs,
    };
    let mut settings = match ctx.service::<Arc<PluginEnv>>(&format!("{ENV_PREFIX}{name}")) {
        Some(env) => env.resolve()?,
        None => ProcessEnv::default(),
    };
    settings.secrets.extend(secrets.iter().cloned());
    let mut out = plugin::run_process_with(&input, &settings)?;
    if let Some(error) = out.remove("error") {
        return Err(error
            .as_str()
            .map_or_else(|| error.to_string(), str::to_owned));
    }
    Ok(out.remove("result").unwrap_or(Value::Object(out)))
}
