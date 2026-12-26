//! The SKILL page as tools. The skill is the original and its diagram only shows it: a step is
//! changed by changing the skill, with a yes to the very lines that change.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Item, Level, Row, UiAsk, read, row, text};
use crate::assistant::tools::Tools;
use crate::quy_trinh::dieu_kien::{self, Book, Process, Rule};
use crate::quy_trinh::skill::{self, DiffLine, Edit, SKILL_FILE, Skill};
use crate::quy_trinh::so_do::{self, Diagram, Found, ITEMS, Step, find};
use crate::quy_trinh::{plain_name, stamp, tro_ly};

/// Lines of a comparison a card shows; the rest is counted.
const CARD_LINES: usize = 60;

pub(super) fn rows() -> Vec<Row> {
    let skill =
        json!({ "type": "string", "description": "Tên skill của quy trình, như ohta-lamdon" });
    let items: Vec<&str> = ITEMS.iter().map(|i| i.name).collect();
    let steps = json!({
        "type": "array",
        "description": "Mọi bước theo thứ tự làm",
        "items": { "type": "object", "required": ["id", "title"], "properties": {
            "id": { "type": "string" }, "title": { "type": "string" },
            "kind": { "type": "string", "enum": ["main", "wait", "split"],
                "description": "main làm ở phiên chính, wait chờ người dùng, split làm ở phiên phụ" },
            "work": { "type": "string", "description": "Bước này làm gì" },
            "when": { "type": "string", "description": "Chữ trên mũi tên vào bước; trống khi luôn làm" },
            "skills": { "type": "array", "items": { "type": "string" } },
            "source": { "type": "string", "description": "Đoạn trong SKILL.md của bước này, chép đúng từng chữ" },
            "links": { "type": "array", "items": { "type": "object", "required": ["item", "dir"], "properties": {
                "item": { "type": "string", "enum": items },
                "dir": { "type": "string", "enum": ["read", "write"] },
                "what": { "type": "string" },
                "missing": { "type": "string", "description": "Làm gì khi kho không có" } } } },
            "doc": { "type": "string", "description": "Mã sơ đồ Mô tả mở từ bước này" },
            "back": { "type": "string", "description": "Mã bước quay về khi còn sai" }
        } }
    });
    let rules = json!({
        "type": "array",
        "description": "Mọi điều kiện của quy trình; điều kiện không có trong danh sách sẽ bị bỏ. Đọc bằng process_get trước rồi sửa",
        "items": { "type": "object", "required": ["when"], "properties": {
            "id": { "type": "string", "description": "Giữ mã cũ khi sửa; điều kiện mới thì bỏ trống" },
            "when": { "type": "string", "enum": ["new_order", "status_change", "command", "clock"] },
            "time": { "type": "string", "description": "Của clock, dạng 17:00" },
            "days": { "type": "array", "items": { "type": "boolean" },
                "description": "Của clock: đúng 7 giá trị, từ thứ Hai" },
            "filters": { "type": "array", "items": { "type": "object", "required": ["col", "op", "value"], "properties": {
                "col": { "type": "string", "enum": ["level", "company", "deadline", "status", "plates"] },
                "op": { "type": "string", "enum": ["is", "is_not", "from", "up_to"] },
                "value": { "type": "string" } } } },
            "auto": { "type": "boolean", "description": "true: tự mở phiên AI (tốn tiền); false: chỉ báo chuông" }
        } }
    });
    let edits = json!({
        "type": "array",
        "description": "Các đoạn đổi trong SKILL.md",
        "items": { "type": "object", "required": ["old", "new"], "properties": {
            "step": { "type": "string", "description": "Tên bước của đoạn này" },
            "old": { "type": "string", "description": "Đoạn đang có, đúng từng chữ, chỉ có một chỗ trong skill" },
            "new": { "type": "string" } } }
    });
    vec![
        row(
            "process_list",
            "Liệt kê quy trình ở Workflow > SKILL, điều kiện của chúng, và các skill có trên máy.",
            Level::Read,
            &[],
            json!({}),
        ),
        row(
            "process_orders",
            "Các đơn đang chạy và đang chờ của mọi quy trình: đơn nào chờ bạn, đang ở bước mấy, từ lúc nào, thứ mấy trong hàng.",
            Level::Read,
            &[],
            json!({}),
        ),
        row(
            "process_orders_drop",
            "Bỏ khỏi danh sách đơn đang chờ một dòng khớp điều kiện mà chưa mở phiên. Truyền đúng `order` và `skill` của \
             process_orders. Đơn đã có phiên thì bỏ bằng order_ai với `stop`; đơn đã làm xong thì đổi Trạng thái bằng \
             order_edit trước.",
            Level::Direct,
            &["skill", "order"],
            json!({ "skill": skill, "order": { "type": "string" } }),
        ),
        row(
            "process_get",
            "Đọc một quy trình: các bước của sơ đồ, điều kiện, nội dung SKILL.md, các bản cũ. Truyền `version` để đọc một bản cũ của SKILL.md.",
            Level::Read,
            &["skill"],
            json!({ "skill": skill, "version": { "type": "string" } }),
        ),
        row(
            "process_try",
            "Chạy thử điều kiện: đơn nào đang khớp. Không mở phiên nào. Không truyền `rules` thì thử điều kiện đang lưu.",
            Level::Read,
            &["skill"],
            json!({ "skill": skill, "rules": rules }),
        ),
        row(
            "process_add",
            "Thêm một quy trình vào Workflow > SKILL. Skill chưa có thì viết bằng skill_create.",
            Level::Undoable,
            &["name", "skill"],
            json!({ "name": { "type": "string" }, "skill": skill,
                "per_order": { "type": "boolean", "description": "Mỗi đơn một phiên (mặc định), hay một phiên cho cả việc" } }),
        ),
        row(
            "process_diagram_save",
            "Vẽ sơ đồ của một skill từ đúng nội dung SKILL.md hiện tại: đọc bằng process_get rồi truyền \
             đủ các bước. Chỉ vẽ điều skill đang viết; muốn đổi cách làm thì dùng skill_edit.",
            Level::Undoable,
            &["skill", "steps"],
            json!({ "skill": skill, "steps": steps }),
        ),
        row(
            "process_rules",
            "Đặt lại điều kiện mở phiên, giờ hẹn và bộ lọc của một quy trình. Bật tự mở, hoặc đổi điều \
             kiện đang tự mở, thì hỏi người dùng trước.",
            Level::Undoable,
            &["skill", "rules"],
            json!({ "skill": skill, "rules": rules, "name": { "type": "string" },
                "per_order": { "type": "boolean" } }),
        ),
        row(
            "process_remove",
            "Bỏ một quy trình khỏi Workflow > SKILL cùng các điều kiện của nó. Skill vẫn còn.",
            Level::Ask,
            &["skill"],
            json!({ "skill": skill }),
        ),
        row(
            "process_run",
            "Mở phiên AI chạy một quy trình, như nút Chạy. Quy trình theo đơn thì cần mã đơn.",
            Level::Ask,
            &["skill"],
            json!({ "skill": skill, "order": { "type": "string", "description": "Mã đơn" } }),
        ),
        row(
            "skill_create",
            "Viết một skill mới trên máy này. `text` là cả tệp SKILL.md, mở đầu bằng khối --- có name và description.",
            Level::Ask,
            &["skill", "text"],
            json!({ "skill": skill, "text": { "type": "string" } }),
        ),
        row(
            "skill_edit",
            "Sửa SKILL.md của một skill; người dùng xem phần bỏ, phần thêm rồi mới ghi. Truyền kèm \
             `steps` là sơ đồ sau khi sửa để sơ đồ khớp skill mới.",
            Level::Ask,
            &["skill", "edits"],
            json!({ "skill": skill, "edits": edits, "steps": steps }),
        ),
        row(
            "skill_restore",
            "Đưa SKILL.md về một bản cũ (xem các bản bằng process_get).",
            Level::Ask,
            &["skill", "version"],
            json!({ "skill": skill, "version": { "type": "string" } }),
        ),
    ]
}

