//! G19 wave 2 in the window: tests G19-41 to G19-49 of `plan-dot-2.md`, and the two fixes of
//! the review of wave 1. No real `claude` runs: the finder and the process are fakes.

use std::collections::VecDeque;
use std::time::Duration;

use super::claude::{self, Status, absolute_paths, now_ms};
use super::claude_ui::{Extra, Pop, Switch};
use super::composer::MenuKind;
use super::later::{Later, LaterAct};
use super::panel::fill;
use super::queue::Picked;
use super::tests::{Rig, line, multi_box, rig, say, view, wait};
use super::words::readable;
use super::*;
use ahw_core::assistant::engines::{Limit, Model};
use ahw_core::assistant::rest::Job;
use ahw_core::assistant::session::Sessions;
use ahw_core::claude::warm::Heat;
use ahw_core::claude::{Cli, Mode, Pipe};
use serde_json::json;

/// What the fake Claude Code saw: the command line of each process and each line sent to it.
#[derive(Default)]
struct Seen {
    args: Mutex<Vec<Vec<String>>>,
    sent: Mutex<Vec<Value>>,
}

struct FakeCli(Arc<Seen>);

struct FakePipe(Arc<Seen>, VecDeque<String>);

impl Cli for FakeCli {
    fn open(&self, args: &[String], _: &Path) -> Result<Box<dyn Pipe>, String> {
        lock(&self.0.args).push(args.to_vec());
        Ok(Box::new(FakePipe(self.0.clone(), VecDeque::new())))
    }
}

impl Pipe for FakePipe {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        lock(&self.0.sent).push(v.clone());
        if v["request"]["subtype"] == "initialize" {
            self.1.push_back(
                json!({"type": "control_response", "response": {"subtype": "success", "request_id": v["request_id"]}})
                    .to_string(),
            );
        }
        // A turn that works until it is written to: what came later is read at once.
        let text = v["message"]["content"].as_array().and_then(|c| c.last());
        let text = text.and_then(|t| t["text"].as_str()).unwrap_or("");
        if v["type"] == "user" && text == "làm lâu" {
            self.1.push_back(
                json!({"type": "system", "subtype": "init", "session_id": "s1"}).to_string(),
            );
            return Ok(());
        }
        if v["request"]["subtype"] == "stop_task" {
            for out in [
                json!({"type": "system", "subtype": "task_notification", "task_id": "b1", "status": "stopped"}),
                json!({"type": "system", "subtype": "background_tasks_changed", "tasks": []}),
            ] {
                self.1.push_back(out.to_string());
            }
        }
        // Its answer comes while the build goes on.
        if v["type"] == "user" && text == "build nền" {
            self.1.push_back(
                json!({"type": "system", "subtype": "background_tasks_changed",
                    "tasks": [{"task_id": "b1", "task_type": "local_bash", "description": "Build app"}]})
                .to_string(),
            );
        }
        if v["type"] == "user" {
            if v["uuid"].is_string() {
                self.1.push_back(
                    json!({"type": "command_lifecycle", "command_uuid": v["uuid"], "state": "started"}).to_string(),
                );
            }
            for out in [
                json!({"type": "system", "subtype": "init", "session_id": "s1", "slash_commands": ["compact", "ohta-ve"]}),
                json!({"type": "assistant", "parent_tool_use_id": null, "message": {"content": [{"type": "text", "text": "Xong."}]}}),
                json!({"type": "result", "session_id": "s1", "is_error": false, "result": "Xong.", "total_cost_usd": 0.42,
                    "usage": {"input_tokens": 100, "output_tokens": 20, "cache_read_input_tokens": 50,
                        "cache_creation": {"ephemeral_1h_input_tokens": 10}}}),
            ] {
                self.1.push_back(out.to_string());
            }
        }
        Ok(())
    }

    fn recv(&mut self, _: Duration) -> Result<Option<String>, String> {
        Ok(self.1.pop_front())
    }
}

fn found(status: Status) -> (claude::Look, Arc<Seen>, claude::Open) {
    let seen = Arc::new(Seen::default());
    let cli = seen.clone();
    let open: claude::Open = Arc::new(move |_| Arc::new(FakeCli(cli.clone())) as Arc<dyn Cli>);
    (Arc::new(move || status.clone()), seen, open)
}

fn ready() -> Status {
    Status::Ready {
        program: "claude.exe".into(),
        version: "2.1.337".into(),
    }
}

/// A rig with a fake Claude Code installed.
fn with_claude() -> (Rig, Arc<Seen>) {
    let r = rig(vec![say("từ model AHW"), say("từ model AHW")]);
    let (look, seen, open) = found(ready());
    r.assistant.claude().fake(look, open);
    r.assistant.claude().check();
    (r, seen)
}

