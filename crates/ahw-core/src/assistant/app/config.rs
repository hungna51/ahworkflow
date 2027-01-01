//! The settings of the app, of the assistant and of the plugins, and the model list (G22 items
//! 30 to 32). Each has one name, so that a change is taken back by itself: the files are written
//! all the time by the app too, so they cannot be put back whole.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{Item, Row, UiAsk, row, text, undo};
use crate::actions::{self, Action, Actor};
use crate::ai::models::{self, ConnectResult, ModelOptions, Models};
use crate::assistant::Level;
use crate::assistant::muc_tieu::MAX_TURNS;
use crate::assistant::settings::{
    AssistantSettings, MAX_LEARN, MAX_STEPS, MAX_WARM_CHATS, MAX_WARM_HOURS, PANEL_MIN_WIDTH,
};
use crate::assistant::tools::Tools;
use crate::command;
use crate::donai::settings::Settings as Orders;
use crate::donai::watchdog::MINUTES;
use crate::plugin::{SettingDecl, SettingKind};
use crate::plugin_settings::{self, CEILING_KEY};
use crate::plugins::Status;
use crate::secrets::{SecretStore, key_name};
use crate::settings::Settings;

/// The name under which "plugin on" is kept for undo; the plugin id follows.
const PLUGIN_ON: &str = "plugin_on/";
const CEILING: &str = "số job của khối nguồn chạy cùng lúc, tính trên mọi workflow";

/// One value the assistant changed. It is put back only while `after` still stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Was {
    pub name: String,
    pub before: Value,
    pub after: Value,
}

/// (name, page, what it is, what it takes).
type Known = (&'static str, &'static str, &'static str, &'static str);

/// The names are the fields of `Settings`.
pub const APP: &[Known] = &[
    (
        "theme",
        "general",
        "Nền tối hay sáng",
        "`dark` hoặc `light`",
    ),
    (
        "accent",
        "general",
        "Màu nhấn",
        "`blue`, `teal`, `indigo`, `purple`, `pink` hoặc `#rrggbb`",
    ),
    (
        "utc_offset_min",
        "general",
        "Múi giờ hiển thị, số phút lệch UTC",
        "null theo máy, hoặc số từ -720 đến 840 (Việt Nam 420, Nhật 540)",
    ),
    (
        "date_format",
        "general",
        "Cách ghi ngày",
        "`dmy` (ngày/tháng/năm) hoặc `ymd`",
    ),
    (
        "retention_days",
        "storage",
        "Job cũ hơn số ngày này thì nằm trong danh sách dọn",
        "null giữ mãi, 7, 30 hoặc 90",
    ),
    (
        "keepwarm_max",
        "assistant",
        "Số hội thoại giữ ấm cùng lúc",
        "số từ 1",
    ),
    (
        "auto_check_updates",
        "general",
        "Tự kiểm bản mới khi mở app",
        "true hoặc false",
    ),
    (
        "file_open_rules",
        "storage",
        "Đuôi tệp nào mở bằng phần mềm nào",
        "cả danh sách: [{\"ext\": \"dxf\", \"program\": \"C:\\\\...\\\\x.exe\"}]",
    ),
];

/// The names are the fields of `AssistantSettings`, after `assistant.`.
pub const ASSISTANT: &[Known] = &[
    (
        "assistant.model",
        "assistant",
        "Model của chat mới",
        "id trong `list_models`, hoặc `claude:` kèm tên model của Claude Code",
    ),
    (
        "assistant.language",
        "assistant",
        "Trợ lý trả lời bằng tiếng gì",
        "`vi`, hoặc `user` theo tiếng người dùng viết",
    ),
    (
        "assistant.panel_open",
        "assistant",
        "Bảng trợ lý đang mở",
        "true hoặc false",
    ),
    (
        "assistant.panel_width",
        "assistant",
        "Bề rộng bảng trợ lý, px",
        "số từ 320",
    ),
    (
        "assistant.max_steps",
        "assistant",
        "Số bước nhiều nhất của một lượt",
        "số từ 1 đến 50",
    ),
    (
        "assistant.skills",
        "skills",
        "Skill bật cho trợ lý",
        "cả danh sách tên skill trong thư mục assistant/skills",
    ),
    (
        "assistant.claude_effort",
        "assistant",
        "Mức suy nghĩ của Claude Code",
        "null, `low`, `medium`, `high`, `xhigh` hoặc `max`",
    ),
    (
        "assistant.warm_hours",
        "assistant",
        "Số giờ giữ ấm một chat",
        "số từ 1 đến 24",
    ),
    (
        "assistant.warm_max",
        "assistant",
        "Số chat giữ ấm cùng lúc",
        "số từ 0 đến 10",
    ),
    (
        "assistant.learn",
        "assistant",
        "Tự rút kinh nghiệm sau mỗi đơn bị sửa",
        "true hoặc false",
    ),
    (
        "assistant.learn_max",
        "assistant",
        "Số lần tự rút kinh nghiệm tối đa mỗi ngày",
        "số từ 1 đến 50",
    ),
    (
        "assistant.goal_turns",
        "assistant",
        "Số lượt tối đa khi làm tới khi đạt",
        "số từ 1 đến 50",
    ),
];