fn process<'a>(book: &'a Book, skill: &str) -> Result<&'a Process, String> {
    (book.processes.iter().find(|p| p.skill == skill))
        .ok_or_else(|| format!("không có quy trình nào của skill `{skill}`"))
}

/// The rules `args` give, with the ids and times the old ones have.
fn rules_of(args: &Value, book: &Book, skill: &str) -> Result<Vec<Rule>, String> {
    let mut said = args["rules"].clone();
    if (said.as_array()).is_some_and(|all| all.iter().any(|r| !r.is_object())) {
        return Err("mỗi điều kiện trong `rules` phải là một đối tượng".into());
    }
    let all = || book.processes.iter().flat_map(|p| &p.rules);
    let mut taken: Vec<String> = all().map(|r| r.id.clone()).collect();
    for r in said.as_array_mut().into_iter().flatten() {
        if r["id"].as_str().is_none_or(|id| id.trim().is_empty()) {
            let id = (1..)
                .map(|n| format!("{skill}-{n}"))
                .find(|id| !taken.contains(id))
                .unwrap_or_default();
            r["id"] = json!(id);
            taken.push(id);
        }
    }
    let mut rules: Vec<Rule> = read(&json!({ "rules": said }), "rules")?;
    // A misspelt `filters` would leave a rule that matches every order.
    for (r, said) in rules.iter().zip(said.as_array().into_iter().flatten()) {
        let known = json!(r);
        let mut keys = said.as_object().into_iter().flat_map(|o| o.keys());
        if let Some(key) = keys.find(|k| known.get(k.as_str()).is_none()) {
            return Err(format!("điều kiện không có trường `{key}`"));
        }
    }
    for r in &mut rules {
        r.since_ms = all().find(|o| o.id == r.id).map_or(0, |o| o.since_ms);
    }
    Ok(rules)
}