/// One finished turn of a new chat on the chosen engine.
fn turn(r: &Rig, text: &str) -> String {
    let id = r.assistant.new_chat().unwrap();
    assert!(r.assistant.post(&id, text, &[], "wf").unwrap());
    wait(&r.assistant);
    id
}

fn extra_of(r: &Rig, chat: &str) -> Extra {
    let mut x = Extra::default();
    fill(&r.assistant, &mut x, chat, "wf", &[chat.to_owned()]);
    x
}

/// The whole box with `extra`, the model and the lists of the composer.
fn boxed(extra: Extra, model: &str, model_open: bool) -> String {
    #[component]
    fn Frame(extra: Extra, model: String, model_open: bool) -> Element {
        let chats = vec![ChatInfo {
            id: extra.marks.keys().next().cloned().unwrap_or_default(),
            name: "Một".to_owned(),
            state: ChatState::Idle,
            has_draft: false,
        }];
        let current = Some(chats[0].id.clone());
        rsx! {
            ChatBox {
                view: BoxView { list_open: true, current, ..super::tests::view(vec![], false, vec![]) },
                multi: MultiView { chats, drafts: vec![], cards: vec![] },
                models: vec![("m1".to_owned(), "M1".to_owned())],
                model,
                model_open,
                extra,
                on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                on_undo: |_| {}, on_close: |_| {},
            }
        }
    }
    let mut dom = VirtualDom::new_with_props(
        Frame,
        FrameProps {
            extra,
            model: model.to_owned(),
            model_open,
        },
    );
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn named(h: &str) {
    assert!(
        crate::a11y::unnamed_controls(h).is_empty(),
        "{:?}",
        crate::a11y::unnamed_controls(h)
    );
}

#[test]
fn g19_41_the_picker_has_a_tab_for_each_engine() {
    let (r, seen) = with_claude();
    let mut x = extra_of(&r, "");
    // Until Claude Code told its list, the four names; its own default is not a choice.
    let h = boxed(x.clone(), "claude:opus", true);
    assert_eq!(h.matches("data-role=\"model-tab\"").count(), 3);
    assert_eq!(h.matches("data-role=\"claude-model\"").count(), 4);
    for name in ["Opus", "Fable", "Sonnet", "Haiku"] {
        assert!(h.contains(name), "{name}");
    }
    assert!(!h.contains("Mặc định"));
    named(&h);
    // Its list, the older versions behind "Model khác".
    let model = |id: &str, name: &str| Model {
        id: id.into(),
        name: name.into(),
        levels: vec!["low".into(), "medium".into(), "max".into()],
        ..Model::default()
    };
    x.engines.claude.models = vec![
        model("default", "Default"),
        model("opus", "Opus 5.6"),
        model("claude-opus-5-5", "Opus 5.5"),
    ];
    let h = boxed(x.clone(), "claude:opus", true);
    assert_eq!(h.matches("data-role=\"claude-model\"").count(), 1);
    assert!(
        h.contains("Opus 5.6 · Vừa") && !h.contains("Opus 5.5"),
        "{h}"
    );
    x.more = true;
    assert!(boxed(x.clone(), "claude:opus", true).contains("Opus 5.5"));
    // Antigravity: the level of the model in use is kept as far as the other one has it.
    x.tab = Some(Tab::Agy);
    x.engines.agy.models = vec![model("gemini-4-neon", "Gemini Neon")];
    let h = boxed(x.clone(), "claude:opus", true);
    assert_eq!(h.matches("data-role=\"agy-model\"").count(), 1);
    // The effort is of the engine in use, not of the tab looked at.
    assert!(!h.contains("data-role=\"effort\""));
    let h = boxed(x.clone(), "agy:gemini-4-neon-max", true);
    assert!(h.contains("Gemini Neon · Tối đa"), "{h}");
    assert!(h.contains("data-role=\"effort\"") && !h.contains("data-role=\"ultracode\""));
    // API: the models of the Model page, or the way to add one.
    x.tab = Some(Tab::Api);
    x.api = vec![];
    let h = boxed(x.clone(), "claude:opus", true);
    assert!(h.contains("Chưa có model API nào.") && h.contains("data-role=\"model-add\""));
    x.api = vec![("m1".into(), "M1".into(), "OpenAI".into())];
    let h = boxed(x, "m1", true);
    assert_eq!(h.matches("data-role=\"model-item\"").count(), 1);
    named(&h);
    // A claude value is saved as it is, and runs without any AHW model.
    assert_eq!(r.assistant.pick("", "claude:opus").unwrap(), Picked::Done);
    assert_eq!(r.assistant.settings().model.as_deref(), Some("claude:opus"));
    std::fs::write(r.dir.path().join("models.json"), "[]").unwrap();
    let id = turn(&r, "chào");
    let lines = r.assistant.lines(&id);
    assert!(
        lines
            .iter()
            .any(|l| matches!(&l.event, E::Assistant { text, .. } if text == "Xong.")),
        "{lines:?}"
    );
    let args = lock(&seen.args)[0].join(" ");
    assert!(args.contains("--model opus"), "{args}");
    // The default has no alias.
    r.assistant.pick("", "claude:").unwrap();
    turn(&r, "nữa");
    assert!(!lock(&seen.args)[1].contains(&"--model".to_owned()));
}

#[test]
fn g19_42_four_modes_auto_first_and_the_choice_is_remembered_with_the_effort() {
    let (r, seen) = with_claude();
    r.assistant.pick("", "claude:").unwrap();
    assert_eq!(r.assistant.settings().claude_mode, Mode::Auto);
    let mut x = extra_of(&r, "");
    x.pop = Some(Pop::Mode);
    let h = boxed(x, "claude:", false);
    assert_eq!(h.matches("data-role=\"mode-item\"").count(), 4);
    for name in ["Hỏi trước", "Tự sửa tệp", "Lập kế hoạch", "Auto"] {
        assert!(h.contains(name), "{name}");
    }
    assert!(h.contains("aria-label=\"Chế độ quyền: Auto\""), "{h}");
    named(&h);
    r.assistant.set_mode(Mode::Plan).unwrap();
    r.assistant.set_effort("high").unwrap();
    let x = extra_of(&r, "");
    assert_eq!((x.mode, x.effort.as_str()), (Mode::Plan, "high"));
    let h = boxed(x, "claude:opus", true);
    assert!(
        h.contains("Opus · Cao") && h.contains("data-role=\"effort\""),
        "{h}"
    );
    turn(&r, "xem");
    let args = lock(&seen.args)[0].join(" ");
    assert!(
        args.contains("--permission-mode plan") && args.contains("--effort high"),
        "{args}"
    );
    // Ultracode goes beside the level.
    r.assistant.set_effort("max+ultracode").unwrap();
    let h = boxed(extra_of(&r, ""), "claude:opus", true);
    assert!(h.contains("Opus · Tối đa") && h.contains("aria-checked=\"true\""));
    turn(&r, "nữa");
    let args = lock(&seen.args)[1].join(" ");
    assert!(
        args.contains("--effort max ") && args.contains(r#"--settings {"ultracode":true}"#),
        "{args}"
    );
    // Nothing of Claude Code shows for an AHW model.
    r.assistant.pick("", "m1").unwrap();
    let h = boxed(extra_of(&r, ""), "m1", true);
    for role in ["assistant-mode", "effort", "folders"] {
        assert!(!h.contains(&format!("data-role=\"{role}\"")), "{role}");
    }
}

#[test]
fn the_ring_the_limits_and_the_stars_show_when_they_have_something_to_say() {
    let (r, _) = with_claude();
    let mut x = extra_of(&r, "");
    assert!(!boxed(x.clone(), "claude:opus", false).contains("data-role=\"quota\""));
    x.engines.claude.limits = vec![Limit {
        session: true,
        used: 91,
        resets: "2020-01-02T03:04:05Z".into(),
        ..Limit::default()
    }];
    let h = boxed(x.clone(), "claude:opus", false);
    assert!(
        h.contains("Hạn mức Claude, đã dùng 91%") && h.contains("var(--err)"),
        "{h}"
    );
    x.pop = Some(Pop::Limits);
    let h = boxed(x.clone(), "claude:opus", false);
    assert!(h.contains("data-role=\"quota-popup\"") && h.contains("Phiên 5 giờ"));
    named(&h);
    // Paid by use, so no limit to show.
    assert!(!boxed(x, "m1", false).contains("data-role=\"quota\""));
    let h = |running| super::tests::render_box(view(vec![], running, vec![]));
    assert!(h(true).contains("data-role=\"orbit\""));
    assert!(!h(false).contains("data-role=\"orbit\""));
}

#[test]
fn g19_43_folders_the_workflows_own_is_there_and_others_are_added_and_removed() {
    let (r, seen) = with_claude();
    r.assistant.pick("", "claude:").unwrap();
    let wf = r.dir.path().join("workflows").join("wf");
    let other = tempfile::tempdir().unwrap();
    r.assistant.add_folder(other.path()).unwrap();
    r.assistant.add_folder(other.path()).unwrap();
    let mut x = extra_of(&r, "");
    assert_eq!(x.folders.len(), 2);
    assert!(x.folders[0].workflow && x.folders[0].path == wf);
    x.pop = Some(Pop::Dirs);
    let h = boxed(x, "claude:", false);
    assert!(h.contains("2 thư mục được phép") && h.contains("Workflow đang mở"));
    // Only the one the user added can be removed.
    assert_eq!(h.matches("data-role=\"folder-drop\"").count(), 1);
    assert!(h.contains("data-role=\"folder-add\""));
    named(&h);
    turn(&r, "xem");
    let args = lock(&seen.args)[0].clone();
    // The workflow folder is where the session runs; the other one is added.
    assert!(
        args.windows(2)
            .any(|w| w[0] == "--add-dir" && w[1] == other.path().display().to_string())
    );
    assert!(!args.iter().any(|a| *a == wf.display().to_string()));
    r.assistant.drop_folder(other.path()).unwrap();
    assert_eq!(extra_of(&r, "").folders.len(), 1);
    // "@file" gets the whole path and its folder is allowed for that turn.
    std::fs::write(r.dir.path().join("ghi chu.txt"), "x").unwrap();
    let (text, dirs) = absolute_paths(
        r.dir.path(),
        "xem @workflows/wf/workflow.json và @ghi chu.txt @khong-co",
    );
    assert!(
        text.contains(&format!("@{}", wf.join("workflow.json").display())),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "@\"{}\"",
            r.dir.path().join("ghi chu.txt").display()
        )),
        "{text}"
    );
    assert!(text.ends_with("@khong-co"), "{text}");
    assert_eq!(dirs, [wf.clone(), r.dir.path().to_path_buf()]);
}

