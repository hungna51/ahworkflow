//! The companies of the app and their stores, for the assistant (G30). A key is typed by the user
//! into the card of `set_key`; which standards serve which company is the user's to say.

use serde_json::{Value, json};

use super::{Level, Row, Tools, UiAsk, row, text};
use crate::actions::{self, Action, Actor};
use crate::cong_ty::{self, Book, Companies, Company, Place};
use crate::donai::order::OrderRef;

const FILE: &str = "cong-ty.json";

pub(super) fn rows() -> Vec<Row> {
    let string = json!({ "type": "string" });
    let company = json!({ "type": "string", "description": "Tên công ty, như ở `company_list`" });
    vec![
        row(
            "company_list",
            "Các công ty của app: ngành, kho nằm đâu, đã có khóa chưa, danh sách đơn nào thuộc về, công \
             ty nào đang xem ở hai tab kho. `kiem_tra`: hỏi thử kho của một công ty.",
            Level::Read,
            &[],
            json!({ "kiem_tra": company }),
        ),
        row(
            "company_save",
            "Thêm công ty (không truyền `cong_ty`), hoặc đổi tên, địa chỉ, chứng chỉ của một công ty. \
             Khóa kho do người dùng gõ vào thẻ của `set_key` với `cong_ty`.",
            Level::Ask,
            &[],
            json!({ "cong_ty": company, "ten": string, "dia_chi": { "type": "string", "description": "https://máy-chủ:cổng" },
                "chung_chi": { "type": "string", "description": "Đường dẫn tệp chứng chỉ của máy chủ" },
                "plugin": { "type": "string", "description": "Plugin kho; bỏ trống khi chỉ cài một" } }),
        ),
        row(
            "company_remove",
            "Bỏ một công ty khỏi app, kèm khóa trên máy này. Dữ liệu trong kho giữ nguyên.",
            Level::Ask,
            &["cong_ty"],
            json!({ "cong_ty": company }),
        ),
        row(
            "company_assign",
            "Đặt công ty cho cả một danh sách đơn (`nguon`), hoặc riêng một đơn (thêm `id`). Không truyền \
             `cong_ty` thì bỏ chọn. AI làm đơn lấy giá và quy chuẩn theo công ty này.",
            Level::Ask,
            &["nguon"],
            json!({ "nguon": { "type": "string", "description": "Tên danh sách đơn" },
                "id": { "type": "string", "description": "Id của đơn trên danh sách" }, "cong_ty": company,
                "plugin": { "type": "string", "description": "Plugin của danh sách; bỏ trống là plugin có tab Đơn" } }),
        ),
        row(
            "company_show",
            "Đổi công ty đang xem ở tab Kho tri thức và Kho dữ liệu.",
            Level::Undoable,
            &["cong_ty"],
            json!({ "cong_ty": company }),
        ),
    ]
}

fn book(t: &Tools) -> Result<Book, String> {
    Ok(Companies::new(&t.data_dir).read()?.unwrap_or_default())
}

fn find<'a>(book: &'a Book, which: &str) -> Result<&'a Company, String> {
    book.find(which).ok_or_else(|| {
        let names: Vec<_> = book.ds.iter().map(|c| c.ten.as_str()).collect();
        format!("không có công ty `{which}`, đang có: {}", names.join(", "))
    })
}

fn opt<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args[key].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// The company as `company_save` leaves it, and as it was.
fn planned(t: &Tools, args: &Value) -> Result<(Option<Company>, Company), String> {
    let book = book(t)?;
    let before = match opt(args, "cong_ty") {
        Some(which) => Some(find(&book, which)?.clone()),
        None => None,
    };
    let old = match before.as_ref().map(|c| &c.tri_thuc) {
        Some(Place::Chu {
            plugin,
            dia_chi,
            chung_chi,
        }) => Some((plugin.clone(), dia_chi.clone(), chung_chi.clone())),
        _ => None,
    };
    let plugin = match (opt(args, "plugin"), &old) {
        (Some(p), _) => p.to_owned(),
        (None, Some(o)) => o.0.clone(),
        (None, None) => only_store_plugin(t)?,
    };
    let dia_chi = (opt(args, "dia_chi").map(str::to_owned))
        .or(old.as_ref().map(|o| o.1.clone()))
        .ok_or("thiếu `dia_chi` của kho")?;
    if !dia_chi.starts_with("https://") {
        return Err("`dia_chi` phải bắt đầu bằng https://".to_owned());
    }
    let place = Place::Chu {
        plugin,
        dia_chi,
        chung_chi: (args["chung_chi"].as_str().map(|s| s.trim().to_owned()))
            .or(old.map(|o| o.2))
            .unwrap_or_default(),
    };
    let after = match &before {
        Some(c) => Company {
            ten: opt(args, "ten").unwrap_or(&c.ten).to_owned(),
            tri_thuc: place,
            ..c.clone()
        },
        None => Company::new(text(args, "ten")?, place),
    };
    Ok((before, after))
}