fn rule_words(r: &Rule) -> String {
    let when = match r.when {
        dieu_kien::When::NewOrder => "đơn mới được giao".to_owned(),
        dieu_kien::When::StatusChange => "đơn đổi trạng thái".into(),
        dieu_kien::When::Command => "có lệnh trong Teams".into(),
        dieu_kien::When::Clock => {
            const DAYS: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
            let on: Vec<&str> = (DAYS.iter().zip(r.days))
                .filter_map(|(d, on)| on.then_some(*d))
                .collect();
            format!("{} {}", r.time, on.join(" "))
        }
    };
    let filters: String = (r.filters.iter())
        .map(|f| {
            let col = match f.col {
                dieu_kien::Col::Level => "độ khó",
                dieu_kien::Col::Company => "công ty",
                dieu_kien::Col::Deadline => "còn mấy ngày",
                dieu_kien::Col::Status => "trạng thái",
                dieu_kien::Col::Plates => "số tấm",
            };
            let op = match f.op {
                dieu_kien::Op::Is => "là",
                dieu_kien::Op::IsNot => "khác",
                dieu_kien::Op::From => "từ",
                dieu_kien::Op::UpTo => "tới",
            };
            format!(", {col} {op} {}", f.value)
        })
        .collect();
    let does = if r.auto {
        "TỰ MỞ PHIÊN AI"
    } else {
        "chỉ báo chuông"
    };
    format!("{when}{filters}: {does}")
}

fn rules_words(rules: &[Rule]) -> String {
    if rules.is_empty() {
        return "(không có, chỉ chạy tay)".into();
    }
    rules.iter().map(rule_words).collect::<Vec<_>>().join("; ")
}