/// The names are fields of the settings of the order sessions, after `orders.`; the others there
/// decide what the AI may send, so they are the user's (`auto_orders`).
pub const ORDERS: &[Known] = &[
    (
        "orders.watch",
        "orders",
        "Canh đơn chạy lâu: một AI khác xem phiên đơn có loay hoay hay làm lệch không, chỉ báo ở chuông",
        "true hoặc false",
    ),
    (
        "orders.watch_min",
        "orders",
        "Canh đơn: xem khi một lượt đã chạy quá số phút này",
        "số từ 10 đến 600",
    ),
];

/// What only the user changes (G22 item 37): (name, page, why).
pub const USER_ONLY: &[(&str, &str, &str)] = &[
    (
        "assistant.levels",
        "skills",
        "mức quyền của công cụ: trợ lý không tự nới quyền cho mình",
    ),
    (
        "assistant.claude_mode",
        "assistant",
        "chế độ quyền: trợ lý không tự nới quyền cho mình",
    ),
    (
        "assistant.claude_dirs",
        "assistant",
        "thư mục Claude Code được vào: trợ lý không tự nới quyền cho mình",
    ),
    (
        "auto_orders",
        "orders",
        "\"Tự nhận và gửi đơn\" và danh sách người được phép: quyết định AI tự gửi khi không ai xem",
    ),
    (
        "phone_on",
        "phone",
        "cổng cho điện thoại, ghép và gỡ điện thoại: đây là quyền vào AHWorkflow từ xa",
    ),
];

/// Fields the app keeps for itself; no page has them.
pub const INNER: &[&str] = &[
    // Always drawn since G29; the field stays so an old file reads.
    "grid",
    // The button always shows since G29.
    "assistant.bubble",
    "window",
    "open_tabs",
    "inspector_width",
    "length_unit",
    "last_notified_version",
    "last_run_version",
    "open_companies",
    "map_points",
    "map_names",
];

pub(super) fn rows() -> Vec<Row> {
    let string = json!({ "type": "string" });
    vec![
        row(
            "settings_get",
            "Đọc mọi mục Cài đặt của app, của trợ lý và của plugin: tên, đang đặt gì, nhận giá trị gì, \
             nằm ở trang nào. `user_only` là những mục chỉ người dùng đổi: nói họ mở trang đó \
             (`open_page`). Ô bí mật chỉ cho biết là ô bí mật.",
            Level::Read,
            &[],
            json!({ "page": { "type": "string", "description": "Chỉ lấy một trang, ví dụ general, storage, assistant, skills, orders, plugin/<id>" } }),
        ),
        row(
            "settings_set",
            "Đổi một mục Cài đặt, tên lấy từ `settings_get` (kể cả `plugin/<id>/<mục>`). Có hiệu lực \
             ngay và hoàn tác được. Đổi phần mềm mở tệp và cài đặt của plugin thì hỏi trước.",
            Level::Undoable,
            &["name", "value"],
            json!({ "name": string, "value": { "description": "Đúng kiểu ghi ở `settings_get`" } }),
        ),
        row(
            "model_save",
            "Thêm model mới hoặc sửa một model đang có (`id`). Chỉ gửi các ô cần đổi. Thêm mới, hoặc \
             đổi nơi gọi tới, thì hỏi trước. Không có ô khóa: khóa do người dùng gõ vào thẻ của \
             `set_key`.",
            Level::Undoable,
            &["id"],
            json!({
                "id": { "type": "string", "description": "a-z 0-9 . _ -" },
                "name": string,
                "kind": { "type": "string", "enum": ["openai", "anthropic", "cli"] },
                "model_id": { "type": "string", "description": "Tên model của nhà cung cấp" },
                "endpoint": string,
                "key_env": { "type": "string", "description": "Tên biến môi trường giữ khóa" },
                "price_in": { "type": "number", "description": "USD cho một triệu token vào" },
                "price_out": { "type": "number" },
                "context_tokens": { "type": "integer" },
                "max_parallel": { "type": "integer" },
                "options": { "type": "object", "description": "Tùy chọn: max_output_tokens, input_text, input_image, reasoning_enabled, reasoning_level, retry_policy, price_cache_read, price_cache_write_5m, price_cache_write_1h, cache_ttl_min, cli_pass_model, resume_args, session_field" },
            }),
        ),
        row(
            "model_remove",
            "Xóa một model khỏi danh sách, kèm khóa đã lưu của nó. Hoàn tác lấy lại được model, không \
             lấy lại được khóa.",
            Level::Ask,
            &["id"],
            json!({ "id": string }),
        ),
        row(
            "model_test",
            "Thử kết nối tới một model: gửi một yêu cầu rất ngắn.",
            Level::Ask,
            &["id"],
            json!({ "id": string }),
        ),
    ]
}

