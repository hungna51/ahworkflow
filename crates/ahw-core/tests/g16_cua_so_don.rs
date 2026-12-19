//! G16 A7, CS-01 to CS-08: the data of the order window (spec items 16 to 20). The plugin's answers
//! are made up here, as the contract `docs/hop-dong-cua-so-don.md` of the plugin shows them.

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::format::{DateFormat, Display};
use ahw_core::order_window::{
    AttachFile, Files, MAX_WINDOWS, Open, OrderEdit, Places, UNDO_MS, Windows, command, ext_tone,
    fit, parse_doc, parse_files, size_text, stdin, too_big, when_text,
};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{FieldKind, FieldValue, run_json};
use ahw_core::settings::WindowState;
use serde_json::{Value, json};

fn s(list: &[&str]) -> Vec<String> {
    list.iter().map(|x| (*x).to_owned()).collect()
}

fn doc(can_edit: Option<bool>) -> Value {
    let mut v = json!({
        "lenh": "doc",
        "don": { "id": "7", "ma": "AB-7", "etag": "e7", "url": "https://x.test/7" },
        "form": { "groups": [ { "title": "OHTA COMPANY", "fields": [
            { "name": "TT", "label": "Trạng thái", "kind": "choice", "editable": true,
              "value": "X", "choices": [ { "value": "X", "label": "X", "color": "#F2C94C" } ] },
            { "name": "NL", "label": "Người làm", "kind": "person", "editable": true,
              "value": ["Trần Thị B"], "choices": [ { "value": "Trần Thị B", "label": "Trần Thị B" } ] },
            { "name": "HAN", "label": "Hạn", "kind": "date", "editable": true, "value": "2026-12-25" },
            { "name": "GC", "label": "Ghi chú", "kind": "text", "editable": true, "required": true, "value": "a" },
            { "name": "KG", "label": "Giờ", "kind": "datetime", "editable": true }
        ] } ] },
        "cot": [ { "ten": "NL", "ten_hien": "Người làm", "kieu": "person", "nhieu": true } ],
        "quyen": { "sua": true, "loi": null },
        "thanh_vien_loi": null
    });
    match can_edit {
        Some(b) => v["quyen"]["sua"] = json!(b),
        None => {
            v.as_object_mut().unwrap().remove("quyen");
        }
    }
    v
}

#[test]
fn cs_01_the_commands_sit_next_to_the_tab_and_stdin_is_flat() {
    let tab = s(&["teams-plugin.exe", "tab", "don"]);
    assert_eq!(
        command(&tab, "doc").unwrap(),
        s(&["teams-plugin.exe", "tab", "cua-so-don", "doc"])
    );
    assert_eq!(
        command(&tab, "tep-xoa").unwrap()[2..],
        s(&["cua-so-don", "tep-xoa"])
    );
    assert!(command(&s(&["teams-plugin.exe", "tab", "bao-gia"]), "doc").is_none());
    let v = stdin("Đơn hàng", "7", json!({ "ten": "a.pdf" }));
    assert_eq!(
        v,
        json!({ "nguon": "Đơn hàng", "don": "7", "ten": "a.pdf" })
    );
}

#[test]
fn cs_02_doc_gives_a_form_by_column_kind_and_the_right_to_edit() {
    let d = parse_doc(&doc(Some(true)), Path::new(".")).unwrap();
    assert_eq!((d.id.as_str(), d.code.as_str()), ("7", "AB-7"));
    assert!(d.can_edit && d.note.is_none());
    assert!(d.many.contains("NL") && !d.many.contains("TT"));
    let f: Vec<_> = d.form.groups[0].fields.iter().collect();
    let kinds: Vec<_> = f.iter().map(|f| f.kind).collect();
    assert_eq!(
        kinds,
        [
            FieldKind::Choice,
            FieldKind::Person,
            FieldKind::Date,
            FieldKind::Text,
            FieldKind::DateTime
        ]
    );
    assert!(f.iter().all(|f| f.editable));
    assert_eq!(f[4].value, FieldValue::Empty, "no `value` is an empty cell");
    assert!(d.form.header.is_none(), "no banner (item 18.2)");
    // No right, or an answer that does not say: read only, every cell locked.
    for answer in [doc(Some(false)), doc(None)] {
        let d = parse_doc(&answer, Path::new(".")).unwrap();
        assert!(!d.can_edit);
        assert!(d.form.groups[0].fields.iter().all(|f| !f.editable));
    }
    let mut lost = doc(Some(false));
    lost["quyen"]["loi"] = json!("không đọc được quyền");
    assert_eq!(
        parse_doc(&lost, Path::new(".")).unwrap().note.as_deref(),
        Some("không đọc được quyền")
    );
    assert!(parse_doc(&json!({}), Path::new(".")).is_err());
}

