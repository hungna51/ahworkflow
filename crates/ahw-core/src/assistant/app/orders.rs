//! What the user does on the Orders tab: the table, one order, its files and messages, several
//! orders at once, and the AI session of an order. Everything goes through the commands of the
//! Teams plugin the screens use.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::super::Level;
use super::super::tools::Tools;
use super::{AiAct, Item, Row, UiAsk, row, text};
use crate::actions::{self, Action, Actor};
use crate::donai::teams::teams_tab;
use crate::order_window::safe_to_open;
use crate::plugin_auto::{RUN_TIMEOUT, kind_name};
use crate::plugin_bang::{self, Filter, Orders, Query, Rel, Sort};
use crate::plugin_settings::ProcessEnv;
use crate::plugin_tab::{self, More, TIMEOUT, TabBody, TabError};
use crate::plugin_tim::side_command;

/// The largest `loc` list of a column the plugin takes.
const CODES_AT_ONCE: usize = 50;
/// The most orders the plugin edits at once.
const MOST_ORDERS: usize = 500;
/// Orders named one by one in the log; a card names them all.
const LOG_ORDERS: usize = 60;
/// Letters of a message on a card.
const MESSAGE_START: usize = 80;
/// Values of a column that are told.
const MOST_CHOICES: usize = 60;

pub(super) fn query_schema() -> Value {
    json!({ "type": "object", "description": "Cột là tên trong (`name`) mà orders_table trả về", "properties": {
        "group": { "type": "array", "items": { "type": "string" }, "description": "Nhóm theo cột, tối đa 2 cấp" },
        "sort": { "type": "object", "properties": {
            "column": { "type": "string" }, "desc": { "type": "boolean" } } },
        "filter": { "type": "object", "description": "{cột: [giá trị, ...]} (\"\" là ô trống, \"@Me\" là tôi) hoặc \
            {cột ngày: \"overdue\" | \"today\" | \"week\"}. Các cột nối bằng VÀ" } } })
}

pub(super) fn source() -> Value {
    json!({ "type": "string", "description": "Tên nguồn (danh sách); bỏ trống là nguồn đầu" })
}

pub(super) fn rows() -> Vec<Row> {
    let source = source();
    let order = json!({ "type": "string",
        "description": "Mã đơn; hai đơn trùng mã thì dùng `id:<id>` lấy từ orders_table" });
    let thread =
        json!({ "type": "string", "description": "Mã chuỗi, từ order_get phần `messages`" });
    vec![
        row(
            "orders_table",
            "Đọc bảng đơn: lọc, sắp xếp, nhóm, tìm. Trả các cột (tên trong, nhãn, kiểu, giá trị), các \
             chế độ xem và các đơn. `show` là true thì mở tab Đơn và hiện đúng bảng đó cho người dùng.",
            Level::Read,
            &[],
            json!({
                "source": source,
                "view": { "type": "string", "description": "Tên chế độ xem; bỏ trống là chế độ mặc định" },
                "query": query_schema(),
                "search": { "type": "string", "description": "Tìm như ô Tìm của bảng" },
                "limit": { "type": "integer", "description": "Số đơn trả về, 1 đến 200, mặc định 50" },
                "show": { "type": "boolean" }
            }),
        ),
        row(
            "order_get",
            "Đọc một đơn: mọi ô (giá trị, kiểu, sửa được không), tệp đính kèm, các chuỗi tin.",
            Level::Read,
            &["order"],
            json!({ "source": source, "order": order, "parts": { "type": "array",
                "items": { "type": "string", "enum": ["fields", "files", "messages"] },
                "description": "Mặc định chỉ `fields`" } }),
        ),
        row(
            "order_open",
            "Mở cửa sổ của một đơn cho người dùng xem. `ai` là true thì mở ở thẻ AI.",
            Level::Read,
            &["order"],
            json!({ "source": source, "order": order, "ai": { "type": "boolean" } }),
        ),
        row(
            "order_file_open",
            "Tải một tệp đính kèm của đơn về máy và mở cho người dùng xem. Chỉ mở tài liệu, bản vẽ, ảnh, chữ và zip.",
            Level::Read,
            &["order", "file"],
            json!({ "source": source, "order": order, "file": { "type": "string", "description": "Tên tệp" } }),
        ),
        row(
            "order_edit",
            "Sửa ô bất kỳ của một hoặc nhiều đơn trên Microsoft Lists. Người dùng xem giá trị cũ và mới \
             rồi mới ghi. undo_change không trả lại được việc này: muốn trả lại thì ghi các giá trị trong `before`.",
            Level::Ask,
            &["orders", "values"],
            json!({ "source": source, "orders": { "type": "array", "items": order },
                "values": { "type": "object", "description": "{cột: giá trị}, cột là tên trong hoặc nhãn. \
                    Ngày YYYY-MM-DD; ô nhiều giá trị và ô người là danh sách; null là xóa ô" } }),
        ),
        row(
            "order_file_delete",
            "Xóa một tệp đính kèm của đơn. Không lấy lại được từ app.",
            Level::Ask,
            &["order", "file"],
            json!({ "source": source, "order": order, "file": { "type": "string", "description": "Tên tệp" } }),
        ),
        row(
            "order_message",
            "Gửi tin vào đúng một chuỗi của đơn trên Teams, có @ và tệp kèm, như ô chat của cửa sổ đơn.",
            Level::Ask,
            &["order"],
            json!({ "source": source, "order": order, "thread": thread,
                "text": { "type": "string" },
                "mentions": { "type": "array", "items": { "type": "string" }, "description": "Tên hoặc email" },
                "files": { "type": "array", "items": { "type": "string" }, "description": "Đường dẫn đầy đủ, tối đa 10" } }),
        ),
        row(
            "order_react",
            "Thả tim, hoặc bỏ tim, ở một tin trong chuỗi của đơn.",
            Level::Ask,
            &["order", "thread", "message"],
            json!({ "source": source, "order": order, "thread": thread,
                "message": { "type": "string", "description": "Mã tin, từ order_get phần `messages`" },
                "on": { "type": "boolean", "description": "Mặc định true" } }),
        ),
        row(
            "order_send",
            "Chạy mục Gửi check hoặc Gửi hoàn thành trên một thư mục đơn, như menu chuột phải ở bảng Tệp. \
             Đọc câu trả về để biết đã gửi hay chưa.",
            Level::Ask,
            &["folder", "kind"],
            json!({ "folder": { "type": "string", "description": "Đường dẫn đầy đủ của thư mục đơn" },
                "kind": { "type": "string", "enum": ["check", "done"] } }),
        ),
        row(
            "order_ai",
            "Phiên AI làm đơn: `status` xem tình trạng, trong đó `watch` là điều Canh đơn thấy không ổn ở lượt đang chạy, `start` mở phiên, `send` nhắn thêm vào phiên đang có, \
             `stop` dừng, hủy việc đang xếp hàng và bỏ đơn khỏi danh sách chờ, `keep` bật hoặc tắt giữ ấm. Thẻ chờ duyệt gửi thì chỉ người dùng bấm.",
            Level::Direct,
            &["op", "order"],
            json!({ "op": { "type": "string", "enum": ["status", "start", "send", "stop", "keep"] },
                "source": source, "order": order,
                "text": { "type": "string", "description": "Lời nhắn của `send`" },
                "on": { "type": "boolean", "description": "Của `keep`" } }),
        ),
    ]
}

