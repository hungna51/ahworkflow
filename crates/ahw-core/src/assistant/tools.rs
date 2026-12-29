//! The assistant's command tools (plan.md §2): the table with each tool's level, and the
//! tools that read data, steer a run, or edit a workflow (through the app's `Editor`, D5).
//! Tools that manage plugins are in the table (so their level is known) but run in a later
//! card (D6): `call` says so. A tool calls the same commands as the interface (H2).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use super::app::{self, AppEnv, UiAsk};
use super::hub::FlowAccess;
use super::merge::Merged;
use super::{ALWAYS_ASK, AssistantSettings, Level};
use crate::actions::Actor;
use crate::ai::models::{ModelDef, Models};
use crate::ai::provider::ToolSpec;
use crate::ai::tool::{self, ToolLevel};
use crate::change::Change;
use crate::command::replace_plugin_as;
use crate::command::{self, Command, Editor, KeySource};
use crate::context::Context;
use crate::engine::Engine;
use crate::host::{self, Status};
use crate::model::{Position, Workflow};
use crate::plugins::PluginManager;
use crate::retention::{self, Remover};
use crate::{catalog, files, secrets};

/// What a tool needs from the app: the engine host of a workflow, and the screen.
pub trait Host: Send + Sync {
    /// The host of workflow `name` (its folder under `workflows/`); the app hands over the
    /// one it already runs, so a run started by a tool shows on the canvas.
    fn engine(&self, workflow: &str) -> Result<Arc<host::Host>, String>;
    fn open_workflow(&self, workflow: &str) -> Result<(), String>;
    /// The editor the app keeps open for `workflow`. Its history is the one the Undo button
    /// uses, so what a tool edits through it can be undone there (H3).
    fn editor(&self, workflow: &str) -> Result<Arc<Mutex<Editor>>, String> {
        Err(format!("không sửa được workflow `{workflow}` ở đây"))
    }
    /// Asks the window to do or say something, and waits for its answer (G22).
    fn ui(&self, _ask: UiAsk) -> Result<Value, String> {
        Err("màn hình của app không mở".into())
    }
}

/// Where a new block goes: right of the rightmost block, past its width (228) and a gap.
const NEXT_BLOCK_DX: f64 = 288.0;

/// Drag numbers for edits that must be one undo step. The UI counts up from 1, so these
/// start far above it.
static GROUP: AtomicU64 = AtomicU64::new(1 << 62);

/// A tool as the model sees it, with how much it may do unasked.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolInfo {
    pub spec: ToolSpec,
    pub level: Level,
}

/// `(name, description, level, arguments)`; an argument is `name:type`, `?` last when optional.
type Row = (&'static str, &'static str, Level, &'static [&'static str]);

const TABLE: &[Row] = &[
    ("list_workflows", "Liệt kê các workflow.", Level::Read, &[]),
    (
        "get_workflow",
        "Xem các khối và dây nối của một workflow.",
        Level::Read,
        &["workflow:string"],
    ),
    (
        "get_status",
        "Trạng thái chạy, từng khối và số việc chờ duyệt của một workflow.",
        Level::Read,
        &["workflow:string"],
    ),
    (
        "read_log",
        "Đọc đuôi một file nhật ký hoặc văn bản trong thư mục dữ liệu.",
        Level::Read,
        &["path:string"],
    ),
    (
        "find_files",
        "Tìm file theo tên trong thư mục dữ liệu.",
        Level::Read,
        &["query:string", "dir:string?"],
    ),
    (
        "list_plugins",
        "Liệt kê plugin đã cài và trạng thái bật tắt.",
        Level::Read,
        &[],
    ),
    (
        "list_models",
        "Liệt kê model (không có khóa).",
        Level::Read,
        &[],
    ),
    (
        "get_cost",
        "Token và chi phí thật của một workflow.",
        Level::Read,
        &["workflow:string", "since_ms:integer?"],
    ),
    (
        "key_status",
        "Model có khóa chưa và khóa lấy từ đâu (không bao giờ trả giá trị khóa).",
        Level::Read,
        &["model:string"],
    ),
    (
        "open_workflow",
        "Mở một workflow trong app.",
        Level::Read,
        &["workflow:string"],
    ),
    (
        "run",
        "Chạy workflow ở nền.",
        Level::Direct,
        &["workflow:string"],
    ),
    (
        "pause_block",
        "Tạm dừng một khối.",
        Level::Direct,
        &["workflow:string", "block:string"],
    ),
    (
        "resume_block",
        "Cho một khối nhận việc lại.",
        Level::Direct,
        &["workflow:string", "block:string"],
    ),
    (
        "step",
        "Chạy một việc ở mỗi khối đang có việc chờ (khi workflow đang dừng).",
        Level::Direct,
        &["workflow:string"],
    ),
    (
        "create_job",
        "Tạo một job ở khối Đầu vào. Workflow có khối ai thì phải hỏi trước (tốn tiền).",
        Level::Direct,
        &["workflow:string", "block:string", "text:string?"],
    ),
    (
        "add_block",
        "Thêm một khối.",
        Level::Undoable,
        &["workflow:string", "kind:string", "title:string?"],
    ),
    (
        "remove_block",
        "Xóa một khối.",
        Level::Undoable,
        &["workflow:string", "block:string"],
    ),
    (
        "move_block",
        "Đổi vị trí một khối.",
        Level::Undoable,
        &["workflow:string", "block:string", "x:number", "y:number"],
    ),
    (
        "rename_block",
        "Đổi tên một khối.",
        Level::Undoable,
        &["workflow:string", "block:string", "title:string"],
    ),
    (
        "connect",
        "Nối hai cổng bằng một dây.",
        Level::Undoable,
        &["workflow:string", "from:string", "to:string"],
    ),
    (
        "disconnect",
        "Bỏ một dây nối.",
        Level::Undoable,
        &["workflow:string", "from:string", "to:string"],
    ),
    (
        "set_block_config",
        "Sửa cấu hình của một khối.",
        Level::Undoable,
        &["workflow:string", "block:string", "config:object"],
    ),
    (
        "assign_model",
        "Gán model cho một khối ai.",
        Level::Undoable,
        &["workflow:string", "block:string", "model:string"],
    ),
    (
        "undo",
        "Hoàn tác việc vừa làm ở workflow.",
        Level::Undoable,
        &["workflow:string"],
    ),
    (
        "redo",
        "Làm lại việc vừa hoàn tác.",
        Level::Undoable,
        &["workflow:string"],
    ),
    (
        "set_plugin_enabled",
        "Bật hoặc tắt một plugin.",
        Level::Undoable,
        &["plugin:string", "enabled:boolean"],
    ),
    (
        "purge",
        "Dọn dữ liệu job cũ hơn số ngày cho trước.",
        Level::Ask,
        &["days:integer"],
    ),
    (
        "delete_workflow",
        "Xóa một workflow.",
        Level::Ask,
        &["workflow:string"],
    ),
    (
        "delete_workspace",
        "Xóa workspace của một job.",
        Level::Ask,
        &["workflow:string", "block:string", "job:string"],
    ),
    (
        "install_plugin",
        "Cài plugin từ một thư mục hoặc file zip (truyền replace=true để cài đè bản đã có, giữ cài đặt).",
        Level::Ask,
        &["path:string", "replace:boolean?"],
    ),
    (
        "remove_plugin",
        "Gỡ một plugin.",
        Level::Ask,
        &["plugin:string"],
    ),
    // No argument holds a key: the user types it on the confirmation card (AS-20).
    (
        "set_key",
        "Đặt khóa API của một model; người dùng tự nhập giá trị ở thẻ xác nhận.",
        Level::Ask,
        &["model:string"],
    ),
    (
        "delete_key",
        "Xóa khóa API đã lưu của một model.",
        Level::Ask,
        &["model:string"],
    ),
];