/// `None`: the level of the row stands.
pub(super) fn level(t: &Tools, name: &str, args: &Value) -> Option<Level> {
    let asks = match name {
        // A program that opens files is a program that runs; a plugin may send with its settings.
        "settings_set" => {
            let which = args["name"].as_str().map_or("", str::trim);
            which == "file_open_rules" || which.starts_with("plugin/")
        }
        // A key goes to the address of its model.
        "model_save" => planned(t, args).is_ok_and(|(before, after)| {
            let reach = |v: &Value| {
                let model =
                    ["kind", "endpoint", "key_env", "model_id"].map(|k| v["model"][k].clone());
                let cli = ["cli_pass_model", "resume_args"].map(|k| v["options"][k].clone());
                (model, cli)
            };
            before.is_null() || reach(&before) != reach(&after)
        }),
        _ => return None,
    };
    asks.then_some(Level::Ask)
}

pub(super) fn describe(t: &Tools, name: &str, args: &Value) -> Option<Result<String, String>> {
    match name {
        "settings_set" => Some(set_words(t, args)),
        "model_save" => Some(save_words(t, args)),
        "model_remove" => Some(remove_words(t, args)),
        "model_test" => Some(text(args, "id").map(|id| {
            format!("Thử model `{id}`: gửi một yêu cầu rất ngắn, tính vào hạn mức của nó")
        })),
        _ => None,
    }
}

pub(super) fn call(t: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "settings_get" => get(t, args),
        "settings_set" => set(t, args),
        "model_save" => save_model(t, args),
        "model_remove" => remove_model(t, args),
        _ => test_model(t, args),
    }
}

fn get(t: &Tools, args: &Value) -> Result<Value, String> {
    let page = args["page"].as_str().map_or("", str::trim);
    let on = |p: &str| page.is_empty() || p == page;
    let mut out = Vec::new();
    for (name, at, words, takes) in all_known().filter(|k| on(k.1)) {
        out.push(json!({ "name": name, "page": at, "what": words, "value": now(t, name)?, "takes": takes }));
    }
    if let Some(plugins) = &t.plugins {
        for info in plugins.infos() {
            let at = format!("plugin/{}", info.id);
            if !on(&at) && page != "plugins" {
                continue;
            }
            let values =
                plugin_settings::load_values(&plugins.plugin_dir(&info.id), &info.settings);
            for d in &crate::cong_ty::own_settings(&t.data_dir, &info.settings) {
                let mut one = json!({ "name": format!("{at}/{}", d.key), "page": at,
                    "what": words_of(d), "takes": takes(d) });
                if d.kind == SettingKind::Secret {
                    let kept = |s: std::sync::Arc<dyn SecretStore>| {
                        let name = plugin_settings::secret_name(&info.id, &d.key);
                        s.get(&name).is_ok_and(|v| v.is_some())
                    };
                    one["set"] = t.secret_store().is_ok_and(kept).into();
                } else {
                    one["value"] = values.get(&d.key).cloned().unwrap_or_default();
                }
                out.push(one);
            }
            if info.listen.is_some() {
                let name = format!("{at}/{CEILING_KEY}");
                out.push(json!({ "name": name, "page": at, "what": CEILING,
                    "value": now(t, &name)?, "takes": "số từ 1" }));
            }
        }
    }
    let user_only: Vec<Value> = (USER_ONLY.iter().filter(|k| on(k.1)))
        .map(|(name, at, why)| json!({ "name": name, "page": at, "why": why }))
        .collect();
    // These pages have tools of their own.
    let see = match page {
        "models" => "`list_models`, `model_save`, `model_remove`, `model_test`",
        "actions" => "`read_log`",
        _ => "",
    };
    if !see.is_empty() {
        return Ok(json!({ "settings": [], "use": see }));
    }
    if out.is_empty() && user_only.is_empty() {
        return Err(format!("không có trang `{page}`"));
    }
    Ok(json!({ "settings": out, "user_only": user_only }))
}

