//! Test data shared by the tests of the Orders tab: the screen the plugin answers (G14 v2 A3).

use ahw_core::plugin_bang::{ColDef, Orders, Query, ViewDef};
use ahw_core::plugin_tab::{Cell, FieldKind, GroupRow, More, Pill, Rgb};

fn col(
    name: &str,
    label: &str,
    kind: FieldKind,
    multi: bool,
    pills: &[(&str, Option<Rgb>)],
) -> ColDef {
    ColDef {
        name: name.into(),
        label: label.into(),
        kind,
        multi,
        choices: pills
            .iter()
            .map(|(l, c)| Pill {
                label: (*l).into(),
                color: *c,
            })
            .collect(),
    }
}

fn view(name: &str, built_in: bool) -> ViewDef {
    ViewDef {
        name: name.into(),
        built_in,
        default: false,
        query: Query::default(),
        rules: vec![],
    }
}

/// Orders as the plugin answers them: choice, person, date, a long text; two data rows in one group.
pub(crate) fn sample(applied: Query) -> (Orders, More) {
    let red = Rgb {
        r: 200,
        g: 30,
        b: 30,
    };
    let cols = vec![
        col(
            "TT",
            "Trạng thái",
            FieldKind::MultiChoice,
            true,
            &[("Đang check", Some(red)), ("Xong", None)],
        ),
        col("NL", "Người làm", FieldKind::Person, false, &[]),
        col("HAN", "Hạn", FieldKind::Date, false, &[]),
        col("CY", "Chú ý", FieldKind::Multiline, false, &[]),
        col("SL", "Số lượng", FieldKind::Number, false, &[]),
    ];
    let person = |n: &str| Cell::People {
        items: vec![Pill {
            label: n.into(),
            color: None,
        }],
        hidden: 0,
    };
    let rows = vec![
        vec!["Đang check (2)".into(), String::new(), String::new()],
        vec!["AB-1".into(), "Đang check".into(), "An Bình".into()],
        vec!["AB-2".into(), "Xong".into(), "Cao Dũng".into()],
    ];
    let more = More {
        row_ids: vec![String::new(), "1".into(), "2".into()],
        cells: vec![
            vec![],
            vec![
                Cell::Text("AB-1".into()),
                Cell::Text("Đang check".into()),
                person("An Bình"),
            ],
            vec![
                Cell::Text("AB-2".into()),
                Cell::Text("Xong".into()),
                person("Cao Dũng"),
            ],
        ],
        row_color: vec![None, None, None],
        group: vec![
            Some(GroupRow {
                label: "Đang check".into(),
                count: 2,
                level: 1,
            }),
            None,
            None,
        ],
        ..More::default()
    };
    let o = Orders {
        source: "Đơn hàng".into(),
        sources: vec!["Đơn hàng".into(), "Báo giá".into()],
        view: "ALL".into(),
        applied,
        views: vec![
            view("ALL", true),
            view("Tiến độ", true),
            view("Việc gấp", false),
        ],
        cols,
        columns: vec!["Mã đơn".into(), "Trạng thái".into(), "Người làm".into()],
        rows,
        row_groups: vec![vec![], vec!["Đang check".into()], vec!["Đang check".into()]],
        has_more: false,
        cursor: None,
        total: Some(183),
        notes: vec![],
        tim: None,
        col_values: Default::default(),
        search_ids: None,
    };
    (o, more)
}