fn schema(args: &[&str]) -> Value {
    let (mut props, mut required) = (serde_json::Map::new(), Vec::new());
    for a in args {
        let (name, ty) = a.split_once(':').expect("name:type");
        let (ty, optional) = ty.strip_suffix('?').map_or((ty, false), |t| (t, true));
        props.insert(name.to_owned(), json!({ "type": ty }));
        if !optional {
            required.push(name);
        }
    }
    json!({ "type": "object", "properties": props, "required": required })
}

fn plain(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
        && !name.starts_with('.');
    ok.then_some(name)
        .ok_or_else(|| format!("tên không hợp lệ: `{name}`"))
}

type Env = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The tools over one data folder.
#[derive(Clone)]
pub struct Tools {
    pub(super) ctx: Context,
    pub(super) data_dir: PathBuf,
    /// The chat that calls, for what it plans.
    pub(super) chat: Option<String>,
    pub(super) host: Arc<dyn Host>,
    env: Env,
    pub(super) plugins: Option<Arc<PluginManager>>,
    remover: Option<Arc<dyn Remover + Send + Sync>>,
    flow: Option<Arc<dyn FlowAccess>>,
    /// The tools of the app's screens, instead of those of the old block canvas (G22).
    pub(super) app: Option<Arc<AppEnv>>,
}

/// `(name, description, default level)` of every tool the assistant panel has.
pub fn panel_levels() -> Vec<(&'static str, &'static str, Level)> {
    (builtin_levels().into_iter())
        .filter(|(name, ..)| !app::RETIRED.contains(name))
        .chain(app::rows().iter().map(|r| (r.name, r.description, r.level)))
        .collect()
}

/// Whether the user cannot let `name` run unasked.
pub fn always_asks(name: &str) -> bool {
    ALWAYS_ASK.contains(&name)
        || (app::rows().iter()).any(|r| r.name == name && r.level == Level::Ask)
}

/// `(name, description, default level)` of every built-in tool.
pub fn builtin_levels() -> Vec<(&'static str, &'static str, Level)> {
    TABLE
        .iter()
        .map(|&(name, description, level, _)| (name, description, level))
        .collect()
}

impl Tools {
    pub fn new(ctx: Context, data_dir: &Path, host: Arc<dyn Host>) -> Self {
        Self {
            ctx,
            data_dir: data_dir.to_owned(),
            chat: None,
            host,
            env: Arc::new(|n| std::env::var(n).ok()),
            plugins: None,
            remover: None,
            flow: None,
            app: None,
        }
    }

    /// Gives the tools of the app's screens and takes away those of the old block canvas.
    pub fn with_app(mut self, app: AppEnv) -> Self {
        self.app = Some(Arc::new(app));
        self
    }

