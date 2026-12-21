//! Real and estimated cost of a workflow's `ai` blocks (G4 spec C16, C17; plan.md §13).
//!
//! Both read only `runs/*/events.jsonl` (spec Q8): the real cost uses the unit
//! prices logged with each `AiCall`, so a later price change leaves old runs as
//! they were; the estimate uses today's price of the model a block is on.
//! Sums are not rounded; rounding is for display.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use super::models::Models;
use crate::events::{self, Event, EventKind};
use crate::model::Workflow;

/// How many of a block's latest finished jobs the estimate averages (spec C17).
const LATEST: usize = 50;

/// Tokens and their cost in USD.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cost {
    pub tokens_in: u64,
    pub tokens_out: u64,
    /// Cache tokens read and written, from the `AiCache` events (G12 item 28).
    pub cache_read: u64,
    pub cache_write: u64,
    pub usd: f64,
}

/// The real cost of a workflow, by model, by block and in total.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub by_model: BTreeMap<String, Cost>,
    pub by_block: BTreeMap<String, Cost>,
    /// What the pings that keep a cache warm cost (G12 item 38); also in `total`.
    pub keepwarm: Cost,
    pub total: Cost,
}

/// The estimate for one `ai` block: tokens per job and USD per month.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockEstimate {
    pub block: String,
    /// The model the block is on; empty when it has none.
    pub model: String,
    pub tokens_in: f64,
    pub tokens_out: f64,
    /// Finished jobs averaged; 0 means the typed-in numbers were used.
    pub jobs: usize,
    pub usd_month: f64,
}

/// The estimate of every `ai` block in workflow order, and their sum.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estimate {
    pub blocks: Vec<BlockEstimate>,
    pub total: f64,
}

/// The real cost of the `AiCall` events logged at or after `since_ms` (0: all).
pub fn cost_report(workflow_dir: &Path, since_ms: u64) -> io::Result<Report> {
    let mut report = Report::default();
    let events = logged(workflow_dir, since_ms)?;
    for (i, event) in events.iter().enumerate() {
        let EventKind::AiCall {
            model,
            tokens_in,
            tokens_out,
            price_in,
            price_out,
            ..
        } = &event.kind
        else {
            continue;
        };
        if event.time_ms < since_ms {
            continue;
        }
        // The `AiCache` right after a call splits its input by price; one that is not there
        // (a call logged before G12) is billed at the input price, as it always was.
        let cache = events
            .get(i + 1)
            .filter(|n| n.job == event.job && n.block == event.block);
        let (usd, cache_read, cache_write) = match cache.map(|n| &n.kind) {
            Some(EventKind::AiCache {
                input,
                cache_write,
                cache_write_1h,
                cache_read,
                output,
                price_cache_read,
                price_cache_write_5m,
                price_cache_write_1h,
            }) => {
                let five = cache_write.saturating_sub(*cache_write_1h);
                let sum = *input as f64 * price_in
                    + *cache_read as f64 * price_cache_read
                    + five as f64 * price_cache_write_5m
                    + *cache_write_1h as f64 * price_cache_write_1h
                    + *output as f64 * price_out;
                (sum / 1e6, *cache_read, *cache_write)
            }
            _ => (
                (*tokens_in as f64 * price_in + *tokens_out as f64 * price_out) / 1e6,
                0,
                0,
            ),
        };
        // A CLI that reports the money of its session: that is the price of the call.
        let reported = events[i + 1..].iter().take(2).find_map(|n| match &n.kind {
            EventKind::AiCliCost { usd } if n.job == event.job && n.block == event.block => {
                Some(*usd)
            }
            _ => None,
        });
        let usd = reported.unwrap_or(usd);
        for line in [
            report.by_model.entry(model.clone()).or_default(),
            report.by_block.entry(event.block.clone()).or_default(),
            &mut report.total,
        ] {
            line.tokens_in += tokens_in;
            line.tokens_out += tokens_out;
            line.cache_read += cache_read;
            line.cache_write += cache_write;
            line.usd += usd;
        }
    }
    // The pings are a line of their own: not a call of a job, not a block's money.
    for line in super::keepwarm::read_logs(workflow_dir) {
        let (Some(ts), Some(usd)) = (line["ts"].as_u64(), line["usd"].as_f64()) else {
            continue;
        };
        if ts >= since_ms {
            report.keepwarm.usd += usd;
            report.total.usd += usd;
        }
    }
    Ok(report)
}