/// Only the lines that change, as `- old` and `+ new`.
pub(super) fn lines_changed(old: &str, new: &str, most: usize) -> String {
    let all: Vec<String> = (skill::diff(old, new).into_iter())
        .filter_map(|l| match l {
            DiffLine::Same(_) => None,
            DiffLine::Out(l) => Some(format!("- {l}")),
            DiffLine::In(l) => Some(format!("+ {l}")),
        })
        .collect();
    let mut out = all[..all.len().min(most)].join("\n");
    if all.len() > most {
        out += &format!("\n(còn {} dòng nữa)", all.len() - most);
    }
    out
}

pub(crate) fn edits_of(args: &Value) -> Result<Vec<Edit>, String> {
    let all = args["edits"].as_array().filter(|a| !a.is_empty());
    (all.ok_or("đối số `edits` phải có ít nhất một đoạn")?.iter())
        .map(|e| {
            let part = |k: &str| e[k].as_str().map(str::to_owned);
            Ok(Edit {
                step: part("step").unwrap_or_else(|| "đoạn này".into()),
                old: part("old").ok_or("mỗi đoạn cần `old`")?,
                new: part("new").ok_or("mỗi đoạn cần `new`")?,
            })
        })
        .collect()
}

pub(super) fn describe(tools: &Tools, name: &str, args: &Value) -> Option<String> {
    // Read as `call` reads it: the card must speak of what will be written.
    let skill = text(args, "skill").unwrap_or("?");
    let open = || Skill::open(&tools.env()?.skills_dir, skill).map_err(|e| e.to_string());
    // What cannot be shown is said: the user must not agree to something unseen.
    let or_why =
        |words: Result<String, String>| words.unwrap_or_else(|e| format!("(không làm được: {e})"));
    Some(match name {
        "process_rules" => or_why(Book::load(&tools.data_dir).and_then(|book| {
            let p = process(&book, skill)?;
            let new = rules_of(args, &book, skill)?;
            let mut words = format!(
                "Đổi điều kiện của quy trình \"{}\".\nĐang là: {}\nSẽ là: {}",
                p.name,
                rules_words(&p.rules),
                rules_words(&new)
            );
            let one = args["per_order"].as_bool().unwrap_or(p.per_order);
            if one != p.per_order {
                words += if one {
                    "\nĐổi sang mỗi đơn khớp mở một phiên riêng"
                } else {
                    "\nĐổi sang một phiên chung cho mọi đơn khớp"
                };
            }
            if let Some(name) = args["name"].as_str().filter(|n| n.trim() != p.name) {
                words += &format!("\nĐổi tên thành \"{}\"", name.trim());
            }
            Ok(words)
        })),
        "process_remove" => or_why(Book::load(&tools.data_dir).and_then(|book| {
            let p = process(&book, skill)?;
            Ok(format!(
                "Bỏ quy trình \"{}\" khỏi Workflow. Điều kiện bị bỏ: {}. Skill `{skill}` vẫn còn.",
                p.name,
                rules_words(&p.rules)
            ))
        })),
        "process_run" => match args["order"].as_str() {
            Some(order) => format!("Mở phiên AI chạy /{skill} cho đơn {order} (tốn tiền)"),
            None => format!("Mở phiên AI chạy /{skill} (tốn tiền)"),
        },
        "skill_create" => format!(
            "Tạo skill mới `{skill}`:\n{}",
            lines_changed("", args["text"].as_str().unwrap_or_default(), CARD_LINES)
        ),
        "skill_edit" => or_why(open().and_then(|s| {
            let new = skill::apply(&s.text, &edits_of(args)?).map_err(|e| e.to_string())?;
            Ok(format!(
                "Sửa skill `{skill}`:\n{}",
                lines_changed(&s.text, &new, CARD_LINES)
            ))
        })),
        "skill_restore" => or_why(open().and_then(|s| {
            let version = args["version"].as_str().unwrap_or_default();
            let old = s.kept_text(version).map_err(|e| e.to_string())?;
            Ok(format!(
                "Đưa skill `{skill}` về bản {version}:\n{}",
                // Whole: the arguments of the card hold only the version.
                lines_changed(&s.text, &old, usize::MAX)
            ))
        })),
        _ => return None,
    })
}