#[test]
fn g19_44_a_diff_sits_folded_under_its_edit_with_added_and_removed_lines() {
    let lines = vec![
        line(E::ToolCall {
            id: "e1".into(),
            tool: "Edit".into(),
            args: json!({"file_path": "ve_tam.py", "old_string": "a", "new_string": "b"}),
            level: "direct".into(),
        }),
        line(E::Diff {
            id: "e1".into(),
            path: "ve_tam.py".into(),
            lines: vec![
                "  41 x".into(),
                "- cũ".into(),
                "+ mới".into(),
                "+ thêm".into(),
            ],
        }),
    ];
    #[component]
    fn Frame(lines: Vec<Line>) -> Element {
        rsx! { Transcript { lines } }
    }
    let mut dom = VirtualDom::new_with_props(Frame, FrameProps { lines });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    assert!(h.contains("Sửa") && h.contains("ve_tam.py"), "{h}");
    assert!(h.contains("thêm 2 dòng, bớt 1 dòng") && h.contains("data-role=\"msg-diff\""));
    assert_eq!(h.matches("data-line=\"add\"").count(), 2);
    assert_eq!(h.matches("data-line=\"del\"").count(), 1);
    assert!(!h.contains("<details open"), "folded: {h}");
    assert!(h.find("msg-tool") < h.find("msg-diff"));
}

