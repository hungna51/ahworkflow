//! What the Inspector shows about kept conversations (G12 items 42, 44, 46, 47, 52 to 54): the
//! list of what an `ai` module keeps with its delete buttons and the box that asks first, the
//! hint after a cold cache, the notes for a `cli` model, and the form of the module "Kết thúc
//! hội thoại". The words are in `strings.rs`; the facts come from `ahw_core::command`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::ai::keep::{self, Info};
use ahw_core::ai::models::{ModelKind, Models};
use ahw_core::command::{delete_conversation, list_conversations};
use ahw_core::context::Context;
use ahw_core::model::{Block, Workflow};
use ahw_core::settings::SettingsStore;
use dioxus::prelude::*;
use serde_json::Value;

use crate::config_form::with_key;
use crate::strings::t;

/// `template` with each `{name}` of `fills` replaced.
pub fn fill(template: &str, fills: &[(&str, String)]) -> String {
    let mut text = template.to_owned();
    for (name, value) in fills {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// "còn 7 giờ 10 phút" for what is left to keep a conversation.
pub fn left_text(ms: u64) -> String {
    let minutes = ms / 60_000;
    let fills = [
        ("giờ", (minutes / 60).to_string()),
        ("phút", (minutes % 60).to_string()),
    ];
    fill(t("keep.left"), &fills)
}

/// Money with four places and a comma, as the screen writes it ("0,0900").
pub fn money(usd: f64) -> String {
    format!("{usd:.4}").replace('.', ",")
}

/// Why a conversation is not kept warm, in words: a code of a stop or of a start refused.
pub fn reason_text(reason: &str, max: u32) -> String {
    let key = |group: &str| format!("keep.{group}.{reason}");
    for group in ["no", "stop"] {
        let k = key(group);
        let found = crate::strings::try_t(&k);
        if let Some(text) = found {
            return fill(text, &[("n", max.to_string())]);
        }
    }
    reason.to_owned()
}

/// The line of one conversation: key, time left, turns, warm or why not, pings and money.
pub fn row_parts(i: &Info, max: u32) -> [String; 4] {
    let warm = if i.warm {
        t("keep.is_warm").to_owned()
    } else if i.reason.is_empty() {
        t("keep.not_warm_plain").to_owned()
    } else {
        fill(
            t("keep.not_warm"),
            &[("lý do", reason_text(&i.reason, max))],
        )
    };
    let pings = fill(
        t("keep.pings"),
        &[("n", i.pings.to_string()), ("usd", money(i.spent_usd))],
    );
    [
        left_text(i.left_ms),
        fill(t("keep.turns"), &[("n", i.turns.to_string())]),
        warm,
        pings,
    ]
}

/// What a click on "Xóa" or "Xóa tất cả" has done so far: nothing is deleted before the box that
/// asks is confirmed (item 46).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asking(Option<Option<String>>);

impl Asking {
    pub fn one(&mut self, key: &str) {
        self.0 = Some(Some(key.to_owned()));
    }

    pub fn all(&mut self) {
        self.0 = Some(None);
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// The question to ask for `module`'s conversation(s) now.
    pub fn question(&self) -> Option<String> {
        match &self.0 {
            Some(Some(key)) => Some(fill(t("keep.confirm_one"), &[("khóa", key.clone())])),
            Some(None) => Some(t("keep.confirm_all").to_owned()),
            None => None,
        }
    }

    /// The person said yes: what to delete, `None` for every conversation of the module. The
    /// box closes.
    pub fn confirm(&mut self) -> Option<Option<String>> {
        self.0.take()
    }
}

/// Whether the model of `block` is a `cli` one.
fn is_cli(ctx: Option<&Context>, block: &Block) -> bool {
    let model = block
        .config
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("");
    let models = ctx.and_then(|c| c.service::<Models>("ai.models"));
    let list = models.and_then(|m| m.list().ok()).unwrap_or_default();
    list.iter()
        .any(|m| m.id == model && m.kind == ModelKind::Cli)
}

fn now_ms(ctx: Option<&Context>) -> u64 {
    ctx.map_or_else(|| keep::SystemClock.now_ms(), |c| keep::clock(c).now_ms())
}

use ahw_core::ai::keep::Clock;

/// The keep part of the Inspector of an `ai` module.
#[component]
pub fn KeepPanel(dir: PathBuf, block: Block, #[props(default)] now: Option<u64>) -> Element {
    let ctx = try_use_context::<Context>();
    let max = try_use_context::<Arc<SettingsStore>>().map_or(3, |s| s.get().keepwarm_max);
    let cli = is_cli(ctx.as_ref(), &block);
    let keepwarm = block
        .config
        .get("keepwarm")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut asking = use_signal(Asking::default);
    let mut refresh = use_signal(|| 0u32);
    let _ = refresh();
    let at = now.unwrap_or_else(|| now_ms(ctx.as_ref()));
    let rows: Vec<Info> = list_conversations(&dir, at)
        .into_iter()
        .filter(|i| i.module == block.id)
        .collect();
    let cold = rows.iter().map(|i| i.cold_write_usd).fold(0.0, f64::max);
    let module = block.id.clone();
    let wf = dir.clone();
    let confirm = move |()| {
        if let Some(which) = asking.write().confirm() {
            let _ = delete_conversation(&wf, &module, which.as_deref(), at);
            refresh += 1;
        }
    };
    rsx! {
        div { class: "flex min-w-0 flex-col gap-3 border-t border-[var(--border-c)] p-3", "data-role": "keep-panel",
            if cli {
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "keep-cli-warm-note",
                    {t("keep.no.cli_no_cache")}
                }
            }
            if !keepwarm && cold > 0.0 {
                p { class: "text-xs text-[var(--warn)]", role: "note", "data-role": "keep-cold-hint",
                    {fill(t("keep.cold_hint"), &[("usd", money(cold))])}
                }
            }
            section { class: "flex min-w-0 flex-col gap-2", "aria-labelledby": "keep-list-title", "data-role": "keep-list",
                h3 { id: "keep-list-title", class: "text-xs font-semibold text-[var(--text-muted)]", {t("keep.list_title")} }
                ul { class: "flex min-w-0 flex-col gap-2",
                    for info in rows.iter() {
                        {row(info, max, asking)}
                    }
                }
                if !rows.is_empty() {
                    button {
                        class: "self-start rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "keep-delete-all",
                        onclick: move |_| asking.write().all(),
                        {t("keep.delete_all")}
                    }
                }
                if let Some(question) = asking().question() {
                    ConfirmBox {
                        question,
                        on_yes: confirm,
                        on_no: move |()| asking.write().cancel(),
                    }
                }
                if cli {
                    p { class: "text-xs text-[var(--text-muted)]", "data-role": "keep-cli-forget", {t("keep.cli_forget")} }
                }
            }
        }
    }
}

fn row(info: &Info, max: u32, mut asking: Signal<Asking>) -> Element {
    let [left, turns, warm, pings] = row_parts(info, max);
    let key = info.key.clone();
    let name = fill(t("keep.confirm_one"), &[("khóa", key.clone())]);
    rsx! {
        li {
            key: "{info.key}",
            class: "flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1 rounded border border-[var(--border-c)] p-2",
            "data-role": "keep-row",
            "data-key": "{info.key}",
            span { class: "min-w-0 break-all font-mono", {info.key.as_str()} }
            span { class: "text-[var(--text-muted)]", {left} }
            span { class: "text-[var(--text-muted)]", {turns} }
            span { "data-role": "keep-warm", {warm} }
            span { class: "text-[var(--text-muted)]", {pings} }
            button {
                class: "ml-auto rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                r#type: "button",
                "aria-label": "{name}",
                "data-role": "keep-delete",
                onclick: move |_| asking.write().one(&key),
                {t("keep.delete")}
            }
        }
    }
}

/// The ids of the `ai` modules of the workflow in `dir`, in workflow order.
pub fn ai_modules(dir: &Path) -> Vec<String> {
    let wf = Workflow::load(dir).ok();
    let blocks = wf.map(|w| w.blocks).unwrap_or_default();
    blocks
        .into_iter()
        .filter(|b| b.kind == "ai")
        .map(|b| b.id)
        .collect()
}

/// Whether `target` names an `ai` module of the workflow (item 54).
pub fn target_ok(dir: &Path, target: &str) -> bool {
    ai_modules(dir).iter().any(|id| id == target)
}

/// The form of the module "Kết thúc hội thoại": the `ai` module to end the conversation of, and
/// the key (item 52); an error in place when the target is not there (item 54).
#[component]
pub fn EndForm(dir: PathBuf, block: Block, on_config: EventHandler<(String, Value)>) -> Element {
    let target = block
        .config
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let key = block
        .config
        .get("key")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let modules = ai_modules(&dir);
    let bad = !target.is_empty() && !target_ok(&dir, &target);
    let (id, config) = (block.id.clone(), block.config.clone());
    let (id2, config2) = (id.clone(), config.clone());
    rsx! {
        div { class: "flex min-w-0 flex-col gap-3 border-t border-[var(--border-c)] p-3", "data-role": "end-form",
            label { class: "flex flex-col gap-1",
                span { class: "text-xs font-semibold text-[var(--text-muted)]", {t("keep.target")} }
                select {
                    class: "w-full min-w-0 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                    "data-role": "end-target",
                    "aria-invalid": "{bad}",
                    onchange: move |e| on_config.call((id.clone(), with_key(&config, "target", Value::String(e.value())))),
                    option { value: "", selected: target.is_empty(), {t("keep.target_none")} }
                    for m in modules.iter() {
                        option { key: "{m}", value: "{m}", selected: *m == target, {m.as_str()} }
                    }
                }
            }
            if bad {
                p { class: "text-xs text-[var(--err)]", role: "alert", "data-role": "end-error", {t("keep.log.bad_target")} }
            }
            label { class: "flex flex-col gap-1",
                span { class: "text-xs font-semibold text-[var(--text-muted)]", {t("keep.key")} }
                input {
                    class: "w-full min-w-0 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                    r#type: "text",
                    "data-role": "end-key",
                    value: "{key}",
                    onchange: move |e| on_config.call((id2.clone(), with_key(&config2, "key", Value::String(e.value())))),
                }
            }
            p { class: "text-xs text-[var(--text-muted)]", {t("keep.key_help")} }
        }
    }
}

/// The box that asks before a conversation is deleted: "Xóa" confirms, "Hủy" and Esc do not.
#[component]
pub fn ConfirmBox(question: String, on_yes: EventHandler<()>, on_no: EventHandler<()>) -> Element {
    rsx! {
        div {
            class: "flex min-w-0 flex-col gap-2 rounded border border-[var(--border-c)] bg-[var(--surface-2)] p-3",
            role: "alertdialog",
            "aria-label": "{question}",
            "data-role": "keep-confirm",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    on_no.call(());
                }
            },
            p { class: "break-words", {question.as_str()} }
            div { class: "flex flex-wrap gap-2",
                button {
                    class: "rounded border border-[var(--err)] px-3 py-1.5 text-[var(--err)] hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "keep-confirm-yes",
                    onclick: move |_| on_yes.call(()),
                    {t("keep.delete")}
                }
                button {
                    class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "keep-confirm-no",
                    onclick: move |_| on_no.call(()),
                    {t("keep.cancel")}
                }
            }
        }
    }
}

