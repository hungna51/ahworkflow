//! G31, part 1: what was said in an old chat is found again, in the chats of the assistant and in
//! those of the orders.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ahw_core::assistant::Level;
use ahw_core::assistant::app::{ShellAct, UiAsk};
use ahw_core::assistant::search::{self, By, Found, Query, Where};
use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::donai::inbox::Inbox;
use ahw_core::donai::order::{OrderRef, ensure_chat};
use serde_json::{Value, json};

use crate::tool_rig::rig;

const HOUR: u64 = 3_600_000;

fn line(at: u64, kind: &str, text: &str) -> String {
    let mut v = json!({ "time_ms": at, "kind": kind, "text": text });
    if kind != "user" {
        v["tokens_in"] = json!(1);
        v["tokens_out"] = json!(1);
        v["cost"] = json!(0.0);
    }
    if kind == "summary" {
        v["upto"] = json!(0);
    }
    v.to_string()
}

fn put(dir: &Path, lines: &[String]) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("events.jsonl"), lines.join("\n") + "\n").unwrap();
}

fn chat_dir(data: &Path, id: &str) -> PathBuf {
    data.join("assistant/sessions").join(id)
}

fn order(id: &str) -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn hàng: 2026".into(),
        id: id.into(),
    }
}

/// An order session with these lines; the app knows its code.
fn order_chat(data: &Path, id: &str, code: &str, lines: &[String]) -> String {
    let o = order(id);
    let chat = ensure_chat(data, &o).unwrap();
    put(
        &o.chat_root(data).join("assistant/sessions").join(&chat),
        lines,
    );
    if !code.is_empty() {
        Inbox::new(data).set_code(&o, code, None).unwrap();
    }
    chat
}

fn look(data: &Path, words: &str) -> Found {
    let q = Query {
        words: words.into(),
        ..Query::default()
    };
    search::search(data, &q).unwrap()
}

#[test]
fn g31_22_marks_and_case_do_not_matter_and_only_what_was_said_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    put(
        &chat_dir(data, "1000-000"),
        &[
            line(1000, "user", "Bảng ĐẾM này xử lý ô trống thế nào?"),
            json!({ "time_ms": 1001, "kind": "tool_result", "id": "c", "ok": true, "summary": "ô trống trong tệp máy" }).to_string(),
            line(1002, "assistant", "Điền số của tháng trước rồi đánh dấu."),
            line(1003, "summary", "Đã chốt: làm tròn hai số lẻ."),
        ],
    );
    let found = look(data, "bang dem O TRONG");
    assert_eq!(found.hits.len(), 1, "{found:?}");
    let hit = &found.hits[0];
    assert_eq!(
        (hit.chat.as_str(), hit.line, hit.by, hit.time_ms),
        ("1000-000", 0, By::User, 1000)
    );
    assert!(hit.words.contains("ô trống"), "{hit:?}");
    assert!(hit.name.starts_with("Bảng ĐẾM này"), "{hit:?}");
    assert_eq!(look(data, "thang truoc").hits[0].by, By::Assistant);
    assert_eq!(look(data, "lam tron").hits[0].by, By::Summary);
    assert!(look(data, "tệp máy").hits.is_empty(), "a tool result");
    assert!(look(data, "không có chữ này").hits.is_empty());
}

#[test]
fn g31_22_words_said_in_two_lines_of_one_chat_find_it_after_those_said_together() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    put(
        &chat_dir(data, "2000-000"),
        &[
            line(2000, "user", "Khách Alfa gửi hợp đồng mới"),
            line(2001, "assistant", "Đã đổi hạn giao hàng."),
        ],
    );
    put(
        &chat_dir(data, "1000-000"),
        &[line(1000, "user", "Alfa hỏi hạn giao hàng")],
    );
    put(
        &chat_dir(data, "3000-000"),
        &[line(3000, "user", "Alfa gọi")],
    );
    let chats: Vec<String> = (look(data, "alfa giao").hits.into_iter())
        .map(|h| h.chat)
        .collect();
    assert_eq!(chats[0], "1000-000");
    assert!(chats[1..].iter().all(|c| c == "2000-000") && chats.len() > 1);
}

