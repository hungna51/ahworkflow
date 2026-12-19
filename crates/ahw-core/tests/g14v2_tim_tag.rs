//! G14 v2 A5, BG-121 to BG-131: the search and quick-filter tag side of the Orders tab. The answers
//! are the fake plugin output of the contract (`tab tim-goi-y`, `tab tim-nguoi`, `tab tag`).

use std::fs;
use std::time::Duration;

use ahw_core::plugin_bang::{Filter, Query, Rel, run_stdin};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{Rgb, Screen, TabBody, TabError, run_screen};
use ahw_core::plugin_tim::{
    ALL_TAG, CreateErr, DEBOUNCE_MS, Extra, HintKind, MAX_HINTS, Search, Side, TagOp, at_token,
    run_stdin_with, side_command, suggest_stdin,
};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn show(view: &Value) -> Result<Screen, TabError> {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("x.cmd"), "").unwrap();
    fs::write(d.path().join("view.json"), view.to_string()).unwrap();
    let cmd = [PLUGIN, "tab-file", "view.json"].map(str::to_owned);
    run_screen(
        d.path(),
        &cmd,
        &json!({}),
        &ProcessEnv::default(),
        Duration::from_secs(20),
    )
}

fn side(v: &Value) -> Side {
    match show(v).unwrap().view.body {
        TabBody::Side(s) => *s,
        other => panic!("not a side answer: {other:?}"),
    }
}

fn tag_answer() -> Value {
    json!({
        "view": "tag_ds",
        "nguon": "Đơn hàng",
        "tag": [
            { "ten": "Tất cả", "cot": "", "mau": "#9E9E9E", "mac_dinh": true },
            { "ten": "Quá hạn", "cot": "HAN", "mau": "#E74C3C", "mac_dinh": true, "tuong_doi": "qua_han" },
            { "ten": "Đang check", "cot": "TT", "mau": "#F1C40F", "mac_dinh": true, "gia_tri": ["Đang check"] },
            { "ten": "Khác", "cot": "TT", "mau": "#607D8B", "mac_dinh": true, "gia_tri": ["Chưa triển khai", ""] },
            { "ten": "Của tôi", "cot": "TT", "mau": "#3498DB", "mac_dinh": false, "gia_tri": ["Xong"] }
        ],
        "an": ["Đang triển khai"],
        "bang_mau": ["#E74C3C", "#E67E22"],
        "thong_bao": "Đã tạo tag.",
        "ghi_chu": ["tag.json hỏng"],
        "dem": { "Tất cả": 183, "Quá hạn": 12, "Đang check": null }
    })
}

fn tags() -> ahw_core::plugin_tim::Tags {
    let Side::Tags(t) = side(&tag_answer()) else {
        panic!("not tags");
    };
    t
}

/// BG-121: `tag_ds` is read: the tags, the hidden ones, the palette, the counts (null while unknown).
#[test]
fn bg_121_reads_the_tag_answer() {
    let t = tags();
    assert_eq!(t.tags.len(), 5);
    assert_eq!(t.tags[0].name, ALL_TAG);
    assert_eq!(t.tags[1].filter, Some(Filter::Rel(Rel::Overdue)));
    assert_eq!(
        t.tags[3].filter,
        Some(Filter::Values(vec![
            "Chưa triển khai".into(),
            String::new()
        ]))
    );
    assert_eq!(t.tags[1].col, "HAN");
    assert_eq!(
        t.tags[1].color,
        Some(Rgb {
            r: 0xE7,
            g: 0x4C,
            b: 0x3C
        })
    );
    assert!(t.tags[1].built_in && !t.tags[4].built_in);
    assert_eq!(t.hidden, ["Đang triển khai"]);
    assert_eq!(t.palette.len(), 2);
    assert_eq!(t.message, "Đã tạo tag.");
    assert_eq!(t.notes, ["tag.json hỏng"]);
    assert_eq!(t.counts.get("Quá hạn"), Some(&Some(12)));
    assert_eq!(t.counts.get("Đang check"), Some(&None));
    assert_eq!(t.counts.get("Khác"), None);
}

