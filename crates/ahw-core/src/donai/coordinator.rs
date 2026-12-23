//! The tools of the coordinator chat (spec 34, 35): list the orders and hand a message to an
//! order's session. It has no tool that sends and no way to Teams.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::inbox::{Delivery, Inbox, Job, ORDER_SKILL, Origin};
use super::intake;
use super::order::{OrderRef, chat_of};
use super::status;
use super::teams::{PluginRun, Teams};
use super::tools::{outbox_dir, plugin_env, tool};
use crate::assistant::Level;
use crate::claude::OrderSession;

/// The installed Teams plugin now: its id and how to run it.
pub type PluginNow = Arc<dyn Fn() -> Option<(String, Arc<dyn PluginRun>)> + Send + Sync>;

/// The only folder of the coordinator.
pub fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("don").join("dieu-phoi")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn list(data_dir: &Path) -> Result<Value, String> {
    let orders: Vec<Value> = status::rows(data_dir, now_ms())?
        .into_iter()
        .map(|r| {
            json!({
                "nguon": r.order.source, "don": r.order.id, "ma": r.code, "do_kho": r.level,
                "dang_o": r.waiting.words(),
                "da_gui": (r.sends.iter())
                    .map(|s| json!({"viec": s.kind, "trang_thai": s.status,
                        "tu_dong": s.auto}))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({ "don": orders }))
}

fn hand(data_dir: &Path, plugin: &PluginNow, args: &Value) -> Result<Value, String> {
    let text = |name: &str| {
        (args[name].as_str().map(str::trim))
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("thiếu `{name}`"))
    };
    let (source, id, message) = (text("nguon")?, text("don")?, text("tin")?);
    let (plugin_id, run) = plugin().ok_or("chưa cài plugin Teams")?;
    let order = OrderRef {
        plugin: plugin_id,
        source,
        id,
    };
    // The order must exist.
    let code = intake::quoted(&Teams::new(run, order.clone()).order_info()?.code);
    let inbox = Inbox::new(data_dir);
    let started = chat_of(data_dir, &order).is_some()
        || (inbox.pending().iter()).any(|d| d.order.as_ref() == Some(&order));
    let relayed = format!("Điều phối chuyển lời: {}", intake::quoted(&message));
    let (job, words) = if started {
        (Job::Message, relayed)
    } else {
        (Job::Start, format!("/{ORDER_SKILL} {code}\n\n{relayed}"))
    };
    inbox.set_code(&order, &code, None)?;
    inbox.push(Delivery {
        id: format!("local:{}", ulid::Ulid::generate()),
        job,
        origin: Origin::Local,
        order: Some(order),
        code: code.clone(),
        text: words,
        files: Vec::new(),
        sender_id: String::new(),
        at_ms: now_ms(),
        not_before_ms: 0,
        started: false,
    })?;
    Ok(Value::String(format!(
        "Đã đưa vào phiên của đơn {code}. Phiên chạy khi có chỗ."
    )))
}

/// The coordinator of one turn, as a restricted session (see `Agent::with_coordinator`).
pub fn session(data_dir: &Path, plugin: PluginNow) -> OrderSession {
    // Without the folder the session has nothing to open.
    let _ = fs::create_dir_all(folder(data_dir));
    let data_dir = data_dir.to_owned();
    let tools = vec![
        tool(
            "tinh_trang",
            "Liệt kê các đơn đang làm: đơn nào, đang chờ gì, đã gửi gì.",
            json!({"type": "object", "properties": {}}),
            Level::Read,
        ),
        tool(
            "mo_phien",
            "Mở phiên làm một đơn, hoặc đưa lời dặn vào phiên đã có.",
            json!({"type": "object", "properties": {
                "nguon": {"type": "string", "description": "Tên nguồn đơn"},
                "don": {"type": "string", "description": "id của đơn trên Lists"},
                "tin": {"type": "string", "description": "Việc cần làm, tiếng Việt"}
            }, "required": ["nguon", "don", "tin"]}),
            Level::Direct,
        ),
    ];
    OrderSession {
        env: plugin_env(&outbox_dir(&data_dir)),
        tools,
        call: Arc::new(move |name, args| match name {
            "tinh_trang" => list(&data_dir),
            "mo_phien" => hand(&data_dir, &plugin, args),
            _ => Err(format!("công cụ `{name}` không có trong chat Điều phối")),
        }),
    }
}