#[test]
fn g19_45_changing_engine_in_a_chat_with_messages_asks_and_no_changes_nothing() {
    let (r, seen) = with_claude();
    let a = &r.assistant;
    let id = turn(&r, "chào model");
    assert_eq!(a.chat_engine(&id), Some("ahw"));
    let before = a.lines(&id);
    // Picking the other engine asks; nothing is changed yet.
    assert_eq!(a.pick(&id, "claude:").unwrap(), Picked::Ask);
    assert_eq!(a.settings().model.as_deref(), Some("m1"));
    let x = Extra {
        switching: Some(Switch {
            chat: id.clone(),
            model: "claude:".into(),
            send: false,
        }),
        ..extra_of(&r, &id)
    };
    let h = boxed(x, "m1", false);
    assert!(h.contains("Đổi sang Claude Code?") && h.contains("bản tóm tắt"));
    assert!(h.contains("data-role=\"switch-no\"") && h.contains("data-role=\"switch-yes\""));
    named(&h);
    assert_eq!(a.lines(&id), before);
    // A chat of another engine than the chosen model is never sent to silently.
    a.set_model("claude:").unwrap();
    assert_eq!(a.needs_switch(&id).as_deref(), Some("claude:"));
    let e = a.post(&id, "tiếp", &[], "wf").unwrap_err();
    assert!(e.contains("bộ máy khác"), "{e}");
    assert_eq!(a.lines(&id), before);
    assert!(lock(&seen.args).is_empty());
    // Yes: a summary and the marker are written, and Claude Code gets the summary.
    a.switch(&id, "claude:").unwrap();
    assert_eq!(a.chat_engine(&id), Some("claude"));
    assert!(a.post(&id, "tiếp", &[], "wf").unwrap());
    wait(a);
    let sent = lock(&seen.sent)
        .iter()
        .find(|v| v["type"] == "user")
        .unwrap()
        .to_string();
    assert!(
        sent.contains("chào model") && sent.contains("Tóm tắt"),
        "{sent}"
    );
    // Between two models of one engine nothing asks.
    assert_eq!(a.pick(&id, "claude:opus").unwrap(), Picked::Done);
    assert_eq!(a.pick(&id, "m1").unwrap(), Picked::Ask);
    // An empty chat never asks.
    let empty = a.new_chat().unwrap();
    assert_eq!(a.pick(&empty, "m1").unwrap(), Picked::Done);
}

