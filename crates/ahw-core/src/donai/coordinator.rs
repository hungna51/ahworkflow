//! The tools of the coordinator chat (G19 spec 34, 35 and G23): read the orders on Lists and
//! the sessions of AHW, and hand a message to an order's session. It has no tool that sends
//! or changes anything on Teams.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::inbox::{Delivery, Inbox, Job, ORDER_SKILL, Origin};
use super::intake;
use super::lists::{self, Source, Twice};
use super::order::{OrderRef, chat_of};
use super::outbox::Status;
use super::settings::Settings;
use super::status::{self, OrderRow, SendLine};
use super::teams::{self, PluginRun, Teams};
use super::tools::{outbox_dir, plugin_env, tool};
use crate::assistant::Level;
use crate::claude::OrderSession;

/// Gives the model the messages of an order: words of others.
pub const READS_WORDS: &str = "xem_don";
/// Opens a session. In a turn that ran [`READS_WORDS`] it asks the user first (G23 spec 23).
pub const OPENS: &str = "mo_phien";

/// The source of a question that names none.
const SOURCE: &str = "Đơn hàng";
/// How many messages of a thread are shown, the newest, and how much of each.
const MESSAGES: usize = 15;
const MESSAGE_CHARS: usize = 1500;
/// How much of a message AHW sent tells which one it is.
const HEAD_CHARS: usize = 160;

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

fn head(text: &str, chars: usize) -> String {
    match text.char_indices().nth(chars) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

fn say_ms(ms: u64) -> String {
    teams::local(ms).map_or_else(|_| String::new(), say_time)
}

fn say_time(at: chrono::NaiveDateTime) -> String {
    at.format("%H:%M %d/%m/%Y").to_string()
}

fn send_line(s: &SendLine) -> Value {
    json!({"viec": s.kind, "trang_thai": s.status, "tu_dong": s.auto, "luc": say_ms(s.at_ms),
        "dau_tin": head(&s.text, HEAD_CHARS)})
}

/// The sessions of AHW, each with how its order stands on Lists.
fn sessions(data_dir: &Path, plugin: &PluginNow) -> Result<Value, String> {
    let rows = status::rows(data_dir, now_ms());
    let all = rows.as_ref().map_err(Clone::clone)?;
    let settings = Settings::load(data_dir);
    let mut wrong = Vec::new();
    let mut read: BTreeMap<&str, (Source, Option<Twice>)> = BTreeMap::new();
    let names: BTreeSet<&str> = all.iter().map(|r| r.order.source.as_str()).collect();
    for name in names {
        let one = plugin()
            .ok_or("chưa cài plugin Teams".to_owned())
            .and_then(|(_, run)| Ok((lists::read(&*run, name)?, run)));
        match one {
            Ok((source, run)) => {
                let twice = twice(&*run, name, &rows, &settings)
                    .map_err(|e| wrong.push(format!("chưa kiểm được đơn giao trùng: {e}")));
                read.insert(name, (source, twice.ok()));
            }
            Err(why) => wrong.push(why),
        }
    }
    let orders: Vec<Value> = (all.iter())
        .map(|r| {
            let mut v = json!({
                "nguon": r.order.source, "don": r.order.id, "ma": r.code, "do_kho": r.level,
                "dang_o": r.waiting.words(),
                "da_gui": r.sends.iter().map(send_line).collect::<Vec<_>>(),
            });
            if let Some((source, twice)) = read.get(r.order.source.as_str()) {
                let row = source.rows.iter().find(|x| x.id == r.order.id);
                v["lists"] = row.map_or_else(|| json!("không còn trên Lists"), lists::Row::brief);
                if let Some(why) = row.and_then(|row| twice.as_ref()?.sign(row)) {
                    v["giao_trung"] = json!(why);
                }
            }
            v
        })
        .collect();
    let mut out = json!({ "don": orders });
    if !wrong.is_empty() {
        out["lists_loi"] = json!(wrong.join("; "));
    }
    Ok(out)
}

/// What tells the orders given out twice in `source`.
fn twice<'a>(
    run: &dyn PluginRun,
    source: &str,
    rows: &'a Result<Vec<OrderRow>, String>,
    settings: &'a Settings,
) -> Result<Twice<'a>, String> {
    Ok(Twice {
        ai: teams::ai_name(run)?,
        settings,
        sessions: (rows.as_ref().map_err(Clone::clone)?.iter())
            .filter(|r| r.order.source == source)
            .map(|r| (r.order.id.as_str(), r))
            .collect(),
    })
}

