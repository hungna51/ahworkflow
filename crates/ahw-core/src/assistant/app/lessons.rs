//! Lessons that wait for the user (G31 part 2). The assistant reads them and asks for new ones;
//! [`accept`] is the user's own yes and no tool leads to it (item 20).

use serde_json::{Value, json};

use super::{Row, row};
use crate::ai::tool;
use crate::assistant::Level;
use crate::assistant::rules;
use crate::assistant::search::{self, Where};
use crate::assistant::tools::Tools;
use crate::bai_hoc::{self, Book, Lesson, Place, Source};
use crate::cong_ty::{Companies, For};
use crate::plugin::LessonDecl;
use crate::quy_trinh::hash;
use crate::quy_trinh::skill::Skill;
use crate::store::write_atomic;

pub(super) fn rows() -> Vec<Row> {
    vec![
        row(
            "lesson_list",
            "Bài học chờ người dùng duyệt, rút ra từ đơn bị sửa: bài học, bằng chứng, ghi vào đâu, phần \
             cũ và phần mới. Chỉ người dùng nhận, sửa hay bỏ được, ở Cài đặt > Trợ lý AI > Rút kinh \
             nghiệm.",
            Level::Read,
            &[],
            json!({}),
        ),
        row(
            "lesson_learn",
            "Rút kinh nghiệm từ một chat khi người dùng bảo: AHW đọc chat ở phiên riêng rồi đưa bài học \
             ra cho họ duyệt. Tốn một lượt AI.",
            Level::Direct,
            &[],
            json!({ "chat": { "type": "string", "description": "`chat` ở `chat_search`, `id` ở `chats`; không có thì chat này" } }),
        ),
    ]
}

fn place_words(place: &Place) -> String {
    match place {
        Place::Skill(name) => format!("skill {name}"),
        Place::Rules => "quy tắc của Trợ lý".into(),
        Place::Plugin {
            title,
            subject,
            company,
            ..
        } => match company {
            Some((_, ten)) => format!("{title} {subject}, kho của {ten}"),
            None => format!("{title} {subject}"),
        },
    }
}

pub(super) fn call(t: &Tools, name: &str, args: &Value) -> Result<Value, String> {
    if name == "lesson_list" {
        let all: Vec<Value> = (Book::load(&t.data_dir)?.shown().iter())
            .map(|l| {
                json!({ "lesson": l.words, "into": place_words(&l.place), "old": l.old, "new": l.new,
                    "seen_in": l.seen_in(), "proofs": l.proofs })
            })
            .collect();
        return Ok(json!({ "waiting": all }));
    }
    let id = match args["chat"].as_str() {
        Some(id) => id.trim(),
        None => t.chat.as_deref().ok_or("thiếu `chat`")?,
    };
    let source = match search::place_of(&t.data_dir, id) {
        Some(Where::Assistant) => Source::Chat(id.to_owned()),
        Some(Where::Order(order, code)) => Source::Order(order, code),
        None => return Err(format!("không có chat `{id}`")),
    };
    bai_hoc::learn(&t.data_dir, source, super::processes::now_ms(), true)?;
    Ok(json!({ "started": true, "note": "Đang đọc ở phiên riêng. Có bài học thì chuông báo." }))
}

/// What a yes did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    pub place: String,
    /// `None`: the plugin takes it back, not the app.
    pub undo_id: Option<u64>,
}

/// What the tool of a plugin is given for lesson `l`: the arguments it declares, with each `{…}`
/// filled. `person` is who said yes on this computer.
pub fn plugin_args(l: &Lesson, decl: &LessonDecl, person: &str) -> Result<Value, String> {
    let Place::Plugin { subject, kind, .. } = &l.place else {
        return Err("bài học này không ghi vào plugin".into());
    };
    let person = person.trim();
    if person.is_empty() && decl.args.to_string().contains("{person}") {
        return Err("Chỗ này cần tên người đồng ý. Đăng nhập Teams rồi bấm lại".into());
    }
    let proof = (l.proofs.iter().find(|p| p.teams)).ok_or("bài học không có tin trên Teams")?;
    let words = [
        ("{subject}", subject.as_str()),
        ("{kind}", kind),
        ("{new}", &l.new),
        ("{order}", &proof.order),
        ("{quote}", &proof.text),
        ("{person}", person),
    ];
    Ok(filled(&decl.args, &words, proof.message))
}