#[test]
fn g19_46_without_claude_code_the_guidance_shows_and_ahw_models_still_work() {
    let r = rig(vec![say("vẫn chạy")]);
    let a = &r.assistant;
    let (look, seen, open) = found(Status::Missing);
    a.claude().fake(look, open);
    a.claude().check();
    assert_eq!(a.pick("", "claude:opus").unwrap(), Picked::Install);
    assert_eq!(
        a.settings().model.as_deref(),
        Some("m1"),
        "the choice stays"
    );
    let mut x = extra_of(&r, "");
    x.pop = Some(Pop::Guide);
    let h = boxed(x, "m1", false);
    assert!(h.contains("Máy này chưa có Claude Code"), "{h}");
    assert!(h.contains("irm https://claude.ai/install.ps1 | iex") && h.contains("đăng nhập"));
    named(&h);
    let id = turn(&r, "chào");
    assert!(
        a.lines(&id)
            .iter()
            .any(|l| matches!(&l.event, E::Assistant { text, .. } if text == "vẫn chạy"))
    );
    // A saved claude choice says why, and starts nothing.
    a.set_model("claude:").unwrap();
    let id = a.new_chat().unwrap();
    let e = a.post(&id, "x", &[], "wf").unwrap_err();
    assert!(e.contains("chưa có Claude Code"), "{e}");
    assert!(lock(&seen.args).is_empty());
    // Too old says so and how to update.
    let (look, _, open) = found(Status::Old {
        version: "2.0.0".into(),
    });
    a.claude().fake(look, open);
    a.claude().check();
    let h = boxed(extra_of(&r, ""), "claude:", false);
    assert!(
        h.contains("đã cũ: 2.0.0") && h.contains("claude update"),
        "{h}"
    );
}

#[test]
fn g19_47_fire_with_minutes_or_ice_with_words_at_the_head_and_in_the_history() {
    let (r, _) = with_claude();
    let a = &r.assistant;
    a.set_model("claude:").unwrap();
    let id = turn(&r, "chào");
    let x = extra_of(&r, &id);
    assert_eq!(x.mark.map(|m| m.heat), Some(Heat::Hot { left_min: 60 }));
    let h = boxed(x, "claude:", false);
    // The head and the history both say it, in words.
    assert_eq!(h.matches("còn 60 phút").count(), 3, "{h}");
    assert!(h.contains("data-role=\"head-engine\"") && h.contains("data-role=\"chat-engine\""));
    assert!(!h.contains("cold-note"));
    let (tokens, cost) = usage(&a.lines(&id));
    assert_eq!((tokens, cost), (170, 0.42));
    named(&h);
    // Past its life: ice, the reminder above the box.
    let later = now_ms() + 61 * 60_000;
    let mut x = extra_of(&r, &id);
    let cold = a.heat_at(&id, later).unwrap();
    assert_eq!(cold.heat, Heat::Cold);
    x.mark = Some(cold);
    x.marks.insert(id.clone(), cold);
    let h = boxed(x, "claude:", false);
    assert!(
        h.contains("Đã nguội") && h.contains("data-role=\"cold-note\""),
        "{h}"
    );
    assert!(!h.contains("còn "), "{h}");
    // Another model would not read the cache.
    a.set_model("claude:opus").unwrap();
    assert_eq!(a.heat_at(&id, now_ms()).map(|m| m.heat), Some(Heat::Cold));
    // A chat of an AHW model has no icon.
    a.set_model("m1").unwrap();
    let plain = turn(&r, "chào");
    let h = boxed(extra_of(&r, &plain), "m1", false);
    assert!(
        !h.contains("data-role=\"heat\"") && !h.contains("Đã nguội"),
        "{h}"
    );
}

#[test]
fn g19_47_a_figure_claude_code_did_not_give_is_not_guessed() {
    let x = Extra {
        claude: true,
        ..Extra::default()
    };
    let h = boxed(x, "claude:", false);
    assert!(
        h.contains("Chi phí không có số liệu · không có số liệu token"),
        "{h}"
    );
}