/// BG-122: the hints are read, at most six, with the kind of each.
#[test]
fn bg_122_reads_the_hints() {
    let many: Vec<Value> = (0..9)
        .map(|i| json!({ "loai": "nguoi_lam", "gia_tri": format!("N{i}"), "so_don": i }))
        .collect();
    let mut goi_y = vec![
        json!({ "loai": "ma", "gia_tri": "AB-12", "so_don": 1 }),
        json!({ "loai": "nguoi_check", "gia_tri": "Trần An", "so_don": 4 }),
        json!({ "loai": "chu_y", "gia_tri": "gấp", "so_don": 2 }),
    ];
    goi_y.extend(many);
    let Side::Suggest(s) = side(&json!({ "view": "tim_goi_y", "goi_y": goi_y, "dang_lap": true }))
    else {
        panic!("not hints");
    };
    assert_eq!(s.hints.len(), MAX_HINTS);
    assert_eq!(s.hints[0].kind, HintKind::Code);
    assert_eq!(s.hints[1].kind, HintKind::Checker);
    assert_eq!(s.hints[2].kind, HintKind::Note);
    assert_eq!(s.hints[3].kind, HintKind::Maker);
    assert_eq!(s.hints[1].count, 4);
    assert!(s.loading);
    // A kind this version does not know is left out, the others stay.
    let mixed = json!({ "view": "tim_goi_y", "goi_y": [
        { "loai": "x", "gia_tri": "a", "so_don": 1 },
        { "loai": "ma", "gia_tri": "AB-1", "so_don": 2 }
    ] });
    let Side::Suggest(m) = side(&mixed) else {
        panic!("not hints");
    };
    assert_eq!(m.hints.len(), 1);
    assert_eq!(m.hints[0].value, "AB-1");
    // A value of a tag that is not text is a wrong answer, not a silent gap.
    let mut bad = tag_answer();
    bad["tag"][2]["gia_tri"] = json!(["Đang check", 5]);
    assert!(matches!(show(&bad), Err(TabError::Shape(_))));
}

/// BG-123: the people of the "@" list.
#[test]
fn bg_123_reads_the_people() {
    let v = json!({ "view": "tim_nguoi", "nguoi": [{ "ten": "Trần Hùng", "so_don": 3 }, { "ten": "An", "so_don": 1 }] });
    let Side::People(p) = side(&v) else {
        panic!("not people");
    };
    assert_eq!(p.list.len(), 2);
    assert_eq!(p.list[0].name, "Trần Hùng");
    assert_eq!(p.list[0].count, 3);
    // Only the screen itself may be one.
    let nested = json!({ "view": "sections", "sections": [v] });
    assert!(matches!(show(&nested), Err(TabError::Shape(_))));
}

/// BG-124: the stdin of a run carries `tag` and `tim` only when there is something to say.
#[test]
fn bg_124_run_stdin_with_tag_and_search() {
    let none = run_stdin_with("Đơn hàng", "ALL", None, &Extra::default());
    assert_eq!(none, run_stdin("Đơn hàng", "ALL", None));
    let extra = Extra {
        tag: vec!["Quá hạn".into(), "Khác".into()],
        search: Search {
            text: "nguyen tuan".into(),
            people: vec!["Trần Hùng".into()],
        },
    };
    let v = run_stdin_with("Đơn hàng", "Tiến độ", Some(&Query::default()), &extra);
    assert_eq!(v["truy_van"]["tag"], json!(["Quá hạn", "Khác"]));
    assert_eq!(
        v["truy_van"]["tim"],
        json!({ "chuoi": "nguyen tuan", "nguoi": ["Trần Hùng"] })
    );
    assert_eq!(v["truy_van"]["che_do_xem"], "Tiến độ");
    // A person being typed ("@tr") is not a word to search; the same query is the same run.
    let typing = Search {
        text: "AB-1 @tr".into(),
        people: vec![],
    };
    assert_eq!(typing.to_json(), json!({ "chuoi": "AB-1" }));
    assert!(typing.same_query(&Search {
        text: "AB-1".into(),
        people: vec![]
    }));
    assert!(!typing.same_query(&Search {
        text: "AB-2".into(),
        people: vec![]
    }));
    assert!(
        Search {
            text: "@tr".into(),
            people: vec![]
        }
        .is_empty()
    );
    // A search of blanks is no search; "Tất cả" is no tag.
    let blank = Extra {
        tag: vec![ALL_TAG.into()],
        search: Search {
            text: "  ".into(),
            people: vec![],
        },
    };
    assert_eq!(
        run_stdin_with("N", "ALL", None, &blank),
        run_stdin("N", "ALL", None)
    );
    assert!(blank.search.is_empty());
}

