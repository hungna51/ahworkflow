//! G19 wave 1 in the window: tests G19-11 to G19-19 of `plan-dot-1.md`.

use super::composer::{MenuKind, chosen, menu_of};
use super::panel::{AssistantState, waiting_of};
use super::question::{Act, AskDraft};
use super::queue::{Attach, AttachData, attach_pasted, attach_path, mention_files};
use super::tests::{
    KEY, Rig, braced, call, gated, line, multi_box, rig, rig_with, say, until, view, wait,
};
use super::*;
use crate::bell::{AssistantWaiting, Bell, BellMenu};
use crate::shell::{AiButton, Shell};
use ahw_core::ai::models::{ModelOptions, Models};
use ahw_core::ai::provider::{ImagePart, Message, ProviderError, Request, Response};
use ahw_core::assistant::ask::Question;
use ahw_core::assistant::pool::ChatCard;
use ahw_core::settings::Theme;
use serde_json::json;

fn four_questions() -> Value {
    let q = |title: &str, multi: bool| {
        json!({"title": title, "question": format!("{title}?"), "multi": multi, "options": [
            {"label": format!("{title} một"), "description": "mô tả một"},
            {"label": format!("{title} hai")}]})
    };
    json!({"questions": [q("Vị trí", false), q("Khi lỗi", false), q("Kiểm gì", true), q("Tên", false)]})
}

fn questions() -> Vec<Question> {
    ask::parse(&four_questions()).unwrap()
}

/// The pending question card of the rig's turn.
fn asked(r: &Rig) -> ChatCard {
    until("the question card", || !r.assistant.pending().is_empty());
    r.assistant.pending_cards().remove(0)
}

fn result_of(r: &Rig, chat: &str) -> (bool, String) {
    (r.assistant.lines(chat).into_iter())
        .find_map(|l| match l.event {
            E::ToolResult { ok, summary, .. } => Some((ok, summary)),
            _ => None,
        })
        .expect("a result")
}

/// The opening tag of the first element with `data-role="<role>"`.
fn tag<'a>(html: &'a str, role: &str) -> &'a str {
    let at = html
        .find(&format!("data-role=\"{role}\""))
        .unwrap_or_else(|| panic!("no {role}: {html}"));
    let start = html[..at].rfind('<').unwrap();
    &html[start..at + html[at..].find('>').unwrap()]
}

