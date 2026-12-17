//! G13 A1, BM-01 to BM-12: the `form` view of a plugin tab (spec items 1, 2, 14, 15, 16, 25,
//! 27, 31, the header `link`). The table is `docs/specs/G13-bieu-mau-chi-tiet/tests.md`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{
    FieldKind, FieldValue, Form, FormIcon, MAX_CHOICES, MAX_FIELDS, MAX_GROUPS, Rgb, Screen,
    TabBody, TabError, run_screen,
};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const T: Duration = Duration::from_secs(20);
const SECRET: &str = "bi-mat-0123456789";

fn cmd(mode: &[&str]) -> Vec<String> {
    std::iter::once(PLUGIN)
        .chain(mode.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// Runs a command that prints `view` as it is, in plugin folder `dir`.
fn show(dir: &Path, view: &Value) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    // The view goes through a file: a long one does not fit on a command line.
    fs::write(dir.join("view.json"), view.to_string()).unwrap();
    run_screen(
        dir,
        &cmd(&["tab-file", "view.json"]),
        &json!({}),
        &ProcessEnv::default(),
        T,
    )
}

fn form_of(screen: &Screen) -> &Form {
    match &screen.view.body {
        TabBody::Form(f) => f,
        other => panic!("not a form: {other:?}"),
    }
}

/// The reason the screen is refused.
fn refused(dir: &Path, view: &Value) -> String {
    match show(dir, view) {
        Err(TabError::Shape(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

/// A screen with one group holding `fields`.
fn one_group(fields: Value) -> Value {
    json!({ "view": "form", "groups": [{ "fields": fields }] })
}

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

#[test]
fn bm_01_a_form_with_every_kind_of_field_is_read_with_all_it_says() {
    let d = tempfile::tempdir().unwrap();
    let view = json!({
        "view": "form",
        "header": { "title": "No. 1234", "subtitle": "Đơn hàng", "color": "#0b6a0b",
                    "link": "https://example.com/item?id=7" },
        "save": { "command": ["x.cmd", "luu"], "label": "Lưu đơn" },
        "groups": [
            { "title": "Chung", "fields": [
                { "name": "ten", "label": "Tên", "kind": "text", "value": "Tấm A", "editable": true },
                { "name": "ghi_chu", "label": "Ghi chú", "kind": "multiline", "value": "dòng 1\ndòng 2" },
                { "name": "so", "label": "Số lượng", "kind": "number", "value": 12.5 },
                { "name": "ngay", "label": "Hạn", "kind": "date", "value": "2026-12-17" },
                { "name": "gio", "label": "Giờ giao", "kind": "datetime", "value": "2026-12-17T09:30" },
            ] },
            { "title": "Trạng thái", "fields": [
                { "name": "tt", "label": "Trạng thái", "kind": "choice", "value": "moi",
                  "choices": [ { "value": "moi", "label": "Mới", "color": "#ff8800" },
                               { "value": "xong", "label": "Xong" } ] },
                { "name": "nhan", "label": "Nhãn", "kind": "multichoice", "value": ["a", "b"],
                  "choices": [ { "value": "a", "label": "A", "color": "#00AaFf" }, "b" ] },
                { "name": "nguoi", "label": "Người làm", "kind": "person", "value": ["u1", "u2"],
                  "choices": [ { "value": "u1", "label": "An" }, { "value": "u2", "label": "Bình" } ] },
                { "name": "lk", "label": "Liên kết", "kind": "link", "value": "https://example.com" },
                { "name": "tep", "label": "Tệp", "kind": "files",
                  "value": [ { "name": "a.pdf", "value": "id-1" }, { "name": "b.dxf", "value": "id-2" } ],
                  "open": { "command": ["x.cmd", "mo"] } },
            ] },
        ],
    });
    let s = show(d.path(), &view).unwrap();
    let f = form_of(&s);
    assert!(!f.truncated);
    let h = f.header.as_ref().unwrap();
    assert_eq!(
        (h.title.as_str(), h.subtitle.as_str()),
        ("No. 1234", "Đơn hàng")
    );
    assert_eq!(h.color, Some(rgb(0x0b, 0x6a, 0x0b)));
    assert_eq!(h.link.as_deref(), Some("https://example.com/item?id=7"));
    let save = f.save.as_ref().unwrap();
    assert_eq!(save.label, "Lưu đơn");
    assert_eq!(save.command.len(), 2);
    assert_eq!(save.command[1], "luu");

    assert_eq!(f.groups.len(), 2);
    assert_eq!(f.groups[0].title, "Chung");
    assert_eq!(f.groups[1].title, "Trạng thái");
    let all: Vec<_> = f.groups.iter().flat_map(|g| &g.fields).collect();
    let kinds: Vec<FieldKind> = all.iter().map(|x| x.kind).collect();
    assert_eq!(
        kinds,
        [
            FieldKind::Text,
            FieldKind::Multiline,
            FieldKind::Number,
            FieldKind::Date,
            FieldKind::DateTime,
            FieldKind::Choice,
            FieldKind::MultiChoice,
            FieldKind::Person,
            FieldKind::Link,
            FieldKind::Files,
        ]
    );
    let names: Vec<&str> = all.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "ten", "ghi_chu", "so", "ngay", "gio", "tt", "nhan", "nguoi", "lk", "tep"
        ]
    );
    assert_eq!(all[0].label, "Tên");
    assert_eq!(all[0].value, FieldValue::Text("Tấm A".into()));
    assert_eq!(all[1].value, FieldValue::Text("dòng 1\ndòng 2".into()));
    assert_eq!(all[2].value, FieldValue::Number(12.5));
    assert_eq!(
        all[3].value,
        FieldValue::Date(chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap())
    );
    assert_eq!(
        all[4].value,
        FieldValue::DateTime(
            chrono::NaiveDate::from_ymd_opt(2026, 12, 17)
                .unwrap()
                .and_hms_opt(9, 30, 0)
                .unwrap()
        )
    );
    assert_eq!(all[5].value, FieldValue::Text("moi".into()));
    assert_eq!(all[5].choices.len(), 2);
    assert_eq!(all[5].choices[0].value, "moi");
    assert_eq!(all[5].choices[0].label, "Mới");
    assert_eq!(all[5].choices[0].color, Some(rgb(0xff, 0x88, 0x00)));
    assert_eq!(all[5].choices[1].color, None);
    assert_eq!(all[6].value, FieldValue::Many(vec!["a".into(), "b".into()]));
    assert_eq!(all[6].choices[0].color, Some(rgb(0x00, 0xaa, 0xff)));
    // A bare string is a choice shown as it is sent.
    assert_eq!(
        (
            all[6].choices[1].value.as_str(),
            all[6].choices[1].label.as_str()
        ),
        ("b", "b")
    );
    assert_eq!(
        all[7].value,
        FieldValue::Many(vec!["u1".into(), "u2".into()])
    );
    assert_eq!(all[7].choices[1].label, "Bình");
    assert_eq!(all[8].value, FieldValue::Text("https://example.com".into()));
    let FieldValue::Files(files) = &all[9].value else {
        panic!("{:?}", all[9].value)
    };
    assert_eq!(files.len(), 2);
    assert_eq!(
        (files[1].name.as_str(), files[1].value.as_str()),
        ("b.dxf", "id-2")
    );
    assert_eq!(all[9].open.as_ref().unwrap()[1], "mo");
    assert!(all[0].editable && !all[1].editable);
}

#[test]
fn bm_02_a_form_is_a_section_beside_a_thread_and_a_table() {
    let d = tempfile::tempdir().unwrap();
    let view = json!({
        "view": "sections",
        "sections": [
            { "title": "Đơn", "view": "form", "groups": [{ "fields": [
                { "name": "ten", "label": "Tên", "kind": "text", "value": "A" } ] }] },
            { "title": "Trao đổi", "view": "thread", "messages": [{ "text": "chào" }] },
            { "title": "Tệp", "view": "table", "columns": ["Tên"], "rows": [["a.pdf"]] },
        ],
    });
    let s = show(d.path(), &view).unwrap();
    let TabBody::Sections(all) = &s.view.body else {
        panic!("{:?}", s.view.body)
    };
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].title, "Đơn");
    let TabBody::Form(f) = &all[0].body else {
        panic!("{:?}", all[0].body)
    };
    assert_eq!(f.groups[0].fields[0].name, "ten");
    assert!(matches!(all[1].body, TabBody::Thread(_)));
    assert!(matches!(all[2].body, TabBody::Table { .. }));
}

#[test]
fn bm_03_what_a_field_does_not_say_has_a_default() {
    let d = tempfile::tempdir().unwrap();
    let kinds = [
        ("text", FormIcon::Text),
        ("multiline", FormIcon::Multiline),
        ("number", FormIcon::Number),
        ("date", FormIcon::Calendar),
        ("datetime", FormIcon::Clock),
        ("choice", FormIcon::Choice),
        ("multichoice", FormIcon::Tags),
        ("person", FormIcon::Person),
        ("link", FormIcon::Link),
        ("files", FormIcon::Files),
    ];
    let fields: Vec<Value> = kinds
        .iter()
        .map(|(k, _)| json!({ "name": k, "label": k, "kind": k }))
        .collect();
    let s = show(d.path(), &one_group(json!(fields))).unwrap();
    let f = form_of(&s);
    for (field, (kind, icon)) in f.groups[0].fields.iter().zip(kinds) {
        assert!(!field.editable, "{kind}");
        assert_eq!(field.placeholder, "Nhập giá trị", "{kind}");
        assert_eq!(field.icon, icon, "{kind}");
        assert_eq!(field.value, FieldValue::Empty, "{kind}");
        assert!(!field.required, "{kind}");
    }
    // An icon of the set wins over the default; a name outside the set falls back to it.
    let s = show(
        d.path(),
        &one_group(json!([
            { "name": "a", "label": "A", "kind": "text", "icon": "person", "placeholder": "Gõ tên" },
            { "name": "b", "label": "B", "kind": "text", "icon": "khong-co-bieu-tuong-nay" },
        ])),
    )
    .unwrap();
    let fields = &form_of(&s).groups[0].fields;
    assert_eq!(fields[0].icon, FormIcon::Person);
    assert_eq!(fields[0].placeholder, "Gõ tên");
    assert_eq!(fields[1].icon, FormIcon::Text);
}

#[test]
fn bm_04_a_wrong_field_refuses_the_screen_and_names_the_field() {
    let d = tempfile::tempdir().unwrap();
    let field = |f: Value| one_group(json!([f]));
    // No name: the place is named instead.
    let why = refused(d.path(), &field(json!({ "label": "Tên", "kind": "text" })));
    assert!(
        why.contains("groups[0].fields[0]") && why.contains("name"),
        "{why}"
    );
    // A name used twice.
    let why = refused(
        d.path(),
        &one_group(json!([
            { "name": "ten", "label": "Tên", "kind": "text" },
            { "name": "ten", "label": "Tên nữa", "kind": "text" },
        ])),
    );
    assert!(why.contains("ten") && why.contains("fields[1]"), "{why}");
    // A name used in two groups is used twice too.
    let why = refused(
        d.path(),
        &json!({ "view": "form", "groups": [
            { "fields": [{ "name": "ten", "label": "A", "kind": "text" }] },
            { "fields": [{ "name": "ten", "label": "B", "kind": "text" }] } ] }),
    );
    assert!(why.contains("ten"), "{why}");
    // Unknown kind.
    let why = refused(
        d.path(),
        &field(json!({ "name": "k1", "label": "K", "kind": "ma-thuat" })),
    );
    assert!(why.contains("k1") && why.contains("ma-thuat"), "{why}");
    // A value of the wrong type.
    for (name, kind, value) in [
        ("so1", "number", json!("mười")),
        ("so2", "number", json!([1])),
        ("ng1", "date", json!("17/12/2026")),
        ("ng2", "date", json!("2026-13-40")),
        ("ng3", "date", json!(20261217)),
        ("gi1", "datetime", json!("2026-12-17")),
        ("gi2", "datetime", json!("2026-12-17 09:30")),
        ("gi3", "datetime", json!("2026-12-17T25:61")),
        ("ch1", "text", json!(5)),
        ("ch2", "multichoice", json!("a")),
        ("ch3", "multichoice", json!([1, 2])),
        ("tep", "files", json!("a.pdf")),
    ] {
        let why = refused(
            d.path(),
            &field(json!({ "name": name, "label": "L", "kind": kind, "value": value })),
        );
        assert!(why.contains(name), "{name}: {why}");
    }
    // A colour that is not `#rrggbb`, on the header and on a choice.
    for bad in ["red", "#fff", "#12345g", "0b6a0b", "#0b6a0b00"] {
        let why = refused(
            d.path(),
            &json!({ "view": "form", "header": { "title": "T", "color": bad }, "groups": [] }),
        );
        assert!(why.contains("color"), "{bad}: {why}");
        let why = refused(
            d.path(),
            &field(json!({ "name": "tt", "label": "T", "kind": "choice",
                           "choices": [{ "value": "a", "color": bad }] })),
        );
        assert!(why.contains("tt") && why.contains("color"), "{bad}: {why}");
    }
    // The error of a form inside `sections` says which section.
    let why = refused(
        d.path(),
        &json!({ "view": "sections", "sections": [
            { "view": "form", "groups": [{ "fields": [{ "name": "z", "label": "Z", "kind": "so" }] }] } ] }),
    );
    assert!(why.contains("sections[0]") && why.contains("z"), "{why}");
}

#[test]
fn bm_05_the_header_link_is_https_only() {
    let d = tempfile::tempdir().unwrap();
    let with = |link: &str| json!({ "view": "form", "header": { "title": "T", "link": link }, "groups": [] });
    let s = show(d.path(), &with("https://example.com/a?b=c")).unwrap();
    assert_eq!(
        form_of(&s).header.as_ref().unwrap().link.as_deref(),
        Some("https://example.com/a?b=c")
    );
    for bad in [
        "http://example.com",
        "file:///C:/x.txt",
        "javascript:alert(1)",
        "example.com",
        "https://",
    ] {
        let why = refused(d.path(), &with(bad));
        assert!(why.contains("link"), "{bad}: {why}");
    }
    // No link is fine.
    let s = show(
        d.path(),
        &json!({ "view": "form", "header": { "title": "T" }, "groups": [] }),
    )
    .unwrap();
    assert_eq!(form_of(&s).header.as_ref().unwrap().link, None);
}

#[test]
fn bm_06_what_is_past_the_limits_is_cut_and_the_form_says_so() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!((MAX_GROUPS, MAX_FIELDS, MAX_CHOICES), (20, 200, 200));
    let field =
        |n: usize| json!({ "name": format!("f{n}"), "label": format!("F{n}"), "kind": "text" });
    // 25 groups of 10 fields: 250 fields.
    let groups: Vec<Value> = (0..25)
        .map(|g| json!({ "title": format!("M{g}"), "fields": (0..10).map(|i| field(g * 10 + i)).collect::<Vec<_>>() }))
        .collect();
    let s = show(d.path(), &json!({ "view": "form", "groups": groups })).unwrap();
    let f = form_of(&s);
    assert_eq!(f.groups.len(), 20);
    assert_eq!(f.groups.iter().map(|g| g.fields.len()).sum::<usize>(), 200);
    assert!(f.truncated && s.view.truncated);
    // 250 fields in one group.
    let fields: Vec<Value> = (0..250).map(field).collect();
    let s = show(d.path(), &one_group(json!(fields))).unwrap();
    let f = form_of(&s);
    assert_eq!(f.groups.iter().map(|g| g.fields.len()).sum::<usize>(), 200);
    assert_eq!(f.groups[0].fields[199].name, "f199");
    assert!(f.truncated);
    // 300 choices in a field.
    let choices: Vec<Value> = (0..300)
        .map(|i| json!({ "value": format!("v{i}") }))
        .collect();
    let s = show(
        d.path(),
        &one_group(json!([{ "name": "c", "label": "C", "kind": "choice", "choices": choices }])),
    )
    .unwrap();
    let f = form_of(&s);
    assert_eq!(f.groups[0].fields[0].choices.len(), 200);
    assert!(f.truncated);
    // Exactly at the limits: nothing is cut.
    let groups: Vec<Value> = (0..20)
        .map(|g| json!({ "fields": (0..10).map(|i| field(g * 10 + i)).collect::<Vec<_>>() }))
        .collect();
    let s = show(d.path(), &json!({ "view": "form", "groups": groups })).unwrap();
    assert!(!form_of(&s).truncated && !s.view.truncated);
}