/// `{group, sort, filter}` of the tools as the query of the plugin.
pub(super) fn query_of(v: &Value) -> Result<Query, String> {
    let words = |v: &Value| -> Option<Vec<String>> {
        (v.as_array()?.iter())
            .map(|x| x.as_str().map(str::to_owned))
            .collect()
    };
    let mut q = Query::default();
    if !v["group"].is_null() {
        q.group = words(&v["group"]).ok_or("`group` phải là danh sách tên cột")?;
        if q.group.len() > plugin_bang::MAX_LEVELS {
            return Err("nhóm tối đa 2 cấp".into());
        }
    }
    if !v["sort"].is_null() {
        q.sort = Some(Sort {
            col: text(&v["sort"], "column")?.to_owned(),
            desc: v["sort"]["desc"].as_bool().unwrap_or(false),
        });
    }
    if !v["filter"].is_null() {
        let all = v["filter"]
            .as_object()
            .ok_or("`filter` phải là {cột: ...}")?;
        for (col, want) in all {
            let filter = match want.as_str() {
                Some("overdue") => Filter::Rel(Rel::Overdue),
                Some("today") => Filter::Rel(Rel::Today),
                Some("week") => Filter::Rel(Rel::Week),
                Some(one) => Filter::Values(vec![one.to_owned()]),
                None => Filter::Values(
                    words(want).ok_or_else(|| format!("lọc cột `{col}` phải là danh sách chữ"))?,
                ),
            };
            q.filter.insert(col.clone(), filter);
        }
    }
    Ok(q)
}

/// The Teams plugin and the source a call is about.
pub(super) struct Desk<'a> {
    tools: &'a Tools,
    dir: PathBuf,
    tab: Vec<String>,
    env: ProcessEnv,
    pub source: String,
}

/// An order as the user names it, and its row on Lists.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    source: String,
    id: String,
    code: String,
}

impl<'a> Desk<'a> {
    pub(super) fn open(tools: &'a Tools, args: &Value) -> Result<Self, String> {
        let plugins = (tools.plugins.as_ref()).ok_or("không có plugin nào ở đây")?;
        let (id, dir, tab) = teams_tab(plugins).ok_or("chưa bật plugin có tab Đơn")?;
        Ok(Self {
            tools,
            dir,
            tab,
            env: plugins.process_env(&id)?,
            source: args["source"].as_str().unwrap_or_default().trim().into(),
        })
    }

