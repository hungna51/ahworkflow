//! The `run_workflow` module (G11): a job at one module makes a job at a module of another
//! workflow (or the same one) and goes on without waiting for it. The called workflow's
//! engine is not asked: its folder is read and its queue is written the way `Engine::trigger`
//! does, but with no engine lock and none of the checks of `trigger` (spec items 17, 24, N3).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::VALUE;
use super::sourcing::QUEUE_MAX;
use crate::context::Context;
use crate::events::{self, Event, EventKind};
use crate::model::{self, Workflow};
use crate::plugin;
use crate::registry::{self, RunInput};
use crate::store::{Queue, copy_into, write_atomic};

/// The value of `workflow` that means the workflow the call is in.
pub const SELF: &str = "__self__";
/// Calls one after another that a job may make, unless the module says otherwise.
pub const MAX_DEPTH: u64 = 20;

/// `<caller workspace>/dispatch.json`: the job a call made, written before the job exists and
/// marked once it is queued, so a call run again after a crash makes no second job (item 32).
#[derive(Serialize, Deserialize)]
struct Dispatch {
    target_dir: PathBuf,
    target_block: String,
    target_job: String,
    dispatched: bool,
}

/// How many calls deep `job` of the workflow in `dir` is (`runs/<job>/call_depth`).
fn depth_of(dir: &Path, job: &str) -> u64 {
    let text = fs::read_to_string(dir.join("runs").join(job).join("call_depth"));
    text.ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// A child job of a split goes on at its parent's depth (item 27).
pub(super) fn inherit_depth(dir: &Path, parent: &str, child: &str) -> std::io::Result<()> {
    let from = dir.join("runs").join(parent).join("call_depth");
    let Ok(depth) = fs::read(from) else {
        return Ok(());
    };
    let to = dir.join("runs").join(child);
    fs::create_dir_all(&to)?;
    write_atomic(&to.join("call_depth"), &depth)?;
    Ok(())
}

fn answer(workflow: &str, block: &str, job: &str) -> Map<String, Value> {
    let out = json!({ "workflow": workflow, "block": block, "job": job });
    Map::from_iter([("out".to_owned(), out)])
}

/// Runs the module for one job. Every error is the reason no job was made.
pub(crate) fn run(ctx: &Context, input: &RunInput) -> Result<Map<String, Value>, String> {
    let io = |e: std::io::Error| e.to_string();
    let ws = input.workspace;
    let caller_dir = ws
        .ancestors()
        .nth(3)
        .ok_or("không tìm thấy thư mục workflow gọi")?;
    let caller_block = (ws.parent().and_then(Path::file_name))
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let text = |k: &str| {
        input
            .config
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let (workflow, block) = (text("workflow"), text("block"));
    let (data_port, files_port) = (text("data_port"), text("files_port"));
    let max_depth = (input.config.get("max_depth"))
        .and_then(Value::as_u64)
        .unwrap_or(MAX_DEPTH);

    let depth = depth_of(caller_dir, input.job);
    if depth >= max_depth {
        return Err(format!(
            "đã gọi nối tiếp {depth} lần, tới giới hạn {max_depth} (Số lần gọi nối tiếp tối đa)"
        ));
    }
    let target_dir = if workflow == SELF {
        caller_dir.to_owned()
    } else if workflow.is_empty() || workflow.contains(['/', '\\']) || workflow.contains("..") {
        return Err(format!("tên workflow `{workflow}` không hợp lệ"));
    } else {
        (caller_dir
            .parent()
            .ok_or("workflow gọi không nằm trong thư mục gốc")?)
        .join(workflow)
    };
    let record_path = ws.join("dispatch.json");
    let prior: Option<Dispatch> =
        (fs::read(&record_path).ok()).and_then(|b| serde_json::from_slice(&b).ok());
    let prior = prior.filter(|d| d.target_dir == target_dir && d.target_block == block);
    if let Some(d) = prior.as_ref().filter(|d| d.dispatched) {
        return Ok(answer(workflow, block, &d.target_job));
    }

    if !target_dir.join("workflow.json").is_file() {
        return Err(format!("không tìm thấy workflow `{workflow}`"));
    }
    let wf = Workflow::load(&target_dir)
        .map_err(|e| format!("không đọc được workflow `{workflow}`: {e}"))?;
    let b = (wf.blocks.iter().find(|b| b.id == block))
        .ok_or_else(|| format!("module `{block}` không còn trong workflow `{workflow}`"))?;
    if registry::get(ctx, &b.kind).is_none() {
        return Err(format!("loại module `{}` của `{block}` không có", b.kind));
    }
    // Item 7: a module with no input ports is fed through its output ports.
    let ports = if b.inputs.is_empty() {
        &b.outputs
    } else {
        &b.inputs
    };
    let port = |name: &str| ports.iter().find(|p| p.name == name);
    let data = input.inputs.get("data");
    let files = input
        .inputs
        .get("files")
        .and_then(Value::as_str)
        .map(Path::new);
    let has_files = files.is_some_and(|d| fs::read_dir(d).is_ok_and(|mut e| e.next().is_some()));
    if !data_port.is_empty() {
        let p = port(data_port)
            .ok_or_else(|| format!("cổng `{data_port}` không còn ở module `{block}`"))?;
        if !matches!(p.port_type.as_str(), "json" | "text") {
            return Err(format!(
                "cổng `{data_port}` kiểu `{}` không nhận dữ liệu",
                p.port_type
            ));
        }
        if p.port_type == "text" && data.is_some_and(|v| !v.is_string()) {
            return Err(format!("cổng `{data_port}` kiểu text chỉ nhận chuỗi"));
        }
    }
    if !files_port.is_empty() {
        let p = port(files_port)
            .ok_or_else(|| format!("cổng `{files_port}` không còn ở module `{block}`"))?;
        if matches!(p.port_type.as_str(), "json" | "text") {
            return Err(format!(
                "cổng `{files_port}` kiểu `{}` không nhận tệp",
                p.port_type
            ));
        }
    }
    // Item 42: a module with input ports gets all of them or none runs.
    let missing: Vec<&str> = b
        .inputs
        .iter()
        .filter(|p| {
            !((p.name == data_port && data.is_some()) || (p.name == files_port && has_files))
        })
        .map(|p| p.name.as_str())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "thiếu dữ liệu cho cổng vào {}",
            missing
                .iter()
                .map(|n| format!("`{n}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    // Item 43: a job there would wait for its brothers for ever.
    if let Some((split, gather)) = model::between_split_and_gather(&wf, block) {
        return Err(format!(
            "module `{block}` nằm giữa split `{split}` và merge gather `{gather}`, gọi vào đó sẽ kẹt"
        ));
    }

    let job = prior.map_or_else(|| ulid::Ulid::generate().to_string(), |d| d.target_job);
    let mut record = Dispatch {
        target_dir: target_dir.clone(),
        target_block: block.to_owned(),
        target_job: job.clone(),
        dispatched: false,
    };
    let write_record =
        |d: &Dispatch| write_atomic(&record_path, &serde_json::to_vec(d).unwrap_or_default());
    write_record(&record).map_err(io)?;

    let runs = target_dir.join("runs").join(&job);
    fs::create_dir_all(&runs).map_err(io)?;
    write_atomic(&runs.join("revision"), wf.revision.to_string().as_bytes()).map_err(io)?;
    write_atomic(&runs.join("call_depth"), (depth + 1).to_string().as_bytes()).map_err(io)?;
    // Item 19, 44: only a job made at a source block counts against its limits.
    if let Some(meta) = plugin::block_meta(ctx, &b.kind).filter(|m| m.source) {
        let origin = json!({ "block": block, "plugin": meta.plugin });
        write_atomic(&runs.join("origin.json"), origin.to_string().as_bytes()).map_err(io)?;
    }
    let inbox = target_dir
        .join("workspaces")
        .join(block)
        .join(&job)
        .join("in");
    let _ = fs::remove_dir_all(&inbox);
    fs::create_dir_all(&inbox).map_err(io)?;
    if let (false, Some(v)) = (data_port.is_empty(), data) {
        let dir = inbox.join(data_port);
        fs::create_dir_all(&dir).map_err(io)?;
        write_atomic(
            &dir.join(VALUE),
            &serde_json::to_vec(v).map_err(|e| e.to_string())?,
        )
        .map_err(io)?;
    }
    if let (false, Some(from), true) = (files_port.is_empty(), files, has_files) {
        copy_into(from, &inbox.join(files_port)).map_err(io)?;
    }

    let caller_event = |kind| {
        events::record(
            ctx,
            caller_dir,
            &Event::now(input.job, caller_block.as_str(), kind),
        )
    };
    let q = Queue::open(&target_dir, block).map_err(io)?;
    let there = |jobs: std::io::Result<Vec<String>>| jobs.is_ok_and(|j| j.contains(&job));
    let done = target_dir
        .join("workspaces")
        .join(block)
        .join(&job)
        .join("done.json")
        .exists();
    if !done && !there(q.jobs()) && !there(q.inflight()) {
        let waiting = fs::read_dir(target_dir.join("state/queues").join(block));
        if plugin::block_meta(ctx, &b.kind).is_some_and(|m| m.source)
            && waiting.map_or(0, Iterator::count) >= QUEUE_MAX
        {
            return Err("hàng đợi đầy".to_owned());
        }
        let called_by = EventKind::CalledBy {
            caller_workflow: caller_dir
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            caller_block: caller_block.clone(),
            caller_job: input.job.to_owned(),
        };
        events::record(
            ctx,
            &target_dir,
            &Event::now(job.as_str(), block, called_by),
        )
        .map_err(io)?;
        q.push(&job, b"{}").map_err(io)?;
        events::record(
            ctx,
            &target_dir,
            &Event::now(job.as_str(), block, EventKind::Queued),
        )
        .map_err(io)?;
    }
    record.dispatched = true;
    write_record(&record).map_err(io)?;
    caller_event(EventKind::CalledWorkflow {
        target_workflow: workflow.to_owned(),
        target_block: block.to_owned(),
        target_job: job.clone(),
    })
    .map_err(io)?;
    Ok(answer(workflow, block, &job))
}