fn named<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    (args[name].as_str().map(str::trim)).filter(|v| !v.is_empty())
}

fn orders(data_dir: &Path, plugin: &PluginNow, args: &Value) -> Result<Value, String> {
    let (_, run) = plugin().ok_or("chưa cài plugin Teams")?;
    let source = lists::read(&*run, named(args, "nguon").unwrap_or(SOURCE))?;
    let rows = status::rows(data_dir, now_ms());
    let settings = Settings::load(data_dir);
    let twice = twice(&*run, &source.name, &rows, &settings);
    lists::answer(&source, args, &twice)
}

/// One order: its columns, the newest messages, and what AHW sent with who answered.
fn order(data_dir: &Path, plugin: &PluginNow, args: &Value) -> Result<Value, String> {
    let name = named(args, "don").ok_or("thiếu `don`")?;
    let (plugin_id, run) = plugin().ok_or("chưa cài plugin Teams")?;
    let mut sources = vec![lists::read(&*run, named(args, "nguon").unwrap_or(SOURCE))?];
    let mut unread = Vec::new();
    if named(args, "nguon").is_none() {
        for other in sources[0].names.clone() {
            if other != SOURCE {
                match lists::read(&*run, &other) {
                    Ok(s) => sources.push(s),
                    Err(e) => unread.push(format!("{other}: {e}")),
                }
            }
        }
    }
    let all = || (sources.iter()).flat_map(|s| s.rows.iter().map(move |r| (s, r)));
    let mut found: Vec<_> = all().filter(|(_, r)| r.is_code(name)).collect();
    if found.is_empty() {
        found = all().filter(|(_, r)| r.id == name).collect();
    }
    let (source, row) = match found[..] {
        [] => {
            let names: Vec<&str> = sources.iter().map(|s| s.name.as_str()).collect();
            let mut why = format!("không thấy đơn `{name}` ở nguồn {}", names.join(", "));
            if !unread.is_empty() {
                why.push_str(&format!(". Chưa đọc được: {}", unread.join("; ")));
            }
            return Err(why);
        }
        [one] => one,
        _ => {
            let which = |(s, r): &(&Source, &lists::Row)| {
                let mut v = r.brief();
                (v["nguon"], v["id"], v["ma"]) = (json!(s.name), json!(r.id), json!(r.code));
                v
            };
            return Ok(json!({
                "nhieu_don": found.iter().map(which).collect::<Vec<_>>(),
                "ghi_chu": "Hỏi người dùng muốn xem đơn nào, rồi gọi lại với `nguon` và `don` là id.",
            }));
        }
    };
    let order = OrderRef {
        plugin: plugin_id,
        source: source.name.clone(),
        id: row.id.clone(),
    };
    let teams = Teams::new(Arc::clone(&run), order.clone());
    let (columns, thread) = (teams.order_row()?, teams.thread());
    let rows = status::rows(data_dir, now_ms());
    let settings = Settings::load(data_dir);
    let mut out = json!({ "don": columns });
    match twice(&*run, &source.name, &rows, &settings) {
        Ok(t) => {
            if let Some(why) = t.sign(row) {
                out["giao_trung"] = json!(why);
            }
        }
        Err(why) => out["giao_trung_loi"] = json!(why),
    }
    match &thread {
        Ok(all) => {
            out["so_tin"] = json!(all.len());
            out["tin"] = (all[all.len().saturating_sub(MESSAGES)..].iter())
                .map(|m| {
                    let text = m["noi_dung"].as_str().unwrap_or_default();
                    json!({"nguoi": m["nguoi"], "luc": m["luc"],
                        "noi_dung": head(text, MESSAGE_CHARS)})
                })
                .collect();
        }
        Err(why) => out["tin_loi"] = json!(why),
    }
    if !unread.is_empty() {
        out["chua_tim_o"] = json!(unread);
    }
    let session = (rows?.into_iter()).find(|r| r.order == order);
    if let Some(s) = session {
        out["phien_ai"] = json!(s.waiting.words());
        let ai = teams::ai_name(&*run);
        let answered = |sent: &SendLine| -> Result<Value, String> {
            let who = teams::replies(
                thread.as_ref().map_err(Clone::clone)?,
                ai.as_ref().map_err(Clone::clone)?,
                &sent.text,
                sent.at_ms,
            )?;
            Ok(if who.is_empty() {
                json!("chưa ai trả lời")
            } else {
                (who.into_iter())
                    .map(|(who, at)| json!({"nguoi": who, "luc": say_time(at)}))
                    .collect()
            })
        };
        out["da_gui"] = (s.sends.iter())
            .map(|sent| {
                let mut v = send_line(sent);
                if sent.status == Status::Sent {
                    v["tra_loi"] =
                        answered(sent).unwrap_or_else(|e| json!(format!("chưa kiểm được: {e}")));
                }
                v
            })
            .collect();
    }
    Ok(out)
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
            "liet_ke_don",
            "Đọc các đơn trên Lists ngay lúc này. Đơn trong ngày là `han`: `hom_nay`. Trả tổng số \
             (`tong`), số theo nhóm (`theo_nhom`), đơn chưa hiện (`chua_hien`) và các đơn giao \
             trùng (`giao_trung`): đơn máy này đang làm mà Lists đã giao cho người khác. Không \
             kể đơn đã xong, trừ khi lọc theo `trang_thai`.",
            json!({"type": "object", "properties": {
                "han": {"type": "string", "enum": ["hom_nay", "qua_han"],
                    "description": "Hạn hoàn thành hôm nay, hoặc đã quá hạn"},
                "tu_ngay": {"type": "string", "description": "Hạn từ ngày này, dạng 2026-12-26"},
                "den_ngay": {"type": "string", "description": "Hạn tới hết ngày này, dạng 2026-12-26"},
                "trang_thai": {"type": "string", "description": "Đúng tên một trạng thái trên Lists"},
                "nguoi_lam": {"type": "string", "description": "Tên hoặc một phần tên người nhận"},
                "chua_ai_nhan": {"type": "boolean", "description": "Chỉ đơn chưa có người nhận"},
                "toi_da": {"type": "integer", "description": "Số đơn hiện nhiều nhất, mặc định 60"},
                "nguon": {"type": "string", "description": "Tên nguồn, chỉ ghi khi người dùng nói; bỏ trống là Đơn hàng"}
            }}),
            Level::Read,
        ),
        tool(
            READS_WORDS,
            "Xem một đơn trên Lists: mọi cột, các tin gần nhất trong chuỗi, tin AHW đã gửi và ai \
             đã trả lời.",
            json!({"type": "object", "properties": {
                "don": {"type": "string", "description": "Mã đơn, hoặc id trên Lists"},
                "nguon": {"type": "string", "description": "Tên nguồn, khi một mã có ở nhiều nguồn"}
            }, "required": ["don"]}),
            Level::Read,
        ),
        tool(
            "tinh_trang",
            "Liệt kê các phiên AI làm đơn trong AHW: phiên nào, đang chờ gì, đã gửi gì, và đơn \
             đang thế nào trên Lists. Chỉ có đơn từng mở phiên; muốn xem các đơn thì dùng \
             liet_ke_don.",
            json!({"type": "object", "properties": {}}),
            Level::Read,
        ),
        tool(
            OPENS,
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
            "liet_ke_don" => orders(&data_dir, &plugin, args),
            READS_WORDS => order(&data_dir, &plugin, args),
            "tinh_trang" => sessions(&data_dir, &plugin),
            OPENS => hand(&data_dir, &plugin, args),
            _ => Err(format!("công cụ `{name}` không có trong chat Điều phối")),
        }),
    }
}