    fn run(&self, command: &[String], stdin: &Value, within: Duration) -> Result<Value, String> {
        plugin_tab::run_json(&self.dir, command, stdin, &self.env, within).map_err(|e| match e {
            // The words of the plugin, meant for the user.
            TabError::Exit { stderr, .. } if !stderr.trim().is_empty() => stderr.trim().to_owned(),
            TabError::Timeout(_) => format!(
                "plugin không trả lời sau {} giây, không rõ đã làm xong chưa. Đọc lại trước khi làm lại",
                within.as_secs()
            ),
            e => e.to_string(),
        })
    }

    /// A sibling of `tab don`: `tab <word>`.
    pub(super) fn side(
        &self,
        word: &str,
        stdin: &Value,
        within: Duration,
    ) -> Result<Value, String> {
        let command = side_command(&self.tab, word).ok_or("plugin không có lệnh này")?;
        self.run(&command, stdin, within)
    }

    /// A command of the order window.
    fn window(&self, what: &str, order: &Found, more: Value) -> Result<Value, String> {
        let mut command =
            side_command(&self.tab, "cua-so-don").ok_or("plugin không có lệnh này")?;
        command.push(what.to_owned());
        let mut stdin = json!({ "nguon": order.source, "don": order.id });
        if let (Some(all), Value::Object(more)) = (stdin.as_object_mut(), more) {
            all.extend(more);
        }
        self.run(&command, &stdin, RUN_TIMEOUT)
    }

    fn table(&self, query: &Value) -> Result<(Orders, More, Value), String> {
        let stdin = json!({ "inputs": { "nguon": self.source }, "truy_van": query });
        let raw = self.run(&self.tab, &stdin, 2 * TIMEOUT)?;
        let screen = plugin_tab::read_screen(&raw, &self.dir).map_err(|e| e.to_string())?;
        match screen.view.body {
            TabBody::Orders(o) => Ok((*o, screen.more, raw)),
            _ => Err("plugin không trả về bảng đơn".into()),
        }
    }

    /// The orders named, each once, in order. One that is missing or named twice on the list
    /// fails them all.
    fn find(&self, names: &[&str]) -> Result<Vec<Found>, String> {
        let mut names: Vec<&str> = names.iter().map(|n| n.trim()).collect();
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(*n));
        if names.is_empty() || names.contains(&"") {
            return Err("cần mã đơn".into());
        }
        if names.len() > MOST_ORDERS {
            return Err(format!("một lần tối đa {MOST_ORDERS} đơn"));
        }
        let (ids, codes): (Vec<&str>, Vec<&str>) = names.iter().partition(|n| n.starts_with("id:"));
        let ids: Vec<&str> = ids.iter().map(|i| i[3..].trim()).collect();
        let plain = |more: Value| json!({ "che_do_xem": "ALL", "nhom": [], "sap_xep": null, "lo": MOST_ORDERS, "loc": more });
        let mut asks: Vec<Value> = (codes.chunks(CODES_AT_ONCE))
            .map(|c| plain(json!({ "Title": c })))
            .collect();
        if !ids.is_empty() {
            let mut q = plain(json!({}));
            q["ids"] = json!(ids);
            asks.push(q);
        }
        let mut all: Vec<Found> = Vec::new();
        for q in asks {
            let (o, more, _) = self.table(&q)?;
            // The list decides the order of its columns.
            let code = (o.cols.iter())
                .position(|c| c.name == "Title" || c.name.starts_with("LinkTitle"))
                .unwrap_or(0);
            for (id, cells) in more.row_ids.iter().zip(&o.rows) {
                if !id.is_empty() && all.iter().all(|f| f.id != *id) {
                    all.push(Found {
                        source: o.source.clone(),
                        id: id.clone(),
                        code: cells.get(code).cloned().unwrap_or_default(),
                    });
                }
            }
        }
        (names.iter())
            .map(|n| {
                let id = n.strip_prefix("id:").map(str::trim);
                let mut hits = (all.iter()).filter(|f| id.map_or(f.code == *n, |id| f.id == id));
                let hit = hits.next().ok_or_else(|| format!("không thấy đơn `{n}`"))?;
                let more: Vec<String> = hits.map(|f| format!("id:{}", f.id)).collect();
                if more.is_empty() {
                    return Ok(hit.clone());
                }
                Err(format!(
                    "có nhiều đơn mã `{n}`: id:{}, {}. Hỏi người dùng rồi dùng `id:`",
                    hit.id,
                    more.join(", ")
                ))
            })
            .collect()
    }

    fn one(&self, args: &Value) -> Result<Found, String> {
        let mut found = self.find(&[text(args, "order")?])?;
        Ok(found.remove(0))
    }

    /// Who the writes of the plugin are signed by, for the cards.
    fn account(&self, order: &Found) -> String {
        let said = self.window("dang-dung", order, json!({}));
        let name = said
            .ok()
            .and_then(|v| v["tai_khoan"].as_str().map(str::to_owned));
        name.unwrap_or_else(|| "(không đọc được tên tài khoản)".into())
    }

    fn note<T>(&self, tool: &str, target: &str, words: &str, done: &Result<T, String>) {
        let mut action = Action::now(Actor::Assistant, tool, target, words);
        if let Err(e) = done {
            (action.ok, action.summary) = (false, format!("{words}: {e}"));
        }
        actions::note(&self.tools.ctx, &action);
    }

    /// The tables and windows of `source` read again.
    pub(super) fn refresh(&self, source: &str, ids: Vec<String>) {
        let _ = self.tools.host.ui(UiAsk::OrdersChanged {
            source: source.to_owned(),
            ids,
        });
    }

    /// A write on one order: only when its window has nothing unsaved.
    fn write(
        &self,
        tool: &str,
        order: &Found,
        words: &str,
        what: &str,
        stdin: Value,
    ) -> Result<Value, String> {
        let target = format!("order/{}", order.code);
        let done = self.window(what, order, stdin);
        self.note(tool, &target, words, &done);
        let done = done?;
        self.refresh(&order.source, vec![order.id.clone()]);
        Ok(done)
    }
}