/// BG-125: what each tag command sends.
#[test]
fn bg_125_tag_commands() {
    let q = Query::default().toggle_value("TT", "Đang check");
    let ops = [
        (TagOp::List, "ds"),
        (
            TagOp::Count {
                view: "Tiến độ".into(),
            },
            "dem",
        ),
        (
            TagOp::Create {
                name: "Việc A".into(),
                color: "#3498DB".into(),
                filter: q.clone(),
            },
            "tao",
        ),
        (
            TagOp::Edit {
                name: "Việc A".into(),
                new_name: Some("Việc B".into()),
                color: None,
            },
            "sua",
        ),
        (
            TagOp::Hide {
                name: "Khác".into(),
            },
            "an",
        ),
        (TagOp::Restore, "khoi-phuc"),
        (TagOp::Order(vec!["Tất cả".into(), "Khác".into()]), "thu-tu"),
    ];
    for (op, word) in ops {
        let v = op.stdin("Đơn hàng");
        assert_eq!(v["thao_tac"], word);
        assert_eq!(v["inputs"]["nguon"], "Đơn hàng");
    }
    let dem = TagOp::Count { view: "X".into() }.stdin("N");
    assert_eq!(dem["che_do_xem"], "X");
    let tao = TagOp::Create {
        name: "Việc A".into(),
        color: "#3498DB".into(),
        filter: q,
    }
    .stdin("N");
    assert_eq!(tao["ten"], "Việc A");
    assert_eq!(tao["mau"], "#3498DB");
    assert_eq!(tao["loc"], json!({ "TT": ["Đang check"] }));
    let sua = TagOp::Edit {
        name: "A".into(),
        new_name: Some("B".into()),
        color: Some("#E74C3C".into()),
    }
    .stdin("N");
    assert_eq!(
        (&sua["ten"], &sua["ten_moi"], &sua["mau"]),
        (&json!("A"), &json!("B"), &json!("#E74C3C"))
    );
    assert_eq!(
        TagOp::Order(vec!["Tất cả".into(), "B".into()]).stdin("N")["ten"],
        json!(["Tất cả", "B"])
    );
}

/// BG-126: picking tags: OR in one column, a tag of another column replaces, "Tất cả" resets.
#[test]
fn bg_126_picking_tags() {
    let t = tags();
    let pick = |p: &[&str], n: &str| {
        let p: Vec<String> = p.iter().map(|s| (*s).to_owned()).collect();
        t.toggle(&p, n)
    };
    assert_eq!(pick(&[], "Đang check"), ["Đang check"]);
    assert_eq!(pick(&["Đang check"], "Khác"), ["Đang check", "Khác"]);
    assert_eq!(pick(&["Đang check", "Khác"], "Khác"), ["Đang check"]);
    // The last one off: back to "Tất cả" (nothing picked).
    assert!(pick(&["Đang check"], "Đang check").is_empty());
    // Another column replaces the old tag.
    assert_eq!(pick(&["Đang check"], "Quá hạn"), ["Quá hạn"]);
    // "Tất cả" clears; a tag turns "Tất cả" off.
    assert!(pick(&["Đang check", "Khác"], ALL_TAG).is_empty());
    // A relative date cannot be joined with another tag of its column.
    assert_eq!(pick(&["Quá hạn"], "Quá hạn").len(), 0);
}