/// The monthly estimate for `jobs_per_month` jobs. Each `ai` block's tokens per job are
/// the average of its latest 50 jobs that ended with `AiFinal`; a block with none uses
/// `overrides[block]` (input, output tokens per job), else zero.
pub fn estimate(
    workflow_dir: &Path,
    models: &Models,
    jobs_per_month: u64,
    overrides: &BTreeMap<String, (u64, u64)>,
) -> io::Result<Estimate> {
    let wf = Workflow::load(workflow_dir).map_err(io::Error::other)?;
    let list = models.list().map_err(io::Error::other)?;
    // (job, block) -> (tokens in, tokens out, time of AiFinal if any).
    let mut per_job: BTreeMap<(String, String), (u64, u64, Option<u64>)> = BTreeMap::new();
    for event in logged(workflow_dir, 0)? {
        let key = (event.job, event.block);
        match event.kind {
            EventKind::AiCall {
                tokens_in,
                tokens_out,
                ..
            } => {
                let e = per_job.entry(key).or_default();
                e.0 += tokens_in;
                e.1 += tokens_out;
            }
            EventKind::AiFinal { .. } => per_job.entry(key).or_default().2 = Some(event.time_ms),
            _ => {}
        }
    }

    let mut out = Estimate::default();
    for b in wf.blocks.iter().filter(|b| b.kind == "ai") {
        let mut done: Vec<(u64, u64, u64)> = per_job
            .iter()
            .filter(|((_, block), _)| *block == b.id)
            .filter_map(|(_, &(i, o, end))| end.map(|t| (t, i, o)))
            .collect();
        done.sort_unstable_by_key(|x| std::cmp::Reverse(x.0));
        done.truncate(LATEST);
        let (tokens_in, tokens_out) = if done.is_empty() {
            let (i, o) = overrides.get(&b.id).copied().unwrap_or_default();
            (i as f64, o as f64)
        } else {
            let n = done.len() as f64;
            let sum = |f: fn(&(u64, u64, u64)) -> u64| done.iter().map(f).sum::<u64>() as f64;
            (sum(|d| d.1) / n, sum(|d| d.2) / n)
        };
        let model = b.config.get("model").and_then(|m| m.as_str()).unwrap_or("");
        let (price_in, price_out) = list
            .iter()
            .find(|m| !model.is_empty() && m.id == model)
            .map_or((0.0, 0.0), |m| (m.price_in, m.price_out));
        let usd_month =
            jobs_per_month as f64 * (tokens_in * price_in + tokens_out * price_out) / 1e6;
        out.total += usd_month;
        out.blocks.push(BlockEstimate {
            block: b.id.clone(),
            model: model.to_owned(),
            tokens_in,
            tokens_out,
            jobs: done.len(),
            usd_month,
        });
    }
    Ok(out)
}

/// Every event in `runs/*/events.jsonl`. A log last written before `since_ms`
/// holds nothing newer, so it is not opened.
/// `shortcut:` reads every remaining log in full on each call; index or cache
/// the sums if tens of thousands of jobs make the cost tab slow (plan.md risks).
fn logged(workflow_dir: &Path, since_ms: u64) -> io::Result<Vec<Event>> {
    let runs = match fs::read_dir(workflow_dir.join("runs")) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let since = UNIX_EPOCH + Duration::from_millis(since_ms);
    let mut all = Vec::new();
    for entry in runs {
        let entry = entry?;
        let job = entry.file_name().to_string_lossy().into_owned();
        let path = events::log_path(workflow_dir, &job);
        match fs::metadata(&path).and_then(|m| m.modified()) {
            Ok(t) if since_ms > 0 && t < since => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            _ => {}
        }
        all.extend(events::read(workflow_dir, &job)?);
    }
    Ok(all)
}
