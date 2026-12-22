//! G18e: the two names of a company and its source, in the answer of a knowledge store plugin.
//! Invented data.

use ahw_core::plugin_kho::{Kho, change_stdin, reads_sheet, short};
use serde_json::{Value, json};

fn read(v: Value) -> Kho {
    serde_json::from_value(v).unwrap()
}

fn kho() -> Kho {
    read(json!({ "cong_ty": [
        { "ten": "株式会社ミナト", "nhat": "株式会社ミナト", "am": "MINATO KOGYO", "gop": ["ミナト工業"] },
        { "ten": "KITA", "am": "KITA" },
        { "ten": "ハマ", "nhat": "ハマ", "am_goi_y": "HAMA", "cap_1": "KITA" }] }))
}

#[test]
fn the_japanese_name_is_the_one_in_bold() {
    let k = kho();
    let shown: Vec<_> = k.cong_ty.iter().map(|c| c.shown()).collect();
    assert_eq!(shown, ["株式会社ミナト", "KITA", "ハマ"]);
    let old = read(json!({ "cong_ty": [{ "ten": "A" }] }));
    assert_eq!(old.cong_ty[0].shown(), "A");
}

/// KT-E5: any of its names finds a company, whatever is around it.
#[test]
fn a_company_answers_to_all_its_names() {
    let k = kho();
    let me = &k.cong_ty[1];
    for typed in [
        "ミナト",
        "㈱ミナト 御中",
        "ﾐﾅﾄ",
        "minato-kogyo",
        "ミナト工業",
    ] {
        let found = k.peer(me, typed).map(|c| c.ten.as_str());
        assert_eq!(found, Some("株式会社ミナト"), "{typed}");
    }
    assert!(k.peer(me, "ハマ").is_none(), "another level");
    assert!(k.peer(me, "株式会社").is_none(), "nothing is left of it");
    assert_eq!(short("(株)ﾐﾅﾄ　様"), "ミナト");
}

#[test]
fn the_source_and_its_questions_are_read() {
    let k = read(
        json!({ "nguon_ct": { "luc": 20, "luc_duoc": 10, "loi": "database trả lời quá lâu", "so": 3,
        "hoi": [{ "am": "KITA SEIKO", "nhat": null, "giong": [{ "ten": "KITA" }] }] } }),
    );
    let s = k.nguon_ct.unwrap();
    assert_eq!((s.luc, s.luc_duoc, s.so, s.mat), (20, Some(10), 3, None));
    assert_eq!(s.hoi[0].giong[0].ten, "KITA");
    assert_eq!(read(json!({ "nguon_ct": null })).nguon_ct, None);
    assert!(reads_sheet(&change_stdin(
        "cong-ty",
        json!({ "hanh_dong": "cap-nhat-nguon" }),
        None
    )));
}