#[test]
fn g31_21_the_sessions_of_orders_are_read_and_found_by_their_code() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let one = order_chat(
        data,
        "7",
        "M4512",
        &[
            line(1000, "user", "/lam-don M4512"),
            line(1001, "assistant", "Cần thêm chữ ký."),
        ],
    );
    let two = order_chat(
        data,
        "8",
        "",
        &[
            line(2000, "user", "/lam-don K77 gấp"),
            line(2001, "assistant", "Chữ ký theo mẫu."),
        ],
    );
    put(
        &chat_dir(data, "3000-000"),
        &[
            line(3000, "user", "Đơn M4512 tới đâu rồi?"),
            line(3001, "assistant", "Chữ ký đã sửa."),
        ],
    );
    put(
        &chat_dir(data, "4000-000"),
        &[line(4000, "user", "Chữ ký là gì")],
    );
    let by_code = |code: &str, words: &str| {
        let q = Query {
            words: words.into(),
            order: code.into(),
            ..Query::default()
        };
        search::search(data, &q).unwrap().hits
    };
    // The order's own session, and the chat that spoke of it.
    let hits = by_code("m4512", "chu ky");
    let chats: Vec<&str> = hits.iter().map(|h| h.chat.as_str()).collect();
    assert_eq!(chats, ["3000-000", one.as_str()]);
    let own = hits[1].order.as_ref().unwrap();
    assert_eq!((&own.0, own.1.as_str()), (&order("7"), "M4512"));
    assert!(hits[0].order.is_none());
    // The code alone lists them; the code typed among the words does too.
    assert_eq!(by_code("M4512", "").len(), 2);
    assert!(look(data, "m4512 ký").hits.iter().any(|h| h.chat == one));
    // Nobody wrote the code of this one down: its first message has it.
    let other = by_code("K77", "");
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].order.as_ref().unwrap().1, "K77");
    assert_eq!(
        search::place_of(data, &two),
        Some(Where::Order(
            other[0].order.as_ref().unwrap().0.clone(),
            "K77".into()
        ))
    );
    assert_eq!(search::place_of(data, "3000-000"), Some(Where::Assistant));
    assert_eq!(search::place_of(data, "../x"), None);
}

#[test]
fn g31_22_a_range_of_days_counts_in_the_time_zone_on_screen() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let day = |d: &str| Some(d.parse().unwrap());
    // 23:30 of one day in Việt Nam, and 00:30 of the next.
    let at_night = chrono::DateTime::parse_from_rfc3339("2026-12-19T23:30:00+07:00").unwrap();
    let late = at_night.timestamp_millis() as u64;
    put(
        &chat_dir(data, "1000-000"),
        &[
            line(late, "user", "mục một"),
            line(late + HOUR, "assistant", "mục hai"),
        ],
    );
    let on = |from: &str, to: &str| {
        let q = Query {
            words: "mục".into(),
            from: day(from),
            to: day(to),
            offset_min: 420,
            ..Query::default()
        };
        let hits = search::search(data, &q).unwrap().hits;
        hits.into_iter().map(|h| h.line).collect::<Vec<_>>()
    };
    assert_eq!(on("2026-12-19", "2026-12-19"), [0]);
    assert_eq!(on("2026-12-20", "2026-12-31"), [1]);
    assert_eq!(on("2026-12-19", "2026-12-20"), [1, 0], "the newest first");
    assert!(on("2026-12-01", "2026-12-18").is_empty());
    let empty = search::search(data, &Query::default());
    assert!(empty.is_err(), "nothing to look for");
}

#[test]
fn g31_24_a_broken_line_is_left_out_and_a_chat_that_is_gone_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let chat = chat_dir(data, "1000-000");
    put(&chat, &[line(1000, "user", "biên bản một")]);
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(chat.join("events.jsonl"))
        .unwrap();
    file.write_all(b"{\"time_ms\":5,\"kind\":\"user\",\"text\":\"m\xff\xfe\n{\"kind\":\"user\"\n")
        .unwrap();
    writeln!(file, "{}", line(1003, "assistant", "biên bản hai")).unwrap();
    drop(file);
    let lines: Vec<usize> = (look(data, "bien ban").hits.iter())
        .map(|h| h.line)
        .collect();
    assert_eq!(lines, [3, 0], "a line keeps its number in the file");
    fs::remove_dir_all(chat).unwrap();
    assert!(look(data, "bien ban").hits.is_empty());
}

#[test]
fn g31_23_long_answers_are_cut_around_the_words_and_there_are_at_most_twenty() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    for n in 0..30 {
        let long = format!("{} ĐIỂM CUỐI {}", "trước ".repeat(200), "sau ".repeat(200));
        put(
            &chat_dir(data, &format!("{}-000", 1000 + n)),
            &[line(1000 + n, "assistant", &long)],
        );
    }
    let found = look(data, "điểm cuối");
    assert_eq!((found.hits.len(), found.more), (search::MAX_HITS, true));
    assert_eq!(found.hits[0].time_ms, 1029);
    for hit in &found.hits {
        assert!(hit.words.contains("ĐIỂM CUỐI"), "{hit:?}");
        assert!(hit.words.chars().count() < 200, "{hit:?}");
    }
}

#[test]
fn g31_27_a_thousand_chats_are_read_in_two_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let filler = "Dòng này cộng hai lần, số tròn chín, ghi chú ở cột bên phải. ".repeat(4);
    for n in 0..1000u64 {
        let lines: Vec<String> = (0..20)
            .map(|i| {
                let kind = if i % 2 == 0 { "user" } else { "assistant" };
                let odd = if n == 500 && i == 11 {
                    "kẹp giấy"
                } else {
                    ""
                };
                line(n * 1000 + i, kind, &format!("{filler}{odd}"))
            })
            .collect();
        put(&chat_dir(data, &format!("{:013}-000", n * 1000)), &lines);
    }
    // The first reading warms nothing up on purpose: this is what the user waits for.
    let start = Instant::now();
    let found = look(data, "kep giay");
    let took = start.elapsed();
    assert_eq!((found.hits.len(), found.hits[0].line), (1, 11));
    assert!(took < Duration::from_secs(2), "{took:?}");
}