#[test]
fn bm_07_a_secret_of_the_plugin_reads_stars_everywhere_in_the_form() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("x.cmd"), "").unwrap();
    let view = json!({
        "view": "form",
        "header": { "title": format!("Đơn {SECRET}"), "subtitle": format!("{SECRET} nhỏ") },
        "groups": [{ "title": format!("Mục {SECRET}"), "fields": [
            { "name": "a", "label": format!("Nhãn {SECRET}"), "kind": "text", "value": format!("giá trị {SECRET}"),
              "placeholder": format!("gõ {SECRET}") },
            { "name": "c", "label": "C", "kind": "choice", "value": "x",
              "choices": [{ "value": "x", "label": format!("Chọn {SECRET}") }] },
            { "name": "m", "label": "M", "kind": "multichoice", "value": [format!("1{SECRET}")] },
            { "name": "t", "label": "T", "kind": "files", "value": [{ "name": format!("{SECRET}.pdf"), "value": "i" }] },
        ] }],
    });
    let env = ProcessEnv {
        vars: Vec::new(),
        secrets: vec![SECRET.to_owned()],
    };
    let s = run_screen(
        d.path(),
        &cmd(&["tab", &view.to_string()]),
        &json!({}),
        &env,
        T,
    )
    .unwrap();
    let f = form_of(&s);
    let h = f.header.as_ref().unwrap();
    assert_eq!(h.title, "Đơn ***");
    assert_eq!(h.subtitle, "*** nhỏ");
    assert_eq!(f.groups[0].title, "Mục ***");
    let fields = &f.groups[0].fields;
    assert_eq!(fields[0].label, "Nhãn ***");
    assert_eq!(fields[0].value, FieldValue::Text("giá trị ***".into()));
    assert_eq!(fields[0].placeholder, "gõ ***");
    assert_eq!(fields[1].choices[0].label, "Chọn ***");
    assert_eq!(fields[2].value, FieldValue::Many(vec!["1***".into()]));
    let FieldValue::Files(files) = &fields[3].value else {
        panic!()
    };
    assert_eq!(files[0].name, "***.pdf");
    assert!(!format!("{f:?}").contains(SECRET));
}

