//! Block type registry. Built-in and plugin block types register the same
//! way, as `Context` services, so dropping the `Registration` removes them
//! and the engine never tells the two apart (decisions.md, Plugin).

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::context::{Context, Registration};
use crate::store::{copy_into, write_atomic};

const KEY_PREFIX: &str = "block_type:";

/// A named, typed port of a block type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub ty: String,
}

impl Port {
    pub fn new(name: &str, ty: &str) -> Self {
        Self {
            name: name.to_owned(),
            ty: ty.to_owned(),
        }
    }
}

/// What a block receives for one job.
pub struct RunInput<'a> {
    pub job: &'a str,
    /// `workspaces/<block>/<job>/`, the working directory of the run.
    pub workspace: &'a Path,
    pub config: &'a Map<String, Value>,
    /// Port name to a path or a json value.
    pub inputs: &'a Map<String, Value>,
}

/// Runs one job; returns port name to a path or a json value.
pub type Runner = Arc<dyn Fn(&RunInput) -> Result<Map<String, Value>, String> + Send + Sync>;

/// Describes a block type: its ports, its config keys with defaults
/// (`null` = required, no default), and how to run it.
pub struct BlockType {
    pub kind: String,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    pub config: Map<String, Value>,
    pub run: Runner,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DuplicateKind(pub String);

impl std::fmt::Display for DuplicateKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "block type `{}` is already registered", self.0)
    }
}

impl std::error::Error for DuplicateKind {}

/// Registers `ty`; dropping the returned `Registration` unregisters it.
pub fn register(ctx: &Context, ty: BlockType) -> Result<Registration, DuplicateKind> {
    let kind = ty.kind.clone();
    ctx.provide_new(&format!("{KEY_PREFIX}{kind}"), ty)
        .ok_or(DuplicateKind(kind))
}

/// The registered block type `kind`.
pub fn get(ctx: &Context, kind: &str) -> Option<Arc<BlockType>> {
    ctx.service(&format!("{KEY_PREFIX}{kind}"))
}

/// Every registered block type kind, sorted.
pub fn kinds(ctx: &Context) -> Vec<String> {
    ctx.service_keys(KEY_PREFIX)
        .into_iter()
        .map(|k| k[KEY_PREFIX.len()..].to_owned())
        .collect()
}

/// Registers the G1 built-in block types (decisions.md, Q33).
pub fn register_builtins(ctx: &Context) -> Result<Vec<Registration>, DuplicateKind> {
    builtins().into_iter().map(|ty| register(ctx, ty)).collect()
}

/// Registers the `approval` block type (G3). Kept apart from `register_builtins`,
/// which lists the G1 set that the locked tests count; the engine registers both.
pub fn register_approval(ctx: &Context) -> Result<Registration, DuplicateKind> {
    let mut config = Map::new();
    config.insert(
        "prompt".to_owned(),
        json!("Xem dữ liệu rồi chọn Duyệt hoặc Từ chối"),
    );
    register(
        ctx,
        BlockType {
            kind: "approval".to_owned(),
            inputs: vec![Port::new("in", "json")],
            outputs: vec![Port::new("approved", "json"), Port::new("rejected", "json")],
            config,
            // The engine parks the job here and never runs it; a person decides.
            run: Arc::new(|_| Err("an approval block is decided by a person, not run".to_owned())),
        },
    )
}