/// BG-127: the tags and the Filters go both ways.
#[test]
fn bg_127_tags_and_filters_stay_in_step() {
    let t = tags();
    let picked = vec!["Đang check".to_owned(), "Khác".to_owned()];
    let (col, f) = t.filter_of(&picked).unwrap();
    assert_eq!(col, "TT");
    assert_eq!(
        f,
        Filter::Values(vec![
            "Đang check".into(),
            "Chưa triển khai".into(),
            String::new()
        ])
    );
    // Picking ticks the values in Filters; the filter of another column stays.
    let base = Query::default().toggle_value("NL", "An");
    let q = t.apply(&base, &[], &picked);
    assert!(q.ticked("TT", "Đang check") && q.ticked("TT", "") && q.ticked("NL", "An"));
    // Changing to a tag of another column drops the old tag's ticks.
    let over = vec!["Quá hạn".to_owned()];
    let q2 = t.apply(&q, &picked, &over);
    assert!(!q2.filter.contains_key("TT"));
    assert!(q2.ticked_rel("HAN", Rel::Overdue) && q2.ticked("NL", "An"));
    // Back to "Tất cả": the tag's ticks go.
    let q3 = t.apply(&q2, &over, &[]);
    assert!(!q3.filter.contains_key("HAN") && q3.ticked("NL", "An"));
    // Filters changed by hand: the tags no longer say what is shown.
    assert!(t.still(&picked, &q));
    assert!(!t.still(&picked, &q.toggle_value("TT", "Xong")));
    assert!(!t.still(&picked, &Query::default()));
    assert!(t.still(&[], &Query::default()));
    // Which tags the Filters spell out: the ones whose values are all ticked.
    assert_eq!(t.spelled(&q), ["Đang check", "Khác"]);
    assert_eq!(t.spelled(&q2), ["Quá hạn"]);
    assert!(t.spelled(&Query::default()).is_empty());
    // What the row shows as picked: the tags the Filters spell out exactly; more ticks than the tags
    // say, and no tag is picked.
    assert_eq!(t.selected(&q), ["Đang check", "Khác"]);
    let more = Query::default()
        .toggle_value("TT", "Đang check")
        .toggle_value("TT", "Zzz");
    assert_eq!(t.spelled(&more), ["Đang check"]);
    assert!(t.selected(&more).is_empty());
    assert!(
        t.selected(&Query::default().toggle_value("TT", "Zzz"))
            .is_empty()
    );
}

/// BG-127b: the first run of the tab asks the plugin to refresh the store in the background.
#[test]
fn bg_127b_open_stdin_asks_for_the_store() {
    let v = ahw_core::plugin_tim::open_stdin();
    assert_eq!(v, json!({ "truy_van": { "mo_tab": true } }));
}

/// BG-128: a tag is made from the ticks of one column of Filters.
#[test]
fn bg_128_create_checks_the_filters() {
    let t = tags();
    assert_eq!(t.createable(&Query::default()), Err(CreateErr::Empty));
    let two = Query::default()
        .toggle_value("TT", "A")
        .toggle_value("NL", "B");
    assert_eq!(t.createable(&two), Err(CreateErr::Many));
    let one = Query::default()
        .toggle_value("TT", "A")
        .toggle_value("TT", "B");
    assert_eq!(t.createable(&one), Ok(()));
    assert_eq!(
        t.createable(&Query::default().toggle_rel("HAN", Rel::Today)),
        Ok(())
    );
}