fn only_store_plugin(t: &Tools) -> Result<String, String> {
    let plugins = t.plugins.as_ref().ok_or("chưa có trình quản lý plugin")?;
    let mut all = (plugins.infos().into_iter())
        .filter(|i| cong_ty::is_store_plugin(&i.settings))
        .map(|i| i.id);
    match (all.next(), all.next()) {
        (Some(one), None) => Ok(one),
        (None, _) => Err("chưa cài plugin kho nào".to_owned()),
        _ => Err("có nhiều plugin kho: truyền `plugin`".to_owned()),
    }
}

fn words(c: &Company) -> String {
    match &c.tri_thuc {
        Place::Chu {
            plugin,
            dia_chi,
            chung_chi,
        } => format!(
            "{}\n  địa chỉ: {dia_chi}\n  chứng chỉ: {chung_chi}\n  plugin: {plugin}",
            c.ten
        ),
        Place::Cung => c.ten.clone(),
    }
}

pub(super) fn describe(t: &Tools, name: &str, args: &Value) -> Option<Result<String, String>> {
    Some(match name {
        "company_save" => planned(t, args).map(|(before, after)| match before {
            Some(b) => format!("Sửa công ty.\nĐang là: {}\nĐổi thành: {}", words(&b), words(&after)),
            None => format!("Thêm công ty: {}", words(&after)),
        }),
        "company_remove" => text(args, "cong_ty").and_then(|which| {
            let mut book = book(t)?;
            let c = find(&book, which)?.clone();
            let gone = book.remove(&c.ma)?;
            Ok(format!(
                "Bỏ công ty {} và khóa của nó trên máy này. {} danh sách đơn và {} đơn sẽ chưa có công \
                 ty. Dữ liệu trong kho giữ nguyên",
                c.ten, gone.sources, gone.orders
            ))
        }),
        "company_assign" => assign_words(t, args),
        _ => return None,
    })
}

/// The list, or the order of it, that `company_assign` names.
fn target(t: &Tools, args: &Value) -> Result<OrderRef, String> {
    let plugin = match opt(args, "plugin") {
        Some(p) => p.to_owned(),
        None => {
            let plugins = t.plugins.as_ref().ok_or("chưa có trình quản lý plugin")?;
            let tab = crate::donai::teams::teams_tab(plugins);
            tab.ok_or("chưa bật plugin có tab Đơn")?.0
        }
    };
    Ok(OrderRef {
        plugin,
        source: text(args, "nguon")?.to_owned(),
        id: opt(args, "id").unwrap_or_default().to_owned(),
    })
}

fn assign_words(t: &Tools, args: &Value) -> Result<String, String> {
    let (book, at) = (book(t)?, target(t, args)?);
    let to = match opt(args, "cong_ty") {
        Some(which) => find(&book, which)?.ten.clone(),
        None if at.id.is_empty() => "chưa có công ty".to_owned(),
        None => "theo danh sách đơn".to_owned(),
    };
    let now = (book.of_order(&at)).map_or("chưa có công ty", |c| c.ten.as_str());
    let what = if at.id.is_empty() {
        format!("Danh sách đơn `{}`", at.source)
    } else {
        format!("Đơn id {} của `{}`", at.id, at.source)
    };
    Ok(format!(
        "{what}: đang là {now}, đổi thành {to}. AI làm đơn sẽ lấy giá và quy chuẩn theo công ty này"
    ))
}

fn note(t: &Tools, tool: &str, target: &str, words: &str, ok: bool) {
    let mut action = Action::now(Actor::Assistant, tool, target, words);
    action.ok = ok;
    actions::note(&t.ctx, &action);
}

fn refresh(t: &Tools) {
    // What was written stays written when no window listens.
    let _ = t.host.ui(UiAsk::Refresh);
}

