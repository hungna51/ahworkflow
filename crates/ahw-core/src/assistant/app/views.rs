//! What the Orders tab keeps on this machine: the saved views and their row colours, the tags,
//! and the Auto rules. The plugin keeps them, so a change is taken back by asking it for the
//! opposite, and only while the thing is still as the assistant left it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::Level;
use super::super::tools::Tools;
use super::orders::{Desk, query_of, query_schema, source};
use super::processes::lines_changed;
use super::{Row, read, row, text, undo};
use crate::actions::{self, Action, Actor};
use crate::plugin_auto::{AutoOp, RUN_TIMEOUT, build_ai_prompt};
use crate::plugin_bang::ViewOp;
use crate::plugin_mau;
use crate::plugin_tab::TIMEOUT;
use crate::plugin_tim::TagOp;

const VIEWS: &str = "che-do-xem-luu";
const TAGS: &str = "tag";
const AUTO: &str = "auto";
/// The built-in view that is always there.
const ALL: &str = "ALL";
/// The name under which the order of the tags is kept.
const ORDER: &str = "*thu-tu";

/// How a change the plugin keeps is taken back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Back {
    source: String,
    /// The command: `tab <word>`.
    word: String,
    /// What was changed, by its name after the change, and how the change left it.
    name: String,
    after: Value,
    /// What the command is given, in order.
    steps: Vec<Value>,
}

pub(super) fn rows() -> Vec<Row> {
    let source = source();
    let name = json!({ "type": "string" });
    vec![
        row(
            "order_views",
            "Chế độ xem đã lưu của bảng đơn và màu dòng: `list`, `save` (tạo mới từ `query`), `overwrite` \
             (đổi `query`), `rename`, `delete`, `default`, `clear_default`, `colors` (thay cả bộ màu; tên ALL cũng được).",
            Level::Undoable,
            &["op"],
            json!({
                "op": { "type": "string", "enum": ["list", "save", "overwrite", "rename", "delete", "default", "clear_default", "colors"] },
                "source": source, "name": name, "new_name": name, "query": query_schema(),
                "colors": { "type": "array", "description": "Tối đa 10; dòng khớp điều kiện đầu tiên lấy màu đó",
                    "items": { "type": "object", "properties": {
                        "column": { "type": "string", "description": "Tên trong của cột" },
                        "condition": { "type": "string", "enum": ["bang", "chua", "truoc_hom_nay", "sau_hom_nay"] },
                        "value": { "type": "string" },
                        "color": { "type": "string", "description": "#RRGGBB" } },
                        "required": ["column", "condition", "color"] } }
            }),
        ),
        row(
            "order_tags",
            "Nhãn lọc nhanh trên bảng đơn: `list`, `create` (lọc đúng một cột), `edit` (tên, màu), \
             `order` (thứ tự), `hide` (nhãn tự tạo thì xóa, nhãn có sẵn thì ẩn), `restore` (hiện lại nhãn có sẵn).",
            Level::Undoable,
            &["op"],
            json!({
                "op": { "type": "string", "enum": ["list", "create", "edit", "order", "hide", "restore"] },
                "source": source, "name": name, "new_name": name,
                "color": { "type": "string", "description": "Một màu trong `bang_mau` mà `list` trả về" },
                "query": query_schema(),
                "names": { "type": "array", "items": { "type": "string" }, "description": "Của `order`: mọi nhãn theo thứ tự mới" }
            }),
        ),
        row(
            "auto_rules",
            "Quy tắc Auto của bảng đơn: `list`, `format` (cách viết một quy tắc), `check` (kiểm `rule`), \
             `try` (chạy thử, không gửi gì), `add` (thêm, luôn ở trạng thái tắt), `update`, `on`, `off`, `delete`, `run` (chạy thật ngay).",
            Level::Undoable,
            &["op"],
            json!({
                "op": { "type": "string", "enum": ["list", "format", "check", "try", "add", "update", "on", "off", "delete", "run"] },
                "source": source, "name": name,
                "rule": { "type": "object", "description": "Quy tắc theo `format`" }
            }),
        ),
    ]
}

/// The state of one thing the plugin keeps; `null` when it is not there.
fn state(desk: &Desk, word: &str, name: &str) -> Result<Value, String> {
    let said = desk.side(word, &stdin(desk, json!({ "thao_tac": "ds" })), TIMEOUT)?;
    Ok(state_in(&said, word, name))
}