fn filled(value: &Value, words: &[(&str, &str)], message: Option<usize>) -> Value {
    match value {
        Value::String(s) if s == "{message}" => json!(message),
        // One pass: what somebody said may hold a `{…}` of its own.
        Value::String(s) => match words.iter().find(|(k, _)| s == k) {
            Some((_, w)) => json!(w),
            None => value.clone(),
        },
        Value::Array(a) => a.iter().map(|v| filled(v, words, message)).collect(),
        Value::Object(o) => (o.iter())
            .map(|(k, v)| (k.clone(), filled(v, words, message)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

/// The user's yes to lesson `id`, with their own words in place of the new ones when `new` is given.
pub fn accept(t: &Tools, id: u64, new: Option<String>) -> Result<Accepted, String> {
    accept_as(t, id, new, "")
}

/// [`accept`] by `person`, the user who is signed in: a store writes down who agreed.
pub fn accept_as(
    t: &Tools,
    id: u64,
    new: Option<String>,
    person: &str,
) -> Result<Accepted, String> {
    let data = &t.data_dir;
    let mut l = (Book::load(data)?.waiting.into_iter())
        .find(|l| l.id == id)
        .ok_or("bài học này không còn chờ duyệt")?;
    if let Some(new) = new {
        l.new = new;
    }
    bai_hoc::words_ok(&l.place, &l.new)?;
    let place = place_words(&l.place);
    let undo_of = |v: &Value| v["undo_id"].as_u64();
    let undo_id = match &l.place {
        Place::Skill(name) => {
            let open = || Skill::open(&t.env()?.skills_dir, name).map_err(|e| e.to_string());
            let skill = open()?;
            if hash(&skill.text) != l.skill_hash {
                bai_hoc::again(data, id, super::processes::now_ms())?;
                return Err(format!(
                    "Skill {name} vừa được sửa ở nơi khác nên chưa ghi gì. AHW sẽ soạn lại bài học này"
                ));
            }
            bai_hoc::skill_edit(&skill.text, &l.old, &l.new)?;
            let edit = json!({ "step": "bài học", "old": l.old, "new": l.new });
            let done = t.call("skill_edit", &json!({ "skill": name, "edits": [edit] }))?;
            bai_hoc::written(data, id, Some(&open()?.text))?;
            undo_of(&done)
        }
        Place::Rules => {
            let now = rules::text(data)?;
            let new = rules::swap(&now, &l.old, &l.new)?;
            let file = rules::file(data);
            let words = format!("Nhận bài học: {}", l.new.trim());
            let undo = t.write(
                "rules",
                "rules",
                &words,
                true,
                std::slice::from_ref(&file),
                || write_atomic(&file, new.as_bytes()).map_err(|e| e.to_string()),
            )?;
            bai_hoc::written(data, id, None)?;
            Some(undo)
        }
        Place::Plugin {
            plugin,
            name,
            company,
            ..
        } => {
            let all = t.plugins.as_ref().map(|p| p.lessons()).unwrap_or_default();
            let (_, decl) = (all.into_iter())
                .find(|(id, p)| id == plugin && p.name == *name)
                .ok_or_else(|| {
                    format!("plugin {plugin} đang tắt hoặc không còn nhận bài học này")
                })?;
            let args = plugin_args(&l, &decl, person)?;
            // The store of the company the order is of, not the one that is on the screen (G30).
            let ma = company.as_ref().map(|c| c.0.as_str());
            if ma.is_none() && Companies::new(data).read()?.is_some() {
                return Err(
                    "Bài học này chưa rõ của công ty nào. Chọn công ty cho đơn rồi rút lại".into(),
                );
            }
            let work = data.join("assistant").join("work");
            std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
            tool::call_agreed(&t.ctx, &decl.tool, &args, &work, For::One(ma))?;
            bai_hoc::written(data, id, None)?;
            None
        }
    };
    Ok(Accepted { place, undo_id })
}
