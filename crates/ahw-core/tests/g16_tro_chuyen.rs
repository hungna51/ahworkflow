//! G16 A8, CS-21 to CS-27: the data of the chat column (spec items 21 to 23). The plugin's answers are
//! made up here, as the contract `docs/hop-dong-cua-so-don.md` of the plugin shows them.

use std::path::PathBuf;

use ahw_core::order_chat::{
    MAX_FILES, Member, Pick, day_label, drop_mention, emoji, insert_mention, mention_query,
    parse_chat, parse_members, plan_files, split_mentions, tags_in, unbase64,
};
use chrono::NaiveDate;
use serde_json::json;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|x| (*x).to_owned()).collect()
}

fn pick(name: &str, size: u64) -> Pick {
    Pick {
        name: name.to_owned(),
        size,
        path: PathBuf::from(name),
    }
}

#[test]
fn cs_21_chat_doc_gives_one_or_two_threads_with_messages_mine_and_reactions() {
    let v = json!({
        "lenh": "chat-doc", "toi": { "id": "u1", "ten": "AI" },
        "bo_cam_xuc": ["like", "heart"],
        "chuoi": [
            { "id": "c1", "tin": [
                { "id": "m1", "nguoi": "Người B", "la_toi": false, "luc": "2026-12-15T09:22:00",
                  "noi_dung": "Xin chào Người C", "nhac": ["Người C"], "anh": ["C:/x/a.png"],
                  "tep": [ { "ten": "bv.dxf", "url": "https://x.test/bv" } ],
                  "cam_xuc": [ { "loai": "heart", "so": 2, "cua_toi": true, "nguoi": ["A", "B"] } ] },
                { "id": "m2", "nguoi": "AI", "la_toi": true, "luc": "bad", "noi_dung": "ok" } ] },
            { "id": "c2", "tin": [] },
            { "id": "c3", "tin": [] } ]
    });
    let c = parse_chat(&v).unwrap();
    assert_eq!(c.kinds, names(&["like", "heart"]));
    assert_eq!(c.threads.len(), 2, "at most two threads");
    let m = &c.threads[0].msgs;
    assert_eq!(
        (m[0].who.as_str(), m[0].mine, m[0].mentions.clone()),
        ("Người B", false, names(&["Người C"]))
    );
    assert_eq!(m[0].files[0].name, "bv.dxf");
    assert_eq!(m[0].images, vec![PathBuf::from("C:/x/a.png")]);
    assert!(m[0].at.is_some() && m[1].at.is_none() && m[1].mine);
    assert_eq!((m[0].reactions[0].n, m[0].reactions[0].mine), (2, true));
    // No thread yet: the first message makes one. No reaction list: Teams' six.
    let none = parse_chat(&json!({ "chuoi": [] })).unwrap();
    assert!(none.threads.is_empty() && none.kinds.len() == 6);
    assert!(parse_chat(&json!({ "lenh": "chat-doc" })).is_err());
}

#[test]
fn cs_22_a_reaction_click_turns_mine_on_or_off_and_the_count_follows() {
    let mut m = parse_chat(&json!({ "chuoi": [ { "id": "c", "tin": [
        { "id": "m", "cam_xuc": [ { "loai": "like", "so": 2, "cua_toi": false }, { "loai": "heart", "so": 1, "cua_toi": true } ] } ] } ] }))
        .unwrap()
        .threads
        .remove(0)
        .msgs
        .remove(0);
    assert!(m.toggle("like"));
    assert_eq!((m.reactions[0].n, m.reactions[0].mine), (3, true));
    assert!(!m.toggle("like"));
    assert_eq!((m.reactions[0].n, m.reactions[0].mine), (2, false));
    // The last one of mine goes: the label goes with it (n reaches 0).
    assert!(!m.toggle("heart"));
    assert!(m.reactions.iter().all(|r| r.kind != "heart"));
    // A reaction nobody gave yet lands as number 1, mine.
    assert!(m.toggle("angry"));
    let last = m.reactions.last().unwrap();
    assert_eq!((last.kind.as_str(), last.n, last.mine), ("angry", 1, true));
    assert_eq!(
        (emoji("like"), emoji("angry"), emoji("🙏")),
        ("👍", "😡", "🙏")
    );
}

