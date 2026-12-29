//! G31 part 1 in the window: the search box over the list of chats, and a link that opens a chat at
//! its line.

use std::cell::RefCell;

use ahw_core::assistant::search::{By, Found, Hit};
use ahw_core::donai::order::OrderRef;

use super::markdown::{Target, target_of};
use super::tests::{line, view};
use super::*;
use crate::display::At;

fn draw(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn hit(chat: &str, order: Option<&str>) -> Hit {
    let name = order.map_or_else(
        || format!("Chat {chat}"),
        |code| format!("Phiên đơn {code}"),
    );
    let order = order.map(|code| {
        let order = OrderRef {
            plugin: "teams".into(),
            source: "a".into(),
            id: "7".into(),
        };
        (order, code.to_owned())
    });
    Hit {
        chat: chat.into(),
        name,
        order,
        // 2026-12-20 03:04 UTC
        time_ms: chrono::DateTime::parse_from_rfc3339("2026-12-20T03:04:00Z")
            .unwrap()
            .timestamp_millis() as u64,
        line: 3,
        by: By::Assistant,
        words: "…điền số rồi đánh dấu…".into(),
    }
}

thread_local! {
    static FOUND: RefCell<Option<Result<Found, String>>> = const { RefCell::new(None) };
}

#[component]
fn Frame() -> Element {
    let found = FOUND.with(|f| f.borrow().clone());
    rsx! {
        At { offset_min: 420,
            ChatBox {
                view: BoxView { list_open: true, ..view(vec![], false, vec![]) },
                multi: MultiView { chats: vec![], drafts: vec![], cards: vec![] },
                found,
                on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                on_undo: |_| {}, on_close: |_| {},
            }
        }
    }
}

fn shown(found: Option<Result<Found, String>>) -> String {
    FOUND.with(|f| *f.borrow_mut() = found);
    draw(Frame)
}

#[test]
fn g31_25_the_list_of_chats_has_a_search_box_and_shows_what_was_found() {
    let h = shown(None);
    assert!(h.contains("data-role=\"chat-find\""), "{h}");
    assert!(h.contains("data-role=\"chat-rows\"") && !h.contains("chat-hit"));
    assert!(crate::a11y::unnamed_controls(&h).is_empty(), "{h}");

    let hits = vec![hit("1-0", None), hit("2-0", Some("M4512"))];
    let h = shown(Some(Ok(Found { hits, more: true })));
    assert_eq!(h.matches("data-role=\"chat-hit\"").count(), 2, "{h}");
    // The name, the order, the time on the user's clock, who said it and the words.
    for words in [
        "Chat 1-0",
        "Phiên đơn M4512",
        "20/12/2026 10:04",
        "Trợ lý",
        "điền số rồi đánh dấu",
        "Còn nữa",
    ] {
        assert!(h.contains(words), "{words}: {h}");
    }
    assert!(!h.contains("data-role=\"chat-rows\""), "one list at a time");
    let none = Found::default();
    assert!(shown(Some(Ok(none))).contains("Không tìm thấy"));
    assert!(shown(Some(Err("hỏng".into()))).contains("hỏng"));
}

#[test]
fn g31_24_a_link_to_a_chat_is_pressed_and_every_line_can_be_gone_to() {
    let to = |url: &str| target_of(url);
    assert_eq!(
        to("ahw:chat/1000-000/4"),
        Some(Target::Chat("1000-000".into(), 4))
    );
    assert_eq!(to("ahw:chat/../4"), None);
    assert_eq!(to("ahw:other"), None);
    let h =
        draw(|| rsx! { markdown::Markdown { text: "Xem [Mẫu báo cáo](ahw:chat/1000-000/4)." } });
    assert!(
        h.contains("data-role=\"md-link\"") && !h.contains("ahw:chat"),
        "{h}"
    );

    let h = draw(|| {
        let lines = vec![
            line(E::User {
                text: "một".into()
            }),
            line(E::Cancelled),
            line(E::User { text: "hai".into() }),
        ];
        rsx! { Transcript { lines, running: true } }
    });
    for n in 0..3 {
        assert!(h.contains(&format!("data-at=\"{n}\"")), "{n}: {h}");
    }
    // The line "Đang trả lời" is no line of the chat.
    assert_eq!(h.matches("data-at=").count(), 3);
}