#[cfg(test)]
mod g12_tests {
    use super::*;
    use ahw_core::ai::keep::{Conversation, SavedMessage};
    use ahw_core::ai::keepwarm::Warm;
    use serde_json::json;

    const NOW: u64 = 1_800_000_000_000;
    const MIN: u64 = 60_000;

    fn turn(n: u32) -> [SavedMessage; 2] {
        [
            SavedMessage::User {
                text: format!("u{n}"),
            },
            SavedMessage::Assistant {
                text: format!("a{n}"),
                tool_calls: vec![],
            },
        ]
    }

    /// A workflow with `ai1`, `ai2` and a source `a`, and one conversation of `ai1` per entry:
    /// `(key, minutes since its last turn, turns, warm state)`.
    fn workflow(convs: &[(&str, u64, u32, Option<Warm>, f64)]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let wf = dir.path().to_owned();
        let doc = json!({ "schema_version": 1, "blocks": [
            { "id": "a", "kind": "manual_input" },
            { "id": "ai1", "kind": "ai", "config": { "keep_hours": 8 } },
            { "id": "ai2", "kind": "ai", "config": {} },
            { "id": "end1", "kind": "end_conversation", "config": { "target": "ai9", "key": "k" } },
        ], "wires": [] });
        std::fs::write(wf.join("workflow.json"), doc.to_string()).unwrap();
        for (key, ago, turns, warm, cold) in convs {
            let conv = Conversation {
                key: (*key).to_owned(),
                model: "m1".into(),
                tools_hash: String::new(),
                keep_hours: 8,
                updated_ms: NOW - ago * MIN,
                last_job: "J".into(),
                turns: (1..=*turns).flat_map(turn).collect(),
                cold_write_usd: *cold,
                keepwarm: warm.clone(),
                sessions: vec![],
                note: None,
            };
            let path = keep::conversation_path(&wf, "ai1", key);
            keep::write(&path, &serde_json::to_vec(&conv).unwrap()).unwrap();
        }
        (dir, wf)
    }