fn fields(doc: &Value) -> impl Iterator<Item = &Value> {
    (doc["form"]["groups"].as_array().into_iter().flatten())
        .flat_map(|g| g["fields"].as_array().into_iter().flatten())
}

/// A value of a cell in words.
fn shown(v: &Value) -> String {
    match v {
        Value::Null => "(trống)".into(),
        Value::String(s) if s.trim().is_empty() => "(trống)".into(),
        Value::String(s) => s.clone(),
        Value::Array(a) if a.is_empty() => "(trống)".into(),
        Value::Array(a) => a.iter().map(shown).collect::<Vec<_>>().join(", "),
        v => v.to_string(),
    }
}

/// `new` is of a shape the plugin writes as the card shows it: it drops what it does not know.
fn fits(field: &Value, new: &Value) -> Result<(), String> {
    let label = field["label"].as_str().unwrap_or("?");
    let word = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
    let empty = match new {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    };
    if empty && field["required"] == Value::Bool(true) {
        return Err(format!("ô `{label}` bắt buộc có giá trị"));
    }
    let many = matches!(field["kind"].as_str(), Some("person" | "multichoice"));
    match new {
        Value::Null | Value::String(_) => Ok(()),
        Value::Array(a) if many && a.iter().all(word) => Ok(()),
        _ if many => Err(format!("ô `{label}` nhận null, một chữ hoặc danh sách chữ")),
        Value::Array(_) | Value::Object(_) => Err(format!("ô `{label}` chỉ nhận một giá trị")),
        _ => Ok(()),
    }
}

/// An edit made ready: the orders, the values by the inner names of the columns, and lines
/// `label: old → new` (old only for one order).
struct Edit {
    orders: Vec<Found>,
    values: Map<String, Value>,
    lines: Vec<String>,
    before: Map<String, Value>,
}

fn edit_of(desk: &Desk, args: &Value) -> Result<Edit, String> {
    let names: Option<Vec<&str>> =
        (args["orders"].as_array()).and_then(|a| a.iter().map(Value::as_str).collect());
    let orders = desk.find(&names.ok_or("`orders` phải là danh sách mã đơn")?)?;
    let said = (args["values"].as_object().filter(|v| !v.is_empty())).ok_or("cần ít nhất một ô")?;
    let doc = desk.window("doc", &orders[0], json!({}))?;
    let (mut values, mut lines, mut before) = (Map::new(), Vec::new(), Map::new());
    for (col, new) in said {
        let by = |key: &str| {
            let mut hits = fields(&doc).filter(|f| f[key].as_str() == Some(col.trim()));
            hits.next().filter(|_| hits.next().is_none())
        };
        let field = by("name").or_else(|| by("label"));
        let field = field.ok_or_else(|| format!("đơn không có ô `{col}`"))?;
        let (name, label) = (field["name"].as_str(), field["label"].as_str());
        let name = name.ok_or("ô không có tên")?;
        let label = label.unwrap_or(name);
        if field["editable"] != Value::Bool(true) {
            return Err(format!("ô `{label}` không sửa được"));
        }
        fits(field, new)?;
        lines.push(if orders.len() == 1 {
            format!("{label}: {} → {}", shown(&field["value"]), shown(new))
        } else {
            format!("{label} → {}", shown(new))
        });
        before.insert(name.to_owned(), field["value"].clone());
        if values.insert(name.to_owned(), new.clone()).is_some() {
            return Err(format!("ô `{label}` được nêu hai lần"));
        }
    }
    Ok(Edit {
        orders,
        values,
        lines,
        before,
    })
}

