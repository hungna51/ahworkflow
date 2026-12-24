//! OC-01..OC-12 (`docs/specs/mo-don-nhanh.md` A3, A5, A7, A8): what is kept of an order on this
//! computer. Made-up names only; every folder is a temporary one.

use ahw_core::order_copy::{
    Kind, Part, dropped, fetched, forget, listed_file, load_copy, load_part, local_file, mark_gone,
    missing_pictures, patch_doc, pictures_dir, plan, save_copy, save_part, take_untold, target,
    view_file, view_of, waiting,
};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn files(list: &[(&str, u64, &str)]) -> Value {
    json!({"tai_khoan_id": "a", "tep": list.iter().map(|(n, s, t)| json!({
        "ten": n, "kich_thuoc": s, "thoi_gian": t, "duong_dan": format!("/x/{n}")})).collect::<Vec<_>>()})
}

fn chat(list: &[(&str, &str)]) -> Value {
    json!({"tai_khoan_id": "a", "chuoi": [{"id": "c1", "tin": [{"id": "m1", "tep":
        list.iter().map(|(n, u)| json!({"ten": n, "url": u})).collect::<Vec<_>>()}]}]})
}

/// Pretends the plan was carried out.
fn carry_out(dir: &Path, files: Option<&Value>, chat: Option<&Value>, bytes: &str) {
    for f in plan(dir, files, chat).fetch {
        let to = target(dir, &f);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(&to, bytes).unwrap();
        let mark = if f.mark.is_empty() { "m" } else { &f.mark };
        fetched(dir, &f, mark, bytes.len() as u64, 1, true).unwrap();
    }
}

#[test]
fn oc_01_a_copy_is_for_its_account_only() {
    let d = tempfile::tempdir().unwrap();
    let doc = json!({"tai_khoan_id": "a", "don": {"ma": "AB-1"}});
    save_part(d.path(), Part::Doc, &doc, 77).unwrap();
    let c = load_part(d.path(), Part::Doc, "a").unwrap();
    assert_eq!((c.at, c.data), (77, doc));
    assert!(load_part(d.path(), Part::Doc, "b").is_none());
    assert!(load_part(d.path(), Part::Doc, "").is_none());
    assert!(load_part(d.path(), Part::Chat, "a").is_none());
    // An answer that names no account is not kept: nobody could be shown it.
    save_part(d.path(), Part::Chat, &json!({"chuoi": []}), 1).unwrap();
    assert!(load_part(d.path(), Part::Chat, "").is_none());
}

#[test]
fn oc_02_a_broken_or_older_copy_counts_as_none() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("x.json");
    save_copy(&p, &json!({"tai_khoan_id": "a"}), 5).unwrap();
    assert!(load_copy(&p, "a").is_some());
    let mut v: Value = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
    v["v"] = json!(0);
    fs::write(&p, v.to_string()).unwrap();
    assert!(load_copy(&p, "a").is_none());
    fs::write(&p, "{\"v\": 1, \"da").unwrap();
    assert!(load_copy(&p, "a").is_none());
}

#[test]
fn oc_03_an_order_that_is_gone_shows_nothing_until_it_is_read_again() {
    let d = tempfile::tempdir().unwrap();
    let doc = json!({"tai_khoan_id": "a"});
    save_part(d.path(), Part::Doc, &doc, 1).unwrap();
    save_part(d.path(), Part::Chat, &doc, 1).unwrap();
    mark_gone(d.path()).unwrap();
    assert!(load_part(d.path(), Part::Doc, "a").is_none());
    assert!(load_part(d.path(), Part::Chat, "a").is_none());
    save_part(d.path(), Part::Doc, &doc, 2).unwrap();
    assert!(load_part(d.path(), Part::Doc, "a").is_some());
}