#[test]
fn bm_08_a_command_outside_the_plugin_and_path_is_not_kept() {
    let d = tempfile::tempdir().unwrap();
    let outside = if cfg!(windows) {
        "C:\\Windows\\System32\\cmd.exe"
    } else {
        "/bin/sh"
    };
    for program in [
        "..\\x.cmd",
        "../x.cmd",
        "khong-co-chuong-trinh-nay-0123",
        outside,
    ] {
        let view = json!({
            "view": "form",
            "save": { "command": [program], "label": "Lưu" },
            "groups": [{ "fields": [
                { "name": "a", "label": "A", "kind": "text", "value": "1", "editable": true },
                { "name": "f", "label": "F", "kind": "files", "value": [{ "name": "n", "value": "v" }],
                  "open": { "command": [program] } } ] }],
        });
        let s = show(d.path(), &view).unwrap();
        let f = form_of(&s);
        assert!(f.save.is_none(), "{program}");
        assert!(f.groups[0].fields[1].open.is_none(), "{program}");
        // Without a save command nothing can be edited (item 31).
        assert!(!f.groups[0].fields[0].editable, "{program}");
    }
    // The plugin's own file is kept.
    let view = json!({
        "view": "form",
        "save": { "command": ["x.cmd"], "label": "Lưu" },
        "groups": [{ "fields": [{ "name": "f", "label": "F", "kind": "files",
                                  "open": { "command": ["x.cmd", "mo"] } }] }],
    });
    let s = show(d.path(), &view).unwrap();
    assert!(form_of(&s).save.is_some());
    assert!(form_of(&s).groups[0].fields[0].open.is_some());
}