fn words_of(d: &SettingDecl) -> String {
    match d.description.trim() {
        "" => d.label.clone(),
        more => format!("{}: {more}", d.label),
    }
}

fn takes(d: &SettingDecl) -> String {
    let end = |v: Option<f64>| v.map_or("…".to_owned(), |v| v.to_string());
    match d.kind {
        SettingKind::Text => "chữ".into(),
        SettingKind::Dir => "đường dẫn thư mục".into(),
        SettingKind::Bool => "true hoặc false".into(),
        SettingKind::Choice => d.choices.join(", "),
        SettingKind::Number => format!("số từ {} đến {}", end(d.min), end(d.max)),
        SettingKind::Secret => {
            "bí mật: `set_key` với `plugin` và `setting`, người dùng tự gõ".into()
        }
    }
}

/// The value of `name` now.
fn now(t: &Tools, name: &str) -> Result<Value, String> {
    if let Some(id) = name.strip_prefix("model/") {
        return model_now(t, id);
    }
    if let Some(id) = name.strip_prefix(PLUGIN_ON) {
        let plugins = t.plugins.as_ref().ok_or("không có plugin nào ở đây")?;
        let row = plugins.list().into_iter().find(|r| r.id == id);
        let row = row.ok_or_else(|| format!("không có plugin `{id}`"))?;
        return Ok((row.status != Status::Disabled).into());
    }
    if let Some((id, key)) = plugin_key(name) {
        if key == CEILING_KEY {
            return Ok(plugin_settings::ceiling(&listening(t, id)?.plugin_dir(id)).into());
        }
        let (plugins, decl, all) = declared(t, id, key)?;
        if decl.kind == SettingKind::Secret {
            return Err(format!(
                "`{name}` là ô bí mật. Gọi `set_key` với `plugin` và `setting` để người dùng tự gõ"
            ));
        }
        let values = plugin_settings::load_values(&plugins.plugin_dir(id), &all);
        return Ok(values.get(key).cloned().unwrap_or_default());
    }
    known(name)?;
    if let Some(key) = name.strip_prefix("orders.") {
        return Ok(json(&Orders::read(&t.data_dir)?)?[key].clone());
    }
    let (all, key) = match name.strip_prefix("assistant.") {
        Some(key) => (json(&assistant(t)?)?, key),
        None => (json(&t.env()?.settings.get())?, name),
    };
    Ok(all[key].clone())
}

fn all_known() -> impl Iterator<Item = &'static Known> {
    APP.iter().chain(ASSISTANT).chain(ORDERS)
}

fn known(name: &str) -> Result<&'static Known, String> {
    if let Some((_, page, why)) = USER_ONLY.iter().find(|k| k.0 == name) {
        return Err(format!(
            "`{name}` chỉ người dùng đổi được ({why}). Mở trang `{page}` cho họ bằng `open_page`"
        ));
    }
    let found = all_known().find(|k| k.0 == name);
    found.ok_or_else(|| format!("không có mục cài đặt `{name}`. Xem tên ở `settings_get`"))
}

fn plugin_key(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("plugin/")?.split_once('/')
}

type Plugins = std::sync::Arc<crate::plugins::PluginManager>;

/// The plugin manager, the setting `key` of plugin `id`, and all its settings.
pub(in crate::assistant) fn declared(
    t: &Tools,
    id: &str,
    key: &str,
) -> Result<(Plugins, SettingDecl, Vec<SettingDecl>), String> {
    let plugins = t.plugins.clone().ok_or("không có plugin nào ở đây")?;
    let info = (plugins.info(id)).ok_or_else(|| format!("không có plugin `{id}`"))?;
    let decl = (info.settings.iter().find(|d| d.key == key)).cloned();
    let decl = decl.ok_or_else(|| format!("plugin `{id}` không có mục cài đặt `{key}`"))?;
    Ok((plugins, decl, info.settings))
}