pub(super) fn call(t: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    let all = Companies::new(&t.data_dir);
    let file = [t.data_dir.join(FILE)];
    let done = match name {
        "company_list" => return see(t, args),
        "company_save" => {
            let (before, after) = planned(t, args)?;
            let undo = t.write(
                name,
                &after.ten,
                "sửa công ty và kho",
                true,
                &file,
                || {
                    all.update(|b| match &before {
                        Some(c) => {
                            b.rename(&c.ma, &after.ten)?;
                            b.move_to(&c.ma, after.tri_thuc.clone())
                        }
                        None => b.add(after.clone()),
                    })
                },
            )?;
            json!({ "saved": after.ten, "undo_id": undo })
        }
        "company_remove" => {
            let c = find(&book(t)?, text(args, "cong_ty")?)?.clone();
            let result = all.update(|b| b.remove(&c.ma)).and_then(|gone| {
                let store = t.secret_store()?;
                (store.delete(&cong_ty::key_name(&c.ma))).map_err(|e| e.to_string())?;
                Ok(gone)
            });
            note(t, name, &c.ten, "bỏ công ty", result.is_ok());
            let gone = result?;
            json!({ "removed": c.ten, "danh_sach_don": gone.sources, "don": gone.orders })
        }
        "company_assign" => {
            let (book, at) = (book(t)?, target(t, args)?);
            let ma = match opt(args, "cong_ty") {
                Some(which) => Some(find(&book, which)?.ma.clone()),
                None => None,
            };
            let undo = t.write(
                name,
                &at.source,
                "đặt công ty cho đơn",
                true,
                &file,
                || {
                    all.update(|b| {
                        if at.id.is_empty() {
                            b.set_source(&at.plugin, &at.source, ma.as_deref())
                        } else {
                            b.set_order(&at, ma.as_deref())
                        }
                    })
                },
            )?;
            json!({ "saved": true, "undo_id": undo })
        }
        _ => {
            let c = find(&book(t)?, text(args, "cong_ty")?)?.clone();
            let undo = t.write(
                name,
                &c.ten,
                "đổi công ty đang xem",
                false,
                &file,
                || {
                    all.update(|b| {
                        b.dang_xem = Some(c.ma.clone());
                        Ok(())
                    })
                },
            )?;
            json!({ "dang_xem": c.ten, "undo_id": undo })
        }
    };
    refresh(t);
    Ok(done)
}

fn see(t: &Tools, args: &Value) -> Result<Value, String> {
    if let Some(which) = opt(args, "kiem_tra") {
        let c = find(&book(t)?, which)?.clone();
        let status = cong_ty::check(&t.ctx, &t.data_dir, &c.ma)?;
        refresh(t);
        return Ok(json!({ "cong_ty": c.ten, "trang_thai": status }));
    }
    let book = book(t)?;
    let shown = book.shown().map(|c| c.ma.clone());
    let store = t.secret_store().ok();
    let list: Vec<Value> = (book.ds.iter())
        .map(|c| {
            let has = |s: &std::sync::Arc<dyn crate::secrets::SecretStore>| {
                s.get(&cong_ty::key_name(&c.ma))
                    .is_ok_and(|k| k.is_some())
            };
            let lists: Vec<_> = (book.nguon.iter().filter(|n| n.2 == c.ma))
                .map(|n| n.1.as_str())
                .collect();
            json!({ "ten": c.ten, "nganh": c.nganh, "kho_tri_thuc": c.tri_thuc, "kho_du_lieu": c.du_lieu,
                "co_khoa": store.as_ref().is_some_and(has), "danh_sach_don": lists,
                "dang_xem": shown.as_deref() == Some(&c.ma) })
        })
        .collect();
    Ok(json!({ "cong_ty": list }))
}

/// Keeps the key the user typed for the store of a company.
pub(in crate::assistant) fn set_key(t: &Tools, which: &str, key: &str) -> Result<Value, String> {
    let c = find(&book(t)?, which)?.clone();
    let result = (t.secret_store()?.set(&cong_ty::key_name(&c.ma), key)).map_err(|e| e.to_string());
    note(
        t,
        "set_key",
        &c.ten,
        "đặt khóa kho của công ty",
        result.is_ok(),
    );
    result?;
    refresh(t);
    Ok(json!({ "saved": c.ten }))
}