    fn block(id: &str, kind: &str, config: Value) -> Block {
        Block {
            id: id.into(),
            kind: kind.into(),
            title: String::new(),
            description: String::new(),
            position: ahw_core::model::Position { x: 0.0, y: 0.0 },
            inputs: vec![],
            outputs: vec![],
            config,
        }
    }

    fn warm_on() -> Warm {
        Warm {
            state: "on".into(),
            pings: 3,
            spent_usd: 0.09,
            ..Warm::default()
        }
    }

    fn off(reason: &str) -> Warm {
        Warm {
            state: "off".into(),
            reason: reason.into(),
            ..Warm::default()
        }
    }

    #[component]
    fn Panel(dir: PathBuf, keepwarm: bool, cli: bool) -> Element {
        use_context_provider(|| {
            let ctx = Context::new();
            if cli {
                let models = dir.join("models.json");
                let def = ahw_core::ai::models::ModelDef {
                    id: "c1".into(),
                    name: "C".into(),
                    kind: ModelKind::Cli,
                    model_id: "x".into(),
                    endpoint: String::new(),
                    key_env: String::new(),
                    price_in: 0.0,
                    price_out: 0.0,
                    context_tokens: 1000,
                    max_parallel: 1,
                };
                ahw_core::command::add_model(&Models::open(&models), def).unwrap();
                std::mem::forget(ahw_core::ai::models::provide(&ctx, &models));
            }
            ctx
        });
        let model = if cli { "c1" } else { "m1" };
        let config = json!({ "model": model, "keepwarm": keepwarm });
        let block = block("ai1", "ai", config);
        rsx! { KeepPanel { dir, block, now: Some(NOW) } }
    }