fn state_in(said: &Value, word: &str, name: &str) -> Value {
    let list = said[match word {
        VIEWS => "ds_che_do_xem",
        TAGS => "tag",
        _ => "auto",
    }]
    .as_array();
    let mut all = list.into_iter().flatten();
    if name == ORDER {
        return json!(all.map(|t| &t["ten"]).collect::<Vec<_>>());
    }
    let Some(one) = all.find(|v| v["ten"].as_str() == Some(name)) else {
        return Value::Null;
    };
    if word == AUTO {
        // Its history moves with every run.
        return json!({ "ten": one["ten"], "bat": one["bat"], "quy_tac": one["quy_tac"] });
    }
    let mut one = one.clone();
    if let Some(one) = one.as_object_mut() {
        // Said only in the answer to the change itself.
        one.remove("khong_con");
    }
    one
}

fn stdin(desk: &Desk, mut more: Value) -> Value {
    more["inputs"] = json!({ "nguon": desk.source });
    more
}

/// A change made ready.
struct Change {
    word: &'static str,
    give: Value,
    /// The name it has afterwards.
    name: String,
    words: String,
    /// Empty: it cannot be taken back.
    back: Vec<Value>,
}

/// Does the change and keeps how to take it back; what the plugin says.
fn make(
    tools: &Tools,
    desk: &Desk,
    tool: &str,
    asked: bool,
    c: Change,
) -> Result<(Value, Option<u64>), String> {
    undo::ready(&tools.data_dir)?;
    let done = desk.side(c.word, &c.give, RUN_TIMEOUT);
    let mut action = Action::now(
        Actor::Assistant,
        tool,
        &format!("{tool}/{}", c.name),
        &c.words,
    );
    if let Err(e) = &done {
        (action.ok, action.summary) = (false, format!("{}: {e}", c.words));
    }
    actions::note(&tools.ctx, &action);
    let done = done?;
    let mut done = done;
    let source = done["nguon"].as_str().unwrap_or(&desk.source).to_owned();
    desk.refresh(&source, vec![]);
    if c.back.is_empty() {
        return Ok((done, None));
    }
    let mut steps = c.back;
    for step in &mut steps {
        // The first source may be another one by then.
        step["inputs"]["nguon"] = json!(source);
    }
    let back = Back {
        after: state_in(&done, c.word, &c.name),
        source,
        word: c.word.to_owned(),
        name: c.name.clone(),
        steps,
    };
    let target = format!("{tool}/{}", c.name);
    match undo::keep_back(&tools.data_dir, &c.words, &target, asked, back) {
        Ok(id) => Ok((done, Some(id))),
        // It is done: an error here would have it done again.
        Err(e) => {
            let said = done["thong_bao"].as_str().unwrap_or("");
            done["thong_bao"] = json!(format!("{said} Đã làm, nhưng không hoàn tác được: {e}"));
            Ok((done, None))
        }
    }
}

/// What taking an Auto rule back does, for the card: it may set a rule going.
pub(super) fn back_words(back: &Back) -> String {
    if back.word != AUTO {
        return String::new();
    }
    let rule = &back.after["quy_tac"];
    let on = back.after["bat"] == Value::Bool(true);
    let mut out = String::new();
    for step in &back.steps {
        let to = || -> Value {
            let said = step["quy_tac"].as_str().unwrap_or_default();
            serde_json::from_str(said).unwrap_or_default()
        };
        out += "\n";
        out += &match step["thao_tac"].as_str().unwrap_or("") {
            "bat" if step["bat"] == Value::Bool(true) => {
                format!("BẬT lại quy tắc này: từ nay nó tự chạy\n{}", pretty(rule))
            }
            "bat" => format!("TẮT lại quy tắc này\n{}", pretty(rule)),
            "them" => format!("Thêm lại quy tắc này, ở trạng thái tắt\n{}", pretty(&to())),
            "sua" => format!(
                "Trả quy tắc ({}) về như trước:\n{}",
                if on { "đang bật" } else { "đang tắt" },
                lines_changed(&pretty(rule), &pretty(&to()), usize::MAX)
            ),
            _ => format!("Xóa quy tắc này\n{}", pretty(rule)),
        };
    }
    out
}

