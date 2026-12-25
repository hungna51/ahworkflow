//! The Mô tả page as tools: diagrams to read, which nothing runs.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::{Item, Level, Row, UiAsk, read, row, text};
use crate::assistant::tools::Tools;
use crate::quy_trinh::mo_ta::{self, Arrow, Block, Doc, SourceFile, WIDTH};
use crate::quy_trinh::{hash, stamp};

pub(super) fn rows() -> Vec<Row> {
    let id = json!({ "type": "string", "description": "Mã sơ đồ: chữ không dấu, số, gạch" });
    let blocks = json!({
        "type": "array",
        "description": "Mọi khối của sơ đồ, theo thứ tự đọc từ trên xuống. Khối cũ không có trong danh sách sẽ bị bỏ",
        "items": { "type": "object", "required": ["id", "title"], "properties": {
            "id": { "type": "string" },
            "kind": { "type": "string", "enum": ["step", "choice", "data", "idea", "note"],
                "description": "step bước, choice chỗ rẽ, data dữ liệu hoặc tệp, idea khái niệm, note ghi chú" },
            "title": { "type": "string", "description": "Nên dưới 28 chữ" },
            "note": { "type": "string", "description": "Một dòng nhỏ, nên dưới 36 chữ" },
            "child": { "type": "string", "description": "Mã sơ đồ nhỏ hơn mở ra từ khối này" },
            "x": { "type": "integer" }, "y": { "type": "integer" }
        } }
    });
    let arrows = json!({
        "type": "array",
        "description": "Mọi mũi tên",
        "items": { "type": "object", "required": ["from", "to"], "properties": {
            "from": { "type": "string" }, "to": { "type": "string" },
            "words": { "type": "string", "description": "Chữ trên mũi tên, như có, không" }
        } }
    });
    vec![
        row(
            "diagram_list",
            "Liệt kê sơ đồ ở Workflow > Mô tả, và sơ đồ đã xóa còn bản cũ.",
            Level::Read,
            &[],
            json!({}),
        ),
        row(
            "diagram_get",
            "Đọc một sơ đồ Mô tả: khối, mũi tên, bài viết, các bản cũ. Truyền `version` để đọc một bản cũ.",
            Level::Read,
            &["id"],
            json!({ "id": id, "version": { "type": "string" } }),
        ),
        row(
            "diagram_save",
            "Tạo hoặc sửa một sơ đồ ở Workflow > Mô tả rồi mở ra cho người dùng xem. Tự vẽ luôn cả \
             sơ đồ trong một lần gọi, không nhờ người dùng tạo trước. Mã chưa có thì tạo mới; đã có \
             thì sửa, phần không truyền được giữ nguyên. Lưu ngay, bản trước được giữ. Không truyền \
             x, y thì app tự xếp chỗ.",
            Level::Undoable,
            &["id"],
            json!({
                "id": id, "name": { "type": "string", "description": "Tên, cần khi tạo mới" },
                "group": { "type": "string", "description": "Nhóm trong danh sách" },
                "text": { "type": "string", "description": "Bài viết bên cạnh sơ đồ" },
                "blocks": blocks, "arrows": arrows,
                "arrange": { "type": "boolean", "description": "Xếp lại chỗ của mọi khối" },
                "source_words": { "type": "string", "description": "Vẽ từ lời nào" },
                "source_files": { "type": "array", "items": { "type": "string" },
                    "description": "Đường dẫn các tệp chữ đã đọc để vẽ; tệp đổi thì app báo sơ đồ cũ" }
            }),
        ),
        row(
            "diagram_restore",
            "Lấy lại một bản cũ của sơ đồ Mô tả, kể cả sơ đồ đã xóa.",
            Level::Undoable,
            &["id", "version"],
            json!({ "id": id, "version": { "type": "string" } }),
        ),
        row(
            "diagram_delete",
            "Xóa một sơ đồ Mô tả. Bản cuối vẫn lấy lại được.",
            Level::Ask,
            &["id"],
            json!({ "id": id }),
        ),
        row(
            "diagram_export",
            "Xuất một sơ đồ Mô tả ra tệp HTML hoặc PNG. Không ghi đè tệp có sẵn.",
            Level::Undoable,
            &["id", "format"],
            json!({
                "id": id, "format": { "type": "string", "enum": ["html", "png"] },
                "path": { "type": "string", "description": "Đường dẫn đầy đủ của tệp; không truyền thì để ở Downloads" }
            }),
        ),
    ]
}