    fn render(dir: &Path, keepwarm: bool, cli: bool) -> String {
        let props = PanelProps {
            dir: dir.to_owned(),
            keepwarm,
            cli,
        };
        let mut dom = VirtualDom::new_with_props(Panel, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// KH-83: what a row of the list says, the two buttons that delete.
    #[test]
    fn kh83_each_conversation_has_a_row_and_a_delete_button() {
        let (_tmp, wf) = workflow(&[
            ("D-1", 50, 2, Some(warm_on()), 0.0),
            ("D-2", 50, 1, Some(off("full")), 0.0),
        ]);
        let h = render(&wf, true, false);
        for text in [
            "D-1",
            "còn 7 giờ 10 phút",
            "2 lượt",
            "Đang giữ ấm",
            "3 ping, 0,0900 USD",
            "Hội thoại đang giữ",
            "Xóa tất cả",
            "Không giữ ấm: đã đủ 3 hội thoại được giữ ấm cùng lúc",
        ] {
            assert!(h.contains(text), "{text} in {h}");
        }
        assert_eq!(h.matches("data-role=\"keep-delete\"").count(), 2);
    }

    /// KH-83: nothing is deleted before the box that asks is confirmed.
    #[test]
    fn kh83_a_click_on_delete_only_asks_and_cancel_deletes_nothing() {
        let mut asking = Asking::default();
        assert_eq!(asking.question(), None);
        asking.one("D-1");
        assert_eq!(
            asking.question().as_deref(),
            Some("Xóa hội thoại của khóa D-1? Job sau sẽ bắt đầu từ đầu.")
        );
        asking.cancel();
        assert_eq!(asking.confirm(), None, "cancelled: nothing to delete");
        asking.all();
        assert_eq!(
            asking.question().as_deref(),
            Some("Xóa mọi hội thoại module này đang giữ?")
        );
        assert_eq!(asking.confirm(), Some(None), "the whole module");
        asking.one("D-2");
        assert_eq!(asking.confirm(), Some(Some("D-2".to_owned())));
        assert_eq!(asking.question(), None, "the box closes");
    }

    /// KH-84: a reason a conversation is not kept warm, in the words of tests.md.
    #[test]
    fn kh84_the_reasons_are_said_in_words_and_a_cli_has_its_notes() {
        let reasons = [
            ("no_cache", "lượt vừa rồi không dùng đệm"),
            ("full", "đã đủ 3 hội thoại được giữ ấm cùng lúc"),
            ("cap_zero", "trần chi phí ping bằng 0"),
            ("unknown_ttl", "không biết thời hạn đệm của model này"),
            (
                "cli_no_cache",
                "Model kiểu cli này chỉ nối tiếp phiên, không giữ ấm.",
            ),
        ];
        for (code, words) in reasons {
            let (_tmp, wf) = workflow(&[("D-1", 5, 1, Some(off(code)), 0.0)]);
            let h = render(&wf, false, false);
            assert!(h.contains(&format!("Không giữ ấm: {words}")), "{code}: {h}");
        }
        let (tmp, wf) = workflow(&[("D-1", 5, 1, None, 0.0)]);
        let h = render(&wf, false, true);
        assert!(h.contains("data-role=\"keep-cli-warm-note\""), "{h}");
        assert!(
            h.contains("Xóa ở đây chỉ làm ứng dụng quên mã phiên, không xóa tệp của CLI."),
            "{h}"
        );
        let plain = render(&wf, false, false);
        assert!(!plain.contains("keep-cli-warm-note") && !plain.contains("quên mã phiên"));
        drop(tmp);
    }

    /// KH-85: after a cold write, with the module not keeping warm, one hint; nothing else.
    #[test]
    fn kh85_a_hint_after_a_cold_write_when_the_module_does_not_keep_warm() {
        let (_tmp, wf) = workflow(&[("D-1", 5, 1, None, 0.0075)]);
        let h = render(&wf, false, false);
        assert!(h.contains("data-role=\"keep-cold-hint\""), "{h}");
        assert!(h.contains("0,0075 USD"), "{h}");
        assert!(!h.contains("alertdialog"), "no box opens");
        let kept = render(&wf, true, false);
        assert!(!kept.contains("keep-cold-hint"));
    }

    /// KH-78: the form of the module that ends a conversation lists the `ai` modules only and says
    /// when its target is not one.
    #[test]
    fn kh78_the_end_form_lists_ai_modules_and_flags_a_missing_target() {
        #[component]
        fn Form(dir: PathBuf, target: String) -> Element {
            let block = block(
                "end1",
                "end_conversation",
                json!({ "target": target, "key": "{{in.ma}}" }),
            );
            rsx! { EndForm { dir, block, on_config: |_| {} } }
        }
        let (_tmp, wf) = workflow(&[]);
        let html = |target: &str| {
            let props = FormProps {
                dir: wf.clone(),
                target: target.to_owned(),
            };
            let mut dom = VirtualDom::new_with_props(Form, props);
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let bad = html("ai9");
        assert!(bad.contains("role=\"alert\""), "{bad}");
        assert!(bad.contains("Module đích không còn trong workflow hoặc không phải module ai"));
        let good = html("ai1");
        assert!(!good.contains("role=\"alert\""));
        assert!(good.contains("value=\"ai1\"") && good.contains("value=\"ai2\""));
        assert!(
            !good.contains("value=\"a\"") && !good.contains("value=\"end1\""),
            "{good}"
        );
    }
}