#[test]
fn cs_03_only_the_cells_the_user_changed_go_to_luu_and_empty_ones_are_null() {
    let mut d = parse_doc(&doc(Some(true)), Path::new(".")).unwrap();
    let mut e = OrderEdit::default();
    assert!(!e.dirty(&d.form), "Save is dim until something changes");
    e.set("TT", FieldValue::Text("X".into()));
    assert!(!e.dirty(&d.form), "the same value is not a change");
    e.set("TT", FieldValue::Text("Y".into()));
    e.set("NL", FieldValue::Many(vec![]));
    e.set("HAN", FieldValue::Date("2026-12-31".parse().unwrap()));
    assert_eq!(e.count(&d.form), 3);
    assert_eq!(
        e.payload(&d.form).unwrap(),
        json!({ "TT": "Y", "NL": null, "HAN": "2026-12-31" })
    );
    let sent = e.payload(&d.form).unwrap();
    e.commit(&mut d.form, &sent);
    assert!(
        !e.dirty(&d.form),
        "saved values are the new start (item 19.2)"
    );
    let nl = &d.form.groups[0].fields[1];
    assert_eq!(nl.value, FieldValue::Empty);
}

#[test]
fn cs_04_a_required_cell_left_empty_blocks_save_and_is_marked() {
    let d = parse_doc(&doc(Some(true)), Path::new(".")).unwrap();
    let mut e = OrderEdit::default();
    e.set("GC", FieldValue::Empty);
    assert!(e.payload(&d.form).is_none());
    assert!(e.missing.contains("GC"));
    e.set("GC", FieldValue::Text("b".into()));
    assert!(e.payload(&d.form).is_some() && e.missing.is_empty());
}

fn file(name: &str) -> AttachFile {
    AttachFile {
        name: name.into(),
        size: 214_016,
        time: None,
        key: format!("/x/{name}"),
        fresh: false,
    }
}

fn three() -> Files {
    Files {
        list: vec![file("a.pdf"), file("b.dxf"), file("c.xls")],
        pending: None,
    }
}

fn names(f: &Files) -> Vec<&str> {
    f.list.iter().map(|x| x.name.as_str()).collect()
}

#[test]
fn cs_05_a_deleted_file_waits_five_seconds_and_comes_back_in_place() {
    let mut f = three();
    assert!(f.remove("b.dxf").is_none());
    assert_eq!(names(&f), ["a.pdf", "c.xls"]);
    assert_eq!(f.pending.as_ref().unwrap().left_ms, UNDO_MS);
    assert_eq!(f.undo().as_deref(), Some("b.dxf"));
    assert_eq!(names(&f), ["a.pdf", "b.dxf", "c.xls"]);
    assert!(f.pending.is_none());
    // Time runs out: the deletion is final.
    f.remove("a.pdf");
    assert!(f.tick(4900).is_none());
    assert_eq!(f.tick(100).unwrap().name, "a.pdf");
    assert!(f.undo().is_none(), "nothing left to bring back");
}

#[test]
fn cs_06_hover_pauses_the_count_a_second_delete_and_closing_make_the_first_final() {
    let mut f = three();
    f.remove("a.pdf");
    f.pause(true);
    assert!(f.tick(60_000).is_none());
    assert_eq!(f.pending.as_ref().unwrap().left_ms, UNDO_MS);
    f.pause(false);
    let first = f.remove("c.xls").expect("the first one is final now");
    assert_eq!(first.name, "a.pdf");
    assert_eq!(names(&f), ["b.dxf"]);
    assert_eq!(f.finish().unwrap().name, "c.xls", "closing the window");
    assert!(f.remove("nope").is_none() && f.pending.is_none());
}