pub(super) fn describe(tools: &Tools, name: &str, args: &Value) -> Option<String> {
    if name != "diagram_delete" {
        return None;
    }
    let id = args["id"].as_str().unwrap_or("?");
    let name = Doc::load(&tools.data_dir, id).map_or_else(|_| id.to_owned(), |d| d.name);
    Some(format!(
        "Xóa sơ đồ \"{name}\" (`{id}`) khỏi Mô tả. Bản cuối vẫn lấy lại được."
    ))
}

pub(super) fn call(tools: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    let data = &tools.data_dir;
    if name == "diagram_list" {
        return Ok(diagram_list(data));
    }
    let id = text(args, "id")?;
    let item = Item::Doc(id.to_owned());
    let path = mo_ta::dir(data).join(format!("{id}.json"));
    let write = |words: &str, asked, work: &dyn Fn() -> Result<(), String>| {
        tools.not_editing(item.clone())?;
        let files = [path.clone()];
        tools.write(name, &format!("diagram/{id}"), words, asked, &files, work)
    };
    match name {
        "diagram_get" => {
            let doc = match args["version"].as_str() {
                Some(v) => Doc::load_kept(data, id, v)?,
                None => Doc::load(data, id)?,
            };
            let mut out = serde_json::to_value(&doc).map_err(|e| e.to_string())?;
            out["stale"] = json!(doc.stale());
            out["versions"] = json!(Doc::kept(data, id));
            Ok(out)
        }
        "diagram_save" => {
            // One that is there but cannot be read is an error, not a new one.
            let before = path.exists().then(|| Doc::load(data, id)).transpose()?;
            let doc = changed(before.as_ref(), id, args)?;
            let words = format!(
                "{} sơ đồ \"{}\"",
                if before.is_some() { "Sửa" } else { "Tạo" },
                doc.name
            );
            let undo = write(&words, false, &|| doc.save(data, before.as_ref(), &stamp()))?;
            let shown = tools.show(&item, true);
            Ok(json!({
                "saved": id, "created": before.is_none(), "blocks": doc.blocks.len(),
                "arrows": doc.arrows.len(), "shown": shown, "undo_id": undo
            }))
        }
        "diagram_restore" => {
            let old = Doc::load_kept(data, id, text(args, "version")?)?;
            let before = path.exists().then(|| Doc::load(data, id)).transpose()?;
            let words = format!("Lấy lại bản cũ của sơ đồ \"{}\"", old.name);
            let undo = write(&words, false, &|| old.save(data, before.as_ref(), &stamp()))?;
            let shown = tools.show(&item, true);
            Ok(json!({ "restored": id, "shown": shown, "undo_id": undo }))
        }
        "diagram_delete" => {
            let words = format!("Xóa sơ đồ \"{}\"", Doc::load(data, id)?.name);
            let undo = write(&words, true, &|| Doc::remove(data, id, &stamp()))?;
            tools.show(&item, false);
            Ok(json!({ "deleted": id, "undo_id": undo }))
        }
        "diagram_export" => export(tools, id, args),
        _ => Err("không có công cụ này".into()),
    }
}

fn diagram_list(data: &Path) -> Value {
    let (docs, bad) = mo_ta::list(data);
    let gone: Vec<Value> = (mo_ta::removed(data).into_iter())
        .map(|id| json!({ "id": id, "versions": Doc::kept(data, &id) }))
        .collect();
    let docs: Vec<Value> = (docs.iter())
        .map(|d| {
            json!({ "id": d.id, "name": d.name, "group": d.group, "blocks": d.blocks.len(),
                "stale": d.stale() })
        })
        .collect();
    json!({ "diagrams": docs, "deleted": gone, "unreadable": bad })
}