#[test]
fn oc_04_a_file_of_the_order_and_one_of_the_chat_may_share_a_name() {
    let d = tempfile::tempdir().unwrap();
    let f = files(&[("bv.pdf", 3, "t1")]);
    let c = chat(&[
        ("bv.pdf", "https://x/1/bv.pdf"),
        ("BV.pdf", "https://x/2/BV.pdf"),
    ]);
    carry_out(d.path(), Some(&f), Some(&c), "abc");
    let at = |k, key: &str| local_file(d.path(), k, key, None).unwrap();
    let all = [
        at(Kind::Order, "/x/bv.pdf"),
        at(Kind::Chat, "https://x/1/bv.pdf"),
        at(Kind::Chat, "https://x/2/BV.pdf"),
    ];
    assert_eq!(all[0], d.path().join("bv.pdf"));
    assert!(all[1].starts_with(d.path().join("tep-chat")));
    assert!(all[1] != all[2] && all.iter().all(|p| p.is_file()));
    assert_eq!(fs::read_dir(d.path().join("tep-chat")).unwrap().count(), 2);
    // The same file again keeps its place.
    let again = plan(d.path(), Some(&f), Some(&c));
    assert!(
        again
            .fetch
            .iter()
            .all(|x| x.kind == Kind::Chat && !x.mark.is_empty())
    );
    assert_eq!(target(d.path(), &again.fetch[1]), all[2]);
}

#[test]
fn oc_05_only_a_new_version_is_fetched_and_big_ones_wait_for_a_click() {
    let d = tempfile::tempdir().unwrap();
    let big = 100 * 1024 * 1024 + 1;
    let f = files(&[("a.pdf", 3, "t1"), ("lon.zip", big, "t1")]);
    let p = plan(d.path(), Some(&f), None);
    assert_eq!(
        p.fetch.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
        ["a.pdf"]
    );
    carry_out(d.path(), Some(&f), None, "abc");
    assert!(plan(d.path(), Some(&f), None).fetch.is_empty());
    let f2 = files(&[("a.pdf", 3, "t2")]);
    assert_eq!(
        plan(d.path(), Some(&f2), None).fetch.len(),
        1,
        "same size, newer time"
    );
    // The old one is not opened as if it were the new one.
    assert!(local_file(d.path(), Kind::Order, "/x/a.pdf", Some("3|t1")).is_some());
    assert!(local_file(d.path(), Kind::Order, "/x/a.pdf", Some("3|t2")).is_none());
    // Deleted on this computer: fetched again.
    fs::remove_file(d.path().join("a.pdf")).unwrap();
    assert_eq!(plan(d.path(), Some(&f), None).fetch.len(), 1);
}