#[test]
fn bm_09_required_is_read_and_is_false_when_not_said() {
    let d = tempfile::tempdir().unwrap();
    let s = show(
        d.path(),
        &one_group(json!([
            { "name": "a", "label": "A", "kind": "text", "required": true },
            { "name": "b", "label": "B", "kind": "text", "required": false },
            { "name": "c", "label": "C", "kind": "text" },
        ])),
    )
    .unwrap();
    let r: Vec<bool> = form_of(&s).groups[0]
        .fields
        .iter()
        .map(|f| f.required)
        .collect();
    assert_eq!(r, [true, false, false]);
}

#[test]
fn bm_10_without_save_no_field_can_be_edited_and_nothing_is_an_error() {
    let d = tempfile::tempdir().unwrap();
    let s = show(
        d.path(),
        &one_group(json!([
            { "name": "a", "label": "A", "kind": "text", "value": "x", "editable": true },
            { "name": "b", "label": "B", "kind": "choice", "editable": true,
              "choices": [{ "value": "1" }] },
        ])),
    )
    .unwrap();
    let f = form_of(&s);
    assert!(f.save.is_none());
    assert!(f.groups[0].fields.iter().all(|x| !x.editable));
    // The same fields with a save command keep what they said.
    let mut with =
        one_group(json!([{ "name": "a", "label": "A", "kind": "text", "editable": true }]));
    with["save"] = json!({ "command": ["x.cmd"], "label": "Lưu" });
    let s = show(d.path(), &with).unwrap();
    assert!(form_of(&s).groups[0].fields[0].editable);
}