#[test]
fn cs_23_members_come_in_graph_order_and_the_day_line_is_in_vietnamese() {
    let v = json!({ "lenh": "chat-thanh-vien", "thanh_vien": [
        { "ten": "Người B", "email": "b@example.com", "id": "1" }, { "ten": "", "email": "x" } ] });
    let m = parse_members(&v);
    assert_eq!(m.len(), 1);
    assert_eq!(
        (m[0].name.as_str(), m[0].email.as_str()),
        ("Người B", "b@example.com")
    );
    assert_eq!(
        day_label(NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()),
        "Thứ tư, 2 tháng 12"
    );
    assert_eq!(
        day_label(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()),
        "Chủ nhật, 20 tháng 12"
    );
}

#[test]
fn cs_24_an_at_opens_a_search_at_a_word_start_and_picking_puts_the_name_in() {
    assert_eq!(mention_query("anh ơi @ng"), Some("ng"));
    assert_eq!(mention_query("@"), Some(""));
    assert_eq!(
        mention_query("a@b"),
        None,
        "an e-mail address is not a mention"
    );
    assert_eq!(mention_query("không có"), None);
    assert_eq!(mention_query("@ng\nxuống dòng"), None);
    assert_eq!(insert_mention("anh ơi @ng", "Nam An"), "anh ơi @Nam An ");
    // Backspace takes the whole name; plain text is left to the caret.
    let who = names(&["Nam An"]);
    assert_eq!(
        drop_mention("anh ơi @Nam An ", &who).as_deref(),
        Some("anh ơi ")
    );
    assert_eq!(drop_mention("anh ơi @Nam An", &who), None);
    assert_eq!(drop_mention("x@Nam An ", &who), None);
}

#[test]
fn cs_25_the_tags_sent_are_the_members_named_in_the_text_each_once() {
    let m = |n: &str| Member {
        name: n.to_owned(),
        email: String::new(),
    };
    let all = [m("Nam"), m("Bắc"), m("Trung")];
    assert_eq!(
        tags_in("@Nam và @Trung, lại @Nam", &all),
        names(&["Nam", "Trung"])
    );
    assert!(tags_in("Nam không có @", &all).is_empty());
}

#[test]
fn cs_26_the_names_that_were_tagged_are_cut_out_of_the_text_for_the_accent_colour() {
    let runs = split_mentions(
        "Người C ko có thì thôi, Người C Ba",
        &names(&["Người C", "Người C Ba"]),
    );
    assert_eq!(runs[0], ("Người C".to_owned(), true));
    assert!(!runs[1].1);
    assert_eq!(runs.last().unwrap(), &("Người C Ba".to_owned(), true));
    let plain = split_mentions("không nhắc ai", &[]);
    assert_eq!(plain, vec![("không nhắc ai".to_owned(), false)]);
}

#[test]
fn cs_27_at_most_ten_files_of_25_mb_wait_to_be_sent() {
    let (ok, said) = plan_files(0, vec![pick("a.dxf", 100), pick("lon.bin", 26 << 20)]);
    assert_eq!(ok.len(), 1);
    assert_eq!(
        said,
        vec!["lon.bin lớn hơn 25 MB nên không đính kèm được".to_owned()]
    );
    let many: Vec<Pick> = (0..12).map(|i| pick(&format!("f{i}.txt"), 1)).collect();
    let (ok, said) = plan_files(MAX_FILES - 3, many);
    assert_eq!(ok.len(), 3);
    assert_eq!(
        said,
        vec!["Mỗi tin gửi tối đa 10 tệp.".to_owned()],
        "said once"
    );
    // What the web view gives for a pasted picture.
    let bytes: Vec<u8> = (0..=255).collect();
    assert_eq!(unbase64(&ahw_core::files::base64(&bytes)).unwrap(), bytes);
    assert!(unbase64("***").is_none());
}

#[test]
fn cs_38_a_tag_needs_the_whole_name_so_a_short_name_is_not_found_in_a_longer_one() {
    let m = |n: &str| Member {
        name: n.to_owned(),
        email: String::new(),
    };
    let all = [m("Người C"), m("Người Công")];
    assert_eq!(tags_in("@Người Công ơi", &all), names(&["Người Công"]));
    assert_eq!(
        tags_in("@Người C, @Người Công", &all),
        names(&["Người C", "Người Công"])
    );
    assert_eq!(tags_in("@Người C", &all), names(&["Người C"]));
}