#[test]
fn oc_06_only_what_the_app_fetched_is_ever_dropped() {
    let d = tempfile::tempdir().unwrap();
    let f = files(&[("a.pdf", 3, "t1"), ("b.pdf", 3, "t1")]);
    let c = chat(&[("c.pdf", "https://x/c.pdf")]);
    carry_out(d.path(), Some(&f), Some(&c), "abc");
    fs::write(d.path().join("AB-1-s.dxf"), "của AI").unwrap();
    let less = files(&[("a.pdf", 3, "t1")]);
    let names = |f: Option<&Value>, c: Option<&Value>| {
        let p = plan(d.path(), f, c);
        p.drop.iter().map(|k| k.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(
        names(Some(&less), None),
        ["b.pdf"],
        "a chat that was not read drops nothing"
    );
    assert_eq!(names(None, Some(&chat(&[]))), ["tep-chat/c.pdf"]);
    let mut lame = chat(&[]);
    lame["chuoi"][0]["loi"] = json!("Graph 404");
    assert!(
        names(None, Some(&lame)).is_empty(),
        "a thread that failed drops nothing"
    );
    let gone = plan(d.path(), Some(&less), None).drop.remove(0);
    dropped(d.path(), &gone).unwrap();
    assert!(names(Some(&less), None).is_empty());
}

#[test]
fn oc_07_a_name_never_leaves_the_folder() {
    let d = tempfile::tempdir().unwrap();
    let c = chat(&[
        ("..\\..\\x.pdf", "https://x/1"),
        ("../y.pdf", "https://x/2"),
        ("C:\\z.pdf", "https://x/3"),
        ("con.txt", "https://x/4"),
        ("a:b.pdf", "https://x/5"),
        ("", "https://x/6"),
    ]);
    let f = files(&[("ban-luu", 1, "t"), ("..", 1, "t"), ("tep-chat", 1, "t")]);
    let p = plan(d.path(), Some(&f), Some(&c));
    assert_eq!(p.fetch.len(), 9);
    for x in &p.fetch {
        let to = target(d.path(), x);
        let root = match x.kind {
            Kind::Order => d.path().to_path_buf(),
            Kind::Chat => d.path().join("tep-chat"),
        };
        assert_eq!(to.parent().unwrap(), root, "{to:?}");
        let name = to.file_name().unwrap().to_str().unwrap().to_owned();
        assert!(
            !["ban-luu", "tep-chat", "con.txt"].contains(&name.as_str()),
            "{name}"
        );
        assert!(!name.contains(':'), "{name}");
    }
}

#[test]
fn oc_08_the_ai_is_told_once_of_what_came() {
    let d = tempfile::tempdir().unwrap();
    let f = files(&[("a.pdf", 3, "t1")]);
    carry_out(
        d.path(),
        Some(&f),
        Some(&chat(&[("c.pdf", "https://x/c.pdf")])),
        "abc",
    );
    assert_eq!(take_untold(d.path()), ["a.pdf", "tep-chat/c.pdf"]);
    assert!(take_untold(d.path()).is_empty());
    // The same bytes under a new time are nothing new to tell.
    let f2 = files(&[("a.pdf", 3, "t2")]);
    let x = plan(d.path(), Some(&f2), None).fetch.remove(0);
    fetched(d.path(), &x, "3|t2", 3, 2, false).unwrap();
    assert!(take_untold(d.path()).is_empty());
    assert!(plan(d.path(), Some(&f2), None).fetch.is_empty());
}

#[test]
fn oc_09_the_copy_follows_a_save_a_picture_and_a_sign_out() {
    let d = tempfile::tempdir().unwrap();
    let doc = json!({"tai_khoan_id": "a", "form": {"groups": [{"fields": [
        {"name": "TT", "value": "X"}, {"name": "DK", "value": 1}]}]}});
    save_part(d.path(), Part::Doc, &doc, 1).unwrap();
    patch_doc(d.path(), "a", json!({"TT": "Y"}).as_object().unwrap());
    let c = load_part(d.path(), Part::Doc, "a").unwrap();
    assert_eq!(
        c.data.pointer("/form/groups/0/fields/0/value"),
        Some(&json!("Y"))
    );
    assert_eq!(
        c.data.pointer("/form/groups/0/fields/1/value"),
        Some(&json!(1))
    );

    let pic = pictures_dir(d.path());
    let lack = |i: usize| json!({"url": format!("https://x/{i}"), "dich": pic.join(format!("m1_{i}.png")).to_str()});
    let has = pic.join("m1_1.jpg").to_string_lossy().into_owned();
    let v = json!({"tai_khoan_id": "a", "chuoi": [{"id": "c1", "tin": [
        {"id": "m1", "anh": [has], "anh_thieu": [lack(0), lack(2)]}]}]});
    save_part(d.path(), Part::Chat, &v, 1).unwrap();
    assert_eq!(missing_pictures(&v).len(), 2);
    fs::create_dir_all(&pic).unwrap();
    // Saved under the extension its bytes called for.
    fs::write(pic.join("m1_0.webp"), "x").unwrap();
    let c = load_part(d.path(), Part::Chat, "a").unwrap().data;
    let m = &c["chuoi"][0]["tin"][0];
    let names: Vec<&str> = m["anh"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            Path::new(p.as_str().unwrap())
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
        })
        .collect();
    assert_eq!(names, ["m1_0.webp", "m1_1.jpg"]);
    assert_eq!(missing_pictures(&c).len(), 1);

    fs::write(d.path().join("AB-1.dxf"), "của AI").unwrap();
    forget(d.path(), &["a".to_owned()]);
    assert!(load_part(d.path(), Part::Chat, "a").is_some());
    forget(d.path(), &["b".to_owned()]);
    assert!(load_part(d.path(), Part::Doc, "a").is_none());
    assert!(!pic.exists());
    assert!(d.path().join("AB-1.dxf").is_file());

    // Views with odd names keep apart and stay in their folder.
    let v = |n: &str| view_file(d.path(), "teams", "Đơn hàng", n);
    assert!(v("a/b") != v("a_b") && v("") != v("_"));
    assert_eq!(v("../../x").parent(), v("y").parent());
}

#[test]
fn oc_10_the_list_on_screen_opens_only_the_version_it_names() {
    let d = tempfile::tempdir().unwrap();
    let old = files(&[("a.pdf", 3, "t1")]);
    carry_out(d.path(), Some(&old), None, "abc");
    save_part(d.path(), Part::Files, &old, 1).unwrap();
    assert_eq!(
        listed_file(d.path(), "a", "/x/a.pdf"),
        Some(d.path().join("a.pdf"))
    );
    assert!(waiting(d.path(), "a").is_empty());
    // Teams has a newer one: the old one is not opened in its place, and it is named as waiting.
    save_part(
        d.path(),
        Part::Files,
        &files(&[("a.pdf", 4, "t2"), ("b.pdf", 1, "t2")]),
        2,
    )
    .unwrap();
    assert!(listed_file(d.path(), "a", "/x/a.pdf").is_none());
    assert!(listed_file(d.path(), "b", "/x/a.pdf").is_none());
    assert_eq!(waiting(d.path(), "a"), ["a.pdf"], "a new file never waits");
    // Taken off Teams: that waits too.
    save_part(d.path(), Part::Files, &files(&[]), 3).unwrap();
    assert_eq!(waiting(d.path(), "a"), ["a.pdf"]);
}

#[test]
fn oc_11_only_a_view_as_it_is_saved_is_kept() {
    let list = |applied: Value, tim: Value| {
        let v = json!({"view": "bang_don", "nguon": "Đơn", "che_do_xem": "Gấp", "ap_dung": applied, "tim": tim,
            "ds_nguon": [], "ds_che_do_xem": [{"ten": "Gấp", "ba": {"nhom": [{"cot": "TT"}], "sap_xep": null, "loc": {}}}],
            "columns": ["A"], "cot_hien": [], "dong": [], "has_more": false, "ghi_chu": []});
        ahw_core::plugin_tab::read_screen(&v, Path::new(".")).unwrap()
    };
    let own = json!({"nhom": [{"cot": "TT"}], "sap_xep": null, "loc": {}});
    let plain = json!({"truy_van": {"che_do_xem": "Gấp"}});
    let kept = |stdin: &Value, applied: &Value| {
        view_of(stdin, &list(applied.clone(), Value::Null).view.body)
    };
    let there = Some(("Đơn".to_owned(), "Gấp".to_owned()));
    assert_eq!(kept(&plain, &own), there);
    assert_eq!(kept(&json!({"truy_van": {"mo_tab": true}}), &own), there);
    let other = json!({"nhom": [], "sap_xep": null, "loc": {}});
    assert_eq!(kept(&plain, &other), None, "a filter of the moment");
    for key in ["tim", "tag", "con_tro", "ids"] {
        let mut q = plain.clone();
        q["truy_van"][key] = json!("x");
        assert_eq!(kept(&q, &own), None, "{key}");
    }
}

struct Attachment(std::path::PathBuf);

impl ahw_core::donai::teams::PluginRun for Attachment {
    fn run(
        &self,
        _: &[&str],
        _: &Value,
        _: std::time::Duration,
    ) -> Result<ahw_core::donai::teams::Ran, ahw_core::donai::teams::RunError> {
        Ok(ahw_core::donai::teams::Ran {
            code: Some(0),
            stdout: json!({"result": {"tep": [self.0]}}).to_string(),
            stderr: String::new(),
        })
    }
}

#[test]
fn oc_12_the_ai_gets_the_new_version_in_place_of_the_one_fetched_before() {
    let d = tempfile::tempdir().unwrap();
    let from = tempfile::tempdir().unwrap();
    let order = ahw_core::donai::order::OrderRef {
        plugin: "teams".into(),
        source: "S".into(),
        id: "1".into(),
    };
    fs::write(from.path().join("a.pdf"), "new").unwrap();
    let teams = ahw_core::donai::teams::Teams::new(
        std::sync::Arc::new(Attachment(from.path().join("a.pdf"))),
        order,
    );
    // Put there by somebody: both stay.
    fs::write(d.path().join("a.pdf"), "mine").unwrap();
    assert_eq!(teams.fetch_files(d.path()).unwrap(), ["a (2).pdf"]);
    assert_eq!(fs::read_to_string(d.path().join("a.pdf")).unwrap(), "mine");
    // Fetched by the 60 second look: replaced.
    fs::remove_file(d.path().join("a (2).pdf")).unwrap();
    carry_out(d.path(), Some(&files(&[("a.pdf", 3, "t1")])), None, "old");
    assert_eq!(teams.fetch_files(d.path()).unwrap(), ["a.pdf"]);
    assert_eq!(fs::read_to_string(d.path().join("a.pdf")).unwrap(), "new");
    assert!(teams.fetch_files(d.path()).unwrap().is_empty());
    assert_eq!(
        fs::read_dir(d.path()).unwrap().count(),
        2,
        "one file and the copy"
    );
}

#[test]
fn oc_13_the_ai_keeps_a_file_somebody_worked_on_until_teams_has_a_newer_one() {
    let d = tempfile::tempdir().unwrap();
    let from = tempfile::tempdir().unwrap();
    let at = |n: &str| d.path().join(n);
    let order = ahw_core::donai::order::OrderRef {
        plugin: "teams".into(),
        source: "S".into(),
        id: "1".into(),
    };
    fs::write(from.path().join("a.pdf"), "new").unwrap();
    let teams = ahw_core::donai::teams::Teams::new(
        std::sync::Arc::new(Attachment(from.path().join("a.pdf"))),
        order,
    );
    let list = files(&[("a.pdf", 3, "t1")]);
    carry_out(d.path(), Some(&list), None, "new");
    save_part(d.path(), Part::Files, &list, 1).unwrap();
    fs::write(at("a.pdf"), "worked on").unwrap();
    assert!(teams.fetch_files(d.path()).unwrap().is_empty());
    assert_eq!(fs::read_to_string(at("a.pdf")).unwrap(), "worked on");
    // A newer one in the list.
    let list = files(&[("a.pdf", 3, "t2")]);
    save_part(d.path(), Part::Files, &list, 2).unwrap();
    assert_eq!(teams.fetch_files(d.path()).unwrap(), ["a.pdf"]);
    assert_eq!(fs::read_to_string(at("a.pdf")).unwrap(), "new");
    assert!(plan(d.path(), Some(&list), None).fetch.is_empty());
    // Newer than the list: taken too, and looked at again by the beat.
    fs::write(from.path().join("a.pdf"), "newest").unwrap();
    assert_eq!(teams.fetch_files(d.path()).unwrap(), ["a.pdf"]);
    assert_eq!(fs::read_to_string(at("a.pdf")).unwrap(), "newest");
    assert_eq!(
        plan(d.path(), Some(&files(&[("a.pdf", 6, "t3")])), None)
            .fetch
            .len(),
        1
    );
}