fn json(v: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn assistant(t: &Tools) -> Result<AssistantSettings, String> {
    AssistantSettings::load(&t.data_dir).map_err(|e| e.to_string())
}

/// Checks `value` and writes it as `name`. What is stored must be what was given.
fn write(t: &Tools, name: &str, value: &Value) -> Result<(), String> {
    if let Some(id) = name.strip_prefix("model/") {
        return write_model(t, id, value);
    }
    if let Some(id) = name.strip_prefix(PLUGIN_ON) {
        let plugins = t.plugins.as_ref().ok_or("không có plugin nào ở đây")?;
        let on = value.as_bool().ok_or("cần true hoặc false")?;
        return command::set_plugin_enabled_as(&t.ctx, Actor::Assistant, plugins, id, on)
            .map_err(|e| e.to_string());
    }
    if let Some((id, key)) = plugin_key(name) {
        if key == CEILING_KEY {
            let most = value.as_u64().filter(|n| *n >= 1);
            let most = most.and_then(|n| usize::try_from(n).ok());
            let most = most.ok_or_else(|| format!("`{name}` không nhận {value}. Nhận: số từ 1"))?;
            return plugin_settings::set_ceiling(&listening(t, id)?.plugin_dir(id), most);
        }
        let (plugins, decl, _) = declared(t, id, key)?;
        let value = match decl.kind {
            // Not set before.
            _ if value.is_null() => return Err(format!("`{name}`: thiếu giá trị")),
            SettingKind::Secret => return now(t, name).map(drop),
            _ => value,
        };
        let by = Actor::Assistant;
        return command::set_plugin_setting_as(&t.ctx, by, &plugins, None, id, key, value);
    }
    let (_, _, _, takes) = known(name)?;
    let bad = || format!("`{name}` không nhận {value}. Nhận: {takes}");
    if let Some(key) = name.strip_prefix("assistant.") {
        let mut all = json(&assistant(t)?)?;
        all[key] = value.clone();
        let next: AssistantSettings = serde_json::from_value(all).map_err(|_| bad())?;
        if json(&next)?[key] != *value || !assistant_ok(t, key, &next)? {
            return Err(bad());
        }
        return next.save(&t.data_dir).map_err(|e| e.to_string());
    }
    if let Some(key) = name.strip_prefix("orders.") {
        let most = value.as_u64().and_then(|n| u32::try_from(n).ok());
        let (on, min) = (value.as_bool(), most.filter(|n| MINUTES.contains(n)));
        if (key == "watch" && on.is_none()) || (key == "watch_min" && min.is_none()) {
            return Err(bad());
        }
        let done = Orders::update(&t.data_dir, |s| {
            s.watch = on.unwrap_or(s.watch);
            s.watch_min = min.unwrap_or(s.watch_min);
        });
        return done.map(drop);
    }
    let store = &t.env()?.settings;
    let with = |now: &Settings| -> Result<Settings, String> {
        let mut all = json(now)?;
        all[name] = value.clone();
        serde_json::from_value(all).map_err(|_| bad())
    };
    let next = with(&store.get())?;
    if json(&next)?[name] != *value || !next.valid() {
        return Err(bad());
    }
    if name == "file_open_rules" {
        for r in &next.file_open_rules {
            if !Path::new(&r.program).is_file() {
                return Err(format!("không có tệp {}", r.program));
            }
        }
    }
    // Checked above; what else changed meanwhile stays.
    let done = store.update(|now| *now = with(now).unwrap_or_else(|_| next.clone()));
    done.map_err(|e| e.to_string())
}

/// The plugins, when `id` is one that listens for work.
fn listening<'a>(t: &'a Tools, id: &str) -> Result<&'a Plugins, String> {
    let plugins = t.plugins.as_ref().ok_or("không có plugin nào ở đây")?;
    let info = (plugins.info(id)).ok_or_else(|| format!("không có plugin `{id}`"))?;
    (info.listen.is_some())
        .then_some(plugins)
        .ok_or_else(|| format!("plugin `{id}` không có mục cài đặt `{CEILING_KEY}`"))
}