#[test]
fn cs_07_the_list_text_size_time_colour_and_the_25_mb_limit() {
    let answer = json!({ "lenh": "tep-ds", "tep": [
        { "ten": "a.pdf", "kich_thuoc": 214016, "thoi_gian": "2026-12-19T08:00:00Z", "duong_dan": "/x/a.pdf" }] });
    let list = parse_files(&answer);
    assert_eq!((list[0].name.as_str(), list[0].size), ("a.pdf", 214_016));
    assert_eq!(size_text(214_016), "209 KB");
    assert_eq!(size_text(1_572_864), "1,5 MB");
    let d = Display {
        offset_min: 0,
        date: DateFormat::Dmy,
    };
    let at = |day: u32, h: u32| {
        chrono::NaiveDate::from_ymd_opt(2026, 12, day)
            .unwrap()
            .and_hms_opt(h, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis() as u64
    };
    assert_eq!(when_text(&list[0], at(20, 9), &d), "Hôm qua");
    assert_eq!(when_text(&list[0], at(19, 12), &d), "Hôm nay");
    assert_eq!(when_text(&list[0], at(25, 12), &d), "19/12/2026");
    let mut fresh = list[0].clone();
    fresh.fresh = true;
    assert_eq!(when_text(&fresh, at(25, 12), &d), "Vừa xong");
    assert_eq!(ext_tone("bv.dxf").0, "DXF");
    assert_ne!(ext_tone("a.pdf").1, ext_tone("a.dxf").1);
    use ahw_core::order_window::safe_to_open;
    for run in [
        "a.EXE",
        "x.bat",
        "x.cmd",
        "x.lnk",
        "x.js",
        "x.ps1",
        "x.vbs",
        "x.msi",
        "x.com",
        "x.scr",
        "x.jar",
        "a.exe.",
        "A.EXE ",
        "a.exe:x.pdf",
        "C:/d/a.exe",
        "noext",
        "exe",
        ".pdf",
        "a.pdf.exe",
    ] {
        assert!(!safe_to_open(run), "{run}");
    }
    for ok in ["a.pdf", "C:\\Down\\B.DXF", "/x/y.xlsx", "n.txt"] {
        assert!(safe_to_open(ok), "{ok}");
    }
    assert!(too_big("lon.bin", 25 << 20).is_none());
    assert_eq!(
        too_big("lon.bin", (25 << 20) + 1).unwrap(),
        "lon.bin lớn hơn 25 MB nên không đính kèm được"
    );
}

fn key(n: usize) -> (String, String, String) {
    ("teams".into(), "Đơn hàng".into(), n.to_string())
}

#[test]
fn cs_08_one_window_per_order_at_most_eight_and_the_oldest_clean_one_makes_room() {
    let mut w = Windows::default();
    assert_eq!(w.request(&key(1)), Open::New { evict: None });
    for n in 1..=MAX_WINDOWS {
        w.add(key(n), &format!("Đơn {n}"));
    }
    assert_eq!(
        w.request(&key(3)),
        Open::Focus,
        "the same order is not opened twice"
    );
    assert_eq!(
        w.request(&key(9)),
        Open::New {
            evict: Some(key(1))
        }
    );
    w.set_dirty(&key(1), true);
    w.set_dirty(&key(2), true);
    assert_eq!(
        w.request(&key(9)),
        Open::New {
            evict: Some(key(3))
        }
    );
    assert_eq!(w.unsaved(), ["Đơn 1", "Đơn 2"]);
    for n in 1..=MAX_WINDOWS {
        w.set_dirty(&key(n), true);
    }
    assert_eq!(w.request(&key(9)), Open::Full);
    w.remove(&key(4));
    assert_eq!(w.request(&key(9)), Open::New { evict: None });
}

#[test]
fn cs_09_places_are_kept_per_order_in_a_file_and_a_small_screen_is_filled() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("order-windows.json");
    let at = |x, y| WindowState {
        x,
        y,
        width: 1100,
        height: 700,
    };
    let mut p = Places::default();
    assert!(p.pick(&key(1), 0).is_none());
    p.put(&key(1), at(100, 80));
    p.save(&path);
    let back = Places::load(&path);
    assert_eq!(back.pick(&key(1), 3), Some(at(100, 80)), "its own place");
    assert_eq!(
        back.pick(&key(2), 0),
        Some(at(132, 112)),
        "the last one, moved a little"
    );
    assert!(
        Places::load(&dir.path().join("none.json"))
            .pick(&key(1), 0)
            .is_none()
    );
    let screen = WindowState {
        x: 0,
        y: 0,
        width: 1366,
        height: 650,
    };
    assert_eq!(
        fit(at(900, 300), screen),
        WindowState {
            x: 266,
            y: 0,
            width: 1100,
            height: 650
        }
    );
    let tiny = WindowState {
        width: 800,
        height: 600,
        ..screen
    };
    assert_eq!(
        fit(at(100, 80), tiny),
        WindowState {
            x: 0,
            y: 0,
            width: 800,
            height: 600
        }
    );
}