/// The codes, at most `most`; one that two orders share is told apart by its row.
fn listed(orders: &[Found], most: usize) -> String {
    let twice = |o: &Found| orders.iter().filter(|x| x.code == o.code).count() > 1;
    let codes: Vec<String> = (orders.iter().take(most))
        .map(|o| {
            if twice(o) {
                format!("{} (id:{})", o.code, o.id)
            } else {
                o.code.clone()
            }
        })
        .collect();
    let mut out = codes.join(", ");
    if orders.len() > most {
        out += &format!(" và {} đơn nữa", orders.len() - most);
    }
    out
}

/// What tells the user which thread `thread` is (none: the first), with its messages.
fn thread_words(
    desk: &Desk,
    order: &Found,
    thread: Option<&str>,
) -> Result<(String, Value), String> {
    let mut chat = desk.window("chat-doc", order, json!({ "anh": false }))?;
    let mut all = chat["chuoi"].as_array_mut().into_iter().flatten();
    let one = match thread {
        Some(id) => {
            let hit = all.find(|c| c["id"].as_str() == Some(id));
            hit.ok_or_else(|| format!("đơn {} không có chuỗi `{id}`", order.code))?
        }
        None => match all.next() {
            Some(c) => c,
            None => return Ok(("chưa có chuỗi nào, sẽ tạo mới".into(), Value::Null)),
        },
    };
    let last = (one["tin"].as_array().into_iter().flatten().last())
        .map_or("chưa có tin nào".into(), message_words);
    let column = one["cot"].as_str().unwrap_or("?");
    let words = format!("cột {column}, tin cuối là {last}");
    Ok((words, one["tin"].take()))
}

/// Who wrote a message and how it begins.
fn message_words(m: &Value) -> String {
    let said = m["noi_dung"].as_str().unwrap_or("").replace('\n', " ");
    let mut start: String = said.chars().take(MESSAGE_START).collect();
    if said.chars().count() > MESSAGE_START {
        start.push('…');
    }
    format!("{}: \"{start}\"", m["nguoi"].as_str().unwrap_or("?"))
}