    /// The row of `name` when these tools have the app's screens.
    fn app_row(&self, name: &str) -> Option<&'static app::Row> {
        self.app.as_ref()?;
        app::rows().iter().find(|r| r.name == name)
    }

    fn retired(&self, name: &str) -> bool {
        self.app.is_some() && app::RETIRED.contains(&name)
    }

    /// One chat's way into the workflows (G5d2 J8): the flow tools edit and read the draft of
    /// that chat, and the tools that act on the live workflow merge the draft first. Without
    /// it they use the editor of the `Host`, as in d1.
    pub fn with_chat(mut self, id: &str) -> Self {
        self.chat = Some(id.to_owned());
        self
    }

    pub fn with_flow(mut self, flow: Arc<dyn FlowAccess>) -> Self {
        self.flow = Some(flow);
        self
    }

    /// Where key variables are read (the process environment by default).
    pub fn with_env(
        mut self,
        env: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.env = Arc::new(env);
        self
    }

    pub fn with_plugins(mut self, plugins: Arc<PluginManager>) -> Self {
        self.plugins = Some(plugins);
        self
    }

    pub(super) fn remover(&self) -> Option<&(dyn Remover + Send + Sync)> {
        self.remover.as_deref()
    }

    /// Where `purge` sends what it cleans (the Recycle Bin in the app, a fake in tests).
    pub fn with_remover(mut self, remover: Arc<dyn Remover + Send + Sync>) -> Self {
        self.remover = Some(remover);
        self
    }

    /// What a confirmation card says the tool is about to do.
    pub fn describe(&self, name: &str, args: &Value) -> String {
        let arg = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_owned()
        };
        if self.app_row(name).is_some()
            && let Some(words) = self.app_describe(name, args)
        {
            return words;
        }
        match name {
            "purge" => match args
                .get("days")
                .and_then(Value::as_u64)
                .map(|d| self.purge_plan(d))
            {
                Some(Ok(plan)) => format!(
                    "Dọn {} job cũ hơn {} ngày vào Thùng rác ({} byte)",
                    plan.jobs.len(),
                    args["days"],
                    plan.total_bytes
                ),
                _ => format!(
                    "Dọn job cũ hơn {} ngày",
                    args.get("days").unwrap_or(&Value::Null)
                ),
            },
            "set_key" if args["cong_ty"].is_string() => format!(
                "Đặt khóa kho của công ty `{}` (bạn tự nhập ở đây)",
                arg("cong_ty")
            ),
            "set_key" if args["plugin"].is_string() => format!(
                "Đặt ô bí mật `{}` của plugin `{}` (bạn tự nhập ở đây)",
                arg("setting"),
                arg("plugin")
            ),
            "set_key" => format!(
                "Đặt khóa API của model `{}` (bạn tự nhập khóa ở đây)",
                arg("model")
            ),
            "delete_key" if args["plugin"].is_string() => format!(
                "Xóa ô bí mật `{}` đã lưu của plugin `{}`. Không lấy lại được",
                arg("setting"),
                arg("plugin")
            ),
            "delete_key" => format!("Xóa khóa API đã lưu của model `{}`", arg("model")),
            "install_plugin" => self.describe_install(
                &arg("path"),
                args.get("replace")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
            "remove_plugin" => {
                let id = arg("plugin");
                let used = self
                    .plugins
                    .as_ref()
                    .map(|m| m.usage(&id))
                    .unwrap_or_default();
                format!(
                    "Gỡ plugin `{id}` (cả thư mục và khóa của nó); {} khối đang dùng, ở {} workflow",
                    used.blocks,
                    used.workflows.len()
                )
            }
            "create_job" => format!(
                "Tạo job ở khối `{}` của workflow `{}` (workflow có khối ai: tốn tiền)",
                arg("block"),
                arg("workflow")
            ),
            _ => format!("{name} {args}"),
        }
    }

    /// The card of an install or replace: the plugin and every program it can run.
    fn describe_install(&self, path: &str, replace: bool) -> String {
        let Some(m) = &self.plugins else {
            return format!("Cài plugin từ `{path}`");
        };
        let p = Path::new(path);
        let zip = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        if replace {
            return match if zip {
                m.preview_replace_zip(p)
            } else {
                m.preview_replace_dir(p)
            } {
                Ok(prev) if !prev.already_installed => {
                    format_install_card(&prev.info, path, "Cài plugin")
                }
                Ok(prev) => {
                    let old_v = prev.old_version.as_deref().unwrap_or("đang lỗi");
                    let head = format!(
                        "Cài đè plugin `{}` ({old_v} → {}) từ `{path}` (giữ cài đặt và khóa bí mật). Nó sẽ chạy:",
                        prev.info.id, prev.info.version
                    );
                    let mut out = append_commands(head, &prev.info);
                    if prev.removed_usage.blocks > 0 {
                        out.push_str(&format!(
                            "\nCảnh báo: bỏ loại module [{}] đang được {} module trong {} workflow dùng ({}).",
                            prev.removed_blocks.join(", "),
                            prev.removed_usage.blocks,
                            prev.removed_usage.workflows.len(),
                            prev.removed_usage.workflows.join(", "),
                        ));
                    }
                    if !prev.settings.reset_settings.is_empty() {
                        out.push_str(&format!(
                            "\nCài đặt đặt lại về mặc định: {}.",
                            prev.settings.reset_settings.join(", ")
                        ));
                    }
                    if !prev.settings.removed_secrets.is_empty() {
                        out.push_str(&format!(
                            "\nKhóa bí mật sẽ xóa: {}.",
                            prev.settings.removed_secrets.join(", ")
                        ));
                    }
                    out
                }
                Err(e) => format!("Cài đè plugin từ `{path}` (không dùng được: {e})"),
            };
        }
        match if zip {
            m.preview_zip(p)
        } else {
            m.preview_dir(p)
        } {
            Ok(info) => format_install_card(&info, path, "Cài plugin"),
            Err(e) => format!("Cài plugin từ `{path}` (không dùng được: {e})"),
        }
    }

    fn plugin_manager(&self) -> Result<&Arc<PluginManager>, String> {
        self.plugins
            .as_ref()
            .ok_or_else(|| "chưa có trình quản lý plugin".to_owned())
    }

    /// An empty `secret` deletes the one that is there.
    fn plugin_secret(&self, id: &str, key: &str, secret: &str) -> Result<Value, String> {
        let (plugins, decl, _) = app::config::declared(self, id, key)?;
        if decl.kind != crate::plugin::SettingKind::Secret {
            return Err(format!("`{key}` không phải ô bí mật. Dùng `settings_set`"));
        }
        let store = self.secret_store()?;
        let (by, value) = (Actor::Assistant, json!(secret));
        command::set_plugin_setting_as(&self.ctx, by, &plugins, Some(&*store), id, key, &value)?;
        app::config::refresh(self);
        let done = if secret.is_empty() {
            "deleted"
        } else {
            "saved"
        };
        Ok(json!({ done: format!("{id}/{key}") }))
    }

    fn purge_plan(&self, days: u64) -> Result<retention::Plan, String> {
        let days = u32::try_from(days).map_err(|_| "số ngày quá lớn".to_owned())?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        retention::plan(&self.data_dir, now, days).map_err(|e| e.to_string())
    }

    /// Every tool the model may be given: the table, then the tools of plugins.
    pub fn specs(&self) -> Vec<ToolInfo> {
        let mut out: Vec<ToolInfo> = TABLE
            .iter()
            .filter(|r| !self.retired(r.0))
            .map(|&(name, description, _, args)| ToolInfo {
                spec: ToolSpec {
                    name: name.into(),
                    description: description.into(),
                    input_schema: schema(args),
                },
                level: self.level(name, &Value::Null).unwrap_or(Level::Ask),
            })
            .collect();
        if self.app.is_some() {
            // On the app's own page a plugin has secrets too.
            for t in out.iter_mut().map(|t| &mut t.spec) {
                if t.name == "set_key" || t.name == "delete_key" {
                    t.description += " Hoặc của một ô bí mật của plugin: truyền `plugin` và `setting` thay cho `model`.";
                    let mut takes = vec!["model:string?", "plugin:string?", "setting:string?"];
                    if t.name == "set_key" {
                        t.description += " Khóa kho của một công ty: truyền `cong_ty`.";
                        takes.push("cong_ty:string?");
                    }
                    t.input_schema = schema(&takes);
                }
            }
            out.extend(app::rows().iter().map(|r| ToolInfo {
                spec: ToolSpec {
                    name: r.name.into(),
                    description: r.description.into(),
                    input_schema: r.schema.clone(),
                },
                level: self.level(r.name, &Value::Null).unwrap_or(Level::Ask),
            }));
        }
        for name in tool::names(&self.ctx) {
            if let Some(def) = tool::get(&self.ctx, &name) {
                out.push(ToolInfo {
                    spec: ToolSpec {
                        name,
                        description: def.description.clone(),
                        input_schema: tool::schema_of(&self.ctx, &def),
                    },
                    level: self.level(&def.name, &Value::Null).unwrap_or(Level::Ask),
                });
            }
        }
        out
    }

    /// How much `name` may do unasked with these `args`. A tool the user cannot lower
    /// (plan.md H4) stays at `Ask` whatever the settings say.
    pub fn level(&self, name: &str, args: &Value) -> Result<Level, String> {
        let overridden = AssistantSettings::load(&self.data_dir)
            .map_err(|e| e.to_string())?
            .levels
            .get(name)
            .copied();
        if self.retired(name) {
            return Err(format!("không có công cụ `{name}`"));
        }
        if let Some(row) = self.app_row(name) {
            // The user may make it ask more, never less.
            return Ok(match self.app_level(row, args) {
                Level::Ask => Level::Ask,
                base => overridden.unwrap_or(base),
            });
        }
        if let Some(&(_, _, base, _)) = TABLE.iter().find(|r| r.0 == name) {
            if ALWAYS_ASK.contains(&name) {
                return Ok(Level::Ask);
            }
            if name == "create_job" && self.has_ai_block(args)? {
                return Ok(Level::Ask);
            }
            return Ok(overridden.unwrap_or(base));
        }
        let def = tool::get(&self.ctx, name).ok_or_else(|| format!("không có công cụ `{name}`"))?;
        Ok(match def.level {
            // Undeclared tools are `Irreversible` too: both ask first and cannot be lowered.
            ToolLevel::Irreversible => Level::Ask,
            ToolLevel::Read => overridden.unwrap_or(Level::Read),
            ToolLevel::Undoable => overridden.unwrap_or(Level::Undoable),
        })
    }

    fn has_ai_block(&self, args: &Value) -> Result<bool, String> {
        let Some(name) = args.get("workflow").and_then(Value::as_str) else {
            return Ok(false);
        };
        let wf = self.flow_workflow(&self.wf_dir(name)?)?;
        Ok(wf.blocks.iter().any(|b| b.kind == "ai"))
    }

    fn wf_dir(&self, name: &str) -> Result<PathBuf, String> {
        let dir = self.data_dir.join("workflows").join(plain(name)?);
        dir.join("workflow.json")
            .is_file()
            .then_some(dir)
            .ok_or_else(|| format!("không có workflow `{name}`"))
    }

    /// Runs `name`. `Err` is the text to give the model.
    pub fn call(&self, name: &str, args: &Value) -> Result<Value, String> {
        self.call_with_secret(name, args, None)
    }

    /// Like [`Tools::call`]; `secret` is what the user typed on the card of `set_key`. It
    /// goes straight to the store: no result, log line or error holds it.
    pub fn call_with_secret(
        &self,
        name: &str,
        args: &Value,
        secret: Option<&str>,
    ) -> Result<Value, String> {
        let text = |key: &str| {
            args.get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("công cụ `{name}`: thiếu đối số `{key}` (chuỗi)"))
        };
        if self.retired(name) {
            return Err(format!("không có công cụ `{name}`"));
        }
        if self.app_row(name).is_some() {
            return self.app_call(name, args);
        }
        match name {
            "list_workflows" => self.list_workflows(),
            "get_workflow" => self.get_workflow(text("workflow")?),
            "get_status" => self.get_status(text("workflow")?),
            "read_log" => self.read_log(text("path")?),
            "find_files" => {
                self.find_files(text("query")?, args.get("dir").and_then(Value::as_str))
            }
            "list_plugins" => self.list_plugins(),
            "list_models" => self.list_models(),
            "get_cost" => self.get_cost(
                text("workflow")?,
                args.get("since_ms").and_then(Value::as_u64),
            ),
            "key_status" => self.key_status(text("model")?),
            "open_workflow" => {
                let wf = text("workflow")?;
                let dir = self.wf_dir(wf)?;
                // The draft of another workflow is merged before the target changes.
                let kept = self.merge_other_drafts(&dir);
                self.host.open_workflow(wf)?;
                let mut out = json!({ "opened": wf });
                if !kept.is_empty() {
                    out["draft_kept"] = json!(kept);
                }
                Ok(out)
            }
            "run" => {
                let wf = text("workflow")?;
                let merged = self.merge_first(wf)?;
                self.host.engine(wf)?.start().map_err(|e| e.to_string())?;
                Ok(with_merged(json!({ "running": wf }), merged))
            }
            "step" => {
                let wf = text("workflow")?;
                let merged = self.merge_first(wf)?;
                let blocks = self.host.engine(wf)?.step().map_err(|e| e.to_string())?;
                Ok(with_merged(json!({ "blocks_run": blocks }), merged))
            }
            "pause_block" | "resume_block" => {
                let (wf, block) = (text("workflow")?, text("block")?);
                let merged = self.merge_first(wf)?;
                self.check_block(wf, block)?;
                let host = self.host.engine(wf)?;
                let done = if name == "pause_block" {
                    host.pause(block)
                } else {
                    host.resume(block)
                };
                done.map_err(|e| e.to_string())?;
                Ok(with_merged(
                    json!({ "block": block, "paused": name == "pause_block" }),
                    merged,
                ))
            }
            "create_job" => {
                let (wf, block) = (text("workflow")?, text("block")?);
                let merged = self.merge_first(wf)?;
                self.check_block(wf, block)?;
                let jobs = self
                    .host
                    .engine(wf)?
                    .trigger(block, args.get("text").and_then(Value::as_str), &[])
                    .map_err(|e| e.to_string())?;
                Ok(with_merged(json!({ "jobs": jobs }), merged))
            }
            "purge" => {
                let days = args
                    .get("days")
                    .and_then(Value::as_u64)
                    .filter(|d| *d >= 1)
                    .ok_or("công cụ `purge`: `days` phải là số nguyên từ 1")?;
                let remover = self
                    .remover
                    .as_deref()
                    .ok_or("chưa có bộ xóa (Thùng rác)")?;
                let plan = self.purge_plan(days)?;
                let done =
                    command::purge_as(&self.ctx, Actor::Assistant, &self.data_dir, &plan, remover);
                Ok(
                    json!({ "removed": done.removed.len(), "skipped": done.skipped.len(), "failed": done.failed.len() }),
                )
            }
            "set_key" => {
                let secret =
                    secret.ok_or("`set_key` cần khóa do người dùng nhập ở thẻ xác nhận")?;
                if args["cong_ty"].is_string() {
                    if secret.trim().is_empty() {
                        return Err("khóa không được để trống".into());
                    }
                    return app::companies::set_key(self, text("cong_ty")?, secret.trim());
                }
                if args["plugin"].is_string() {
                    if secret.trim().is_empty() {
                        return Err("khóa không được để trống".into());
                    }
                    return self.plugin_secret(text("plugin")?, text("setting")?, secret.trim());
                }
                let id = text("model")?;
                command::set_key_as(
                    &self.ctx,
                    Actor::Assistant,
                    &*self.secret_store()?,
                    id,
                    secret,
                )
                .map_err(|e| e.to_string())?;
                app::config::refresh(self);
                Ok(json!({ "saved": id }))
            }
            "delete_key" => {
                if args["plugin"].is_string() {
                    return self.plugin_secret(text("plugin")?, text("setting")?, "");
                }
                let id = text("model")?;
                let had =
                    command::delete_key_as(&self.ctx, Actor::Assistant, &*self.secret_store()?, id)
                        .map_err(|e| e.to_string())?;
                app::config::refresh(self);
                Ok(json!({ "deleted": had }))
            }
            "add_block" | "remove_block" | "move_block" | "rename_block" | "connect"
            | "disconnect" | "set_block_config" | "assign_model" | "undo" | "redo" => {
                self.edit_flow(name, args)
            }
            "set_plugin_enabled" => {
                let (id, on) = (
                    text("plugin")?,
                    args.get("enabled")
                        .and_then(Value::as_bool)
                        .ok_or("công cụ `set_plugin_enabled`: thiếu đối số `enabled` (đúng/sai)")?,
                );
                app::config::switch_plugin(self, id, on)
            }
            "install_plugin" => {
                let path = Path::new(text("path")?);
                let replace = args
                    .get("replace")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let m = self.plugin_manager()?;
                if replace {
                    let remover = self
                        .remover
                        .as_deref()
                        .ok_or("chưa có bộ xóa (Thùng rác)")?;
                    let keys = StoreKeys(self.secret_store()?);
                    let rep =
                        replace_plugin_as(&self.ctx, Actor::Assistant, m, remover, &keys, path)
                            .map_err(|e| e.to_string())?;
                    app::config::refresh(self);
                    return Ok(json!({
                        "installed": rep.info.id,
                        "plugin": rep.info.id,
                        "version": rep.info.version,
                        "replaced": rep.replaced,
                        "old_version": rep.old_version,
                        "removed_blocks": rep.removed_blocks,
                        "removed_tools": rep.removed_tools,
                        "reset_settings": rep.settings.reset_settings,
                        "removed_secrets": rep.settings.removed_secrets,
                        "warnings": rep.warnings,
                    }));
                }
                let id = command::install_plugin_as(&self.ctx, Actor::Assistant, m, path)
                    .map_err(|e| e.to_string())?;
                app::config::refresh(self);
                Ok(json!({ "installed": id }))
            }
            "remove_plugin" => {
                let id = text("plugin")?;
                let remover = self
                    .remover
                    .as_deref()
                    .ok_or("chưa có bộ xóa (Thùng rác)")?;
                let keys = StoreKeys(self.secret_store()?);
                let m = self.plugin_manager()?;
                let usage =
                    command::remove_plugin_as(&self.ctx, Actor::Assistant, m, remover, &keys, id)
                        .map_err(|e| e.to_string())?;
                app::config::refresh(self);
                Ok(
                    json!({ "removed": id, "blocks_used": usage.blocks, "workflows": usage.workflows }),
                )
            }
            _ if TABLE.iter().any(|r| r.0 == name) => {
                Err(format!("công cụ `{name}` chưa dùng được ở bản này"))
            }
            // A plugin's tool. The user already answered its card if it needed one.
            _ if tool::get(&self.ctx, name).is_some() => {
                let work = self.data_dir.join("assistant").join("work");
                std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
                let names = [name.to_owned()];
                let grant = tool::Grant {
                    tools: &names,
                    allow_irreversible: &names,
                };
                tool::call(&self.ctx, name, args, &grant, &work, "assistant")
            }
            _ => Err(format!("không có công cụ `{name}`")),
        }
    }

    /// The tools that edit a workflow: each runs as the assistant, on the chat's draft when the
    /// tools have a `FlowAccess`, else on the app's `Editor` (one line of `actions.jsonl` and
    /// one step of the shared undo history).
    fn edit_flow(&self, name: &str, args: &Value) -> Result<Value, String> {
        let text = |key: &str| {
            args.get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("công cụ `{name}`: thiếu đối số `{key}` (chuỗi)"))
        };
        let num = |key: &str| {
            args.get(key)
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("công cụ `{name}`: thiếu đối số `{key}` (số)"))
        };
        let wf = text("workflow")?;
        let dir = self.wf_dir(wf)?;
        let (editor, mut guard);
        let mut ed = match &self.flow {
            Some(flow) => Surface::Draft(flow.as_ref(), &dir),
            None => {
                editor = self.host.editor(wf)?;
                guard = editor.lock().unwrap_or_else(PoisonError::into_inner);
                Surface::Live(guard.as_actor(Actor::Assistant))
            }
        };
        let mut out = json!({});
        match name {
            "add_block" => {
                let position = Position {
                    x: (ed.workflow()?.blocks.iter())
                        .map(|b| b.position.x + NEXT_BLOCK_DX)
                        .fold(0.0, f64::max),
                    y: 0.0,
                };
                let kind = text("kind")?.to_owned();
                let group = GROUP.fetch_add(1, Ordering::Relaxed);
                let change = ed.apply_drag(Command::AddBlock { kind, position }, group)?;
                let crate::change::Edit::AddBlock { block, .. } = change.forward else {
                    return Err("không thêm được khối".to_owned());
                };
                // The title is part of the same step, not a second one to undo.
                if let Some(title) = args.get("title").and_then(Value::as_str) {
                    let (id, title) = (block.id.clone(), title.to_owned());
                    ed.apply_drag(Command::RenameBlock { id, title }, group)?;
                }
                out["block"] = json!(block.id);
            }
            "remove_block" => {
                let id = text("block")?.to_owned();
                ed.apply(Command::RemoveBlock { id })?;
            }
            "move_block" => {
                let (id, position) = (
                    text("block")?.to_owned(),
                    Position {
                        x: num("x")?,
                        y: num("y")?,
                    },
                );
                ed.apply(Command::MoveBlock { id, position })?;
            }
            "rename_block" => {
                let (id, title) = (text("block")?.to_owned(), text("title")?.to_owned());
                ed.apply(Command::RenameBlock { id, title })?;
            }
            "connect" | "disconnect" => {
                let (from, to) = (text("from")?.to_owned(), text("to")?.to_owned());
                let cmd = if name == "connect" {
                    Command::Connect { from, to }
                } else {
                    Command::Disconnect { from, to }
                };
                ed.apply(cmd)?;
            }
            "set_block_config" => {
                let id = text("block")?;
                let given = (args.get("config").and_then(Value::as_object))
                    .ok_or("công cụ `set_block_config`: `config` phải là một object")?;
                let now = ed.workflow()?;
                let block = (now.blocks.iter().find(|b| b.id == id))
                    .ok_or_else(|| format!("workflow `{wf}` không có khối `{id}`"))?;
                // shortcut: keys only add or replace, none is removed; give a key `null` to clear it.
                let mut config = block.config.as_object().cloned().unwrap_or_default();
                config.extend(given.clone());
                let (id, config) = (id.to_owned(), Value::Object(config));
                ed.apply(Command::SetBlockConfig { id, config })?;
            }
            "assign_model" => {
                let model = text("model")?;
                if !self.models()?.iter().any(|m| m.id == model) {
                    return Err(format!("không có model `{model}`"));
                }
                ed.assign_model(text("block")?, model)?;
            }
            "undo" => out["undone"] = json!(ed.undo()?),
            _ => out["redone"] = json!(ed.redo()?),
        }
        out["revision"] = json!(ed.workflow()?.revision);
        Ok(out)
    }

    /// The workflow in `dir` as this chat sees it: its draft, or the live one.
    fn flow_workflow(&self, dir: &Path) -> Result<Workflow, String> {
        match &self.flow {
            Some(flow) => flow.workflow(dir),
            None => catalog::open(dir).map_err(|e| e.to_string()),
        }
    }

    /// Before a tool acts on the live workflow `wf`: merges the chat's draft of it. A merge
    /// that is blocked stops the tool, and the draft stays.
    fn merge_first(&self, wf: &str) -> Result<Option<Merged>, String> {
        let dir = self.wf_dir(wf)?;
        let Some(flow) = &self.flow else {
            return Ok(None);
        };
        flow.merge_now(&dir)
            .map_err(|b| format!("chưa làm được vì chưa gộp được bản nháp: {}", b.reason))
    }

    /// The target changes to `dir`: the drafts of other workflows are merged. Returns why each
    /// one that could not be merged waits.
    fn merge_other_drafts(&self, dir: &Path) -> Vec<String> {
        let Some(flow) = &self.flow else {
            return Vec::new();
        };
        let name = |d: &Path| {
            d.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        (flow.drafts().into_iter())
            .filter(|d| d != dir)
            .filter_map(|d| {
                let b = flow.merge_now(&d).err()?;
                Some(format!("{}: {}", name(&d), b.reason))
            })
            .collect()
    }

    fn check_block(&self, workflow: &str, block: &str) -> Result<(), String> {
        let wf = catalog::open(&self.wf_dir(workflow)?).map_err(|e| e.to_string())?;
        if wf.blocks.iter().any(|b| b.id == block) {
            Ok(())
        } else {
            Err(format!("workflow `{workflow}` không có khối `{block}`"))
        }
    }

    fn list_workflows(&self) -> Result<Value, String> {
        let list = catalog::list(&self.data_dir.join("workflows")).map_err(|e| e.to_string())?;
        Ok(Value::Array(
            list.into_iter()
                .map(|e| {
                    let id = e.dir.file_name().map(|n| n.to_string_lossy().into_owned());
                    json!({ "id": id, "name": e.name, "blocks": e.blocks, "error": e.error })
                })
                .collect(),
        ))
    }

    fn get_workflow(&self, name: &str) -> Result<Value, String> {
        let wf = self.flow_workflow(&self.wf_dir(name)?)?;
        serde_json::to_value(wf).map_err(|e| e.to_string())
    }

    fn get_status(&self, name: &str) -> Result<Value, String> {
        let dir = self.wf_dir(name)?;
        let engine = Engine::new(&dir, self.ctx.clone()).map_err(|e| e.to_string())?;
        let wf = self.flow_workflow(&dir)?;
        let blocks = wf
            .blocks
            .iter()
            .map(|b| {
                let state = engine.block_state(&b.id).map_err(|e| e.to_string())?;
                Ok(json!({ "id": b.id, "state": serde_json::to_value(state).map_err(|e| e.to_string())? }))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let status = match self.host.engine(name)?.status() {
            Status::Stopped => "stopped".to_owned(),
            Status::Running => "running".to_owned(),
            Status::Stopping => "stopping".to_owned(),
            Status::LockedElsewhere => "locked_elsewhere".to_owned(),
            Status::Failed(e) => format!("failed: {e}"),
        };
        let pending = crate::engine::pending_in(&dir)
            .map_err(|e| e.to_string())?
            .len();
        Ok(json!({ "engine": status, "blocks": blocks, "pending": pending }))
    }

    fn read_log(&self, rel: &str) -> Result<Value, String> {
        use std::io::{Read, Seek, SeekFrom};
        const TAIL: u64 = 16 * 1024;
        let path = files::safe_path(&self.data_dir, Path::new(rel)).map_err(|e| e.to_string())?;
        let mut file = std::fs::File::open(&path).map_err(|e| format!("{rel}: {e}"))?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(TAIL)))
            .map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.take(TAIL)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Ok(json!({ "text": String::from_utf8_lossy(&bytes), "cut": len > TAIL }))
    }

    fn find_files(&self, query: &str, dir: Option<&str>) -> Result<Value, String> {
        const MAX: usize = 100;
        const DEPTH: usize = 8;
        let root = files::safe_path(&self.data_dir, Path::new(dir.unwrap_or("")))
            .map_err(|e| e.to_string())?;
        let base = files::safe_path(&self.data_dir, Path::new("")).map_err(|e| e.to_string())?;
        let needle = query.to_lowercase();
        let (mut found, mut stack) = (Vec::new(), vec![(root, 0)]);
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for e in entries.flatten() {
                let Ok(kind) = e.file_type() else { continue };
                // Links are never followed, so a search cannot leave the data folder.
                if kind.is_symlink() {
                    continue;
                }
                let path = e.path();
                if e.file_name()
                    .to_string_lossy()
                    .to_lowercase()
                    .contains(&needle)
                    && found.len() < MAX
                {
                    let rel = path.strip_prefix(&base).unwrap_or(&path);
                    found.push(rel.to_string_lossy().replace('\\', "/"));
                }
                if kind.is_dir() && depth < DEPTH {
                    stack.push((path, depth + 1));
                }
            }
        }
        found.sort();
        Ok(json!({ "files": found }))
    }

    fn list_plugins(&self) -> Result<Value, String> {
        let plugins = self
            .plugins
            .as_ref()
            .ok_or("chưa có trình quản lý plugin")?;
        Ok(Value::Array(
            plugins
                .list()
                .into_iter()
                .map(|r| {
                    json!({
                        "id": r.id, "title": r.title, "version": r.version,
                        "description": r.description, "blocks": r.blocks, "tools": r.tools,
                        "status": format!("{:?}", r.status),
                    })
                })
                .collect(),
        ))
    }

    fn models(&self) -> Result<Vec<ModelDef>, String> {
        Models::open(self.data_dir.join("models.json"))
            .list()
            .map_err(|e| e.to_string())
    }

    fn list_models(&self) -> Result<Value, String> {
        let options = Models::open(self.data_dir.join("models.json")).load_options();
        Ok(Value::Array(
            self.models()?
                .into_iter()
                .map(|m| {
                    let mut one = crate::ai::models::to_value(&m);
                    one["options"] = json!(options.get(&m.id).cloned().unwrap_or_default());
                    one
                })
                .collect(),
        ))
    }

    fn get_cost(&self, workflow: &str, since_ms: Option<u64>) -> Result<Value, String> {
        let report = crate::ai::cost::cost_report(&self.wf_dir(workflow)?, since_ms.unwrap_or(0))
            .map_err(|e| e.to_string())?;
        let cost = |c: &crate::ai::cost::Cost| json!({ "tokens_in": c.tokens_in, "tokens_out": c.tokens_out, "usd": c.usd });
        Ok(json!({
            "total": cost(&report.total),
            "by_model": report.by_model.iter().map(|(k, c)| (k.clone(), cost(c))).collect::<serde_json::Map<_, _>>(),
        }))
    }

    pub(super) fn secret_store(&self) -> Result<Arc<dyn secrets::SecretStore>, String> {
        secrets::store(&self.ctx).ok_or_else(|| "chưa có kho khóa".to_owned())
    }

    fn key_status(&self, model: &str) -> Result<Value, String> {
        let def = self
            .models()?
            .into_iter()
            .find(|m| m.id == model)
            .ok_or_else(|| format!("không có model `{model}`"))?;
        let store = secrets::store(&self.ctx).ok_or("chưa có kho khóa")?;
        let status = command::key_status(&def, &*self.env, &*store).map_err(|e| e.to_string())?;
        let (source, var) = match status.source {
            KeySource::Env(v) => ("env", Some(v)),
            KeySource::Stored => ("stored", None),
            KeySource::Missing => ("missing", None),
        };
        Ok(json!({ "source": source, "variable": var, "stored": status.stored }))
    }
}

