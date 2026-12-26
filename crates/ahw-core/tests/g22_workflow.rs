//! G22, part 1: the assistant does on the Workflow tab what the user does there.

use std::fs;

use ahw_core::actions::{ActionLog, Actor, Filter};
use ahw_core::assistant::app::{Item, UiAsk};
use ahw_core::assistant::tools::{Tools, always_asks, panel_levels};
use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::quy_trinh::dieu_kien::Book;
use ahw_core::quy_trinh::mo_ta::{Doc, Kind};
use ahw_core::quy_trinh::skill::Skill;
use ahw_core::quy_trinh::so_do::Diagram;
use serde_json::{Value, json};

use crate::tool_rig::{ToolRig, rig};

const SKILL: &str = "---\nname: thu\ndescription: Thử\n---\n\n1. Đọc đơn.\n2. Vẽ tấm.\n";

fn setup() -> (ToolRig, Tools) {
    let r = rig();
    let dir = r.dir.path().join("claude-skills").join("thu");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), SKILL).unwrap();
    let t = r.app_tools();
    (r, t)
}

fn call(t: &Tools, name: &str, args: Value) -> Value {
    t.call(name, &args)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The diagram the assistant could not draw on 25/12/2026.
fn ohta_ve() -> Value {
    let b = |id: &str, kind: &str, title: &str| json!({ "id": id, "kind": kind, "title": title });
    let a = |from: &str, to: &str, words: &str| json!({ "from": from, "to": to, "words": words });
    json!({
        "id": "so-do-ohta-ve", "name": "Sơ đồ ohta-ve", "group": "Skill OHTA",
        "blocks": [
            b("k1", "data", "Thư mục đơn"),
            b("k2", "choice", "Bị chặn do đơn tham khảo?"),
            b("k3", "note", "Dừng, báo lý do"),
            b("k4", "choice", "Repeat hoàn toàn?"),
            b("k5", "note", "Xong, không có tấm mới"),
            b("k6", "choice", "Có chi_tiet.json?"),
            b("k7", "note", "Dừng, đơn chưa đọc"),
            b("k8", "step", "Kiểm luật"),
            b("k9", "step", "Triển khai phẳng, ghi CSV"),
            b("k10", "choice", "Đủ Python, ezdxf, môi trường vẽ?"),
            b("k11", "note", "Dừng"),
            b("k12", "step", "Vẽ DXF từng tấm"),
            b("k13", "step", "Gom <mã>-s.dxf"),
            b("k14", "data", "Kết quả: tấm vẽ được / tấm lỗi"),
        ],
        "arrows": [
            a("k1", "k2", ""), a("k2", "k3", "có"), a("k2", "k4", "không"), a("k4", "k5", "có"),
            a("k4", "k6", "không"), a("k6", "k7", "không"), a("k6", "k8", "có"), a("k8", "k9", ""),
            a("k9", "k10", ""), a("k10", "k11", "không"), a("k10", "k12", "có"),
            a("k12", "k13", ""), a("k13", "k14", ""),
        ]
    })
}

#[test]
fn g22_the_panel_has_the_app_tools_and_not_the_old_canvas_ones() {
    let (r, t) = setup();
    let names: Vec<String> = t.specs().into_iter().map(|s| s.spec.name).collect();
    for n in [
        "diagram_save",
        "process_rules",
        "skill_edit",
        "undo_change",
        "read_log",
        "set_key",
    ] {
        assert!(names.contains(&n.to_owned()), "{n}");
    }
    for n in ["list_workflows", "add_block", "undo", "delete_workflow"] {
        assert!(!names.contains(&n.to_owned()), "{n}");
        assert!(t.call(n, &json!({ "workflow": "wf" })).is_err(), "{n}");
        assert!(t.level(n, &Value::Null).is_err(), "{n}");
    }
    let shown: Vec<&str> = panel_levels().into_iter().map(|l| l.0).collect();
    assert!(names.iter().all(|n| shown.contains(&n.as_str())) && shown.len() == names.len());
    // An order session and the command line keep theirs.
    let old: Vec<String> = r.tools.specs().into_iter().map(|s| s.spec.name).collect();
    assert!(old.contains(&"add_block".to_owned()) && !old.contains(&"diagram_save".to_owned()));
    assert!(r.tools.call("diagram_list", &json!({})).is_err());
    for s in t.specs() {
        let (schema, name) = (&s.spec.input_schema, &s.spec.name);
        for req in schema["required"].as_array().unwrap() {
            assert!(
                schema["properties"][req.as_str().unwrap()].is_object(),
                "{name}: {req}"
            );
        }
    }
}

#[test]
fn g22_the_asked_diagram_is_drawn_whole_in_one_call_and_opened() {
    let (r, t) = setup();
    let said = call(&t, "diagram_save", ohta_ve());
    assert_eq!((&said["blocks"], &said["arrows"]), (&json!(14), &json!(13)));
    assert_eq!(said["created"], json!(true));
    let doc = Doc::load(r.dir.path(), "so-do-ohta-ve").unwrap();
    let kinds = |k: Kind| doc.blocks.iter().filter(|b| b.kind == k).count();
    assert_eq!((kinds(Kind::Choice), kinds(Kind::Note)), (4, 4));
    let words = |from: &str, to: &str| {
        let a = doc.arrows.iter().find(|a| a.from == from && a.to == to);
        a.unwrap().words.clone()
    };
    assert_eq!(words("k2", "k3"), "có");
    assert_eq!(words("k6", "k7"), "không");
    // Every block has a place of its own.
    let mut places: Vec<_> = doc.blocks.iter().map(|b| (b.x, b.y)).collect();
    places.sort_unstable();
    places.dedup();
    assert_eq!(places.len(), 14);
    let item = Item::Doc("so-do-ohta-ve".into());
    let asks = r.host.asks.lock().unwrap().clone();
    assert_eq!(
        asks,
        [
            UiAsk::Editing(item.clone()),
            UiAsk::Changed(item.clone()),
            UiAsk::Open(item)
        ]
    );
    let log = ActionLog::open(r.dir.path()).read(&Filter::default());
    assert_eq!(
        (log[0].by, log[0].command.as_str()),
        (Actor::Assistant, "diagram_save")
    );
}

#[test]
fn g22_an_edit_keeps_what_it_does_not_name_and_can_be_taken_back() {
    let (r, t) = setup();
    call(&t, "diagram_save", ohta_ve());
    let load = || Doc::load(r.dir.path(), "so-do-ohta-ve").unwrap();
    let first = load();
    let second = call(
        &t,
        "diagram_save",
        json!({ "id": "so-do-ohta-ve", "name": "Tên mới" }),
    );
    assert_eq!(second["created"], json!(false));
    assert_eq!(
        (load().name.as_str(), &load().blocks),
        ("Tên mới", &first.blocks)
    );
    // One more block goes near the one that leads to it; the others do not move.
    let mut more = ohta_ve();
    let push = |v: &mut Value, item: Value| v.as_array_mut().unwrap().push(item);
    push(
        &mut more["blocks"],
        json!({ "id": "k15", "title": "Báo người dùng" }),
    );
    push(&mut more["arrows"], json!({ "from": "k14", "to": "k15" }));
    call(&t, "diagram_save", more);
    let third = load();
    assert_eq!(third.blocks[..14], first.blocks[..]);
    let (last, new) = (third.block("k14").unwrap(), third.block("k15").unwrap());
    assert!(new.y > last.y);
    // Back one, back two, back to nothing; then the first taking back is itself taken back.
    call(&t, "undo_change", json!({}));
    assert_eq!(load().blocks.len(), 14);
    call(&t, "undo_change", json!({}));
    assert_eq!(load(), first);
    let gone = call(&t, "undo_change", json!({}));
    assert!(Doc::load(r.dir.path(), "so-do-ohta-ve").is_err());
    call(&t, "undo_change", json!({ "id": gone["undo_id"] }));
    assert_eq!(load(), first);
    assert!(
        t.call("undo_change", &json!({}))
            .unwrap_err()
            .contains("không còn việc")
    );
}

#[test]
fn g22_nothing_is_written_over_what_the_user_changes() {
    let (r, t) = setup();
    call(&t, "diagram_save", ohta_ve());
    let path = r.dir.path().join("mo-ta").join("so-do-ohta-ve.json");
    let was = fs::read(&path).unwrap();
    *r.host.editing.lock().unwrap() = true;
    let edit = json!({ "id": "so-do-ohta-ve", "name": "Khác" });
    assert!(
        t.call("diagram_save", &edit)
            .unwrap_err()
            .contains("đang sửa dở")
    );
    assert!(
        t.call("undo_change", &json!({}))
            .unwrap_err()
            .contains("đang sửa dở")
    );
    assert_eq!(fs::read(&path).unwrap(), was);
    *r.host.editing.lock().unwrap() = false;
    // Saved by the user after the assistant: the taking back says so and writes nothing.
    let doc = Doc::load(r.dir.path(), "so-do-ohta-ve").unwrap();
    let mut mine = doc.clone();
    mine.text = "Người dùng viết".into();
    mine.save(r.dir.path(), Some(&doc), "s1").unwrap();
    assert!(
        t.call("undo_change", &json!({}))
            .unwrap_err()
            .contains("sửa tiếp")
    );
    assert_eq!(Doc::load(r.dir.path(), "so-do-ohta-ve").unwrap(), mine);
}

#[test]
fn g22_bad_drawings_say_why_and_write_nothing() {
    let (r, t) = setup();
    let save = |v: Value| t.call("diagram_save", &v).unwrap_err();
    assert!(save(json!({ "id": "a" })).contains("name"));
    assert!(save(json!({ "id": "a", "name": "A" })).contains("blocks"));
    assert!(
        save(json!({ "id": "../a", "name": "A", "blocks": [{ "id": "k", "title": "K" }] }))
            .contains("không hợp lệ")
    );
    let lost = json!({ "id": "a", "name": "A", "blocks": [{ "id": "k", "title": "K" }],
        "arrows": [{ "from": "k", "to": "z" }] });
    assert!(save(lost).contains("mũi tên"));
    let kind =
        json!({ "id": "a", "name": "A", "blocks": [{ "id": "k", "title": "K", "kind": "x" }] });
    assert!(save(kind).contains("blocks"));
    assert!(!r.dir.path().join("mo-ta").exists());
}

#[test]
fn g22_a_deleted_diagram_comes_back_and_a_file_is_not_written_over() {
    let (r, t) = setup();
    call(&t, "diagram_save", ohta_ve());
    let id = json!({ "id": "so-do-ohta-ve" });
    assert_eq!(t.level("diagram_delete", &id).unwrap(), Level::Ask);
    assert!(t.describe("diagram_delete", &id).contains("Sơ đồ ohta-ve"));
    call(&t, "diagram_delete", id.clone());
    let list = call(&t, "diagram_list", json!({}));
    assert_eq!(list["diagrams"], json!([]));
    let version = list["deleted"][0]["versions"][0].clone();
    let back = json!({ "id": "so-do-ohta-ve", "version": version });
    call(&t, "diagram_restore", back);
    assert_eq!(
        call(&t, "diagram_get", id)["blocks"]
            .as_array()
            .unwrap()
            .len(),
        14
    );

    for format in ["html", "png"] {
        let args = json!({ "id": "so-do-ohta-ve", "format": format });
        let file = r.dir.path().join(format!("so-do-ohta-ve.{format}"));
        assert_eq!(
            call(&t, "diagram_export", args.clone())["file"],
            json!(file)
        );
        assert!(file.is_file());
        assert!(
            t.call("diagram_export", &args)
                .unwrap_err()
                .contains("đã có tệp")
        );
        call(&t, "undo_change", json!({}));
        assert!(!file.exists());
    }
    let bad =
        json!({ "id": "so-do-ohta-ve", "format": "html", "path": r.dir.path().join("a.exe") });
    assert!(
        t.call("diagram_export", &bad)
            .unwrap_err()
            .contains(".html")
    );
}

#[test]
fn g22_rules_that_open_sessions_ask_and_the_others_do_not() {
    let (r, t) = setup();
    call(&t, "process_add", json!({ "name": "Thử", "skill": "thu" }));
    let rules = |auto: bool| {
        json!({ "skill": "thu", "rules": [{ "when": "new_order", "auto": auto,
            "filters": [{ "col": "level", "op": "up_to", "value": "3" }] }] })
    };
    let level = |v: &Value| t.level("process_rules", v).unwrap();
    assert_eq!(
        (level(&rules(false)), level(&rules(true))),
        (Level::Undoable, Level::Ask)
    );
    // The user cannot let it open sessions unasked by lowering the level.
    let mut s = AssistantSettings::load(r.dir.path()).unwrap();
    s.levels.insert("process_rules".into(), Level::Direct);
    s.levels.insert("diagram_save".into(), Level::Ask);
    s.save(r.dir.path()).unwrap();
    assert_eq!(level(&rules(true)), Level::Ask);
    assert_eq!(t.level("diagram_save", &json!({})).unwrap(), Level::Ask);
    let card = t.describe("process_rules", &rules(true));
    assert!(
        card.contains("TỰ MỞ PHIÊN AI") && card.contains("độ khó tới 3"),
        "{card}"
    );

    let on = call(&t, "process_rules", rules(true));
    let book = || Book::load(r.dir.path()).unwrap();
    let mine = || {
        book()
            .processes
            .into_iter()
            .find(|p| p.skill == "thu")
            .unwrap()
    };
    assert!(mine().rules[0].auto && mine().rules[0].since_ms > 0);
    // Taking away or changing one that opens sessions asks too, and so does its undo.
    assert_eq!(level(&json!({ "skill": "thu", "rules": [] })), Level::Ask);
    let back = json!({ "id": on["undo_id"] });
    assert_eq!(t.level("undo_change", &back).unwrap(), Level::Ask);
    let since = mine().rules[0].since_ms;
    let mut same = rules(true);
    same["rules"][0]["id"] = json!(mine().rules[0].id);
    // As lowered above: it opens nothing new.
    assert_eq!(level(&same), Level::Direct);
    call(&t, "process_rules", same);
    assert_eq!(mine().rules[0].since_ms, since);
    // The other processes are as they were.
    assert_eq!(book().processes[..3], Book::default().processes[..]);
    let tried = call(&t, "process_try", json!({ "skill": "thu" }));
    assert_eq!(tried["rules"], json!(1));
    let bad = json!({ "skill": "thu", "rules": [{ "when": "clock", "time": "25:00" }] });
    assert!(t.call("process_rules", &bad).is_err());
    let misspelt = json!({ "skill": "thu", "rules": [{ "when": "new_order", "filter": [] }] });
    let e = t.call("process_rules", &misspelt).unwrap_err();
    assert!(e.contains("`filter`"), "{e}");
}

#[test]
fn g22_a_card_asks_and_speaks_of_what_will_be_written() {
    let (r, t) = setup();
    call(&t, "process_add", json!({ "name": "Thử", "skill": "thu" }));
    // A space after the name is dropped when it is written, so it must not hide the card.
    let on = json!({ "skill": "thu ", "rules": [{ "when": "new_order", "auto": true }] });
    assert_eq!(t.level("process_rules", &on).unwrap(), Level::Ask);
    assert!(t.describe("process_rules", &on).contains("TỰ MỞ PHIÊN AI"));
    let id = call(&t, "process_rules", on)["rules"][0]["id"].clone();
    let one = json!({ "skill": "thu", "per_order": false, "name": "Khác",
        "rules": [{ "id": id, "when": "new_order", "auto": true }] });
    assert_eq!(t.level("process_rules", &one).unwrap(), Level::Ask);
    let card = t.describe("process_rules", &one);
    assert!(
        card.contains("một phiên chung") && card.contains("\"Khác\""),
        "{card}"
    );
    let odd = json!({ "skill": "thu", "rules": ["x"] });
    assert_eq!(t.level("process_rules", &odd).unwrap(), Level::Undoable);
    assert!(t.call("process_rules", &odd).is_err());
    drop(r);
}

#[test]
fn g22_a_skill_changes_only_after_its_lines_were_shown_and_its_diagram_follows() {
    let (r, t) = setup();
    call(&t, "process_add", json!({ "name": "Thử", "skill": "thu" }));
    let steps = json!([
        { "id": "b1", "title": "Đọc đơn", "source": "1. Đọc đơn.",
          "links": [{ "item": "Vật liệu", "dir": "read" }] },
        { "id": "b2", "title": "Vẽ tấm", "source": "không có trong skill" }
    ]);
    let drawn = call(
        &t,
        "process_diagram_save",
        json!({ "skill": "thu", "steps": steps }),
    );
    assert_eq!(drawn["steps_without_source"], json!(["Vẽ tấm"]));
    let folder = r.dir.path().join("claude-skills").join("thu");
    let edit = json!({ "skill": "thu", "edits": [{ "old": "2. Vẽ tấm.", "new": "2. Vẽ tấm.\n3. Kiểm lại." }] });
    assert!(always_asks("skill_edit"));
    let card = t.describe("skill_edit", &edit);
    assert!(
        card.contains("+ 3. Kiểm lại.") && !card.contains("Đọc đơn"),
        "{card}"
    );
    let said = call(&t, "skill_edit", edit);
    assert_eq!(said["diagram_updated"], json!(true));
    let text = || fs::read_to_string(folder.join("SKILL.md")).unwrap();
    assert_eq!(text(), format!("{SKILL}3. Kiểm lại.\n"));
    assert!(!Diagram::load(&folder).unwrap().unwrap().stale(&text()));
    // The skill and its diagram go back together. What was asked is taken back by its number:
    // "the last change" may be another one once the card is answered.
    let id = &said["undo_id"];
    let why = t.call("undo_change", &json!({})).unwrap_err();
    assert!(why.contains(&format!("`id` {id}")), "{why}");
    assert!(t.call("undo_change", &json!({ "id": "1" })).is_err());
    assert_eq!(
        t.level("undo_change", &json!({ "id": id })).unwrap(),
        Level::Ask
    );
    call(&t, "undo_change", json!({ "id": id }));
    assert_eq!(text(), SKILL);
    assert!(!Diagram::load(&folder).unwrap().unwrap().stale(SKILL));
    let twice = json!({ "skill": "thu", "edits": [{ "old": "không có", "new": "x" }] });
    assert!(t.describe("skill_edit", &twice).contains("không làm được"));
    assert!(t.call("skill_edit", &twice).is_err());
    assert_eq!(text(), SKILL);
}

#[test]
fn g22_a_skill_is_made_a_process_taken_away_and_a_run_asked() {
    let (r, t) = setup();
    let text = "---\nname: moi\ndescription: Mới\n---\n1. Làm.";
    let make = json!({ "skill": "moi", "text": text });
    assert!(t.describe("skill_create", &make).contains("+ 1. Làm."));
    call(&t, "skill_create", make.clone());
    assert!(
        t.call("skill_create", &make)
            .unwrap_err()
            .contains("Đã có skill")
    );
    let other = json!({ "skill": "khac", "text": text });
    assert!(t.call("skill_create", &other).is_err());
    call(&t, "process_add", json!({ "name": "Mới", "skill": "moi" }));
    let need = t
        .call("process_run", &json!({ "skill": "moi" }))
        .unwrap_err();
    assert!(need.contains("mã đơn"));
    call(
        &t,
        "process_run",
        json!({ "skill": "moi", "order": "100001" }),
    );
    let run = UiAsk::Run {
        skill: "moi".into(),
        order: Some("100001".into()),
    };
    assert!(r.host.asks.lock().unwrap().contains(&run));
    for n in [
        "process_run",
        "process_remove",
        "skill_create",
        "skill_edit",
        "skill_restore",
    ] {
        assert_eq!(t.level(n, &Value::Null).unwrap(), Level::Ask, "{n}");
    }
    call(&t, "process_remove", json!({ "skill": "moi" }));
    let list = call(&t, "process_list", json!({}));
    assert_eq!(list["processes"].as_array().unwrap().len(), 3);
    assert_eq!(list["installed_skills"], json!(["moi", "thu"]));
    assert!(Skill::open(&r.dir.path().join("claude-skills"), "moi").is_ok());
}

#[test]
fn g22_what_runs_and_waits_is_read_without_asking() {
    let (r, t) = setup();
    assert_eq!(
        t.level("process_orders", &Value::Null).unwrap(),
        Level::Read
    );
    call(&t, "process_orders", json!({}));
    assert!(r.host.asks.lock().unwrap().contains(&UiAsk::Tasks));
}

#[test]
fn g24_a_match_is_taken_off_the_list_by_what_the_list_calls_it() {
    let (r, t) = setup();
    let args = json!({ "skill": "ohta-lamdon", "order": "C129192" });
    assert_eq!(
        t.level("process_orders_drop", &args).unwrap(),
        Level::Direct
    );
    call(&t, "process_orders_drop", args);
    let drop = UiAsk::DropMatch {
        skill: "ohta-lamdon".into(),
        order: "C129192".into(),
    };
    assert!(r.host.asks.lock().unwrap().contains(&drop));
    assert!((t.call("process_orders_drop", &json!({ "skill": "ohta-lamdon" }))).is_err());
}