#[test]
fn bm_11_the_older_views_are_read_as_before() {
    let d = tempfile::tempdir().unwrap();
    let s = show(
        d.path(),
        &json!({ "view": "table", "columns": ["A", "B"], "rows": [["1", "2"]] }),
    )
    .unwrap();
    assert_eq!(
        s.view.body,
        TabBody::Table {
            columns: vec!["A".into(), "B".into()],
            rows: vec![vec!["1".into(), "2".into()]]
        }
    );
    let s = show(
        d.path(),
        &json!({ "view": "list", "items": [{ "title": "t", "subtitle": "s" }] }),
    )
    .unwrap();
    assert!(matches!(&s.view.body, TabBody::List(l) if l.len() == 1 && l[0].title == "t"));
    let s = show(d.path(), &json!({ "view": "text", "text": "xin chào" })).unwrap();
    assert_eq!(s.view.body, TabBody::Text("xin chào".into()));
    let s = show(
        d.path(),
        &json!({ "view": "thread", "messages": [{ "text": "a" }] }),
    )
    .unwrap();
    assert!(matches!(&s.view.body, TabBody::Thread(m) if m.len() == 1));
    let s = show(
        d.path(),
        &json!({ "view": "sections", "sections": [{ "view": "text", "text": "x" }] }),
    )
    .unwrap();
    assert!(matches!(&s.view.body, TabBody::Sections(a) if a.len() == 1));
    // A section still cannot hold sections; an unknown view is still refused.
    let why = refused(
        d.path(),
        &json!({ "view": "sections", "sections": [{ "view": "sections", "sections": [] }] }),
    );
    assert!(why.contains("cannot hold sections"), "{why}");
    let why = refused(d.path(), &json!({ "view": "ma-thuat" }));
    assert!(why.contains("unknown view"), "{why}");
}