/// Takes a change of the plugin back.
pub(super) fn take_back(tools: &Tools, back: &Back) -> Result<(), String> {
    let desk = Desk::open(tools, &json!({ "source": back.source }))?;
    if state(&desk, &back.word, &back.name)? != back.after {
        return Err(
            "chỗ này đã được sửa tiếp sau việc đó nên không hoàn tác được. Chưa ghi gì".into(),
        );
    }
    let mut result = Ok(());
    for (at, step) in back.steps.iter().enumerate() {
        if let Err(e) = desk.side(&back.word, step, RUN_TIMEOUT) {
            result = Err(match at {
                0 => e,
                _ => format!("đã trả lại một phần rồi dừng: {e}. Đọc lại bằng `list`"),
            });
            break;
        }
    }
    desk.refresh(&back.source, vec![]);
    result
}

pub(super) fn level(tools: &Tools, name: &str, args: &Value) -> Option<Level> {
    Some(match (name, super::op(args)) {
        ("order_views" | "order_tags", "list") => Level::Read,
        (
            "order_views",
            "save" | "overwrite" | "rename" | "default" | "clear_default" | "colors",
        )
        | ("order_tags", "create" | "edit" | "order") => Level::Undoable,
        ("order_views" | "order_tags", _) => Level::Ask,
        ("auto_rules", "list" | "format" | "check" | "try") => Level::Read,
        ("auto_rules", "add") => Level::Undoable,
        // Only a rule that is surely off is changed unasked.
        // shortcut: one the user turns on in the second between this and the write is changed too;
        // needs a plugin command that refuses a live rule.
        ("auto_rules", "update") => {
            let now =
                Desk::open(tools, args).and_then(|desk| state(&desk, AUTO, text(args, "name")?));
            if now.is_ok_and(|r| r["bat"] == Value::Bool(false)) {
                Level::Undoable
            } else {
                Level::Ask
            }
        }
        ("auto_rules", _) => Level::Ask,
        _ => return None,
    })
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// What the card says.
pub(super) fn describe(tools: &Tools, name: &str, args: &Value) -> Option<Result<String, String>> {
    let op = super::op(args);
    let what = args["name"].as_str().map(str::trim).unwrap_or("?");
    let in_source = match args["source"].as_str().unwrap_or("").trim() {
        "" => String::new(),
        s => format!(" của {s}"),
    };
    Some(match (name, op) {
        ("order_views", "delete") => Ok(format!("Xóa chế độ xem \"{what}\"{in_source}")),
        ("order_tags", "hide") => Ok(format!(
            "Bỏ nhãn \"{what}\"{in_source}: nhãn tự tạo thì xóa, nhãn có sẵn thì ẩn"
        )),
        ("order_tags", "restore") => Ok(format!(
            "Hiện lại các nhãn có sẵn{in_source}, trả tên và màu gốc"
        )),
        ("auto_rules", "on" | "off" | "delete" | "run" | "update") => (|| {
            let desk = Desk::open(tools, args)?;
            let now = state(&desk, AUTO, what)?;
            if now.is_null() {
                return Err(format!("không có quy tắc Auto `{what}`"));
            }
            let on = if now["bat"] == Value::Bool(true) {
                "đang bật"
            } else {
                "đang tắt"
            };
            let rule = pretty(&now["quy_tac"]);
            Ok(match op {
                "on" => format!("BẬT quy tắc Auto \"{what}\": từ nay nó tự chạy\n{rule}"),
                "off" => format!("TẮT quy tắc Auto \"{what}\"\n{rule}"),
                "delete" => format!("Xóa quy tắc Auto \"{what}\" ({on})\n{rule}"),
                "run" => format!("Chạy thật ngay quy tắc Auto \"{what}\" ({on})\n{rule}"),
                _ => format!(
                    "Sửa quy tắc Auto \"{what}\" ({on}):\n{}",
                    lines_changed(&rule, &pretty(&rule_of(args)?.1), usize::MAX)
                ),
            })
        })(),
        _ => return None,
    })
}

/// The rule of the call as the plugin keeps it, with its name. The plugin drops a field it does
/// not know, so one is refused here: the card shows what is written.
fn rule_of(args: &Value) -> Result<(String, Value), String> {
    const RULE: &[&str] = &["ten", "chu_ky_phut", "khi", "dieu_kien", "lam"];
    const WHEN: &[&str] = &["loai", "cot", "kenh_nguon"];
    const IF: &[&str] = &["cot", "op", "gia_tri"];
    const DO: &[&str] = &[
        "loai",
        "cot",
        "gia_tri",
        "kenh_dich",
        "noi_dung",
        "workflow",
    ];
    let known = |v: &Value, all: &[&str]| {
        let mut keys = v.as_object().into_iter().flat_map(|o| o.keys());
        match keys.find(|k| !all.contains(&k.as_str())) {
            Some(k) => Err(format!("quy tắc không có trường `{k}`. Xem `format`")),
            None => Ok(()),
        }
    };
    let mut rule = args["rule"].clone();
    if !rule.is_object() {
        return Err("cần `rule` là một đối tượng".into());
    }
    known(&rule, RULE)?;
    known(&rule["khi"], WHEN)?;
    for (list, all) in [("dieu_kien", IF), ("lam", DO)] {
        for one in rule[list].as_array().into_iter().flatten() {
            known(one, all)?;
        }
    }
    let name = rule["ten"].as_str().unwrap_or("").trim().to_owned();
    if name.is_empty() {
        return Err("quy tắc cần `ten`".into());
    }
    rule["ten"] = json!(name);
    // What the plugin fills in.
    if rule["chu_ky_phut"].is_null() {
        rule["chu_ky_phut"] = json!(5);
    }
    if rule["dieu_kien"].is_null() {
        rule["dieu_kien"] = json!([]);
    }
    Ok((name, rule))
}

pub(super) fn call(tools: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    let desk = Desk::open(tools, args)?;
    match name {
        "order_views" => order_views(tools, &desk, args),
        "order_tags" => order_tags(tools, &desk, args),
        _ => auto_rules(tools, &desk, args),
    }
}

fn order_views(tools: &Tools, desk: &Desk, args: &Value) -> Result<Value, String> {
    let op = text(args, "op")?;
    let give = |op: &ViewOp| op.stdin(&desk.source);
    let said = desk.side(VIEWS, &stdin(desk, json!({ "thao_tac": "ds" })), TIMEOUT)?;
    if op == "list" {
        return Ok(json!({ "source": said["nguon"], "views": said["ds_che_do_xem"] }));
    }
    let views = || said["ds_che_do_xem"].as_array().into_iter().flatten();
    let default = (views().find(|v| v["mac_dinh"] == Value::Bool(true)))
        .and_then(|v| v["ten"].as_str())
        .unwrap_or(ALL);
    let make_default = |name: &str| {
        give(&if name == ALL {
            ViewOp::ClearDefault
        } else {
            ViewOp::SetDefault {
                name: name.to_owned(),
            }
        })
    };
    let name = if op == "clear_default" {
        ALL.to_owned()
    } else {
        text(args, "name")?.to_owned()
    };
    let was = state_in(&said, VIEWS, &name);
    if op != "save" && was.is_null() {
        return Err(format!("không có chế độ xem `{name}`"));
    }
    // What brings a view back as it was.
    let old_query = |thao_tac: &str| {
        stdin(
            desk,
            json!({ "thao_tac": thao_tac, "ten": name, "truy_van": was["ba"], "mau": was["mau"] }),
        )
    };
    let (op, after, words, back) = match op {
        "save" => (
            ViewOp::Save {
                name: name.clone(),
                query: query_of(&args["query"])?,
                rules: colors(args)?,
            },
            name.clone(),
            format!("Lưu chế độ xem \"{name}\""),
            vec![give(&ViewOp::Delete { name: name.clone() })],
        ),
        "overwrite" => (
            ViewOp::Overwrite {
                name: name.clone(),
                query: query_of(&args["query"])?,
            },
            name.clone(),
            format!("Đổi bộ lọc của chế độ xem \"{name}\""),
            vec![old_query("ghi_de")],
        ),
        "rename" => {
            let new = text(args, "new_name")?.to_owned();
            (
                ViewOp::Rename {
                    name: name.clone(),
                    new: new.clone(),
                },
                new.clone(),
                format!("Đổi tên chế độ xem \"{name}\" thành \"{new}\""),
                vec![give(&ViewOp::Rename {
                    name: new,
                    new: name.clone(),
                })],
            )
        }
        "delete" => {
            let mut back = vec![old_query("luu")];
            if default == name {
                back.push(make_default(&name));
            }
            (
                ViewOp::Delete { name: name.clone() },
                name.clone(),
                format!("Xóa chế độ xem \"{name}\""),
                back,
            )
        }
        "default" | "clear_default" => (
            if name == ALL {
                ViewOp::ClearDefault
            } else {
                ViewOp::SetDefault { name: name.clone() }
            },
            name.clone(),
            format!("Đặt chế độ xem mặc định: \"{name}\""),
            vec![make_default(default)],
        ),
        "colors" => (
            ViewOp::SetRules {
                name: name.clone(),
                rules: colors(args)?,
            },
            name.clone(),
            format!("Đổi màu dòng của chế độ xem \"{name}\""),
            vec![old_query("mau_ghi")],
        ),
        other => return Err(format!("không có `op` `{other}`")),
    };
    let asked = super::op(args) == "delete";
    let change = Change {
        word: VIEWS,
        give: give(&op),
        name: after,
        words,
        back,
    };
    let (done, undo) = make(tools, desk, "order_views", asked, change)?;
    Ok(json!({ "done": done["thong_bao"], "undo_id": undo }))
}

fn colors(args: &Value) -> Result<Vec<plugin_mau::Rule>, String> {
    if args["colors"].is_null() {
        return Ok(Vec::new());
    }
    let rules: Vec<plugin_mau::Rule> = read(args, "colors")?;
    if rules.len() > plugin_mau::MAX_RULES {
        return Err(format!("tối đa {} màu", plugin_mau::MAX_RULES));
    }
    Ok(rules)
}

fn order_tags(tools: &Tools, desk: &Desk, args: &Value) -> Result<Value, String> {
    let op = text(args, "op")?;
    let give = |op: &TagOp| op.stdin(&desk.source);
    let said = desk.side(TAGS, &give(&TagOp::List), TIMEOUT)?;
    if op == "list" {
        return Ok(
            json!({ "source": said["nguon"], "tags": said["tag"], "hidden": said["an"],
            "bang_mau": said["bang_mau"], "notes": said["ghi_chu"] }),
        );
    }
    let tag = || {
        let name = text(args, "name")?;
        match state_in(&said, TAGS, name) {
            Value::Null => Err(format!("không có nhãn `{name}`")),
            was => Ok((name.to_owned(), was)),
        }
    };
    let own = |s: &Value, key: &str| s[key].as_str().unwrap_or_default().to_owned();
    let (op, after, words, back) = match op {
        "create" => {
            let name = text(args, "name")?.to_owned();
            let create = TagOp::Create {
                name: name.clone(),
                color: text(args, "color")?.to_owned(),
                filter: query_of(&args["query"])?,
            };
            let back = vec![give(&TagOp::Hide { name: name.clone() })];
            (create, name.clone(), format!("Tạo nhãn \"{name}\""), back)
        }
        "edit" => {
            let (name, was) = tag()?;
            let new = |key: &str| args[key].as_str().map(|s| s.trim().to_owned());
            let edit = TagOp::Edit {
                name: name.clone(),
                new_name: new("new_name"),
                color: new("color"),
            };
            let after = new("new_name").unwrap_or_else(|| name.clone());
            let back = TagOp::Edit {
                name: after.clone(),
                new_name: Some(name.clone()),
                color: Some(own(&was, "mau")),
            };
            (
                edit,
                after,
                format!("Sửa nhãn \"{name}\""),
                vec![give(&back)],
            )
        }
        "order" => {
            let names: Vec<String> = read(args, "names")?;
            let was = state_in(&said, TAGS, ORDER);
            let was: Vec<String> = serde_json::from_value(was).map_err(|e| e.to_string())?;
            (
                TagOp::Order(names),
                ORDER.to_owned(),
                "Xếp lại thứ tự nhãn".to_owned(),
                vec![give(&TagOp::Order(was))],
            )
        }
        "hide" => {
            let (name, was) = tag()?;
            // A default one only comes back with all the others, which the user may not want.
            let back = if was["mac_dinh"] == Value::Bool(true) {
                vec![]
            } else {
                let mut loc = json!({});
                loc[own(&was, "cot")] = match &was["tuong_doi"] {
                    Value::Null => was["gia_tri"].clone(),
                    rel => json!({ "tuong_doi": rel }),
                };
                vec![stdin(
                    desk,
                    json!({ "thao_tac": "tao", "ten": name, "mau": was["mau"], "loc": loc }),
                )]
            };
            let words = format!("Bỏ nhãn \"{name}\"");
            (TagOp::Hide { name: name.clone() }, name, words, back)
        }
        "restore" => (
            TagOp::Restore,
            ORDER.to_owned(),
            "Hiện lại các nhãn có sẵn".to_owned(),
            vec![],
        ),
        other => return Err(format!("không có `op` `{other}`")),
    };
    let asked = matches!(super::op(args), "hide" | "restore");
    let change = Change {
        word: TAGS,
        give: give(&op),
        name: after,
        words,
        back,
    };
    let (done, undo) = make(tools, desk, "order_tags", asked, change)?;
    Ok(json!({ "done": done["thong_bao"], "undo_id": undo }))
}

fn auto_rules(tools: &Tools, desk: &Desk, args: &Value) -> Result<Value, String> {
    let op = text(args, "op")?;
    let give = |op: &AutoOp| op.stdin(&desk.source);
    let rule = || rule_of(args).map(|(name, rule)| (name, rule.to_string()));
    let name = || text(args, "name").map(str::to_owned);
    let read_only = match op {
        "format" => {
            // The words of the app's own help for writing a rule, up to the user's wish.
            let said = build_ai_prompt(&desk.source, &[], &[]);
            let from = said.find("## Schema").unwrap_or(0);
            let to = said.find("## Thông tin").unwrap_or(said.len());
            return Ok(json!({ "format": &said[from..to],
                "note": "Tên cột lấy từ orders_table. Hành động chay_workflow đã bỏ: dùng process_rules." }));
        }
        "list" => Some(AutoOp::List),
        "check" => Some(AutoOp::Validate { json: rule()?.1 }),
        "try" => Some(AutoOp::DryRun { name: name()? }),
        _ => None,
    };
    if let Some(op) = read_only {
        let done = desk.side(AUTO, &give(&op), RUN_TIMEOUT)?;
        return Ok(if op == AutoOp::List {
            json!({ "source": done["nguon"], "rules": done["auto"], "notes": done["ghi_chu"] })
        } else {
            json!({ "said": done["thong_bao"], "would_do": done["du_kien"] })
        });
    }
    let asked = level(tools, "auto_rules", args) == Some(Level::Ask);
    if op == "add" {
        let (name, json) = rule()?;
        let change = Change {
            word: AUTO,
            give: give(&AutoOp::Add { json }),
            words: format!("Thêm quy tắc Auto \"{name}\" (tắt)"),
            back: vec![give(&AutoOp::Delete { name: name.clone() })],
            name,
        };
        let (done, undo) = make(tools, desk, "auto_rules", asked, change)?;
        return Ok(json!({ "done": done["thong_bao"], "on": false, "undo_id": undo }));
    }
    let name = name()?;
    let was = state(desk, AUTO, &name)?;
    if was.is_null() {
        return Err(format!("không có quy tắc Auto `{name}`"));
    }
    let toggle = |enabled: bool| AutoOp::Toggle {
        name: name.clone(),
        enabled,
    };
    let was_on = was["bat"] == Value::Bool(true);
    let old = was["quy_tac"].to_string();
    let (op, after, words, back) = match op {
        "update" => {
            let (new, json) = rule()?;
            let back = give(&AutoOp::Update {
                name: new.clone(),
                json: old,
            });
            let update = AutoOp::Update {
                name: name.clone(),
                json,
            };
            (
                update,
                new,
                format!("Sửa quy tắc Auto \"{name}\""),
                vec![back],
            )
        }
        "on" | "off" => {
            let on = op == "on";
            let words = format!("{} quy tắc Auto \"{name}\"", if on { "Bật" } else { "Tắt" });
            (toggle(on), name.clone(), words, vec![give(&toggle(was_on))])
        }
        "delete" => {
            // It comes back off, whatever it was: only the user turns a rule on.
            let back = vec![give(&AutoOp::Add { json: old })];
            let words = format!("Xóa quy tắc Auto \"{name}\"");
            let delete = AutoOp::Delete { name: name.clone() };
            (delete, name.clone(), words, back)
        }
        "run" => {
            let words = format!("Chạy ngay quy tắc Auto \"{name}\"");
            (
                AutoOp::Run { name: name.clone() },
                name.clone(),
                words,
                vec![],
            )
        }
        other => return Err(format!("không có `op` `{other}`")),
    };
    let change = Change {
        word: AUTO,
        give: give(&op),
        name: after,
        words,
        back,
    };
    let (done, undo) = make(tools, desk, "auto_rules", asked, change)?;
    Ok(json!({ "done": done["thong_bao"], "app_notices": done["thong_bao_app"], "undo_id": undo }))
}