/// Registers the `run_workflow` block type (G11): a job at it makes a job at a module of another
/// workflow and goes on. Apart from `register_builtins` for the same reason as `approval`.
pub fn register_run_workflow(ctx: &Context) -> Result<Registration, DuplicateKind> {
    let weak = ctx.downgrade();
    register(
        ctx,
        BlockType {
            kind: "run_workflow".to_owned(),
            inputs: vec![Port::new("data", "json"), Port::new("files", "file")],
            outputs: vec![Port::new("out", "json")],
            config: json!({
                "workflow": "",
                "block": "",
                "data_port": "",
                "files_port": "",
                "max_depth": crate::engine::calling::MAX_DEPTH,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
            run: Arc::new(move |input| {
                let ctx = weak
                    .upgrade()
                    .ok_or_else(|| "the host is gone".to_owned())?;
                crate::engine::calling::run(&ctx, input)
            }),
        },
    )
}

/// Registers the `ai` block type (G4 T8): one `in`, one `out`, run by the agent loop of `ai`.
pub fn register_ai(ctx: &Context) -> Result<Registration, DuplicateKind> {
    register(
        ctx,
        BlockType {
            kind: "ai".to_owned(),
            inputs: vec![Port::new("in", "json")],
            outputs: vec![Port::new("out", "json")],
            config: json!({
                "model": null,
                "prompt": null,
                "skills": [],
                "tools": [],
                "allow_irreversible": [],
                "max_steps": 20,
                "timeout_s": 600,
                "retry": 0,
                "keep": false,
                "keep_hours": 8,
                "keepwarm": false,
                "keepwarm_cap_usd": 0.5,
                "keepwarm_breakeven": true,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
            run: crate::ai::runner(ctx),
        },
    )
}

/// Registers the `end_conversation` block type (G12 item 52): one `in`, one `out`, config `target`
/// (an `ai` block of the workflow) and `key`. Kept apart from `register_builtins`, which the
/// locked tests count; it goes where `register_ai` goes.
pub fn register_end_conversation(ctx: &Context) -> Result<Registration, DuplicateKind> {
    register(
        ctx,
        BlockType {
            kind: "end_conversation".to_owned(),
            inputs: vec![Port::new("in", "json")],
            outputs: vec![Port::new("out", "json")],
            config: json!({ "target": null, "key": null })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            run: crate::ai::end::runner(ctx),
        },
    )
}

fn builtins() -> Vec<BlockType> {
    let p = Port::new;
    [
        (
            "manual_input",
            vec![],
            vec![p("text", "text"), p("file", "file")],
            json!({ "files_per_job": "each" }),
        ),
        (
            "folder_watch",
            vec![],
            vec![p("file", "file")],
            json!({ "path": null, "settle_ms": 2000 }),
        ),
        (
            "process",
            vec![p("in", "json")],
            vec![p("out", "json")],
            json!({ "command": null, "timeout_s": crate::plugin::DEFAULT_TIMEOUT_S, "env": {} }),
        ),
        (
            "if",
            vec![p("in", "json")],
            vec![p("true", "json"), p("false", "json")],
            json!({ "expr": null }),
        ),
        (
            "split",
            vec![p("in", "json")],
            vec![p("item", "json")],
            json!({}),
        ),
        (
            "merge",
            vec![p("a", "json"), p("b", "json")],
            vec![p("out", "json")],
            json!({ "mode": "branch" }),
        ),
        (
            "write_files",
            vec![p("in", "file")],
            vec![],
            json!({ "dir": null }),
        ),
    ]
    .into_iter()
    .map(|(kind, inputs, outputs, config)| BlockType {
        kind: kind.to_owned(),
        inputs,
        outputs,
        config: match config {
            Value::Object(m) => m,
            _ => unreachable!("built-in config is a json object"),
        },
        run: runner(kind),
    })
    .collect()
}

// Every built-in kind has a runner; the last arm only catches a kind this list lacks.
fn runner(kind: &'static str) -> Runner {
    match kind {
        // A source block hands what the trigger gave it on, unchanged.
        "manual_input" | "folder_watch" => Arc::new(|input| Ok(input.inputs.clone())),
        "process" => Arc::new(crate::plugin::run_process),
        // The engine parks the job at this block and never runs it (G3).
        "approval" => {
            Arc::new(|_| Err("an approval block is decided by a person, not run".to_owned()))
        }
        "write_files" => Arc::new(|input| {
            let src = input.inputs.get("in").and_then(Value::as_str);
            let dir = input.config.get("dir").and_then(Value::as_str);
            let (Some(src), Some(dir)) = (src, dir) else {
                return Err("write_files needs an `in` input and a `dir` config".to_owned());
            };
            copy_into(Path::new(src), Path::new(dir))
                .map_err(|e| format!("cannot write to {dir}: {e}"))?;
            Ok(Map::new())
        }),
        "if" => Arc::new(|input| {
            let program = compile_expr(input.config.get("expr").unwrap_or(&Value::Null))?;
            let data = input.inputs.get("in").cloned().unwrap_or(Value::Null);
            let mut files = Vec::new();
            file_names(&input.workspace.join("in"), &mut files)
                .map_err(|e| format!("cannot list the job's files: {e}"))?;
            files.sort();
            let mut ctx = cel::Context::default();
            ctx.add_variable("data", &data).map_err(|e| e.to_string())?;
            ctx.add_variable("files", &files)
                .map_err(|e| e.to_string())?;
            let port = match program.execute(&ctx).map_err(|e| e.to_string())? {
                cel::Value::Bool(true) => "true",
                cel::Value::Bool(false) => "false",
                v => return Err(format!("expression gave {v:?}, not a bool")),
            };
            Ok(Map::from_iter([(port.to_owned(), data)]))
        }),
        "split" => Arc::new(split_items),
        "merge" => Arc::new(|input| {
            // The engine ran this job because every port (branch) or every
            // child job (gather) has data.
            let out = match input.config.get("mode").and_then(Value::as_str) {
                Some("branch") => Value::Object(input.inputs.clone()),
                Some("gather") => Value::Array(gathered(&input.workspace.join("gather"))?),
                mode => return Err(format!("unknown merge mode {mode:?}")),
            };
            Ok(Map::from_iter([("out".to_owned(), out)]))
        }),
        _ => Arc::new(move |_| Err(format!("block type `{kind}` is not implemented yet"))),
    }
}

/// Cuts the `in` list into `items/<n>/` (n from 1), laid out like a port
/// directory so the engine can hand each one to a child job as it is. The
/// list is a json array, or a folder whose files go in name order.
fn split_items(input: &RunInput) -> Result<Map<String, Value>, String> {
    let items = input.workspace.join("items");
    let fail = |e: std::io::Error| format!("cannot write the child jobs: {e}");
    match std::fs::remove_dir_all(&items) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(fail(e)),
        _ => {}
    }
    std::fs::create_dir_all(&items).map_err(fail)?;
    let data = input.inputs.get("in");
    // `ahw trigger --text` gives the array as a json string.
    let list = match data {
        Some(Value::Array(a)) => Some(a.clone()),
        Some(Value::String(s)) => serde_json::from_str::<Vec<Value>>(s).ok(),
        _ => None,
    };
    if let Some(list) = list {
        for (i, v) in list.iter().enumerate() {
            let bytes = serde_json::to_vec(v).map_err(|e| e.to_string())?;
            let dir = items.join((i + 1).to_string());
            std::fs::create_dir_all(&dir).map_err(fail)?;
            write_atomic(&dir.join(crate::engine::VALUE), &bytes).map_err(fail)?;
        }
        write_count(&items, list.len())?;
        return Ok(Map::new());
    }
    let dir = data.and_then(Value::as_str).map(Path::new);
    let Some(dir) = dir.filter(|d| d.is_dir()) else {
        return Err("split needs a json array or a folder as `in`".to_owned());
    };
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .and_then(|rd| {
            rd.map(|e| e.map(|e| e.path()))
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
    files.retain(|p| p.is_file());
    files.sort();
    for (i, f) in files.iter().enumerate() {
        copy_into(f, &items.join((i + 1).to_string())).map_err(fail)?;
    }
    write_count(&items, files.len())?;
    Ok(Map::new())
}

/// `items/count` says the split finished and how many items it made; the
/// engine reads it again if it delivers a second time after a kill.
fn write_count(items: &Path, n: usize) -> Result<(), String> {
    write_atomic(&items.join("count"), n.to_string().as_bytes())
        .map_err(|e| format!("cannot write the child jobs: {e}"))
}

/// What the children left in `gather/<n>/`, in child order: the json value,
/// or the path of the directory for files.
fn gathered(dir: &Path) -> Result<Vec<Value>, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(Vec::new());
    };
    let mut parts: Vec<(u64, std::path::PathBuf)> = entries
        .filter_map(|e| {
            let p = e.ok()?.path();
            Some((p.file_name()?.to_str()?.parse().ok()?, p))
        })
        .collect();
    parts.sort();
    parts
        .into_iter()
        .map(|(_, p)| match std::fs::read(p.join(crate::engine::VALUE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(_) => Ok(Value::String(p.to_string_lossy().into_owned())),
        })
        .collect()
}

/// What a path config points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    File,
    Dir,
}

/// The input kind of a config field; decides the form control and the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    /// A string, or a list of strings (a `command` with its args).
    Text,
    Number,
    Bool,
    /// One of the listed values.
    Choice(Vec<String>),
    Path(PathKind),
    /// A CEL expression, checked with `compile_expr`.
    Expr,
    /// A json object of strings, such as the environment of a tool.
    Map,
    /// The id of a model listed in `models.json`.
    Model,
    /// A list of strings chosen from a set that exists elsewhere (skills, tools).
    List,
}

/// One config entry of a block type, described well enough to build a form.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigField {
    pub key: String,
    pub label: String,
    pub help: String,
    pub kind: FieldKind,
    pub default: Value,
    pub required: bool,
}

/// A config value that fails its field; the message names the key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("config `{key}`: {reason}")]
pub struct FieldError {
    pub key: String,
    pub reason: String,
}

/// Key to default value; `null` for a required field (no default).
pub fn defaults(fields: &[ConfigField]) -> Map<String, Value> {
    fields
        .iter()
        .map(|f| {
            let v = if f.required {
                Value::Null
            } else {
                f.default.clone()
            };
            (f.key.clone(), v)
        })
        .collect()
}

impl ConfigField {
    /// Checks `value` against this field's kind. Empty (`null` or `""`) fails
    /// only a required field.
    pub fn validate(&self, value: &Value) -> Result<(), FieldError> {
        let fail = |reason: &str| FieldError {
            key: self.key.clone(),
            reason: reason.to_owned(),
        };
        if value.is_null() || value.as_str() == Some("") {
            return if self.required {
                Err(fail("is required"))
            } else {
                Ok(())
            };
        }
        let ok = match &self.kind {
            FieldKind::Number => value.is_number(),
            FieldKind::Bool => value.is_boolean(),
            // A list of strings is text too: `command` is program plus args.
            FieldKind::Text => {
                value.is_string()
                    || value
                        .as_array()
                        .is_some_and(|a| a.iter().all(Value::is_string))
            }
            FieldKind::Path(_) => value.is_string(),
            FieldKind::Map => value
                .as_object()
                .is_some_and(|m| m.values().all(Value::is_string)),
            FieldKind::Model => value.is_string(),
            FieldKind::List => value
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_string)),
            FieldKind::Choice(opts) => value.as_str().is_some_and(|s| opts.iter().any(|o| o == s)),
            FieldKind::Expr => return compile_expr(value).map(drop).map_err(|e| fail(&e)),
        };
        if ok {
            Ok(())
        } else {
            Err(fail("has the wrong kind of value"))
        }
    }
}