fn words_of(args: &Value, key: &str) -> Vec<String> {
    (args[key].as_array().into_iter().flatten())
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

pub(super) fn level(name: &str, args: &Value) -> Option<Level> {
    if name != "order_ai" {
        return None;
    }
    Some(match super::op(args) {
        "status" => Level::Read,
        "stop" | "send" | "keep" => Level::Direct,
        _ => Level::Ask,
    })
}

/// What the card says. An error here means the call cannot work; it is said instead.
pub(super) fn describe(tools: &Tools, name: &str, args: &Value) -> Option<Result<String, String>> {
    let on_order = |say: &dyn Fn(&Desk, &Found) -> Result<String, String>| {
        let desk = Desk::open(tools, args)?;
        let order = desk.one(args)?;
        say(&desk, &order)
    };
    Some(match name {
        "order_edit" => (|| {
            let desk = Desk::open(tools, args)?;
            let e = edit_of(&desk, args)?;
            let who = desk.account(&e.orders[0]);
            let what = if e.orders.len() == 1 {
                format!("Sửa đơn {} trên Lists", e.orders[0].code)
            } else {
                format!(
                    "Sửa {} đơn trên Lists: {}",
                    e.orders.len(),
                    listed(&e.orders, usize::MAX)
                )
            };
            Ok(format!("{what}\n{}\nĐứng tên: {who}", e.lines.join("\n")))
        })(),
        "order_file_delete" => on_order(&|desk, o| {
            let file = file_of(desk, o, args)?;
            Ok(format!(
                "Xóa tệp \"{}\" khỏi đơn {}. Không lấy lại được từ app.",
                file["ten"].as_str().unwrap_or("?"),
                o.code
            ))
        }),
        "order_message" => on_order(&|desk, o| {
            let mut words = format!("Gửi tin vào chuỗi của đơn {} trên Teams", o.code);
            let (thread, _) = thread_words(desk, o, args["thread"].as_str())?;
            words += &format!("\nChuỗi: {thread}");
            words += &format!("\nĐứng tên: {}", desk.account(o));
            for (label, key) in [("Nhắc", "mentions"), ("Tệp", "files")] {
                let all = words_of(args, key);
                if !all.is_empty() {
                    words += &format!("\n{label}: {}", all.join(", "));
                }
            }
            words += &format!("\n\n{}", args["text"].as_str().unwrap_or_default());
            Ok(words)
        }),
        "order_react" => on_order(&|desk, o| {
            let tin = text(args, "message")?;
            let (_, all) = thread_words(desk, o, args["thread"].as_str())?;
            let mut all = all.as_array().into_iter().flatten();
            let tin = all.find(|m| m["id"].as_str() == Some(tin));
            let tin = message_words(tin.ok_or("chuỗi không có tin này")?);
            let act = if args["on"].as_bool().unwrap_or(true) {
                "Thả tim"
            } else {
                "Bỏ mọi biểu cảm của bạn"
            };
            Ok(format!("{act} ở tin trong chuỗi của đơn {}\n{tin}", o.code))
        }),
        "order_send" => {
            let what = if args["kind"] == "done" {
                "Gửi hoàn thành"
            } else {
                "Gửi check"
            };
            let folder = args["folder"].as_str().unwrap_or("?");
            Ok(format!(
                "Chạy mục {what} trên thư mục {folder}, như menu ở bảng Tệp. Mục này nói bước tiếp \
                 theo; có khi còn phải xác nhận ở tab Đơn"
            ))
        }
        "order_ai" => on_order(&|_, o| {
            Ok(format!(
                "Mở phiên AI làm đơn {} ({}). Tốn lượt AI.",
                o.code, o.source
            ))
        }),
        _ => return None,
    })
}

fn file_of(desk: &Desk, order: &Found, args: &Value) -> Result<Value, String> {
    let name = text(args, "file")?;
    let all = desk.window("tep-ds", order, json!({}))?;
    (all["tep"].as_array().into_iter().flatten())
        .find(|f| f["ten"].as_str() == Some(name))
        .cloned()
        .ok_or_else(|| format!("đơn {} không có tệp `{name}`", order.code))
}

fn orders_table(tools: &Tools, args: &Value) -> Result<Value, String> {
    let desk = Desk::open(tools, args)?;
    let mut query = json!({});
    if let Some(view) = args["view"].as_str() {
        query["che_do_xem"] = json!(view);
    }
    if !args["query"].is_null() {
        // Only what is said goes over the view.
        let q = query_of(&args["query"])?.to_json();
        for (ours, theirs) in [("group", "nhom"), ("sort", "sap_xep"), ("filter", "loc")] {
            if !args["query"][ours].is_null() {
                query[theirs] = q[theirs].clone();
            }
        }
    }
    if let Some(words) = args["search"].as_str().filter(|s| !s.trim().is_empty()) {
        query["tim"] = json!({ "chuoi": words });
    }
    let screen = json!({ "inputs": { "nguon": desk.source }, "truy_van": query.clone() });
    query["lo"] = json!(args["limit"].as_u64().unwrap_or(50).clamp(1, 200));
    let (o, more, raw) = desk.table(&query)?;
    let rows: Vec<Value> = (more.row_ids.iter().zip(&o.rows).enumerate())
        .filter(|(_, (id, _))| !id.is_empty())
        .map(|(at, (id, cells))| {
            let cells: Map<String, Value> = (o.columns.iter().zip(cells))
                .filter(|(_, c)| !c.is_empty())
                .map(|(l, c)| (l.clone(), json!(c)))
                .collect();
            let mut row = json!({ "id": format!("id:{id}"), "cells": cells });
            if let Some(g) = o.row_groups.get(at).filter(|g| !g.is_empty()) {
                row["group"] = json!(g);
            }
            row
        })
        .collect();
    let columns: Vec<Value> = (o.cols.iter())
        .map(|c| {
            let choices: Vec<&str> = (c.choices.iter())
                .take(MOST_CHOICES)
                .map(|p| p.label.as_str())
                .collect();
            json!({ "name": c.name, "label": c.label, "type": kind_name(&c.kind), "many": c.multi, "choices": choices })
        })
        .collect();
    let mut out = json!({
        "source": o.source, "sources": o.sources, "view": o.view,
        "views": o.views.iter().map(|v| &v.name).collect::<Vec<_>>(),
        "applied": raw["ap_dung"], "columns": columns, "orders": rows,
        "total": o.total, "more": o.has_more, "notes": o.notes,
    });
    if args["show"].as_bool() == Some(true) {
        out["shown"] = json!(match tools.host.ui(UiAsk::Table(screen)) {
            Ok(_) => json!(true),
            Err(e) => json!(e),
        });
    }
    Ok(out)
}

fn order_get(desk: &Desk, args: &Value) -> Result<Value, String> {
    let order = desk.one(args)?;
    let mut parts = words_of(args, "parts");
    if parts.is_empty() {
        parts.push("fields".into());
    }
    let mut out =
        json!({ "source": order.source, "order": order.code, "id": format!("id:{}", order.id) });
    for part in parts {
        match part.as_str() {
            "fields" => {
                let doc = desk.window("doc", &order, json!({}))?;
                let all: Vec<Value> = fields(&doc)
                    .map(|f| {
                        let choices: Vec<&Value> = (f["choices"].as_array().into_iter().flatten())
                            .take(MOST_CHOICES)
                            .map(|c| &c["value"])
                            .collect();
                        json!({ "name": f["name"], "label": f["label"], "type": f["kind"],
                            "editable": f["editable"], "required": f["required"],
                            "value": f["value"], "choices": choices })
                    })
                    .collect();
                out["fields"] = json!(all);
                out["may_edit"] = doc["quyen"]["sua"].clone();
            }
            "files" => {
                let files = desk.window("tep-ds", &order, json!({}))?;
                out["files"] = files["tep"].clone();
            }
            "messages" => {
                let mut chat = desk.window("chat-doc", &order, json!({ "anh": false }))?;
                let threads = chat["chuoi"].as_array_mut().into_iter().flatten();
                for m in threads.flat_map(|c| c["tin"].as_array_mut().into_iter().flatten()) {
                    if let Some(m) = m.as_object_mut() {
                        // Pictures and cards are for the window.
                        m.remove("anh_thieu");
                        m.remove("the");
                    }
                }
                out["threads"] = chat["chuoi"].take();
            }
            other => return Err(format!("không có phần `{other}`")),
        }
    }
    Ok(out)
}

fn order_edit(desk: &Desk, args: &Value) -> Result<Value, String> {
    let e = edit_of(desk, args)?;
    desk.tools.not_editing(Item::Orders {
        source: e.orders[0].source.clone(),
        ids: e.orders.iter().map(|o| o.id.clone()).collect(),
    })?;
    let words = format!(
        "Sửa đơn {}: {}",
        listed(&e.orders, LOG_ORDERS),
        e.lines.join("; ")
    );
    if let [order] = e.orders.as_slice() {
        let done = desk.write(
            "order_edit",
            order,
            &words,
            "luu",
            json!({ "cot": e.values }),
        )?;
        return Ok(
            json!({ "edited": order.code, "columns": done["da_sua"], "account": done["tai_khoan"],
            "before": e.before }),
        );
    }
    let ids: Vec<String> = e.orders.iter().map(|o| o.id.clone()).collect();
    let source = &e.orders[0].source;
    let stdin = plugin_bang::many_stdin(source, &ids, &Value::Object(e.values));
    let done = desk.side("sua-nhieu", &stdin, RUN_TIMEOUT);
    desk.note("order_edit", &format!("orders/{source}"), &words, &done);
    // Some may have been written even when it failed.
    desk.refresh(source, ids);
    let done = done?;
    let code = |id: &Value| {
        let hit = e.orders.iter().find(|o| Some(o.id.as_str()) == id.as_str());
        hit.map_or_else(|| shown(id), |o| o.code.clone())
    };
    let list = |key: &str| done[key].as_array().cloned().unwrap_or_default();
    Ok(json!({
        "edited": list("da_sua").iter().map(code).collect::<Vec<_>>(),
        "failed": list("loi").iter()
            .map(|f| json!({ "order": code(&f["id"]), "why": f["ly_do"] })).collect::<Vec<_>>(),
        "account": done["tai_khoan"],
    }))
}

fn order_send(tools: &Tools, args: &Value) -> Result<Value, String> {
    let folder = PathBuf::from(text(args, "folder")?);
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(format!("không có thư mục {}", folder.display()));
    }
    let name = match args["kind"].as_str() {
        Some("check") => "gui-check",
        Some("done") => "gui-hoan-thanh",
        _ => return Err("`kind` là `check` hoặc `done`".into()),
    };
    let plugins = (tools.plugins.as_ref()).ok_or("không có plugin nào ở đây")?;
    let menu = (plugins.file_menus().into_iter()).find(|m| m.name == name);
    let menu = menu.ok_or("chưa bật plugin có mục gửi này")?;
    let env = plugins.process_env(&menu.plugin_id)?;
    let done = crate::plugin::run_file_menu(&menu, &folder, true, &env);
    let words = format!("{}: {}", menu.title, folder.display());
    let mut action = Action::now(
        Actor::Assistant,
        "order_send",
        &format!("folder/{}", folder.display()),
        &words,
    );
    action.ok = done.is_ok();
    actions::note(&tools.ctx, &action);
    Ok(json!({ "said": done? }))
}

