//! G19 batch 2b in the window: tests G19-65 to G19-68 of `plan-dot-2b.md`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::assistant::ask;
use ahw_core::assistant::session::{Line, SessionEvent as E};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::markdown::{Markdown, Target, target_of};
use super::{AskCard, Transcript};

const URL: &str = "data:image/png;base64,AAAA";

fn with_pictures() -> Value {
    json!({"questions": [{"title": "Lỗ", "question": "Lỗ nào sai?",
    "image": {"file": "1-ask-0.png", "alt": "Tấm có hai lỗ", "source": "tam.pdf, trang 2"},
    "options": [
        {"label": "Lỗ trái", "image": {"file": "1-ask-1.svg", "alt": "Khoanh lỗ trái",
            "source": "Hình minh hoạ"}},
        {"label": "Lỗ phải", "image": {"error": "không thấy tệp", "alt": "Khoanh lỗ phải"}}
    ]}]})
}

fn pictures() -> BTreeMap<String, Arc<str>> {
    ["1-ask-0.png", "1-ask-1.svg"]
        .into_iter()
        .map(|n| (n.to_owned(), Arc::from(URL)))
        .collect()
}

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn g19_65_the_card_shows_the_pictures_and_a_picture_is_not_part_of_the_choice() {
    fn app() -> Element {
        let questions = ask::parse(&with_pictures()).unwrap();
        rsx! { AskCard { id: "a/k".to_owned(), questions, pictures: pictures(), on_decide: |_| {} } }
    }
    let h = render(app);
    for part in [
        "alt=\"Tấm có hai lỗ\"",
        "alt=\"Khoanh lỗ trái\"",
        "tam.pdf, trang 2",
        "Hình minh hoạ",
        "không thấy tệp",
        "Khoanh lỗ phải",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    // The question's picture is above the options.
    assert!(
        h.find("Tấm có hai lỗ").unwrap() < h.find("ask-option").unwrap(),
        "{h}"
    );
    // No picture is inside the label that picks an answer.
    for label in h.split("<label").skip(1) {
        let inside = &label[..label.find("</label>").unwrap()];
        assert!(!inside.contains("<img"), "{inside}");
    }
    assert!(
        !h.contains("<svg id"),
        "an svg is only shown through img: {h}"
    );
    assert_eq!(h.matches("data-role=\"picture-open\"").count(), 2, "{h}");
    assert!(crate::a11y::unnamed_controls(&h).is_empty(), "{h}");
}

fn line(event: E) -> Line {
    Line { time_ms: 1, event }
}

#[test]
fn g19_66_the_timeline_shows_the_pictures_of_a_question_again() {
    fn app() -> Element {
        let lines = vec![
            line(E::ToolCall {
                id: "q".into(),
                tool: "ask_user".into(),
                args: with_pictures(),
                level: "read".into(),
            }),
            line(E::AskPictures {
                id: "q".into(),
                questions: with_pictures()["questions"].clone(),
            }),
            line(E::ToolResult {
                id: "q".into(),
                ok: true,
                summary: "Lỗ: Lỗ trái".into(),
            }),
        ];
        rsx! { Transcript { lines, pictures: pictures() } }
    }
    let h = render(app);
    for part in [
        "alt=\"Tấm có hai lỗ\"",
        "alt=\"Khoanh lỗ trái\"",
        "tam.pdf, trang 2",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
}

const REPLY: &str = "# Kết quả\n\nĐã **sửa** tệp ve_tam_moi.py, *xong*.\n\n\
- một `a_b`\n- hai\n\n1. đầu\n2. sau\n\n```python\nif a < b:\n    print(\"**\")\n```\n\n\
<img src=x onerror=alert(1)>\n\n[trang](https://x.test/a) [xấu](javascript:alert(1))";

#[test]
fn g19_67_markdown_of_a_reply_is_drawn_and_html_stays_text() {
    fn app() -> Element {
        rsx! { Markdown { text: REPLY.to_owned() } }
    }
    let h = render(app);
    for tag in [
        "<h3", "<strong", "<em", "<ul", "<ol", "<li", "<code", "<pre",
    ] {
        assert!(h.contains(tag), "{tag}: {h}");
    }
    assert!(h.contains("ve_tam_moi.py"), "{h}");
    assert!(h.contains("a_b"), "{h}");
    assert!(!h.contains("**sửa**") && !h.contains("# Kết quả"), "{h}");
    // Inside a code block nothing is markup.
    assert!(h.contains("**"), "{h}");
    assert!(!h.contains("<img") && !h.contains("<a "), "{h}");
    assert_eq!(h.matches("data-role=\"md-link\"").count(), 1, "{h}");
    assert!(h.contains("javascript:alert"), "the target is shown: {h}");

    fn timeline() -> Element {
        let lines = vec![line(E::Assistant {
            text: "**đậm**".into(),
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
        })];
        rsx! { Transcript { lines } }
    }
    let h = render(timeline);
    assert!(h.contains("<strong") && !h.contains("**"), "{h}");
}

#[test]
fn g19_68_only_https_and_file_links_open() {
    assert_eq!(
        target_of("https://x.test/a"),
        Some(Target::Web("https://x.test/a".into()))
    );
    let file = if cfg!(windows) {
        ("file:///C:/a%20b/v%E1%BA%BD.pdf", "C:/a b/vẽ.pdf")
    } else {
        ("file:///tmp/a%20b/v%E1%BA%BD.pdf", "/tmp/a b/vẽ.pdf")
    };
    assert_eq!(target_of(file.0), Some(Target::File(PathBuf::from(file.1))));
    for no in [
        "http://x.test",
        "javascript:alert(1)",
        "data:text/html,x",
        "ve_tam.py",
        "C:/a.exe",
        "file://server/share/a.txt",
        "file:////server/share/a.txt",
        "file:///%5C%5Cserver/a.txt",
        "https://",
    ] {
        assert_eq!(target_of(no), None, "{no}");
    }
}