/// Where the flow tools make their edits: the chat's draft, or the editor the app holds.
enum Surface<'a> {
    Draft(&'a dyn FlowAccess, &'a Path),
    Live(command::AsActor<'a>),
}

impl Surface<'_> {
    fn workflow(&self) -> Result<Workflow, String> {
        match self {
            Self::Draft(flow, dir) => flow.workflow(dir),
            Self::Live(ed) => Ok(ed.workflow().clone()),
        }
    }

    fn apply(&mut self, cmd: Command) -> Result<(), String> {
        match self {
            Self::Draft(flow, dir) => flow.apply(dir, cmd),
            Self::Live(ed) => ed.apply(cmd).map(drop).map_err(|e| e.to_string()),
        }
    }

    fn apply_drag(&mut self, cmd: Command, group: u64) -> Result<Change, String> {
        match self {
            Self::Draft(flow, dir) => flow.apply_drag(dir, cmd, Some(group)),
            Self::Live(ed) => ed.apply_drag(cmd, group).map_err(|e| e.to_string()),
        }
    }

    fn assign_model(&mut self, block: &str, model: &str) -> Result<(), String> {
        match self {
            Self::Draft(flow, dir) => flow.assign_model(dir, block, model),
            Self::Live(ed) => ed.assign_model(block, model).map_err(|e| e.to_string()),
        }
    }

    fn undo(&mut self) -> Result<bool, String> {
        match self {
            Self::Draft(flow, dir) => flow.undo(dir),
            Self::Live(ed) => ed.undo().map_err(|e| e.to_string()),
        }
    }

    fn redo(&mut self) -> Result<bool, String> {
        match self {
            Self::Draft(flow, dir) => flow.redo(dir),
            Self::Live(ed) => ed.redo().map_err(|e| e.to_string()),
        }
    }
}

