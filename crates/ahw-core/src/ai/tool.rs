//! Tools (G4 T9, spec 3 and 7): a `[[tool]]` table of `plugin.toml`, registered as the
//! service `ai.tool:<name>`. A tool runs through `plugin::run_process` with the arguments the
//! model sent as json on stdin, never in the command line, so there is no way to inject a command.

use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::cong_ty::{self, For};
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
    envs.flat_map(|env| env.secrets()).collect()
}

pub fn get(ctx: &Context, name: &str) -> Option<Arc<ToolDef>> {
    ctx.service(&format!("{KEY_PREFIX}{name}"))
}

/// The read tools of store plugin `plugin`.
pub(crate) fn of_store(ctx: &Context, plugin: &str) -> Vec<Arc<ToolDef>> {
    (names(ctx).iter())
        .filter(|name| {
            let env = ctx.service::<Arc<PluginEnv>>(&format!("{ENV_PREFIX}{name}"));
            env.is_some_and(|e| e.is_store() && e.dir.file_name().is_some_and(|d| d == plugin))
        })
        .filter_map(|name| get(ctx, name))
        .filter(|d| d.level == ToolLevel::Read)
        .collect()
}

/// The schema of `def` for a model that may choose the company (G30).
pub fn schema_of(ctx: &Context, def: &ToolDef) -> Value {
    let mut schema = def.input_schema.clone();
    let env = ctx.service::<Arc<PluginEnv>>(&format!("{ENV_PREFIX}{}", def.name));
    if env.is_some_and(|e| e.is_store()) {
        if !schema.is_object() {
            schema = json!({ "type": "object" });
        }
        schema["properties"][cong_ty::ARG] = json!({
            "type": "string",
            "description": "Tên công ty có kho cần tra. Bỏ trống khi chỉ có một công ty. Người dùng nói \"kho này\" thì xem công ty đang chọn ở `company_list`."
        });
    }
    schema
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
    let env = ctx.service::<Arc<PluginEnv>>(&format!("{ENV_PREFIX}{name}"));
    let mut args = args.clone();
    // The company a store tool is asked about is for the app, not for the plugin (G30).
    let company = match (&env, args.as_object_mut()) {
        (Some(env), Some(o)) if env.is_store() => o.remove(cong_ty::ARG),
        _ => None,
    };
    let company = match &company {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_str()),
        Some(_) => return Err(format!("công cụ `{name}`: `{}` phải là chữ", cong_ty::ARG)),
    };
    run(
        ctx,
        name,
        &def,
        &args,
        (workspace, job, secrets),
        For::Named(company),
    )
}

/// Runs a read tool for the company `who` says, whatever a block was granted: the caller chose it.
pub(crate) fn call_for(
    ctx: &Context,
    name: &str,
    args: &Value,
    workspace: &Path,
    who: For<'_>,
) -> Result<Value, String> {
    let def = get(ctx, name).ok_or_else(|| format!("không có công cụ `{name}`"))?;
    if def.level != ToolLevel::Read {
        return Err(format!("công cụ `{name}` không chỉ để đọc"));
    }
    run(ctx, name, &def, args, (workspace, "", &[]), who)
}

/// Runs a tool for the company `who` says, once the user has said yes to this very call.
pub(crate) fn call_agreed(
    ctx: &Context,
    name: &str,
    args: &Value,
    workspace: &Path,
    who: For<'_>,
) -> Result<Value, String> {
    let def = get(ctx, name).ok_or_else(|| format!("không có công cụ `{name}`"))?;
    run(ctx, name, &def, args, (workspace, "", &[]), who)
}

fn run(
    ctx: &Context,
    name: &str,
    def: &ToolDef,
    args: &Value,
    (workspace, job, secrets): (&Path, &str, &[String]),
    who: For<'_>,
) -> Result<Value, String> {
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
    let (mut settings, company) =
        match ctx.service::<Arc<PluginEnv>>(&format!("{ENV_PREFIX}{name}")) {
            Some(env) => env.resolve_for(who)?,
            None => (ProcessEnv::default(), None),
        };
    settings.secrets.extend(secrets.iter().cloned());
    let mut out = plugin::run_process_with(&input, &settings)?;
    if let Some(error) = out.remove("error") {
        return Err(error
            .as_str()
            .map_or_else(|| error.to_string(), str::to_owned));
    }
    let result = out.remove("result").unwrap_or(Value::Object(out));
    Ok(cong_ty::signed(company, result))
}