impl BlockType {
    /// The type's config described for a form: each key's Vietnamese label,
    /// help and kind, the type's value as default, and `null` as required.
    pub fn fields(&self) -> Vec<ConfigField> {
        self.config
            .iter()
            .map(|(key, default)| {
                let (label, help, kind) = describe(&self.kind, key, default);
                ConfigField {
                    key: key.clone(),
                    label: label.to_owned(),
                    help: help.to_owned(),
                    kind,
                    default: default.clone(),
                    required: default.is_null(),
                }
            })
            .collect()
    }
}

// shortcut: described by key, so every type (plugins too) shares one meaning
// per key; store fields per type once a plugin declares its own.
fn describe<'a>(block: &str, key: &'a str, default: &Value) -> (&'a str, &'a str, FieldKind) {
    if block == "end_conversation" {
        match key {
            "target" => {
                return (
                    "Module AI đích",
                    "Module ai của workflow này có hội thoại cần kết thúc",
                    FieldKind::Text,
                );
            }
            "key" => {
                return (
                    "Khóa hội thoại",
                    "Khóa của hội thoại cần kết thúc; dùng được {{in.tên-cổng}}",
                    FieldKind::Text,
                );
            }
            _ => {}
        }
    }
    if block == "ai" {
        // Keys the `ai` block means differently from the others, or only it has.
        match key {
            "model" => {
                return (
                    "Model",
                    "Chọn một model đã khai báo ở Cài đặt › Model và API",
                    FieldKind::Model,
                );
            }
            "prompt" => {
                return (
                    "Lời nhắc",
                    "Yêu cầu gửi cho model; dùng {{in.tên-cổng}} để đưa dữ liệu của job vào",
                    FieldKind::Text,
                );
            }
            "skills" => {
                return (
                    "Skill",
                    "Thư mục skill ghép vào lời nhắc hệ thống, theo thứ tự chọn",
                    FieldKind::List,
                );
            }
            "tools" => return ("Công cụ", "Công cụ model được phép gọi", FieldKind::List),
            "allow_irreversible" => {
                return (
                    "Cho phép công cụ không hoàn tác",
                    "Chỉ các công cụ liệt kê ở đây mới được chạy dù không hoàn tác được",
                    FieldKind::List,
                );
            }
            "max_steps" => {
                return (
                    "Số bước tối đa",
                    "Quá số bước này khối báo lỗi",
                    FieldKind::Number,
                );
            }
            "keep" => {
                return (
                    "Giữ hội thoại",
                    "Job có cùng khóa nối tiếp hội thoại của nhau; tắt thì mỗi job bắt đầu từ đầu",
                    FieldKind::Bool,
                );
            }
            "keep_key" => {
                return (
                    "Khóa hội thoại",
                    "Job có cùng khóa nối tiếp hội thoại của nhau. Để trống thì mỗi job bắt đầu từ đầu.",
                    FieldKind::Text,
                );
            }
            "keep_hours" => {
                return (
                    "Giữ trong (giờ)",
                    "Số nguyên từ 1 đến 72; tính từ lượt gần nhất",
                    FieldKind::Number,
                );
            }
            "keepwarm" => {
                return (
                    "Giữ ấm",
                    "Gửi ping định kỳ để bộ nhớ đệm không nguội trong lúc chờ; chỉ có tác dụng khi Giữ hội thoại bật",
                    FieldKind::Bool,
                );
            }
            "keepwarm_cap_usd" => {
                return (
                    "Trần chi phí ping (USD)",
                    "Một lần giữ ấm dừng khi tiền ping sắp vượt mức này; 0 là không ping",
                    FieldKind::Number,
                );
            }
            "keepwarm_breakeven" => {
                return (
                    "Dừng khi giữ ấm không còn rẻ hơn ghi lại",
                    "Bật thì lần giữ ấm dừng khi tiền ping sắp vượt giá một lần ghi lại bộ nhớ đệm nguội",
                    FieldKind::Bool,
                );
            }
            _ => {}
        }
    }
    let choice = |opts: &[&str]| FieldKind::Choice(opts.iter().map(|s| (*s).to_owned()).collect());
    match key {
        "files_per_job" => (
            "Số file mỗi job",
            "each: mỗi file một job; all: tất cả file cùng một job",
            choice(&["each", "all"]),
        ),
        "path" => (
            "Thư mục theo dõi",
            "File mới trong thư mục này thành job",
            FieldKind::Path(PathKind::Dir),
        ),
        "settle_ms" => (
            "Chờ file ổn định (ms)",
            "File không đổi trong khoảng này mới được nhận",
            FieldKind::Number,
        ),
        "command" => (
            "Lệnh chạy",
            "Chương trình và tham số; nhận job qua stdin. Dùng {{in.tên-cổng}} để đưa dữ liệu của job vào tham số",
            FieldKind::Text,
        ),
        "env" => (
            "Biến môi trường",
            "Đối tượng json tên → giá trị; giá trị dùng được {{in.tên-cổng}}",
            FieldKind::Map,
        ),
        "prompt" => (
            "Lời nhắc cho người duyệt",
            "Hiện cạnh job đang chờ để người duyệt biết cần xem gì",
            FieldKind::Text,
        ),
        "timeout_s" => (
            "Thời gian tối đa (giây)",
            "Chạy quá thời gian này thì khối báo lỗi",
            FieldKind::Number,
        ),
        "retry" => (
            "Số lần thử lại",
            "Thử chạy lại khối chừng này lần nếu gặp lỗi",
            FieldKind::Number,
        ),
        "max_in_flight" => (
            "Số job chạy cùng lúc tối đa",
            "Job tạo tại module này chờ trong hàng đợi khi đã có chừng này job đang chạy",
            FieldKind::Number,
        ),
        "expr" => (
            "Biểu thức điều kiện",
            "Biểu thức CEL trên `data` và `files`; đúng thì ra cổng true",
            FieldKind::Expr,
        ),
        "mode" => (
            "Cách gộp",
            "branch: chờ đủ các cổng; gather: gom các job con",
            choice(&["branch", "gather"]),
        ),
        "dir" => (
            "Thư mục ghi ra",
            "File vào khối được chép vào thư mục này",
            FieldKind::Path(PathKind::Dir),
        ),
        // A key only a plugin declares: its default says what it holds (G7 item 36).
        _ => {
            let kind = match default {
                Value::Number(_) => FieldKind::Number,
                Value::Bool(_) => FieldKind::Bool,
                _ => FieldKind::Text,
            };
            (key, "", kind)
        }
    }
}