#[test]
fn bm_12_a_datetime_takes_minutes_and_null_is_an_empty_field() {
    let d = tempfile::tempdir().unwrap();
    let s = show(
        d.path(),
        &one_group(json!([
            { "name": "a", "label": "A", "kind": "datetime", "value": "2026-12-17T09:30" },
            { "name": "b", "label": "B", "kind": "datetime", "value": null },
            { "name": "c", "label": "C", "kind": "date", "value": null },
            { "name": "d", "label": "D", "kind": "number", "value": null },
            { "name": "e", "label": "E", "kind": "choice", "value": null },
            { "name": "f", "label": "F", "kind": "multichoice", "value": null },
            { "name": "g", "label": "G", "kind": "files", "value": null },
            { "name": "h", "label": "H", "kind": "datetime" },
            { "name": "i", "label": "I", "kind": "datetime", "value": "" },
        ])),
    )
    .unwrap();
    let v: Vec<&FieldValue> = form_of(&s).groups[0]
        .fields
        .iter()
        .map(|f| &f.value)
        .collect();
    assert!(matches!(v[0], FieldValue::DateTime(t) if t.to_string() == "2026-12-17 09:30:00"));
    assert!(v[1..].iter().all(|x| **x == FieldValue::Empty), "{v:?}");
}