fn title_bar(ai: Option<AiButton>) -> String {
    #[component]
    fn Frame(ai: Option<AiButton>) -> Element {
        rsx! { Shell { theme: Theme::Dark, assistant: ai, "x" } }
    }
    let mut dom = VirtualDom::new_with_props(Frame, FrameProps { ai });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn ai(open: bool, running: usize, waiting: bool) -> Option<AiButton> {
    Some(AiButton {
        open,
        running,
        waiting,
    })
}

#[test]
fn g19_11_the_title_button_sits_between_files_and_the_bell_and_says_its_state() {
    let h = title_bar(ai(true, 0, false));
    let at = |role: &str| h.find(&format!("data-role=\"{role}\"")).unwrap();
    assert!(at("files-toggle") < at("assistant-toggle") && at("assistant-toggle") < at("bell"));
    let lit = tag(&h, "assistant-toggle");
    assert!(lit.contains("aria-label=\"Trợ lý\"") && lit.contains("aria-pressed=\"true\""));
    assert!(lit.contains("bg-[var(--hover-bg)] text-[var(--text)]") && lit.contains("h-8 w-8"));
    assert!(!h.contains("assistant-badge"));
    let off = title_bar(ai(false, 2, false));
    assert!(tag(&off, "assistant-toggle").contains("aria-label=\"Trợ lý, đang chạy\""));
    assert!(tag(&off, "assistant-toggle").contains("aria-pressed=\"false\""));
    assert!(off.contains("assistant-badge") && off.contains(">2<"));
    let waits = title_bar(ai(false, 2, true));
    assert!(waits.contains("Trợ lý, đang chờ bạn") && waits.contains(">!<"));
    // Switched off in Settings: no button.
    assert!(!title_bar(None).contains("assistant-toggle"));
}

/// The state of a window over the rig, and what is read from it.
fn state_of(r: &Rig) -> (VirtualDom, AssistantState) {
    #[derive(Clone, PartialEq, Props)]
    struct P {
        a: Arc<Assistant>,
        out: Arc2,
    }
    #[derive(Clone)]
    struct Arc2(std::rc::Rc<std::cell::Cell<Option<AssistantState>>>);
    impl PartialEq for Arc2 {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }
    fn host(p: P) -> Element {
        use_context_provider(|| {
            let (_tx, rx) = std::sync::mpsc::channel::<PathBuf>();
            AssistantCtx {
                assistant: p.a.clone(),
                opened: Arc::new(Mutex::new(rx)),
            }
        });
        let state = use_assistant(use_callback(|_: PathBuf| {}));
        p.out.0.set(Some(state));
        rsx! { panel::AssistantPanel { state, workflow: "wf".to_owned(), on_add_model: |_| {} } }
    }
    let out = Arc2(std::rc::Rc::default());
    let mut dom = VirtualDom::new_with_props(
        host,
        P {
            a: r.assistant.clone(),
            out: out.clone(),
        },
    );
    dom.rebuild_in_place();
    let state = out.0.get().expect("the state");
    (dom, state)
}

#[test]
fn g19_12_the_panel_keeps_whether_it_shows_and_how_wide_never_under_320() {
    let r = rig(vec![]);
    let a = &r.assistant;
    let s = a.settings();
    assert!(
        s.panel_open && s.panel_width == 420,
        "the first run shows it"
    );
    assert_eq!(a.save_panel(None, Some(100)).unwrap().panel_width, 320);
    a.save_panel(Some(false), Some(500)).unwrap();
    let s = a.settings();
    assert_eq!((s.panel_open, s.panel_width), (false, 500));
    a.save_panel(Some(true), None).unwrap();
    // The panel of the window draws from the same state.
    let (dom, _) = state_of(&r);
    let h = dioxus_ssr::render(&dom);
    assert!(h.contains("data-role=\"assistant-box\""), "{h}");
}

#[test]
fn g19_13_nothing_in_the_panel_is_wider_than_a_narrow_window() {
    let too_wide = |t: &str| {
        let rest = t.strip_prefix("min-w-").or_else(|| t.strip_prefix("w-"));
        rest.is_some_and(|r| r.starts_with('[') || r.parse::<u32>().is_ok_and(|n| n >= 64))
    };
    let mut h = full_box();
    h.push_str(&{
        #[component]
        fn Frame() -> Element {
            rsx! { AskCard { id: "a/k".to_owned(), questions: questions(), on_decide: |_| {} } }
        }
        let mut dom = VirtualDom::new(Frame);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    });
    for token in h.split(['"', ' ']) {
        assert!(!too_wide(token), "{token} is wider than a 375 px window");
    }
    assert!(!h.contains("width:"), "no fixed width in the panel: {h}");
    assert!(crate::a11y::unnamed_controls(&h).is_empty(), "{h}");
}

/// The panel with everything it can show at once.
fn full_box() -> String {
    #[component]
    fn Frame() -> Element {
        let long = "một-tên-rất-dài-không-có-chỗ-ngắt-để-thử-cửa-sổ-hẹp.txt".to_owned();
        rsx! {
            ChatBox {
                view: BoxView { list_open: true, input: "x".into(), ..view(vec![], true, vec![]) },
                multi: None,
                queued: vec![(1, long.clone())],
                chips: vec![long.clone()],
                menu: Menu { kind: MenuKind::At, items: vec![(long.clone(), String::new())] },
                models: vec![("m1".to_owned(), long.clone())],
                model: "m1".to_owned(),
                model_open: true,
                on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                on_undo: |_| {}, on_close: |_| {},
            }
        }
    }
    let mut dom = VirtualDom::new(Frame);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn g19_14_the_bell_has_a_line_for_a_chat_that_waits_and_opens_that_chat() {
    let r = rig(vec![call("c1", "purge", json!({"days": 7})), say("xong")]);
    let id = r.assistant.new_chat().unwrap();
    r.assistant.post(&id, "dọn dẹp", &[], "wf").unwrap();
    let card = asked(&r);
    let waiting = waiting_of(&[card.clone(), card.clone()]);
    assert_eq!(waiting.len(), 1, "one line per chat");
    assert_eq!(waiting[0].chat, id);
    assert!(waiting[0].what.starts_with("Xin phép: "), "{waiting:?}");

    #[component]
    fn Frame(waiting: Vec<AssistantWaiting>) -> Element {
        rsx! { BellMenu { bell: Bell::default(), waiting, expanded: true } }
    }
    let mut dom = VirtualDom::new_with_props(Frame, FrameProps { waiting });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    assert!(
        h.contains("Trợ lý đang chờ bạn") && h.contains("Xin phép: "),
        "{h}"
    );
    assert!(
        tag(&h, "bell").contains("aria-label=\"Thông báo, 1 "),
        "{h}"
    );
    assert!(!h.contains("bell-empty"));

    // The click opens that chat and shows the panel; nothing did by itself.
    r.assistant.save_panel(Some(false), None).unwrap();
    let ctx_a = r.assistant.clone();
    let (dom, state) = state_of(&r);
    dom.in_scope(ScopeId::APP, || {
        assert!(!state.shown());
        let (_tx, rx) = std::sync::mpsc::channel::<PathBuf>();
        let ctx = AssistantCtx {
            assistant: ctx_a.clone(),
            opened: Arc::new(Mutex::new(rx)),
        };
        state.open_chat(id.clone());
        state.show(&ctx, true);
        assert!(state.shown());
    });
    assert!(r.assistant.settings().panel_open);
    r.assistant.decide(&card.card.id, Decision::Deny);
    wait(&r.assistant);
}

#[test]
fn g19_15_the_question_card_has_tabs_numbers_another_answer_and_keys() {
    let qs = questions();
    let mut d = AskDraft::default();
    assert_eq!(d.button_words(&qs), "Câu tiếp");
    assert!(!d.done(&qs, 0));
    // Number keys pick; one of them only, unless the question takes several.
    d.key(&qs, "2");
    d.key(&qs, "1");
    assert_eq!(d.picked[0], [0]);
    d.key(&qs, "9");
    assert_eq!(d.picked[0], [0], "there is no ninth option");
    assert_eq!(d.next(&qs), Act::Stay);
    // "Khác" counts once something is typed.
    d.key(&qs, "3");
    assert!(!d.done(&qs, 1));
    d.set_other(&qs, "  để tôi xem ".into());
    assert!(d.done(&qs, 1));
    d.next(&qs);
    d.key(&qs, "1");
    d.key(&qs, "2");
    assert_eq!(d.picked[2], [0, 1], "several");
    d.at = 3;
    assert_eq!(d.button_words(&qs), "Tới câu chưa trả lời");
    d.at = 0;
    d.picked[0].clear();
    d.at = 3;
    assert_eq!(d.next(&qs), Act::Stay);
    assert_eq!(d.at, 0, "goes to the question left out");
    d.key(&qs, "1");
    d.at = 3;
    d.key(&qs, "2");
    assert_eq!(d.button_words(&qs), "Gửi câu trả lời");
    let Act::Send(answers) = d.next(&qs) else {
        panic!("not sent")
    };
    assert_eq!(
        answers,
        vec![
            vec!["Vị trí một".to_owned()],
            vec!["để tôi xem".to_owned()],
            vec!["Kiểm gì một".to_owned(), "Kiểm gì hai".to_owned()],
            vec!["Tên hai".to_owned()],
        ]
    );
    assert_eq!(d.key(&qs, "Escape"), Act::Cancel);

    // Through a real turn: the card of the chat on screen, the timeline line, the answer.
    let r = rig(vec![call("c1", ASK_USER, four_questions()), say("rõ rồi")]);
    let id = r.assistant.new_chat().unwrap();
    r.assistant.post(&id, "thêm bước", &[], "wf").unwrap();
    let card = asked(&r);
    assert_eq!(card.card.tool, ASK_USER);
    assert!(
        waiting_of(std::slice::from_ref(&card))[0]
            .what
            .starts_with("Có 4 câu hỏi: ")
    );
    let multi = |current: &str| {
        multi_box(
            BoxView {
                current: Some(current.to_owned()),
                ..view(r.assistant.lines(&id), true, vec![])
            },
            MultiView {
                chats: r.assistant.chats(),
                drafts: vec![],
                cards: vec![card.clone()],
            },
        )
    };
    let h = multi(&id);
    assert_eq!(h.matches("data-role=\"ask-tab\"").count(), 4);
    assert_eq!(
        h.matches("data-role=\"ask-option\"").count(),
        3,
        "two and Khác"
    );
    for part in [
        "○ Vị trí",
        "Khác",
        "mô tả một",
        "Phím số để chọn, Esc để hủy",
        "Câu tiếp",
        "4 câu hỏi, đang chờ bạn",
        "type=\"radio\"",
        "ask-fold",
        "ask-cancel",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
    assert!(!h.contains("confirm-card"));
    let elsewhere = multi("another");
    assert!(elsewhere.contains("ask-elsewhere") && !elsewhere.contains("ask-card"));
    assert!(
        r.assistant
            .decide_in(&card.chat, &card.card.id, Decision::Answer(answers))
    );
    wait(&r.assistant);
    let (ok, summary) = result_of(&r, &id);
    assert!(ok && summary.contains("Khi lỗi: để tôi xem"), "{summary}");
    let h = render(r.assistant.lines(&id));
    assert!(h.contains("Đã trả lời 4 câu hỏi"), "{h}");
}

#[test]
fn g19_15_closing_the_card_is_a_no() {
    let r = rig(vec![call("c1", ASK_USER, four_questions()), say("thôi")]);
    let id = r.assistant.new_chat().unwrap();
    r.assistant.post(&id, "hỏi tôi", &[], "wf").unwrap();
    let card = asked(&r);
    r.assistant
        .decide_in(&card.chat, &card.card.id, Decision::Deny);
    wait(&r.assistant);
    assert!(!result_of(&r, &id).0);
    assert!(render(r.assistant.lines(&id)).contains("Đã hủy 4 câu hỏi"));
}

fn render(lines: Vec<Line>) -> String {
    #[component]
    fn Frame(lines: Vec<Line>) -> Element {
        rsx! { Transcript { lines } }
    }
    let mut dom = VirtualDom::new_with_props(Frame, FrameProps { lines });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn said(r: &Rig, id: &str) -> Vec<String> {
    (r.assistant.lines(id).into_iter())
        .filter_map(|l| match l.event {
            E::User { text } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn g19_16_messages_queue_while_a_chat_runs_can_be_dropped_and_go_in_turn() {
    let (r, gate) = gated();
    let a = &r.assistant;
    let ids: Vec<String> = (0..4).map(|_| a.new_chat().unwrap()).collect();
    assert!(a.post(&ids[0], "một", &[], "wf").unwrap(), "starts");
    assert!(!a.post(&ids[0], "hai", &[], "wf").unwrap(), "waits");
    assert!(!a.post(&ids[0], "ba", &[], "wf").unwrap());
    assert!(!a.post(&ids[0], "bốn", &[], "wf").unwrap());
    // All three places taken: the fourth chat waits too.
    assert!(a.post(&ids[1], "x", &[], "wf").unwrap());
    assert!(a.post(&ids[2], "y", &[], "wf").unwrap());
    assert!(!a.post(&ids[3], "chờ chỗ", &[], "wf").unwrap());
    assert!(a.lines(&ids[3]).is_empty());
    let waits = a.queued(&ids[0]);
    assert_eq!(
        waits.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(),
        ["hai", "ba", "bốn"]
    );
    let h = {
        #[component]
        fn Frame(queued: Vec<(u64, String)>) -> Element {
            rsx! {
                ChatBox {
                    view: view(vec![], true, vec![]), multi: None, queued,
                    on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                    on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                    on_undo: |_| {}, on_close: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(
            Frame,
            FrameProps {
                queued: waits.clone(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    };
    assert_eq!(h.matches("data-role=\"queued-drop\"").count(), 3);
    assert!(
        h.contains("Xếp hàng:") && h.contains("Gõ tiếp, tin sẽ xếp hàng"),
        "{h}"
    );
    assert!(
        h.contains("assistant-stop") && !h.contains("assistant-send"),
        "nothing typed"
    );
    a.drop_queued(&ids[0], waits[1].0);
    assert!(!a.pump(), "nothing is free yet");
    // Stop ends the turn; the next message then goes.
    assert!(a.stop(&ids[0]));
    gate.open();
    until("everything sent", || {
        a.pump();
        a.queued(&ids[0]).is_empty() && a.queued(&ids[3]).is_empty() && a.active().is_empty()
    });
    assert_eq!(said(&r, &ids[0]), ["một", "hai", "bốn"]);
    assert_eq!(said(&r, &ids[3]), ["chờ chỗ"]);
    // With text in the box while it runs, send is there and queues.
    let h = {
        #[component]
        fn Frame() -> Element {
            rsx! {
                ChatBox {
                    view: BoxView { input: "nữa".into(), ..view(vec![], true, vec![]) }, multi: None,
                    on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                    on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                    on_undo: |_| {}, on_close: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Frame);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    };
    assert!(h.contains("assistant-send") && h.contains("assistant-stop"));
}

/// Keeps what the model was sent.
struct Spy(Sent);

impl Provider for Spy {
    fn complete(&self, req: &Request) -> Result<Response, ProviderError> {
        lock(&self.0).push((req.system.clone(), req.messages.clone()));
        Ok(say("ừ"))
    }
}

type Sent = Arc<Mutex<Vec<(String, Vec<Message>)>>>;

fn spied() -> (Rig, Sent) {
    let sent = Sent::default();
    let out = sent.clone();
    let spy = Arc::new(Spy(sent));
    (
        rig_with(Arc::new(move |_| Ok(spy.clone() as Arc<dyn Provider>))),
        out,
    )
}

#[test]
fn g19_17_slash_lists_the_skills_and_turns_one_on_for_that_message() {
    let (r, sent) = spied();
    let a = &r.assistant;
    let skill = r.dir.path().join("assistant").join("skills").join("ve-dxf");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\ndescription: vẽ DXF\n---\nLUẬT VẼ DXF RIÊNG",
    )
    .unwrap();
    assert_eq!(a.skills(), [("ve-dxf".to_owned(), "vẽ DXF".to_owned())]);
    assert_eq!(menu_of("/ve"), Some((MenuKind::Slash, "ve")));
    assert_eq!(menu_of("xem /ve"), None);
    assert_eq!(chosen("/ve", MenuKind::Slash, "ve-dxf"), "/ve-dxf ");
    assert_eq!(chosen("tấm 3", MenuKind::Slash, "ve-dxf"), "/ve-dxf tấm 3");
    let id = a.new_chat().unwrap();
    for text in ["/ve-dxf tấm 3", "tiếp"] {
        a.post(&id, text, &[], "wf").unwrap();
        wait(a);
    }
    let sent = lock(&sent);
    assert!(sent[0].0.contains("LUẬT VẼ DXF RIÊNG"), "on for this turn");
    assert!(
        !sent[1].0.contains("LUẬT VẼ DXF RIÊNG"),
        "and only this one"
    );
    assert!(a.settings().skills.is_empty(), "Settings is as it was");
}

#[test]
fn g19_17_at_lists_text_files_and_never_keys_or_settings() {
    let r = rig(vec![]);
    let data = r.dir.path();
    let write = |rel: &str| {
        let p = data.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    };
    for rel in [
        "notes.md",
        "workflows/wf/ve_tam.py",
        "workflows/other/a.txt",
        "assistant/settings.json",
        "api-key.txt",
        "secrets/a.txt",
        ".env",
        "anh.png",
    ] {
        write(rel);
    }
    let all = r.assistant.mentions("wf", "");
    assert_eq!(
        all[0], "workflows/wf/ve_tam.py",
        "the workflow on screen first: {all:?}"
    );
    assert!(
        all.contains(&"notes.md".to_owned()) && all.contains(&"workflows/other/a.txt".to_owned())
    );
    for hidden in ["key", "secret", "settings", ".env", "models.json", "png"] {
        assert!(!all.iter().any(|p| p.contains(hidden)), "{hidden}: {all:?}");
    }
    assert_eq!(all.iter().filter(|p| p.ends_with("ve_tam.py")).count(), 1);
    assert_eq!(mention_files(data, "wf", "NOTE"), ["notes.md"]);
    for i in 0..60 {
        write(&format!("many/{i}.txt"));
    }
    assert_eq!(r.assistant.mentions("wf", "").len(), 30, "capped");
    assert_eq!(menu_of("xem @ve"), Some((MenuKind::At, "ve")));
    assert_eq!(menu_of("a@b"), None);
    assert_eq!(
        chosen("xem @ve", MenuKind::At, "notes.md"),
        "xem @notes.md "
    );
}

#[test]
fn g19_17_pictures_need_a_model_that_reads_them_and_other_files_are_copied() {
    let (r, sent) = spied();
    let a = &r.assistant;
    let picture = attach_pasted("image/png", ahw_core::files::base64(b"PNG")).unwrap();
    assert!(attach_pasted("text/html", String::new()).is_err());
    let big = vec![0u8; 5 * 1024 * 1024 + 1];
    assert!(attach_pasted("image/png", ahw_core::files::base64(&big)).is_err());
    let notes = r.dir.path().join("so-lieu.csv");
    std::fs::write(&notes, "a;b").unwrap();
    let file = attach_path(&notes).unwrap();
    assert!(matches!(file.data, AttachData::File(_)));

    let id = a.new_chat().unwrap();
    let both: Vec<Attach> = vec![picture, file];
    let e = a.post(&id, "xem ảnh", &both, "wf").unwrap_err();
    assert_eq!(e, "Model này không đọc được ảnh");
    assert!(a.lines(&id).is_empty() && a.queued(&id).is_empty());

    Models::open(r.dir.path().join("models.json"))
        .save_options(&BTreeMap::from([(
            "m1".to_owned(),
            ModelOptions {
                input_image: true,
                ..ModelOptions::default()
            },
        )]))
        .unwrap();
    assert!(a.post(&id, "xem ảnh", &both, "wf").unwrap());
    wait(a);
    let path = format!("assistant/sessions/{id}/files/so-lieu.csv");
    assert!(r.dir.path().join(&path).is_file());
    assert_eq!(said(&r, &id), [format!("xem ảnh\n[Tệp đính kèm: {path}]")]);
    let sent = lock(&sent);
    assert!(sent[0].1.iter().any(|m| matches!(
        m,
        Message::UserParts { images, .. } if images.len() == 1
            && matches!(&images[0], ImagePart { media_type, .. } if media_type == "image/png")
    )));
    let h = render(a.lines(&id));
    assert!(h.contains("1 ảnh đính kèm"), "{h}");
}

#[test]
fn g19_18_the_foot_of_the_panel_adds_up_the_chat() {
    let answer = |tokens_in, cost| {
        line(E::Assistant {
            text: "x".into(),
            tokens_in,
            tokens_out: 10,
            cost,
        })
    };
    let lines = vec![
        answer(4000, 0.01),
        answer(100, 0.002),
        line(E::Summary {
            upto: 0,
            text: "tóm".into(),
            tokens_in: 80,
            tokens_out: 10,
            cost: 0.0003,
        }),
    ];
    assert_eq!(thousands(4210), "4.210");
    assert_eq!(thousands(61_300), "61.300");
    assert_eq!(thousands(7), "7");
    let h = super::tests::render_box(view(lines, false, vec![]));
    assert!(h.contains("Chi phí $0.0123 · 4.210 token"), "{h}");
    // A key in a queued message is masked like everywhere else.
    let (r, gate) = gated();
    let id = r.assistant.new_chat().unwrap();
    r.assistant.post(&id, "một", &[], "wf").unwrap();
    r.assistant.post(&id, KEY, &[], "wf").unwrap();
    assert_eq!(r.assistant.queued(&id)[0].1, "***");
    r.assistant.drop_queued(&id, r.assistant.queued(&id)[0].0);
    gate.open();
    wait(&r.assistant);
}

#[test]
fn g19_19_no_bubble_is_left_and_the_new_files_keep_the_lint() {
    let sources = [
        include_str!("../assistant.rs"),
        include_str!("composer.rs"),
        include_str!("panel.rs"),
        include_str!("question.rs"),
        include_str!("queue.rs"),
        include_str!("timeline.rs"),
        include_str!("../main.rs"),
        include_str!("../shell.rs"),
    ];
    let code = |s: &'static str| &s[..s.find("#[cfg(test)]\nmod ").unwrap_or(s.len())];
    for src in sources {
        assert!(!code(src).contains("Bubble {") && !code(src).contains("assistant-bubble"));
    }
    for src in &sources[..6] {
        let code = code(src);
        for (i, part) in code.split("button {").enumerate().skip(1) {
            let body = braced(part);
            assert!(body.contains("onclick"), "button {i} does nothing: {body}");
        }
        for (n, line) in code.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for lit in line.split('"').skip(1).step_by(2) {
                assert!(
                    !lit.chars().any(|c| !c.is_ascii() && c.is_alphabetic()),
                    "line {}: \"{lit}\" belongs in strings.rs",
                    n + 1
                );
            }
        }
    }
}

#[test]
fn g19_a_card_of_one_question_says_send_before_anything_is_picked() {
    let qs = vec![questions().remove(0)];
    let d = AskDraft::default();
    assert!(!d.done(&qs, 0));
    assert_eq!(d.button_words(&qs), "Gửi câu trả lời");
}