#[test]
fn g19_48_keep_warm_is_off_at_first_pings_each_50_minutes_and_has_its_limits() {
    let (r, seen) = with_claude();
    let a = &r.assistant;
    a.set_model("claude:").unwrap();
    let id = turn(&r, "chào");
    assert!(!a.claude().keeping(&id), "off until asked");
    let mut x = extra_of(&r, &id);
    x.pop = Some(Pop::Heat);
    let h = boxed(x, "claude:", false);
    assert!(
        h.contains("Giữ ấm chat này") && h.contains("tối đa 8 giờ"),
        "{h}"
    );
    assert!(!h.contains("checked") && !h.contains("keep-later"), "{h}");
    named(&h);
    a.set_keep(&id, true).unwrap();
    let lines = a.lines(&id);
    let start = now_ms();
    let pings = || {
        lock(&seen.args)
            .iter()
            .filter(|a| a.contains(&"--fork-session".to_owned()))
            .count()
    };
    let min = |m: u64| start + m * 60_000;
    a.warm_tick(min(10));
    assert_eq!(pings(), 0);
    a.warm_tick(min(51));
    assert_eq!(pings(), 1);
    // The ping repeats the session and writes nothing into the chat.
    let args = lock(&seen.args).last().unwrap().join(" ");
    assert!(args.contains("--resume s1"), "{args}");
    assert_eq!(a.lines(&id), lines);
    // It counts as hot after the ping.
    assert!(matches!(
        a.heat_at(&id, min(90)).unwrap().heat,
        Heat::Hot { .. }
    ));
    assert_eq!(a.heat_at(&id, min(120)).unwrap().heat, Heat::Cold);
    // Every 50 minutes, but never past 8 hours from the last real turn.
    for k in 2..=12 {
        a.warm_tick(min(51 * k));
    }
    assert_eq!(pings(), 9);
    // At most `warm_max` chats; the number is from Settings.
    let mut s = a.settings();
    s.warm_max = 1;
    s.save(r.dir.path()).unwrap();
    let second = turn(&r, "hai");
    let e = a.set_keep(&second, true).unwrap_err();
    assert!(e.contains("đủ 1 chat"), "{e}");
    a.set_keep(&id, false).unwrap();
    a.set_keep(&second, true).unwrap();
    // The Settings page saves both numbers.
    use crate::assistant_page::{Change, apply};
    apply(r.dir.path(), Change::WarmHours(99)).unwrap();
    apply(r.dir.path(), Change::WarmMax(3)).unwrap();
    assert_eq!((a.settings().warm_hours, a.settings().warm_max), (24, 3));
}

#[test]
fn g19_48_no_ping_for_a_chat_without_a_turn_since_the_app_started() {
    let (r, seen) = with_claude();
    let a = &r.assistant;
    a.set_model("claude:").unwrap();
    let id = a.new_chat().unwrap();
    let log = Sessions::new(r.dir.path()).open(&id).unwrap();
    let old = now_ms() - 55 * 60_000;
    for e in [
        E::User { text: "cũ".into() },
        E::ClaudeSession {
            session: "s0".into(),
            cwd: r.dir.path().display().to_string(),
            model: String::new(),
            at_ms: old,
            ttl_min: 60,
            total_cost: 0.0,
        },
    ] {
        log.append(&e).unwrap();
    }
    a.set_keep(&id, true).unwrap();
    a.warm_tick(now_ms());
    assert!(lock(&seen.args).is_empty());
    let mut x = extra_of(&r, &id);
    x.pop = Some(Pop::Heat);
    assert!(boxed(x, "claude:", false).contains("data-role=\"keep-later\""));
}

#[test]
fn g19_49_the_history_says_the_engine_of_each_chat_and_slash_lists_its_commands() {
    let (r, _) = with_claude();
    let a = &r.assistant;
    let plain = turn(&r, "model");
    a.set_model("claude:").unwrap();
    let cc = turn(&r, "claude");
    let mut x = Extra::default();
    fill(a, &mut x, &cc, "wf", &[plain.clone(), cc.clone()]);
    assert_eq!(x.marks[&plain].engine, "ahw");
    assert_eq!(x.marks[&cc].engine, "claude");
    // "/" lists what the last session reported; AHW's skills otherwise.
    let names: Vec<String> = a.slash_items().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["compact", "ohta-ve"]);
    a.set_model("m1").unwrap();
    assert!(a.slash_items().is_empty());
    assert_eq!(MenuKind::Slash, super::composer::menu_of("/oh").unwrap().0);
    // Claude Code takes pictures whatever the AHW models say.
    a.set_model("claude:").unwrap();
    assert!(a.reads_images());
}

