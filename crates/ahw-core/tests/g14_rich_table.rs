//! G14 A1, BG-01 to BG-19: the rich `table` of a plugin tab (spec items 1 to 5, 12, 14 to 16).
//! The table is `docs/specs/G14-bang-giau-cho-tab-plugin/tests.md`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{
    Cell, GroupRow, MAX_RICH_ROWS, Pill, Rgb, Screen, TabBody, TabError, run_screen,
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
fn show_with(dir: &Path, view: &Value, env: &ProcessEnv) -> Result<Screen, TabError> {
    fs::write(dir.join("x.cmd"), "").unwrap();
    // The view goes through a file: a long one does not fit on a command line.
    fs::write(dir.join("view.json"), view.to_string()).unwrap();
    run_screen(dir, &cmd(&["tab-file", "view.json"]), &json!({}), env, T)
}

fn show(dir: &Path, view: &Value) -> Result<Screen, TabError> {
    show_with(dir, view, &ProcessEnv::default())
}

fn ok(view: &Value) -> Screen {
    let d = tempfile::tempdir().unwrap();
    show(d.path(), view).unwrap()
}

/// The reason the screen is refused.
fn refused(view: &Value) -> String {
    let d = tempfile::tempdir().unwrap();
    match show(d.path(), view) {
        Err(TabError::Shape(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

fn table(columns: &[&str], rows: Value) -> Value {
    json!({ "view": "table", "columns": columns, "rows": rows })
}

fn rows_of(s: &Screen) -> &Vec<Vec<String>> {
    match &s.view.body {
        TabBody::Table { rows, .. } => rows,
        other => panic!("not a table: {other:?}"),
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

fn pill(label: &str, color: Option<Rgb>) -> Pill {
    Pill {
        label: label.into(),
        color,
    }
}

#[test]
fn bg_01_the_four_kinds_of_cell_are_read_with_plain_text_beside() {
    let s = ok(&table(
        &["A", "B", "C", "D", "E"],
        json!([[
            "plain",
            { "text": "chữ" },
            { "pills": [{ "label": "X", "color": "#ff0000" }, { "label": "Y" }] },
            { "people": [{ "name": "An", "color": "#00ff00" }] },
            { "pills": [] }
        ]]),
    ));
    assert_eq!(
        s.more.cells,
        [vec![
            Cell::Text("plain".into()),
            Cell::Text("chữ".into()),
            Cell::Pills {
                items: vec![pill("X", Some(rgb(255, 0, 0))), pill("Y", None)],
                hidden: 0
            },
            Cell::People {
                items: vec![pill("An", Some(rgb(0, 255, 0)))],
                hidden: 0
            },
            Cell::Pills {
                items: vec![],
                hidden: 0
            },
        ]]
    );
    assert_eq!(rows_of(&s)[0], ["plain", "chữ", "X, Y", "An", ""]);
}

#[test]
fn bg_02_the_three_row_shapes_read_together_one_entry_per_row() {
    let s = ok(&table(
        &["A", "B"],
        json!([
            { "group": { "label": "G", "count": 2, "level": 1 } },
            { "id": "7", "cells": ["a", { "text": "b" }], "color": "#102030" },
            ["c", "d"]
        ]),
    ));
    assert_eq!(rows_of(&s).len(), 3);
    assert_eq!(s.more.row_ids, ["", "7", ""]);
    assert_eq!(s.more.cells.len(), 3);
    assert_eq!(s.more.row_color, [None, Some(rgb(16, 32, 48)), None]);
    assert_eq!(s.more.group.len(), 3);
    assert!(s.more.group[0].is_some() && s.more.group[1].is_none() && s.more.group[2].is_none());
}

#[test]
fn bg_03_a_colour_may_be_missing_and_either_case_of_hex_is_read() {
    let s = ok(&table(
        &["A"],
        json!([[{ "pills": [{ "label": "x" }, { "label": "y", "color": "#AbCdEf" }] }]]),
    ));
    let Cell::Pills { items, .. } = &s.more.cells[0][0] else {
        panic!()
    };
    assert_eq!(items[0].color, None);
    assert_eq!(items[1].color, Some(rgb(0xab, 0xcd, 0xef)));
}

#[test]
fn bg_04_the_colour_of_a_row_is_read_and_absent_is_none() {
    let s = ok(&table(
        &["A"],
        json!([{ "cells": ["a"], "color": "#ffeedd" }, { "cells": ["b"] }]),
    ));
    assert_eq!(s.more.row_color, [Some(rgb(255, 238, 221)), None]);
}

#[test]
fn bg_05_a_group_row_is_read_and_its_plain_text_fills_the_columns() {
    let s = ok(&table(
        &["A", "B", "C"],
        json!([{ "group": { "label": "Đang làm", "count": 7, "level": 2 } }]),
    ));
    assert_eq!(
        s.more.group,
        [Some(GroupRow {
            label: "Đang làm".into(),
            count: 7,
            level: 2
        })]
    );
    assert_eq!(rows_of(&s)[0], ["Đang làm (7)", "", ""]);
}

#[test]
fn bg_06_a_group_row_has_no_id() {
    let s = ok(&table(
        &["A"],
        json!([
            { "group": { "label": "G", "count": 1, "level": 1 } },
            { "id": "5", "cells": ["a"] }
        ]),
    ));
    assert_eq!(s.more.row_ids, ["", "5"]);
}

#[test]
fn bg_07_a_group_row_with_cells_or_an_id_is_refused_with_its_number() {
    let g = json!({ "label": "G", "count": 1, "level": 1 });
    for bad in [
        json!({ "group": g, "cells": ["a"] }),
        json!({ "group": g, "id": "3" }),
    ] {
        let why = refused(&table(&["A"], json!([["ok"], bad])));
        assert!(why.contains("row 2"), "{why}");
    }
}

#[test]
fn bg_08_a_bad_group_names_its_row_and_field() {
    let cases = [
        (json!({ "count": 1, "level": 1 }), "label"),
        (json!({ "label": "G", "level": 1 }), "count"),
        (json!({ "label": "G", "count": -1, "level": 1 }), "count"),
        (json!({ "label": "G", "count": 1, "level": 0 }), "level"),
        (json!({ "label": "G", "count": 1, "level": 3 }), "level"),
        (json!({ "label": "G", "count": 1, "level": "1" }), "level"),
        (json!({ "label": "G", "count": 1 }), "level"),
    ];
    for (g, field) in cases {
        let why = refused(&table(&["A"], json!([["ok"], { "group": g }])));
        assert!(why.contains("row 2") && why.contains(field), "{g}: {why}");
    }
}

#[test]
fn bg_09_an_unknown_cell_names_its_row_and_column() {
    let cells = [
        json!({ "icon": "x" }),
        json!({ "text": "a", "pills": [] }),
        json!({ "pills": "x" }),
        json!({ "pills": [{ "color": "#000000" }] }),
        json!({ "people": [{ "label": "x" }] }),
        json!({ "text": 5 }),
    ];
    for c in cells {
        let why = refused(&table(
            &["A", "B", "C"],
            json!([["a", "b", "c"], ["a", "b", c]]),
        ));
        assert!(
            why.contains("row 2") && why.contains("column 3"),
            "{c}: {why}"
        );
    }
}

#[test]
fn bg_10_a_colour_that_is_not_rrggbb_is_refused_wherever_it_sits() {
    for bad in [
        json!("red"),
        json!("#fff"),
        json!("#GGGGGG"),
        json!("#12345678"),
        json!(5),
    ] {
        let in_pill = json!([["a", { "pills": [{ "label": "x", "color": bad }] }]]);
        let why = refused(&table(&["A", "B"], in_pill));
        assert!(
            why.contains("row 1") && why.contains("column 2"),
            "{bad}: {why}"
        );
        let in_person = json!([["a", { "people": [{ "name": "x", "color": bad }] }]]);
        let why = refused(&table(&["A", "B"], in_person));
        assert!(
            why.contains("row 1") && why.contains("column 2"),
            "{bad}: {why}"
        );
        let in_row = json!([["ok", "ok"], { "cells": ["a", "b"], "color": bad }]);
        let why = refused(&table(&["A", "B"], in_row));
        assert!(
            why.contains("row 2") && why.contains("color"),
            "{bad}: {why}"
        );
    }
}

#[test]
fn bg_11_cells_must_match_columns_but_a_group_row_is_exempt() {
    let why = refused(&table(
        &["A", "B"],
        json!([{ "cells": ["a"], "color": "#000000" }]),
    ));
    assert!(
        why.contains("row 1") && why.contains("1 cells") && why.contains("2 columns"),
        "{why}"
    );
    let s = ok(&table(
        &["A", "B"],
        json!([{ "group": { "label": "G", "count": 0, "level": 1 } }]),
    ));
    assert_eq!(rows_of(&s).len(), 1);
}

#[test]
fn bg_12_a_cell_keeps_20_labels_and_counts_the_rest() {
    let many = |key: &str, name: &str, n: usize| {
        let list: Vec<Value> = (0..n).map(|i| json!({ name: format!("L{i}") })).collect();
        json!({ key: list })
    };
    let s = ok(&table(
        &["A", "B", "C"],
        json!([[
            many("pills", "label", 25),
            many("people", "name", 25),
            many("pills", "label", 20)
        ]]),
    ));
    let c = &s.more.cells[0];
    let (
        Cell::Pills {
            items: p,
            hidden: hp,
        },
        Cell::People {
            items: q,
            hidden: hq,
        },
    ) = (&c[0], &c[1])
    else {
        panic!()
    };
    assert_eq!((p.len(), *hp, q.len(), *hq), (20, 5, 20, 5));
    let Cell::Pills { hidden, .. } = &c[2] else {
        panic!()
    };
    assert_eq!(*hidden, 0);
    assert!(!s.view.truncated, "a cut cell does not flag the screen");
}

#[test]
fn bg_13_the_plain_text_of_a_cut_cell_has_only_the_kept_labels() {
    let list: Vec<Value> = (0..25)
        .map(|i| json!({ "label": format!("L{i}") }))
        .collect();
    let s = ok(&table(&["A"], json!([[{ "pills": list }]])));
    let text = &rows_of(&s)[0][0];
    assert!(text.contains("L19") && !text.contains("L20"), "{text}");
}

#[test]
fn bg_14_a_group_row_with_a_colour_ignores_it() {
    let s = ok(&table(
        &["A"],
        json!([{ "group": { "label": "G", "count": 1, "level": 1 }, "color": "#112233" }]),
    ));
    assert_eq!(s.more.row_color, [None]);
    assert!(s.more.group[0].is_some());
}

#[test]
fn bg_15_an_old_table_reads_as_before_with_the_new_lists_empty() {
    let s = ok(&table(
        &["A", "B"],
        json!([["a", "b"], { "id": "4", "cells": ["c", "d"] }]),
    ));
    assert_eq!(rows_of(&s), &vec![vec!["a", "b"], vec!["c", "d"]]);
    assert_eq!(s.more.row_ids, ["", "4"]);
    assert!(s.more.cells.is_empty() && s.more.row_color.is_empty() && s.more.group.is_empty());
}

#[test]
fn bg_16_a_secret_is_hidden_in_labels_names_and_group_labels() {
    let d = tempfile::tempdir().unwrap();
    let env = ProcessEnv {
        secrets: vec![SECRET.into()],
        ..ProcessEnv::default()
    };
    let view = table(
        &["A", "B", "C"],
        json!([
            ["x", { "pills": [{ "label": format!("p-{SECRET}") }] }, { "people": [{ "name": SECRET }] }],
            { "group": { "label": format!("g-{SECRET}"), "count": 1, "level": 1 } }
        ]),
    );
    let s = show_with(d.path(), &view, &env).unwrap();
    let dump = format!("{:?} {:?}", rows_of(&s), s.more);
    assert!(!dump.contains(SECRET), "{dump}");
    assert!(dump.contains("p-***") && dump.contains("g-***"), "{dump}");
}

#[test]
fn bg_17_group_rows_count_toward_the_2000_rows() {
    let mut rows: Vec<Value> = (0..2097)
        .map(|i| json!({ "id": i.to_string(), "cells": ["a"], "color": "#000000" }))
        .collect();
    for at in [0, 200, 400] {
        rows.insert(
            at,
            json!({ "group": { "label": "G", "count": 1, "level": 1 } }),
        );
    }
    let s = ok(&table(&["A"], json!(rows)));
    assert!(s.view.truncated);
    assert_eq!(rows_of(&s).len(), MAX_RICH_ROWS);
    for n in [
        s.more.row_ids.len(),
        s.more.cells.len(),
        s.more.row_color.len(),
        s.more.group.len(),
    ] {
        assert_eq!(n, MAX_RICH_ROWS);
    }
}

#[test]
fn bg_18_the_new_lists_default_empty() {
    let m = ahw_core::plugin_tab::More::default();
    assert!(m.cells.is_empty() && m.row_color.is_empty() && m.group.is_empty());
}

#[test]
fn bg_19_a_rich_table_in_sections_keeps_its_own_data() {
    let view = json!({ "view": "sections", "sections": [
        { "title": "t", "view": "text", "text": "hi" },
        { "title": "b", "view": "table", "columns": ["A"], "rows": [
            { "cells": [{ "pills": [{ "label": "x" }] }], "color": "#010203" } ] }
    ]});
    let s = ok(&view);
    let TabBody::Sections(list) = &s.view.body else {
        panic!()
    };
    assert!(list[0].more.cells.is_empty());
    assert_eq!(list[1].more.row_color, [Some(rgb(1, 2, 3))]);
    assert_eq!(list[1].more.cells.len(), 1);
    assert!(s.more.cells.is_empty(), "the screen itself has none");
}