/// The optional engine-level `retry` field, kept outside built-in `BlockType::config` defaults
/// where locked tests fix the exact keys of `process`.
pub fn retry_field() -> ConfigField {
    let (label, help, kind) = describe("", "retry", &Value::Null);
    ConfigField {
        key: "retry".to_owned(),
        label: label.to_owned(),
        help: help.to_owned(),
        kind,
        default: json!(0),
        required: false,
    }
}

/// The `keep_key` cell of an `ai` block (G12 item 2). It is kept out of `BlockType::config`
/// because the engine refuses a config value that is empty, and an empty key is allowed.
pub fn keep_key_field() -> ConfigField {
    let (label, help, kind) = describe("ai", "keep_key", &Value::Null);
    ConfigField {
        key: "keep_key".to_owned(),
        label: label.to_owned(),
        help: help.to_owned(),
        kind,
        default: json!(""),
        required: false,
    }
}

/// `keep_hours` of an `ai` block is a whole number from 1 to 72 (G12 item 4).
pub fn validate_keep(config: &Map<String, Value>) -> Result<(), FieldError> {
    let Some(hours) = config.get("keep_hours").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    match hours.as_u64() {
        Some(1..=72) => Ok(()),
        _ => Err(FieldError {
            key: "keep_hours".to_owned(),
            reason: "must be a whole number from 1 to 72".to_owned(),
        }),
    }
}

/// Checks every field of `fields` against its value in `config`; a key
/// missing from `config` counts as empty. The first failure wins.
pub fn validate_config(
    fields: &[ConfigField],
    config: &Map<String, Value>,
) -> Result<(), FieldError> {
    fields
        .iter()
        .try_for_each(|f| f.validate(config.get(&f.key).unwrap_or(&Value::Null)))
}

/// Compiles the `expr` config of an `if` block.
pub fn compile_expr(expr: &Value) -> Result<cel::Program, String> {
    let s = expr.as_str().ok_or("`expr` must be a string")?;
    cel::Program::compile(s).map_err(|e| e.to_string())
}

/// Names of the files under `dir`, skipping the `value.json` of value ports.
fn file_names(dir: &Path, names: &mut Vec<String>) -> std::io::Result<()> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for e in entries {
        let p = e?.path();
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if p.is_dir() {
            file_names(&p, names)?;
        } else if name != "value.json" {
            names.push(name.into_owned());
        }
    }
    Ok(())
}