#[test]
fn g19_9a_a_narrow_page_moves_the_inspector_below_the_board() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("workflow.json"),
        json!({"schema_version": 1, "blocks": []}).to_string(),
    )
    .unwrap();
    #[component]
    fn Frame(dir: PathBuf) -> Element {
        use_context_provider(crate::run::Hosts::default);
        use_context_provider(ahw_core::context::Context::new);
        rsx! { crate::run::WorkflowPane { dir, grid: false } }
    }
    let mut dom = VirtualDom::new_with_props(
        Frame,
        FrameProps {
            dir: dir.path().to_path_buf(),
        },
    );
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    // The page is the container, the row inside it turns into a column when it is narrow.
    assert!(
        h.contains("data-role=\"board-page\"") && h.contains("data-role=\"board-row\""),
        "{h}"
    );
    assert!(h.contains("container-type:inline-size"));
    assert!(h.contains("@container (max-width:719px)"));
    assert!(h.contains("[data-role=board-row]{flex-direction:column!important"));
    assert!(h.contains("data-role=\"inspector\""), "still there to use");
}

#[test]
fn g19_9b_a_card_says_the_work_in_words_and_keeps_the_exact_arguments() {
    let args = json!({"workflow": "lam-don-cu"});
    let raw = format!("delete_workflow {args}");
    let said = readable("delete_workflow", &args, &raw);
    assert_eq!(said.title, "Xóa workflow lam-don-cu");
    assert!(said.why.unwrap().contains("Auto"));
    let call = line(E::ToolCall {
        id: "d1".into(),
        tool: "delete_workflow".into(),
        args: args.clone(),
        level: "ask".into(),
    });
    let confirm = |state: &str, summary: Option<&str>| {
        line(E::Confirm {
            id: "d1".into(),
            tool: summary.map(|_| "delete_workflow".to_owned()),
            summary: summary.map(str::to_owned),
            state: state.into(),
        })
    };
    let lines = vec![call, confirm("asked", Some(&raw)), confirm("denied", None)];
    let card = Card {
        id: "d1".into(),
        tool: "delete_workflow".into(),
        summary: raw.clone(),
        args: args.clone(),
        wants_secret: false,
    };
    let waiting = super::panel::waiting_of(&[ChatCard {
        chat: "a".into(),
        chat_name: "a".into(),
        card: card.clone(),
    }]);
    assert_eq!(waiting[0].what, "Xin phép: Xóa workflow lam-don-cu");
    let h = multi_box(
        BoxView {
            current: Some("a".into()),
            ..view(lines, false, vec![])
        },
        MultiView {
            chats: vec![],
            drafts: vec![],
            cards: vec![ChatCard {
                chat: "a".into(),
                chat_name: "a".into(),
                card,
            }],
        },
    );
    assert!(h.contains("Đã từ chối: Xóa workflow lam-don-cu"), "{h}");
    assert!(h.contains(">Xóa workflow lam-don-cu</p>"), "{h}");
    assert!(!h.contains("delete_workflow {\""), "no raw form: {h}");
    assert!(
        h.contains("data-role=\"confirm-args\"")
            && h.contains("&#34;workflow&#34;: &#34;lam-don-cu&#34;"),
        "{h}"
    );
    // Claude Code's own card: a title, the whole command and why.
    let command = json!({"command": "rm -rf build\necho xong", "description": "x"});
    let said = readable("Bash", &command, "Bash: rm -rf build\necho xong (Lệnh xóa)");
    assert_eq!(said.title, "Chạy lệnh");
    assert_eq!(said.full.as_deref(), Some("rm -rf build\necho xong"));
    assert_eq!(said.why.as_deref(), Some("Lệnh xóa"));
}