fn order_ai(desk: &Desk, args: &Value) -> Result<Value, String> {
    let act = match text(args, "op")? {
        "status" => AiAct::Look,
        "start" => AiAct::Start,
        "send" => AiAct::Send(text(args, "text")?.to_owned()),
        "stop" => AiAct::Stop,
        "keep" => AiAct::Keep(args["on"].as_bool().ok_or("`keep` cần `on`")?),
        other => return Err(format!("không có `op` `{other}`")),
    };
    let order = desk.one(args)?;
    let words = match &act {
        AiAct::Look => None,
        AiAct::Start => Some("Mở phiên AI làm đơn".to_owned()),
        AiAct::Send(t) => Some(format!("Nhắn phiên AI: {t}")),
        AiAct::Stop => Some("Dừng phiên AI".into()),
        AiAct::Keep(true) => Some("Bật giữ ấm phiên AI".into()),
        AiAct::Keep(false) => Some("Tắt giữ ấm phiên AI".into()),
    };
    let done = desk.tools.host.ui(UiAsk::OrderAi {
        source: order.source.clone(),
        id: order.id.clone(),
        code: order.code.clone(),
        act,
    });
    if let Some(words) = words {
        let words = format!("{words} (đơn {})", order.code);
        desk.note("order_ai", &format!("order/{}", order.code), &words, &done);
    }
    done
}

