//! Block type registry. Built-in and plugin block types register the same
//! way, as `Context` services, so dropping the `Registration` removes them
//! and the engine never tells the two apart (decisions.md, Plugin).

use std::path::Path;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::context::{Context, Registration};
use crate::store::copy_into;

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

fn builtins() -> Vec<BlockType> {
    let p = Port::new;
    [
        (
            "manual_input",
            vec![],
            vec![p("text", "text"), p("file", "file")],
            json!({}),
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
            json!({ "command": null, "timeout_s": crate::plugin::DEFAULT_TIMEOUT_S }),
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

// shortcut: the other built-in runners are stubs, each lands with its task (T13).
fn runner(kind: &'static str) -> Runner {
    match kind {
        // A source block hands what the trigger gave it on, unchanged.
        "manual_input" | "folder_watch" => Arc::new(|input| Ok(input.inputs.clone())),
        "process" => Arc::new(crate::plugin::run_process),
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
        "merge" => Arc::new(|input| {
            // Branch mode: the engine ran this job because every port has data.
            match input.config.get("mode").and_then(Value::as_str) {
                Some("branch") => Ok(Map::from_iter([(
                    "out".to_owned(),
                    Value::Object(input.inputs.clone()),
                )])),
                _ => Err("merge mode `gather` is not implemented yet".to_owned()),
            }
        }),
        _ => Arc::new(move |_| Err(format!("block type `{kind}` is not implemented yet"))),
    }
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