impl Tools {
    /// Whether these rules open sessions by themselves, or change ones that do.
    pub(super) fn rules_ask(&self, args: &Value) -> bool {
        let skill = text(args, "skill").unwrap_or_default();
        let Ok(book) = Book::load(&self.data_dir) else {
            return true;
        };
        let (Ok(old), Ok(new)) = (process(&book, skill), rules_of(args, &book, skill)) else {
            // It fails before it writes; no card for that.
            return false;
        };
        let auto = |rules: &[Rule]| rules.iter().filter(|r| r.auto).cloned().collect::<Vec<_>>();
        let (was, is) = (auto(&old.rules), auto(&new));
        let one = args["per_order"].as_bool();
        was != is || (!was.is_empty() && one.is_some_and(|o| o != old.per_order))
    }
}

fn steps_of(args: &Value, text: &str, old: Option<&Diagram>) -> Result<Vec<Step>, String> {
    let mut steps: Vec<Step> = read(args, "steps")?;
    for (s, said) in (steps.iter_mut()).zip(args["steps"].as_array().into_iter().flatten()) {
        // A piece that is not in the skill once cannot be shown nor changed later.
        if find(text, &s.source) != Found::Once {
            s.source.clear();
        }
        if said["doc"].is_null() {
            let was = old.and_then(|d| d.steps.iter().find(|o| o.id == s.id));
            s.doc = was.and_then(|o| o.doc.clone());
        }
    }
    if steps.is_empty() {
        return Err("sơ đồ cần ít nhất một bước".into());
    }
    Ok(steps)
}