/// BG-129: the commands next to the tab's own.
#[test]
fn bg_129_side_commands() {
    let cmd = ["teams-plugin", "tab", "don"].map(str::to_owned).to_vec();
    assert_eq!(
        side_command(&cmd, "tim-goi-y"),
        Some(
            ["teams-plugin", "tab", "tim-goi-y"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert_eq!(side_command(&cmd, "tag").unwrap().last().unwrap(), "tag");
    let other = ["x", "tab", "bao-gia"].map(str::to_owned).to_vec();
    assert_eq!(side_command(&other, "tag"), None);
    let s = suggest_stdin("Đơn hàng", "ng");
    assert_eq!(
        s,
        json!({ "inputs": { "nguon": "Đơn hàng" }, "chuoi": "ng" })
    );
    assert_eq!(DEBOUNCE_MS, 150);
}

/// BG-130: the "@" token and what a chip does to the text.
#[test]
fn bg_130_at_token_and_chips() {
    assert_eq!(at_token("@tr"), Some((0, "tr".to_owned())));
    assert_eq!(at_token("AB-1 @hun"), Some((5, "hun".to_owned())));
    assert_eq!(at_token("@"), Some((0, String::new())));
    assert_eq!(at_token("mail@x"), None);
    assert_eq!(at_token("@a b"), None);
    assert_eq!(at_token("abc"), None);
    let mut s = Search {
        text: "AB-1 @hun".into(),
        people: vec![],
    };
    s.add_person("Trần Hùng");
    assert_eq!(s.text, "AB-1");
    assert_eq!(s.people, ["Trần Hùng"]);
    // The same person twice is one chip.
    s.add_person("Trần Hùng");
    assert_eq!(s.people.len(), 1);
    // Backspace in an empty box takes the last chip off; with text it is the input's own.
    assert!(!s.backspace());
    s.text.clear();
    assert!(s.backspace());
    assert!(s.people.is_empty());
    assert!(!s.backspace());
}

/// BG-131: a hint chosen: a code or a note becomes the text, a person a chip.
#[test]
fn bg_131_choosing_a_hint() {
    let Side::Suggest(h) = side(&json!({ "view": "tim_goi_y", "goi_y": [
        { "loai": "ma", "gia_tri": "AB-12", "so_don": 1 },
        { "loai": "nguoi_lam", "gia_tri": "Trần An", "so_don": 4 },
        { "loai": "nguoi_check", "gia_tri": "Lê Bình", "so_don": 2 }
    ] })) else {
        panic!("not hints");
    };
    let mut s = Search {
        text: "ab".into(),
        people: vec![],
    };
    s.pick(&h.hints[0]);
    assert_eq!((s.text.as_str(), s.people.len()), ("AB-12", 0));
    let mut s = Search {
        text: "tr".into(),
        people: vec![],
    };
    s.pick(&h.hints[1]);
    assert_eq!(
        (s.text.as_str(), s.people.as_slice()),
        ("", &["Trần An".to_owned()][..])
    );
    s.pick(&h.hints[2]);
    assert_eq!(s.people.len(), 2);
}

/// BG-137: a tag dropped in front of another; "Tất cả" never moves and stays first.
#[test]
fn bg_137_reorder() {
    use ahw_core::plugin_tim::reorder;
    let v = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let all = v(&["Tất cả", "A", "B", "C"]);
    assert_eq!(reorder(&all, "C", "A"), v(&["Tất cả", "C", "A", "B"]));
    // From the left a drop lands behind the tag (a step right, the last place).
    assert_eq!(reorder(&all, "A", "C"), v(&["Tất cả", "B", "C", "A"]));
    assert_eq!(reorder(&all, "A", "B"), v(&["Tất cả", "B", "A", "C"]));
    assert_eq!(reorder(&all, "A", "Lạ"), all);
    assert_eq!(reorder(&all, "C", "Tất cả"), v(&["Tất cả", "C", "A", "B"]));
    assert_eq!(reorder(&all, "Tất cả", "B"), all);
    assert_eq!(reorder(&all, "B", "B"), all);
}

/// BG-145: the `tim` of an Orders answer is read, and says what to show under the box.
#[test]
fn bg_145_reads_the_search_answer() {
    use ahw_core::plugin_tim::{TimInfo, TimNote};
    let mut v = json!({ "view": "bang_don", "nguon": "N", "columns": [], "dong": [] });
    assert!(
        show(&v)
            .map(|s| matches!(s.view.body, TabBody::Orders(ref o) if o.tim.is_none()))
            .unwrap()
    );
    v["tim"] = json!({ "tong": 640, "bi_cat": true, "tam": true, "dang_lap": true, "cu": false, "ids": [1] });
    let TabBody::Orders(o) = show(&v).unwrap().view.body else {
        panic!("not orders");
    };
    let t = o.tim.unwrap();
    assert_eq!(
        t,
        TimInfo {
            total: 640,
            cut: true,
            temp: true,
            loading: true
        }
    );
    assert_eq!(t.notes(false), [TimNote::Cut(640), TimNote::Indexing]);
    assert_eq!(
        t.notes(true),
        [TimNote::Cut(640), TimNote::Indexing, TimNote::TempPeople]
    );
    assert!(TimInfo::default().notes(true).is_empty());
}