fn names_of(v: &Value) -> Vec<&str> {
    (v["found"].as_array().unwrap().iter())
        .map(|h| h["chat"].as_str().unwrap())
        .collect()
}

/// Found with the real model: it saw the old question only, and searched twice more for the answer.
#[test]
fn g31_23_a_question_comes_with_what_was_answered() {
    let r = rig();
    let log = Sessions::new(r.dir.path()).create().unwrap();
    let answer = |text: &str| E::Assistant {
        text: text.into(),
        tokens_in: 1,
        tokens_out: 1,
        cost: 0.0,
    };
    for e in [
        E::User {
            text: "Tấm R3 chừa mép bao nhiêu?".into(),
        },
        answer("Để em xem lại."),
        answer(&format!("Chừa 10 mm. {}", "x".repeat(600))),
        E::User {
            text: "cảm ơn".into(),
        },
        answer("Dạ."),
    ] {
        log.append(&e).unwrap();
    }
    let t = r.app_tools();
    let v = t.call("chat_search", &json!({ "query": "chua mep" }));
    let reply = v.unwrap()["found"][0]["reply"].as_str().unwrap().to_owned();
    assert!(reply.starts_with("Chừa 10 mm.") && reply.ends_with('…'));
    assert_eq!(reply.chars().count(), 401);
    // What the assistant said is there itself.
    let v = t
        .call("chat_search", &json!({ "query": "xem lai" }))
        .unwrap();
    assert!(v["found"][0]["reply"].is_null(), "{v}");
}

#[test]
fn g31_24_the_tool_reads_answers_with_links_and_leaves_out_the_question_itself() {
    let r = rig();
    let data = r.dir.path();
    let sessions = Sessions::new(data);
    let said = |text: &str| {
        let s = sessions.create().unwrap();
        s.append(&E::User { text: text.into() }).unwrap();
        s
    };
    let old = said("chốt dùng mẫu R3 cho đơn M9");
    let now = said("mình bàn về mẫu R3 rồi");
    now.append(&E::User {
        text: "hôm trước mẫu R3 xử lý sao?".into(),
    })
    .unwrap();
    fs::write(
        data.join("assistant/chat-names.json"),
        json!({ old.id(): "Mẫu báo cáo" }).to_string(),
    )
    .unwrap();
    let t = r.app_tools().with_chat(now.id());
    let args = json!({ "query": "mau r3" });
    assert_eq!(t.level("chat_search", &args).unwrap(), Level::Read);
    let v = t.call("chat_search", &args).unwrap();
    // The question that is being answered is not an old one; what came before it is.
    assert_eq!(names_of(&v), [now.id(), old.id()]);
    assert_eq!(v["found"][0]["link"], format!("ahw:chat/{}/0", now.id()));
    assert_eq!(v["found"][1]["name"], "Mẫu báo cáo");
    assert!(v["found"][1]["time"].as_str().unwrap().len() >= 16);
    assert_eq!(v["more"], false);
    assert_eq!(
        search::read_link(v["found"][1]["link"].as_str().unwrap()),
        Some((old.id().to_owned(), 0))
    );
    for bad in [
        "ahw:chat/../0",
        "ahw:chat/1000-000/x",
        "ahw:chat/a b/1",
        "https://x",
    ] {
        assert_eq!(search::read_link(bad), None, "{bad}");
    }
    assert!(t.call("chat_search", &json!({})).is_err());
    assert!(
        t.call("chat_search", &json!({ "query": "a", "from": "hôm qua" }))
            .is_err()
    );
    // An order session has it no more than the other tools of the app.
    assert!(r.tools.call("chat_search", &args).is_err());
}

#[test]
fn g31_24_a_chat_opens_at_its_line_also_that_of_an_order() {
    let r = rig();
    let data = r.dir.path();
    let one = order_chat(data, "7", "M4512", &[line(1000, "user", "/lam-don M4512")]);
    put(&chat_dir(data, "2000-000"), &[line(2000, "user", "x")]);
    let t = r.app_tools();
    let open = |args: Value| t.call("chats", &args);
    open(json!({ "op": "open", "chat": "2000-000", "line": 4 })).unwrap();
    open(json!({ "op": "open", "chat": one, "line": 0 })).unwrap();
    open(json!({ "op": "open", "chat": "2000-000" })).unwrap();
    assert!(open(json!({ "op": "open", "chat": "9-9", "line": 1 })).is_err());
    let asks = r.host.asks.lock().unwrap();
    let want = [
        ShellAct::ChatAt("2000-000".into(), 4),
        ShellAct::ChatAt(one, 0),
        ShellAct::ChatOpen("2000-000".into()),
    ];
    assert_eq!(*asks, want.map(UiAsk::Shell));
}