#[test]
fn cs_10_run_json_returns_what_a_command_prints_even_when_it_is_not_a_screen() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("view.json"), doc(Some(true)).to_string()).unwrap();
    let plugin = env!("CARGO_BIN_EXE_ahw-test-plugin");
    let v = run_json(
        dir.path(),
        &s(&[plugin, "tab-file", "view.json"]),
        &json!({ "don": "7" }),
        &ProcessEnv::default(),
        Duration::from_secs(20),
    )
    .unwrap();
    let d = parse_doc(&v, dir.path()).unwrap();
    assert_eq!(d.code, "AB-7");
}

#[test]
fn cs_11_label_colours_are_fixed_by_name_and_boxes_read_text_as_their_kind() {
    use ahw_core::order_window::{add_months, from_text, month_grid, name_color};
    assert_eq!(name_color("切板"), name_color("切板"));
    assert!((0..40).any(|i| name_color(&format!("x{i}")) != name_color("x0")));
    assert_eq!(
        from_text(FieldKind::Number, " 12.5 "),
        Some(FieldValue::Number(12.5))
    );
    assert_eq!(from_text(FieldKind::Number, "abc"), None);
    assert_eq!(from_text(FieldKind::Number, ""), Some(FieldValue::Empty));
    assert_eq!(
        from_text(FieldKind::Text, "a"),
        Some(FieldValue::Text("a".into()))
    );
    assert_eq!(from_text(FieldKind::Date, "x"), None);
    let d = |s: &str| s.parse::<chrono::NaiveDate>().unwrap();
    let g = month_grid(d("2026-12-20"));
    assert_eq!(g[0][0], d("2026-11-30"), "Monday first");
    assert_eq!(g[5][6], d("2027-01-10"));
    assert!(g.iter().flatten().any(|x| *x == d("2026-12-20")));
    assert_eq!(add_months(d("2026-01-31"), 1), d("2026-02-28"));
    assert_eq!(add_months(d("2026-01-15"), -1), d("2025-12-15"));
}

#[test]
fn cs_12_typing_during_a_save_stays_changed_and_an_old_empty_required_cell_does_not_block() {
    let mut d = parse_doc(&doc(Some(true)), Path::new(".")).unwrap();
    let mut e = OrderEdit::default();
    e.set("TT", FieldValue::Text("Y".into()));
    let sent = e.payload(&d.form).unwrap();
    // The user types again while the save runs.
    e.set("TT", FieldValue::Text("Z".into()));
    e.set("HAN", FieldValue::Date("2026-12-31".parse().unwrap()));
    e.commit(&mut d.form, &sent);
    assert_eq!(
        d.form.groups[0].fields[0].value,
        FieldValue::Text("Y".into())
    );
    assert!(e.dirty(&d.form), "Z and the new date are not saved yet");
    assert_eq!(e.count(&d.form), 2);
    // A required cell that was empty before and is not touched does not stop Save.
    let mut d = parse_doc(&doc(Some(true)), Path::new(".")).unwrap();
    d.form.groups[0].fields[3].value = FieldValue::Empty;
    let mut e = OrderEdit::default();
    e.set("TT", FieldValue::Text("Y".into()));
    assert!(e.payload(&d.form).is_some() && e.missing.is_empty());
}