/// Whether the field `key` of `s` is a value its page can give. The others may have gone bad
/// since they were set (a model removed, a skill deleted) and are not asked about.
fn assistant_ok(t: &Tools, key: &str, s: &AssistantSettings) -> Result<bool, String> {
    Ok(match key {
        "model" => match s.model.as_deref() {
            None => true,
            Some(m) if m.contains(':') => m.starts_with("claude:") && m.len() > "claude:".len(),
            Some(m) => !model_now(t, m)?.is_null(),
        },
        "language" => ["vi", "user"].contains(&s.language.as_str()),
        "panel_width" => s.panel_width >= PANEL_MIN_WIDTH,
        "max_steps" => (1..=MAX_STEPS).contains(&s.max_steps),
        "warm_hours" => (1..=MAX_WARM_HOURS).contains(&s.warm_hours),
        "warm_max" => s.warm_max <= MAX_WARM_CHATS,
        "learn_max" => (1..=MAX_LEARN).contains(&s.learn_max),
        "goal_turns" => (1..=MAX_TURNS).contains(&s.goal_turns),
        "claude_effort" => (s.claude_effort.as_deref()).is_none_or(|e| {
            let e = e.strip_suffix(crate::claude::ULTRA).unwrap_or(e);
            ["low", "medium", "high", "xhigh", "max"].contains(&e)
        }),
        "skills" => {
            let dir = t.data_dir.join("assistant").join("skills");
            let plain =
                |n: &str| !n.is_empty() && !n.contains(['/', '\\', ':']) && !n.starts_with('.');
            (s.skills.iter()).all(|n| plain(n) && dir.join(n).is_dir())
        }
        _ => true,
    })
}