pub(super) fn call(tools: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    let data = &tools.data_dir;
    let skills_dir = &tools.env()?.skills_dir;
    if name == "process_list" {
        return process_list(tools);
    }
    if name == "process_orders" {
        return tools.host.ui(UiAsk::Tasks);
    }
    let id = text(args, "skill")?;
    if !plain_name(id) {
        return Err("tên skill chỉ gồm chữ không dấu, số, dấu gạch".into());
    }
    if name == "process_orders_drop" {
        return tools.host.ui(UiAsk::DropMatch {
            skill: id.to_owned(),
            order: text(args, "order")?.to_owned(),
        });
    }
    let item = Item::Process(id.to_owned());
    let book_file = dieu_kien::dir(data).join("quy-trinh.json");
    let open = || Skill::open(skills_dir, id).map_err(|e| e.to_string());
    // Every file that a change of the skill may touch.
    let skill_files = |s: &Skill| -> Vec<PathBuf> {
        let mut all = vec![
            s.folder().join(SKILL_FILE),
            s.folder().join(so_do::FILE),
            skills_dir.join(id).join(SKILL_FILE),
        ];
        all.dedup();
        if all.first() == all.last() {
            all.pop();
        }
        all
    };
    let write = |words: &str, asked, files: &[PathBuf], work: &dyn Fn() -> Result<(), String>| {
        tools.not_editing(item.clone())?;
        tools.write(name, &format!("process/{id}"), words, asked, files, work)
    };
    let save_book = |old: &Book, new: &Book| {
        // The window was asked meanwhile: the user may have saved.
        if Book::load(data)? != *old {
            return Err(
                "quy trình vừa được sửa ở chỗ khác, chưa ghi gì. Đọc lại rồi làm lại".into(),
            );
        }
        new.clone().save(data, old, now_ms())
    };
    match name {
        "process_get" => {
            let skill = open();
            let mut out = json!({ "skill": id });
            if let Some(p) = Book::load(data)?.processes.iter().find(|p| p.skill == id) {
                out["process"] = json!(p);
            }
            let s = match skill {
                Ok(s) => s,
                Err(e) if out["process"].is_null() => return Err(e),
                Err(e) => {
                    out["problem"] = json!(e);
                    return Ok(out);
                }
            };
            if let Some(v) = args["version"].as_str() {
                out["text"] = json!(s.kept_text(v).map_err(|e| e.to_string())?);
                return Ok(out);
            }
            match Diagram::load(s.folder()) {
                Ok(Some(d)) => {
                    out["stale"] = json!(d.stale(&s.text));
                    out["steps"] = json!(d.steps);
                }
                Ok(None) => {}
                Err(e) => out["problem"] = json!(e),
            }
            out["text"] = json!(s.text);
            out["versions"] = json!(s.kept());
            Ok(out)
        }
        "process_try" => {
            let book = Book::load(data)?;
            let rules = if args["rules"].is_null() {
                process(&book, id)?.rules.clone()
            } else {
                rules_of(args, &book, id)?
            };
            if let Some(why) = rules.iter().find_map(Rule::problem) {
                return Err(why.into());
            }
            tools.host.ui(UiAsk::Try(rules))
        }
        "process_add" => {
            let old = Book::load(data)?;
            if old.processes.iter().any(|p| p.skill == id) {
                return Err(format!("đã có quy trình của skill `{id}`"));
            }
            let mut new = old.clone();
            let title = text(args, "name")?;
            new.processes.push(Process {
                name: title.to_owned(),
                skill: id.to_owned(),
                per_order: args["per_order"].as_bool().unwrap_or(true),
                rules: Vec::new(),
            });
            let words = format!("Thêm quy trình \"{title}\"");
            let undo = write(&words, false, &[book_file], &|| save_book(&old, &new))?;
            let shown = tools.show(&item, true);
            Ok(
                json!({ "added": id, "skill_found": open().is_ok(), "shown": shown, "undo_id": undo }),
            )
        }
        "process_remove" => {
            let old = Book::load(data)?;
            let words = format!("Bỏ quy trình \"{}\"", process(&old, id)?.name);
            let mut new = old.clone();
            new.processes.retain(|p| p.skill != id);
            let undo = write(&words, true, &[book_file], &|| save_book(&old, &new))?;
            tools.show(&item, false);
            Ok(json!({ "removed": id, "undo_id": undo }))
        }
        "process_rules" => {
            let asked = tools.rules_ask(args);
            let old = Book::load(data)?;
            let title = process(&old, id)?.name.clone();
            let rules = rules_of(args, &old, id)?;
            let mut new = old.clone();
            for p in new.processes.iter_mut().filter(|p| p.skill == id) {
                p.rules.clone_from(&rules);
                p.per_order = args["per_order"].as_bool().unwrap_or(p.per_order);
                if let Some(n) = args["name"].as_str() {
                    n.trim().clone_into(&mut p.name);
                }
            }
            let words = format!("Đổi điều kiện của \"{title}\": {}", rules_words(&rules));
            let undo = write(&words, asked, &[book_file], &|| save_book(&old, &new))?;
            let shown = tools.show(&item, true);
            Ok(json!({ "saved": id, "rules": rules, "shown": shown, "undo_id": undo }))
        }
        "process_diagram_save" => {
            let s = open()?;
            // A broken file is drawn over; what it was is kept for the undo.
            let old = Diagram::load(s.folder()).ok().flatten();
            let made = Diagram::new(&s.text, steps_of(args, &s.text, old.as_ref())?)?;
            let unclear: Vec<&str> = (made.steps.iter())
                .filter(|s| s.source.is_empty())
                .map(|s| s.title.as_str())
                .collect();
            let files = [s.folder().join(so_do::FILE)];
            let undo = write(
                &format!("Vẽ sơ đồ của skill `{id}`"),
                false,
                &files,
                &|| made.save(s.folder()),
            )?;
            let shown = tools.show(&item, true);
            Ok(
                json!({ "saved": id, "steps": made.steps.len(), "steps_without_source": unclear,
                "shown": shown, "undo_id": undo }),
            )
        }
        "process_run" => {
            let order = args["order"].as_str().map(|o| o.trim().to_owned());
            if process(&Book::load(data)?, id)?.per_order && order.is_none() {
                return Err("quy trình này chạy theo đơn: cần mã đơn (`order`)".into());
            }
            let skill = id.to_owned();
            let said = tools.host.ui(UiAsk::Run { skill, order })?;
            Ok(json!({ "started": id, "said": said }))
        }
        "skill_create" => {
            let body = args["text"].as_str().unwrap_or_default().trim();
            let named = |l: &str| l.strip_prefix("name:").is_some_and(|n| n.trim() == id);
            if !body.starts_with("---") || !skill::front(body).lines().any(named) {
                return Err(format!(
                    "`text` phải mở đầu bằng khối --- có dòng `name: {id}`"
                ));
            }
            let files = [skills_dir.join(id).join(SKILL_FILE)];
            let undo = write(&format!("Tạo skill `{id}`"), true, &files, &|| {
                let made = Skill::create(skills_dir, id, &format!("{body}\n"));
                made.map(drop).map_err(|e| e.to_string())
            })?;
            tools.show(&item, false);
            Ok(json!({ "created": id, "undo_id": undo }))
        }
        "skill_edit" => {
            let (s, edits) = (open()?, edits_of(args)?);
            let new = skill::apply(&s.text, &edits).map_err(|e| e.to_string())?;
            let old = Diagram::load(s.folder()).ok().flatten();
            // The diagram that goes with the new text; checked before the skill is written.
            let drawn = if !args["steps"].is_null() {
                Some(Diagram::new(&new, steps_of(args, &new, old.as_ref())?)?)
            } else {
                (old.filter(|d| !d.stale(&s.text)))
                    .and_then(|d| tro_ly::settled(&d, &edits, &new).ok())
            };
            let installed = std::cell::Cell::new(true);
            let files = skill_files(&s);
            let undo = write(&format!("Sửa skill `{id}`"), true, &files, &|| {
                let saved = s.save(&edits, &stamp()).map_err(|e| e.to_string())?;
                installed.set(saved.installed);
                drawn.as_ref().map_or(Ok(()), |d| d.save(s.folder()))
            })?;
            let shown = tools.show(&item, true);
            Ok(
                json!({ "saved": id, "installed": installed.get(), "diagram_updated": drawn.is_some(),
                "shown": shown, "undo_id": undo }),
            )
        }
        "skill_restore" => {
            let (s, version) = (open()?, text(args, "version")?);
            let files = skill_files(&s);
            let words = format!("Đưa skill `{id}` về bản {version}");
            let undo = write(&words, true, &files, &|| {
                let done = s.restore(version, &stamp());
                done.map(drop).map_err(|e| e.to_string())
            })?;
            let shown = tools.show(&item, true);
            Ok(json!({ "restored": id, "shown": shown, "undo_id": undo }))
        }
        _ => Err("không có công cụ này".into()),
    }
}

fn process_list(tools: &Tools) -> Result<Value, String> {
    let dir = &tools.env()?.skills_dir;
    let all: Vec<Value> = (Book::load(&tools.data_dir)?.processes.iter())
        .map(|p| {
            let skill = Skill::open(dir, &p.skill);
            let drawn =
                (skill.as_ref().ok()).and_then(|s| Diagram::load(s.folder()).ok().flatten());
            let stale = matches!((&skill, &drawn), (Ok(s), Some(d)) if d.stale(&s.text));
            json!({ "name": p.name, "skill": p.skill, "per_order": p.per_order,
                "rules": rules_words(&p.rules), "skill_found": skill.is_ok(),
                "steps": drawn.map_or(0, |d| d.steps.len()), "diagram_stale": stale })
        })
        .collect();
    Ok(json!({ "processes": all, "installed_skills": skill::installed(dir) }))
}

pub(super) fn now_ms() -> u64 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH))
        .map_or(0, |d| d.as_millis() as u64)
}