/// Opens the session of the order with this code for the user, from their phone (G33).
pub fn start(tools: &Tools, code: &str) -> Result<(), String> {
    let args = json!({ "order": code });
    let order = Desk::open(tools, &args)?.one(&args)?;
    let ask = UiAsk::OrderAi {
        source: order.source,
        id: order.id,
        code: order.code,
        act: AiAct::Start,
    };
    tools.host.ui(ask).map(|_| ())
}

pub(super) fn call(tools: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "orders_table" => return orders_table(tools, args),
        "order_send" => return order_send(tools, args),
        _ => {}
    }
    let desk = Desk::open(tools, args)?;
    match name {
        "order_get" => order_get(&desk, args),
        "order_edit" => order_edit(&desk, args),
        "order_ai" => order_ai(&desk, args),
        "order_open" => {
            let o = desk.one(args)?;
            tools.host.ui(UiAsk::Order {
                source: o.source,
                id: o.id,
                code: o.code.clone(),
                ai: args["ai"].as_bool().unwrap_or(false),
            })?;
            Ok(json!({ "opened": o.code }))
        }
        "order_file_open" => {
            let o = desk.one(args)?;
            let file = file_of(&desk, &o, args)?;
            if !safe_to_open(file["ten"].as_str().unwrap_or_default()) {
                return Err(
                    "loại tệp này có thể chạy được nên không mở hộ. Người dùng tự mở nếu cần"
                        .into(),
                );
            }
            let got = desk.window("tep-mo", &o, json!({ "duong_dan": file["duong_dan"] }))?;
            let path = got["duong_dan_may"]
                .as_str()
                .filter(|p| safe_to_open(p))
                .ok_or("plugin không trả về tệp mở được")?;
            tools.host.ui(UiAsk::File(PathBuf::from(path)))?;
            Ok(json!({ "opened": path }))
        }
        "order_file_delete" => {
            let o = desk.one(args)?;
            let file = file_of(&desk, &o, args)?;
            let name = file["ten"].as_str().unwrap_or_default();
            let words = format!("Xóa tệp \"{name}\" của đơn {}", o.code);
            desk.write(
                "order_file_delete",
                &o,
                &words,
                "tep-xoa",
                json!({ "ten": name }),
            )?;
            Ok(json!({ "deleted": name, "order": o.code }))
        }
        "order_message" => {
            let (body, files) = (
                args["text"].as_str().unwrap_or_default(),
                words_of(args, "files"),
            );
            if body.trim().is_empty() && files.is_empty() {
                return Err("tin cần chữ hoặc tệp".into());
            }
            if let Some(gone) = (files.iter()).find(|f| {
                let p = Path::new(f);
                !p.is_absolute() || !p.is_file()
            }) {
                return Err(format!("không có tệp {gone}"));
            }
            let o = desk.one(args)?;
            let mut stdin =
                json!({ "noi_dung": body, "tag": words_of(args, "mentions"), "tep": files });
            if let Some(t) = args["thread"].as_str() {
                stdin["chuoi"] = json!(t);
            }
            let words = format!("Gửi tin vào chuỗi của đơn {}", o.code);
            let done = desk.write("order_message", &o, &words, "chat-gui", stdin)?;
            Ok(
                json!({ "sent": o.code, "thread": done["chuoi"], "new_thread": done["tao_chuoi_moi"],
                "account": done["tai_khoan"], "warning": done["canh_bao"] }),
            )
        }
        "order_react" => {
            let on = args["on"].as_bool().unwrap_or(true);
            let (thread, message) = (text(args, "thread")?, text(args, "message")?);
            let o = desk.one(args)?;
            let words = format!(
                "{} ở chuỗi của đơn {}",
                if on { "Thả tim" } else { "Bỏ tim" },
                o.code
            );
            let stdin = json!({ "chuoi": thread, "tin": message, "loai": "heart", "bat": on });
            desk.write("order_react", &o, &words, "chat-cam-xuc", stdin)?;
            Ok(json!({ "reacted": message, "on": on }))
        }
        _ => Err("không có công cụ này".into()),
    }
}