/// How a value reads on a card or in the log.
fn said(v: &Value) -> String {
    match v {
        Value::Null => "(không đặt)".into(),
        Value::Bool(true) => "bật".into(),
        Value::Bool(false) => "tắt".into(),
        Value::String(s) if s.is_empty() => "(trống)".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn label(t: &Tools, name: &str) -> Result<String, String> {
    if let Some((id, key)) = plugin_key(name) {
        if key == CEILING_KEY {
            return Ok(format!("{CEILING} (plugin {id})"));
        }
        let (_, decl, _) = declared(t, id, key)?;
        return Ok(format!("{} (plugin {id})", decl.label));
    }
    Ok(known(name)?.2.to_owned())
}

fn set_words(t: &Tools, args: &Value) -> Result<String, String> {
    let name = text(args, "name")?;
    let (before, label) = (now(t, name)?, label(t, name)?);
    Ok(format!(
        "Đổi cài đặt {label}\n{} → {}",
        said(&before),
        said(&args["value"])
    ))
}

fn set(t: &Tools, args: &Value) -> Result<Value, String> {
    let name = text(args, "name")?;
    if args.get("value").is_none() {
        return Err("thiếu đối số `value`".into());
    }
    let value = &args["value"];
    let (before, label) = (now(t, name)?, label(t, name)?);
    let words = format!("{label}: {} → {}", said(&before), said(value));
    let asked = level(t, "settings_set", args) == Some(Level::Ask);
    let undo_id = change(t, "settings_set", name, &words, asked, value)?;
    Ok(json!({ "name": name, "before": before, "value": value, "undo_id": undo_id }))
}

/// Switches plugin `id` on or off.
pub(in crate::assistant) fn switch_plugin(t: &Tools, id: &str, on: bool) -> Result<Value, String> {
    let words = format!("{} plugin {id}", if on { "Bật" } else { "Tắt" });
    let name = format!("{PLUGIN_ON}{id}");
    let undo_id = change(t, "set_plugin_enabled", &name, &words, false, &on.into())?;
    Ok(json!({ "plugin": id, "enabled": on, "undo_id": undo_id }))
}

/// Writes `value` as `name`, keeps what was there and tells the window. No id when nothing changed.
fn change(
    t: &Tools,
    tool: &str,
    name: &str,
    words: &str,
    asked: bool,
    value: &Value,
) -> Result<Option<u64>, String> {
    undo::ready(&t.data_dir)?;
    not_editing(t, name)?;
    let before = now(t, name)?;
    let result = write(t, name, value);
    // The commands of models and plugins write the log themselves.
    if !name.contains('/') || name.ends_with(CEILING_KEY) {
        let mut action = Action::now(Actor::Assistant, tool, &format!("settings/{name}"), words);
        if let Err(e) = &result {
            (action.ok, action.summary) = (false, e.clone());
        }
        actions::note(&t.ctx, &action);
    }
    result?;
    refresh(t);
    let after = now(t, name)?;
    if before == after {
        return Ok(None);
    }
    let was = Was {
        name: name.to_owned(),
        before,
        after,
    };
    undo::keep_setting(&t.data_dir, words, &format!("settings/{name}"), asked, was).map(Some)
}

/// The Models page writes its whole list when the user saves it.
fn not_editing(t: &Tools, name: &str) -> Result<(), String> {
    if name.starts_with("model/") {
        t.not_editing(Item::Models)?;
    }
    Ok(())
}

/// What is written stays written when no window listens.
pub(in crate::assistant) fn refresh(t: &Tools) {
    let _ = t.host.ui(UiAsk::Refresh);
}

/// Puts back what `was` keeps; nothing when it was changed after that.
pub(super) fn take_back(t: &Tools, was: &Was) -> Result<(), String> {
    if now(t, &was.name)? != was.after {
        return Err(
            "chỗ này đã được đổi tiếp sau việc này nên không hoàn tác được. Chưa ghi gì".into(),
        );
    }
    not_editing(t, &was.name)?;
    write(t, &was.name, &was.before)?;
    refresh(t);
    Ok(())
}

fn models_of(t: &Tools) -> Models {
    Models::open(t.data_dir.join("models.json"))
}

/// `{model, options}`; null when there is no such model.
fn model_now(t: &Tools, id: &str) -> Result<Value, String> {
    let models = models_of(t);
    let list = models.list().map_err(|e| e.to_string())?;
    let Some(def) = list.iter().find(|m| m.id == id) else {
        return Ok(Value::Null);
    };
    let options = models.load_options().remove(id).unwrap_or_default();
    Ok(json!({ "model": models::to_value(def), "options": json(&options)? }))
}

fn write_model(t: &Tools, id: &str, value: &Value) -> Result<(), String> {
    let (models, by) = (models_of(t), Actor::Assistant);
    let had = !model_now(t, id)?.is_null();
    let mut options = models.load_options();
    if value.is_null() {
        if had {
            let store = t.secret_store()?;
            // The model is gone even when its key is not; `remove_model` says so.
            command::remove_model_and_key_as(&t.ctx, by, &models, &*store, id, &[])
                .map_err(|e| e.to_string())?;
        }
        options.remove(id);
    } else {
        let def = models::from_value(&value["model"])?;
        let kept: ModelOptions =
            serde_json::from_value(value["options"].clone()).map_err(|e| e.to_string())?;
        let done = if had {
            command::update_model_as(&t.ctx, by, &models, def)
        } else {
            command::add_model_as(&t.ctx, by, &models, def)
        };
        done.map_err(|e| e.to_string())?;
        options.insert(id.to_owned(), kept);
    }
    models.save_options(&options).map_err(|e| e.to_string())
}

/// The model as it is (null: new) and as `args` make it.
fn planned(t: &Tools, args: &Value) -> Result<(Value, Value), String> {
    let id = text(args, "id")?;
    let before = model_now(t, id)?;
    let mut after = before.clone();
    if before.is_null() {
        after = blank(id)?;
    }
    let given = args.as_object().ok_or("thiếu đối số")?;
    let mut model = after["model"].as_object().cloned().unwrap_or_default();
    put(&mut model, given.iter().filter(|(k, _)| *k != "options"))?;
    after["model"] = Value::Object(model);
    let after_model = models::from_value(&after["model"])?;
    if let Some(given) = args["options"].as_object() {
        let mut options = after["options"].as_object().cloned().unwrap_or_default();
        // Those that are not set are left out of the json.
        for k in [
            "price_cache_read",
            "price_cache_write_5m",
            "price_cache_write_1h",
            "cache_ttl_min",
            "resume_args",
            "session_field",
        ] {
            options.entry(k).or_insert(Value::Null);
        }
        put(&mut options, given.iter())?;
        options.retain(|_, v| !v.is_null());
        after["options"] = Value::Object(options);
    } else if !args["options"].is_null() {
        return Err("`options` phải là một đối tượng".into());
    }
    let options: ModelOptions = serde_json::from_value(after["options"].clone())
        .map_err(|e| format!("`options` không đúng: {e}"))?;
    let after = json!({ "model": models::to_value(&after_model), "options": json(&options)? });
    Ok((before, after))
}

/// A field that is not there is a mistake, never dropped in silence.
fn put<'a>(
    all: &mut Map<String, Value>,
    given: impl Iterator<Item = (&'a String, &'a Value)>,
) -> Result<(), String> {
    for (k, v) in given {
        let at = all
            .get_mut(k)
            .ok_or_else(|| format!("model không có ô `{k}`"))?;
        at.clone_from(v);
    }
    Ok(())
}

/// The fields that differ, as "ô: cũ → mới"; of a new model, those that are not as in a blank one.
fn differs(before: &Value, after: &Value) -> Result<Vec<String>, String> {
    let blank = blank("")?;
    let new = before.is_null();
    let before = if new { &blank } else { before };
    let mut out = Vec::new();
    for part in ["model", "options"] {
        let empty = Map::new();
        let now = after[part].as_object().unwrap_or(&empty);
        let old = before[part].as_object().unwrap_or(&empty);
        for k in now
            .keys()
            .chain(old.keys().filter(|k| !now.contains_key(*k)))
        {
            let (a, b) = (&before[part][k], &after[part][k]);
            if a != b {
                let from = if new {
                    String::new()
                } else {
                    format!("{} → ", said(a))
                };
                out.push(format!("{k}: {from}{}", said(b)));
            }
        }
    }
    Ok(out)
}

fn blank(id: &str) -> Result<Value, String> {
    let mut blank = models::blank();
    id.clone_into(&mut blank.id);
    Ok(json!({ "model": models::to_value(&blank), "options": json(&ModelOptions::default())? }))
}

fn save_words(t: &Tools, args: &Value) -> Result<String, String> {
    let (before, after) = planned(t, args)?;
    let id = text(args, "id")?;
    let head = if before.is_null() {
        format!("Thêm model `{id}`")
    } else {
        format!("Sửa model `{id}`. Khóa đã lưu của model sẽ được gửi tới địa chỉ ghi dưới đây")
    };
    Ok(format!("{head}\n{}", differs(&before, &after)?.join("\n")))
}

fn save_model(t: &Tools, args: &Value) -> Result<Value, String> {
    let id = text(args, "id")?;
    let (before, after) = planned(t, args)?;
    let what = if before.is_null() { "Thêm" } else { "Sửa" };
    let words = format!(
        "{what} model {id}: {}",
        differs(&before, &after)?.join("; ")
    );
    let asked = level(t, "model_save", args) == Some(Level::Ask);
    let undo_id = change(
        t,
        "model_save",
        &format!("model/{id}"),
        &words,
        asked,
        &after,
    )?;
    Ok(json!({ "id": id, "changed": differs(&before, &after)?, "undo_id": undo_id }))
}

fn remove_words(t: &Tools, args: &Value) -> Result<String, String> {
    let id = text(args, "id")?;
    let now = model_now(t, id)?;
    if now.is_null() {
        return Err(format!("không có model `{id}`"));
    }
    Ok(format!(
        "Xóa model `{id}` ({}) và khóa đã lưu của nó. Khóa không lấy lại được",
        said(&now["model"]["name"])
    ))
}

fn remove_model(t: &Tools, args: &Value) -> Result<Value, String> {
    let id = text(args, "id")?;
    remove_words(t, args)?;
    let words = format!("Xóa model {id}");
    let name = format!("model/{id}");
    let undo_id = change(t, "model_remove", &name, &words, true, &Value::Null)?;
    let mut done = json!({ "removed": id, "undo_id": undo_id });
    if !matches!(t.secret_store()?.get(&key_name(id)), Ok(None)) {
        done["warning"] =
            "chưa xóa được khóa đã lưu của model này. Thử lại bằng `delete_key`".into();
    }
    Ok(done)
}

fn test_model(t: &Tools, args: &Value) -> Result<Value, String> {
    let id = text(args, "id")?;
    let list = models_of(t).list().map_err(|e| e.to_string())?;
    let def = list.iter().find(|m| m.id == id);
    let def = def.ok_or_else(|| format!("không có model `{id}`"))?;
    Ok(match models::test_connection(&t.ctx, def) {
        ConnectResult::Connected => json!({ "connected": true }),
        ConnectResult::Failed(why) => json!({ "connected": false, "why": why }),
        ConnectResult::MissingEnv(name) => {
            json!({ "connected": false, "why": format!("chưa có khóa (biến {name} chưa đặt và chưa lưu khóa)") })
        }
    })
}
