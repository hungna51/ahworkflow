//! Cross-workflow calling (`run_workflow`), independent queue dispatch, `call_depth`,
//! idempotent `dispatch.json`, and source block `origin.json` handling (G11 B1).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::context::Context;
use crate::engine::VALUE;
use crate::events::{self, Event, EventKind};
use crate::model::{Block, Workflow, between_split_and_gather};
use crate::plugin;
use crate::registry::{self, BlockType, RunInput};
use crate::store::{Queue, copy_into, write_atomic};
use crate::types::PortTypes;

pub const SELF_WORKFLOW: &str = "__self__";
pub const DEFAULT_MAX_DEPTH: u64 = 20;
const QUEUE_MAX: usize = 10_000;

pub type CallFaultHook = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;
pub const FAULT_HOOK_KEY: &str = "calling.fault_hook";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DispatchRecord {
    pub target_wf: String,
    pub target_block: String,
    pub target_job: String,
    pub dispatched: bool,
}

fn call_depth_path(wf_dir: &Path, job: &str) -> PathBuf {
    wf_dir.join("runs").join(job).join("call_depth")
}

/// Returns the sequential call depth of `job` (`0` when not present or unparseable).
pub fn read_call_depth(wf_dir: &Path, job: &str) -> u64 {
    fs::read_to_string(call_depth_path(wf_dir, job))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn write_call_depth(wf_dir: &Path, job: &str, depth: u64) -> io::Result<()> {
    let path = call_depth_path(wf_dir, job);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_atomic(&path, depth.to_string().as_bytes())
}

/// Propagates `from_job`'s `call_depth` to a split child job `to_job` when non-zero.
pub fn copy_call_depth(wf_dir: &Path, from_job: &str, to_job: &str) -> io::Result<()> {
    let depth = read_call_depth(wf_dir, from_job);
    if depth > 0 {
        write_call_depth(wf_dir, to_job, depth)?;
    }
    Ok(())
}

/// For target blocks that declare input ports, lists every input port that receives no value
/// from this call (G11 item 42).
pub fn missing_target_inputs(
    target_ty: &BlockType,
    data_port: &str,
    files_port: &str,
    has_data: bool,
    has_files: bool,
) -> Vec<String> {
    if target_ty.inputs.is_empty() {
        return Vec::new();
    }
    target_ty
        .inputs
        .iter()
        .filter(|p| {
            let gets_data = p.name == data_port && has_data;
            let gets_files = p.name == files_port && has_files;
            !(gets_data || gets_files)
        })
        .map(|p| p.name.clone())
        .collect()
}

fn fault(ctx: &Context, point: &str) -> Result<(), String> {
    if let Some(hook) = ctx.service::<CallFaultHook>(FAULT_HOOK_KEY) {
        hook(point)?;
    }
    Ok(())
}

fn safe_folder_name(raw: &str) -> bool {
    let mut comps = Path::new(raw).components();
    !raw.is_empty()
        && !raw.contains(['/', '\\', ':'])
        && !raw.contains("..")
        && matches!(comps.next(), Some(Component::Normal(_)))
        && comps.next().is_none()
}

fn collect_input_files(files_input: Option<&Value>) -> Result<Vec<PathBuf>, String> {
    let Some(val) = files_input else {
        return Ok(Vec::new());
    };
    let Some(raw) = val.as_str() else {
        return Err("cổng `files` không hợp lệ".to_owned());
    };
    let path = Path::new(raw);
    if path.is_file() {
        return Ok(vec![path.to_owned()]);
    }
    if !path.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(path).map_err(|e| format!("không đọc được tệp vào: {e}"))?
    {
        let p = entry
            .map_err(|e| format!("không đọc được tệp vào: {e}"))?
            .path();
        if p.is_file() {
            out.push(p);
        }
    }
    out.sort();
    Ok(out)
}

fn out_map(target_wf: &str, target_block: &str, target_job: &str) -> Map<String, Value> {
    Map::from_iter([(
        "out".to_owned(),
        json!({
            "workflow": target_wf,
            "block": target_block,
            "job": target_job,
        }),
    )])
}

pub(crate) fn run(ctx: &Context, input: &RunInput) -> Result<Map<String, Value>, String> {
    let caller_wf_dir = input
        .workspace
        .ancestors()
        .nth(3)
        .ok_or_else(|| "không xác định được thư mục workflow gọi".to_owned())?;
    let caller_wf_name = caller_wf_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_owned();
    let caller_block = input
        .workspace
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_owned();

    let caller_depth = read_call_depth(caller_wf_dir, input.job);
    let max_depth = input
        .config
        .get("max_depth")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_MAX_DEPTH);
    if caller_depth >= max_depth {
        return Err(format!("đã đạt giới hạn gọi nối tiếp ({max_depth})"));
    }

    let wf_cfg = input
        .config
        .get("workflow")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if wf_cfg.is_empty() {
        return Err("chưa chọn workflow đích".to_owned());
    }
    let block_cfg = input
        .config
        .get("block")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if block_cfg.is_empty() {
        return Err("chưa chọn module đích".to_owned());
    }

    let (target_wf_dir, target_wf_name) = if wf_cfg == SELF_WORKFLOW {
        (caller_wf_dir.to_owned(), caller_wf_name.clone())
    } else {
        if !safe_folder_name(wf_cfg) {
            return Err(format!("tên workflow đích `{wf_cfg}` không hợp lệ"));
        }
        let parent = caller_wf_dir
            .parent()
            .ok_or_else(|| "không xác định được thư mục chứa workflow đích".to_owned())?;
        (parent.join(wf_cfg), wf_cfg.to_owned())
    };

    if !target_wf_dir.join("workflow.json").is_file() {
        return Err(format!("workflow đích `{target_wf_name}` không tồn tại"));
    }
    let target_wf = Workflow::load(&target_wf_dir)
        .map_err(|e| format!("không đọc được workflow đích `{target_wf_name}`: {e}"))?;
    target_wf
        .validate(&PortTypes::default())
        .map_err(|e| format!("workflow đích `{target_wf_name}` không hợp lệ: {e}"))?;

    let target_block: &Block = target_wf
        .blocks
        .iter()
        .find(|b| b.id == block_cfg)
        .ok_or_else(|| {
            format!("không tìm thấy module đích `{block_cfg}` trong workflow `{target_wf_name}`")
        })?;
    let target_ty = registry::get(ctx, &target_block.kind).ok_or_else(|| {
        format!(
            "loại module `{}` của `{block_cfg}` chưa được đăng ký",
            target_block.kind
        )
    })?;

    if let Some((split_id, gather_id)) = between_split_and_gather(&target_wf, &target_block.id) {
        return Err(format!(
            "module đích `{block_cfg}` nằm giữa `{split_id}` và merge gather `{gather_id}`"
        ));
    }

    let data_port = input
        .config
        .get("data_port")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let files_port = input
        .config
        .get("files_port")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();

    let selectable = if target_ty.inputs.is_empty() {
        &target_ty.outputs
    } else {
        &target_ty.inputs
    };

    if !data_port.is_empty() {
        let Some(p) = selectable.iter().find(|p| p.name == data_port) else {
            return Err(format!(
                "cổng nhận dữ liệu `{data_port}` không hợp lệ trên module `{block_cfg}`"
            ));
        };
        if !matches!(p.ty.as_str(), "json" | "text") {
            return Err(format!(
                "cổng `{data_port}` mang kiểu `{}`, không phải `json` hoặc `text`",
                p.ty
            ));
        }
        if p.ty == "text"
            && let Some(val) = input.inputs.get("data")
            && !val.is_string()
        {
            return Err(format!(
                "cổng `{data_port}` kiểu chữ chỉ nhận chuỗi, không nhận kiểu JSON khác"
            ));
        }
    }
    if !files_port.is_empty() {
        let Some(p) = selectable.iter().find(|p| p.name == files_port) else {
            return Err(format!(
                "cổng nhận tệp `{files_port}` không hợp lệ trên module `{block_cfg}`"
            ));
        };
        if matches!(p.ty.as_str(), "json" | "text") {
            return Err(format!(
                "cổng `{files_port}` mang kiểu `{}`, không phải cổng tệp",
                p.ty
            ));
        }
    }

    let files_list = collect_input_files(input.inputs.get("files"))?;
    let missing = missing_target_inputs(
        &target_ty,
        data_port,
        files_port,
        input.inputs.contains_key("data"),
        !files_list.is_empty(),
    );
    if !missing.is_empty() {
        return Err(format!(
            "module đích `{block_cfg}` thiếu giá trị cho cổng vào: {}",
            missing.join(", ")
        ));
    }

    let dispatch_path = input.workspace.join("dispatch.json");
    let existing: Option<DispatchRecord> = fs::read(&dispatch_path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());

    let mut rec = match existing {
        Some(prev) if prev.target_wf == target_wf_name && prev.target_block == target_block.id => {
            if prev.dispatched {
                return Ok(out_map(&target_wf_name, &target_block.id, &prev.target_job));
            }
            prev
        }
        _ => DispatchRecord {
            target_wf: target_wf_name.clone(),
            target_block: target_block.id.clone(),
            target_job: ulid::Ulid::generate().to_string(),
            dispatched: false,
        },
    };
    write_atomic(
        &dispatch_path,
        &serde_json::to_vec(&rec).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let target_job = rec.target_job.clone();
    let is_source = plugin::block_meta(ctx, &target_block.kind).filter(|m| m.source);
    let q = Queue::open(&target_wf_dir, &target_block.id).map_err(|e| e.to_string())?;
    let done = target_wf_dir
        .join("workspaces")
        .join(&target_block.id)
        .join(&target_job)
        .join("done.json")
        .exists();
    let queued = q
        .jobs()
        .map_err(|e| e.to_string())?
        .iter()
        .any(|j| j == &target_job);
    let inflight = q
        .inflight()
        .map_err(|e| e.to_string())?
        .iter()
        .any(|j| j == &target_job);

    if !done && !queued && !inflight {
        if is_source.is_some() {
            let waiting = fs::read_dir(target_wf_dir.join("state/queues").join(&target_block.id))
                .map_or(0, Iterator::count);
            if waiting >= QUEUE_MAX {
                return Err("hàng đợi đầy".to_owned());
            }
        }

        let runs_dir = target_wf_dir.join("runs").join(&target_job);
        fs::create_dir_all(&runs_dir).map_err(|e| e.to_string())?;
        write_atomic(
            &runs_dir.join("revision"),
            target_wf.revision.to_string().as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        write_call_depth(&target_wf_dir, &target_job, caller_depth + 1)
            .map_err(|e| e.to_string())?;

        let inbox = target_wf_dir
            .join("workspaces")
            .join(&target_block.id)
            .join(&target_job)
            .join("in");
        let _ = fs::remove_dir_all(&inbox);
        fs::create_dir_all(&inbox).map_err(|e| e.to_string())?;

        if !data_port.is_empty()
            && let Some(val) = input.inputs.get("data")
        {
            let dir = inbox.join(data_port);
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let bytes = serde_json::to_vec(val).map_err(|e| e.to_string())?;
            write_atomic(&dir.join(VALUE), &bytes).map_err(|e| e.to_string())?;
        }
        if !files_port.is_empty() && !files_list.is_empty() {
            let dir = inbox.join(files_port);
            for file in &files_list {
                copy_into(file, &dir).map_err(|e| e.to_string())?;
            }
        }

        if let Some(meta) = is_source {
            let origin = json!({
                "block": target_block.id,
                "plugin": meta.plugin,
            });
            write_atomic(&runs_dir.join("origin.json"), origin.to_string().as_bytes())
                .map_err(|e| e.to_string())?;
        }

        fault(ctx, "before_enqueue")?;

        q.push(&target_job, b"{}").map_err(|e| e.to_string())?;
        events::record(
            ctx,
            &target_wf_dir,
            &Event::now(&target_job, &target_block.id, EventKind::Queued),
        )
        .map_err(|e| e.to_string())?;
        events::record(
            ctx,
            &target_wf_dir,
            &Event::now(
                &target_job,
                &target_block.id,
                EventKind::CalledBy {
                    caller_workflow: caller_wf_name,
                    caller_block,
                    caller_job: input.job.to_owned(),
                },
            ),
        )
        .map_err(|e| e.to_string())?;
    }

    rec.dispatched = true;
    write_atomic(
        &dispatch_path,
        &serde_json::to_vec(&rec).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    events::record(
        ctx,
        caller_wf_dir,
        &Event::now(
            input.job,
            "",
            EventKind::CalledWorkflow {
                target_workflow: target_wf_name.clone(),
                target_block: target_block.id.clone(),
                target_job: target_job.clone(),
            },
        ),
    )
    .map_err(|e| e.to_string())?;

    fault(ctx, "after_dispatch")?;

    Ok(out_map(&target_wf_name, &target_block.id, &target_job))
}