/// `out` plus what the merge of the chat's draft did, so the model knows its blocks moved.
fn with_merged(mut out: Value, merged: Option<Merged>) -> Value {
    if let Some(m) = merged {
        let renamed: Vec<String> = (m.renamed.iter())
            .map(|(old, new)| format!("{old} -> {new}"))
            .collect();
        out["merged"] = json!({ "changes": m.n_changes, "renamed": renamed });
    }
    out
}

fn format_install_card(info: &crate::plugin::PluginInfo, path: &str, verb: &str) -> String {
    let head = format!(
        "{verb} `{}` ({}) từ `{path}`. Nó sẽ chạy:",
        info.id, info.title
    );
    append_commands(head, info)
}

fn append_commands(mut out: String, info: &crate::plugin::PluginInfo) -> String {
    for c in &info.commands {
        out.push_str(&format!("\n- {} `{}`: {}", c.of, c.name, c.line));
    }
    if info.commands.is_empty() {
        out.push_str(" (không có lệnh nào)");
    }
    out
}

/// Lets the plugin manager delete a plugin's keys through the key store.
struct StoreKeys(Arc<dyn secrets::SecretStore>);

impl crate::plugins::Keys for StoreKeys {
    fn delete(&self, name: &str) -> std::io::Result<()> {
        self.0
            .delete(name)
            .map(|_| ())
            .map_err(std::io::Error::other)
    }
}

#[cfg(test)]
mod declared_names {
    use super::*;

    #[test]
    fn no_two_declared_tools_look_alike_to_the_model() {
        let names = TABLE
            .iter()
            .map(|r| r.0)
            .chain([crate::assistant::ask::ASK_USER]);
        let mut seen = std::collections::HashSet::new();
        for name in names {
            let shown = crate::claude::protocol::shown(name);
            assert!(seen.insert(shown), "{name}");
        }
    }
}
