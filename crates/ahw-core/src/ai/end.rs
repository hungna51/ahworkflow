//! The block "Kết thúc hội thoại" (G12 items 52 to 54, plan K17): a job that goes through it ends
//! the kept conversation of (module, key), as if the person had deleted it. The data goes
//! through unchanged. The core knows nothing of what the key is made of.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::context::Context;
use crate::events::{self, Event, EventKind};
use crate::model::Workflow;
use crate::plugin;
use crate::registry::{RunInput, Runner};

/// The runner of the `end_conversation` block; like `ai::runner` it holds `ctx` weakly.
pub fn runner(ctx: &Context) -> Runner {
    let weak = ctx.downgrade();
    Arc::new(move |input: &RunInput| {
        let ctx = weak
            .upgrade()
            .ok_or_else(|| "the host is gone".to_owned())?;
        run(&ctx, input)
    })
}

fn run(ctx: &Context, input: &RunInput) -> Result<Map<String, Value>, String> {
    let (dir, block) = super::locate(input.workspace)?;
    let text = |k: &str| {
        input
            .config
            .get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let target = text("target");
    let said = |action: &str, key: &str, reason: String| {
        let kind = EventKind::AiKeep {
            action: action.to_owned(),
            key: key.to_owned(),
            turns: 0,
            reason,
        };
        let event = Event::now(input.job, &block, kind);
        events::record(ctx, &dir, &event).map_err(|e| e.to_string())
    };
    // Not finding what to end is no error: the job goes on and the log says why.
    let is_ai = Workflow::load(&dir)
        .ok()
        .is_some_and(|w| w.blocks.iter().any(|b| b.id == target && b.kind == "ai"));
    let key = plugin::expand(text("key"), input.inputs).unwrap_or_default();
    if !is_ai {
        said("off", "", "bad_target".to_owned())?;
    } else if key.trim().is_empty() || key.chars().count() > super::keep::KEY_MAX {
        said("off", "", "bad_key".to_owned())?;
    } else {
        let now = super::keep::clock(ctx).now_ms();
        let was = super::keep::delete_with(&dir, target, &key, now, "ended");
        match was {
            Ok(true) => said("end", &key, format!("end:{target}"))?,
            _ => said("off", &key, "none".to_owned())?,
        }
    }
    // The port may be named by the person who built the workflow; the data goes through as it is.
    let through = input
        .inputs
        .get("in")
        .or_else(|| input.inputs.values().next());
    let through = through.cloned().unwrap_or(Value::Null);
    Ok(Map::from_iter([("out".to_owned(), through)]))
}