/// G25 article 23: a message goes into the turn that runs; what the turn cannot read waits for its
/// end, as before.
#[test]
fn g25_23_a_message_goes_into_the_turn_that_runs() {
    let (r, seen) = with_claude();
    let a = &r.assistant;
    let _ = a.pick("", "claude:sonnet");
    let id = a.new_chat().unwrap();
    assert!(a.post(&id, "làm lâu", &[], "wf").unwrap());
    assert!(!a.post(&id, "/compact", &[], "wf").unwrap());
    assert_eq!(a.queued(&id).len(), 1, "a command waits");
    a.drop_queued(&id, a.queued(&id)[0].0);
    // The turn may not take messages yet: it gets them as soon as it does.
    assert!(!a.post(&id, "thêm việc này", &[], "wf").unwrap());
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !a.queued(&id).is_empty() || !a.active().is_empty() {
        assert!(std::time::Instant::now() < end, "{:?}", a.queued(&id));
        a.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(lock(&seen.args).len(), 1, "the turn that ran read it");
    assert!(a.queued(&id).is_empty());
    let said: Vec<_> = (a.lines(&id).into_iter())
        .filter_map(|l| match l.event {
            E::User { text } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["làm lâu", "thêm việc này"]);
}

#[test]
fn g25_24_the_chat_goes_on_while_work_runs_behind_it() {
    let (r, seen) = with_claude();
    let a = &r.assistant;
    let _ = a.pick("", "claude:sonnet");
    let id = a.new_chat().unwrap();
    assert!(a.post(&id, "build nền", &[], "wf").unwrap());
    wait(a);
    assert_eq!(a.all_jobs(), ["Build app"]);
    let end = std::time::Instant::now() + Duration::from_secs(5);
    let until = |what: &str, ok: &dyn Fn() -> bool| {
        while !ok() {
            assert!(std::time::Instant::now() < end, "{what}");
            a.pump();
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let answers = || {
        let lines = a.lines(&id).into_iter();
        (lines.filter(|l| matches!(l.event, E::Assistant { .. }))).count()
    };
    until("the chat rests", &|| a.pool.resting(&id) && answers() == 1);
    // The same Claude Code answers.
    assert!(!a.post(&id, "còn gì nữa", &[], "wf").unwrap());
    until("the next answer", &|| a.pool.resting(&id) && answers() == 2);
    assert_eq!(lock(&seen.args).len(), 1);
    // Another model waits for the end of the work, and says so.
    a.set_model("claude:opus").unwrap();
    assert!(!a.post(&id, "dùng opus", &[], "wf").unwrap());
    a.pump();
    assert_eq!(a.queued(&id).len(), 1);
    assert_eq!(a.stuck(&id).as_deref(), Some(t("assistant.waits_for_jobs")));
    let job = a.later(&id).jobs[0].id.clone();
    a.act_later(&id, LaterAct::StopJob(job)).unwrap();
    until("the turn with the other model", &|| answers() == 3);
    assert!(a.all_jobs().is_empty());
    assert_eq!(lock(&seen.args).len(), 2);
}

#[test]
fn g25_26_a_plan_comes_as_a_message_and_a_missed_one_comes_once() {
    let (r, _seen) = with_claude();
    let a = &r.assistant;
    let _ = a.pick("", "claude:sonnet");
    let id = a.new_chat().unwrap();
    let now = now_ms();
    let add = |chat: &str, args: Value| {
        ahw_core::assistant::schedule::add(a.data_dir(), chat, "xem lại", &args, now).unwrap()
    };
    add(&id, json!({"in_minutes": 2}));
    let often = add(&id, json!({"every_minutes": 10}));
    add("khong-con", json!({"in_minutes": 2}));
    a.run_due(now).unwrap();
    assert!(a.lines(&id).is_empty() && a.later(&id).plans.len() == 2);
    // The chat works: its plans wait in the file, however long that takes.
    assert!(a.post(&id, "làm lâu", &[], "wf").unwrap());
    for h in 1..4 {
        a.run_due(now + h * 3_600_000).unwrap();
    }
    assert!(a.queued(&id).is_empty() && a.later(&id).plans.len() == 2);
    a.stop(&id);
    wait(a);
    // Hours later, as after the app was closed.
    a.run_due(now + 5 * 3_600_000).unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !a.queued(&id).is_empty() || !a.active().is_empty() {
        assert!(std::time::Instant::now() < end);
        a.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    let said: Vec<_> = (a.lines(&id).into_iter())
        .filter_map(|l| match l.event {
            E::User { text } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!((said[1..].iter()).all(|s| s.starts_with("[Lịch hẹn ") && s.ends_with("] xem lại")));
    let left = a.later(&id).plans;
    assert_eq!(left.len(), 1);
    a.act_later(&id, LaterAct::Cancel(often.id)).unwrap();
    assert!(a.later(&id).plans.is_empty());
}

#[test]
fn g25_25_what_runs_and_what_is_planned_show_with_a_button_each() {
    let later = Later {
        jobs: vec![Job {
            id: "b1".into(),
            what: "Build app".into(),
        }],
        plans: vec![(3, "mỗi ngày 08:00".into(), "xem đơn".into())],
    };
    #[component]
    fn Frame(later: Later) -> Element {
        super::later::rows(later, EventHandler::new(|_| {}))
    }
    let mut dom = VirtualDom::new_with_props(Frame, FrameProps { later });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    for part in [
        "Đang chạy nền:",
        "Build app",
        "Dừng",
        "Lịch hẹn mỗi ngày 08:00:",
        "xem đơn",
        "Hủy",
    ] {
        assert!(h.contains(part), "{part}: {h}");
    }
}

#[test]
fn g25_30_quitting_names_the_work_that_stops() {
    #[component]
    fn Frame() -> Element {
        rsx! {
            crate::tray::QuitBox { workflows: false, jobs: vec!["Build app".to_owned()], on_answer: |_| {} }
        }
    }
    let mut dom = VirtualDom::new(Frame);
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    assert!(h.contains(t("quit.jobs")) && h.contains("Build app"), "{h}");
    assert!(!h.contains(t("quit.question")), "no workflow runs: {h}");
}