/// `before` with what `args` say; what they leave out stays.
fn changed(before: Option<&Doc>, id: &str, args: &Value) -> Result<Doc, String> {
    let mut doc = match before {
        Some(d) => d.clone(),
        None => Doc::new(id, text(args, "name")?, ""),
    };
    let set = |to: &mut String, key: &str| {
        if let Some(v) = args[key].as_str() {
            v.trim().clone_into(to);
        }
    };
    set(&mut doc.name, "name");
    set(&mut doc.group, "group");
    set(&mut doc.text, "text");
    set(&mut doc.source.words, "source_words");
    if doc.group.is_empty() {
        doc.group = "Chung".into();
    }
    if !args["source_files"].is_null() {
        let files: Vec<PathBuf> = read(args, "source_files")?;
        doc.source.files = (files.into_iter())
            .map(|path| {
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                let hash = hash(&text);
                Ok(SourceFile { path, hash })
            })
            .collect::<Result<_, String>>()?;
    }
    let mut unplaced = Vec::new();
    if !args["blocks"].is_null() {
        let old = std::mem::take(&mut doc.blocks);
        doc.blocks = read(args, "blocks")?;
        for (b, said) in
            (doc.blocks.iter_mut()).zip(args["blocks"].as_array().into_iter().flatten())
        {
            if b.title.trim().is_empty() {
                return Err(format!("khối `{}` chưa có chữ (`title`)", b.id));
            }
            let was = old.iter().find(|o| o.id == b.id);
            if said["x"].is_null() || said["y"].is_null() {
                match was {
                    Some(o) => (b.x, b.y) = (o.x, o.y),
                    None => unplaced.push(b.id.clone()),
                }
            }
        }
        // Arrows of blocks that are gone go with them, unless new ones were given.
        let ids: Vec<&str> = doc.blocks.iter().map(|b| b.id.as_str()).collect();
        (doc.arrows).retain(|a| ids.contains(&a.from.as_str()) && ids.contains(&a.to.as_str()));
    }
    if !args["arrows"].is_null() {
        doc.arrows = read(args, "arrows")?;
    }
    if before.is_none() && doc.blocks.is_empty() {
        return Err("sơ đồ mới cần `blocks`".into());
    }
    doc.check()?;
    if args["arrange"] == Value::Bool(true)
        || (!unplaced.is_empty() && unplaced.len() == doc.blocks.len())
    {
        doc.arrange();
    } else {
        for id in unplaced {
            place(&mut doc, &id);
        }
    }
    Ok(doc)
}

/// Puts a new block under the one that leads to it, or below everything, over no other.
fn place(doc: &mut Doc, id: &str) {
    let from = |a: &&Arrow| a.to == id && a.from != id;
    let above = (doc.arrows.iter().find(from)).and_then(|a| doc.block(&a.from));
    let (mut x, y) = above.map_or((20, doc.size().1 + 20), |b| (b.x, b.y + 120));
    let hits = |b: &Block, x: i32| b.id != id && (b.x - x).abs() < WIDTH && (b.y - y).abs() < 70;
    while doc.blocks.iter().any(|b| hits(b, x)) {
        x += WIDTH + 80;
    }
    if let Some(b) = doc.blocks.iter_mut().find(|b| b.id == id) {
        (b.x, b.y) = (x, y);
    }
}

fn export(tools: &Tools, id: &str, args: &Value) -> Result<Value, String> {
    let doc = Doc::load(&tools.data_dir, id)?;
    let ext = match text(args, "format")? {
        "html" => "html",
        "png" => "png",
        other => return Err(format!("không xuất được dạng `{other}`, chỉ có html, png")),
    };
    let to = match args["path"].as_str() {
        Some(p) => PathBuf::from(p),
        None => tools.env()?.downloads.join(format!("{id}.{ext}")),
    };
    if !to.is_absolute() || to.extension().is_none_or(|e| !e.eq_ignore_ascii_case(ext)) {
        return Err(format!(
            "`path` phải là đường dẫn đầy đủ, kết thúc bằng .{ext}"
        ));
    }
    if to.exists() {
        return Err(format!("đã có tệp {}, chọn tên khác", to.display()));
    }
    let bytes = if ext == "html" {
        doc.html().into_bytes()
    } else {
        let png = tools.host.ui(UiAsk::Png(doc.svg()))?;
        serde_json::from_value(png).map_err(|e| e.to_string())?
    };
    let words = format!("Xuất sơ đồ \"{}\" ra {}", doc.name, to.display());
    let undo = tools.write(
        "diagram_export",
        &format!("file/{}", to.display()),
        &words,
        false,
        std::slice::from_ref(&to),
        || {
            // `create_new`: a file that appeared meanwhile is not written over.
            let mut file = std::fs::File::create_new(&to).map_err(|e| e.to_string())?;
            std::io::Write::write_all(&mut file, &bytes).map_err(|e| e.to_string())
        },
    )?;
    Ok(json!({ "file": to, "undo_id": undo }))
}
