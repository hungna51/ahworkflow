//! The question card of `ask_user` (G19): a tab per question, numbered options, "Khác" with a
//! text box; number keys pick, Esc cancels.

use std::collections::BTreeMap;
use std::sync::Arc;

use ahw_core::assistant::ask::{Picture, Question};
use ahw_core::assistant::confirm::Decision;
use dioxus::prelude::*;

use super::picture::Shown;
use crate::strings::t;

/// What the user picked so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AskDraft {
    /// The question on screen.
    pub at: usize,
    /// Picked options per question; the index past the last option is "Khác".
    pub picked: Vec<Vec<usize>>,
    /// The text of "Khác" per question.
    pub other: Vec<String>,
    pub folded: bool,
}

/// What a key or the button asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Stay,
    Cancel,
    Send(Vec<Vec<String>>),
}

impl AskDraft {
    fn picks(&self, q: usize) -> &[usize] {
        self.picked.get(q).map_or(&[], Vec::as_slice)
    }

    fn other_text(&self, q: usize) -> &str {
        self.other.get(q).map_or("", String::as_str)
    }

    pub fn choose(&mut self, qs: &[Question], option: usize) {
        let Some(q) = qs.get(self.at) else { return };
        if option > q.options.len() {
            return;
        }
        if self.picked.len() < qs.len() {
            self.picked.resize(qs.len(), Vec::new());
        }
        let now = &mut self.picked[self.at];
        if !q.multi {
            *now = vec![option];
        } else if let Some(i) = now.iter().position(|o| *o == option) {
            now.remove(i);
        } else {
            now.push(option);
            now.sort_unstable();
        }
    }

    pub fn set_other(&mut self, qs: &[Question], text: String) {
        if self.other.len() < qs.len() {
            self.other.resize(qs.len(), String::new());
        }
        if let Some(o) = self.other.get_mut(self.at) {
            *o = text;
        }
    }

    pub fn done(&self, qs: &[Question], q: usize) -> bool {
        let picks = self.picks(q);
        let other = qs.get(q).map_or(0, |x| x.options.len());
        !picks.is_empty() && (!picks.contains(&other) || !self.other_text(q).trim().is_empty())
    }

    fn all_done(&self, qs: &[Question]) -> bool {
        (0..qs.len()).all(|q| self.done(qs, q))
    }

    pub fn button_words(&self, qs: &[Question]) -> &'static str {
        if self.at + 1 < qs.len() {
            t("assistant.ask_next")
        } else if qs.len() == 1 || self.all_done(qs) {
            t("assistant.ask_send")
        } else {
            t("assistant.ask_missing")
        }
    }

    /// The labels picked, question by question; "Khác" is what was typed.
    pub fn answers(&self, qs: &[Question]) -> Vec<Vec<String>> {
        qs.iter()
            .enumerate()
            .map(|(i, q)| {
                self.picks(i)
                    .iter()
                    .map(|&o| match q.options.get(o) {
                        Some(c) => c.label.clone(),
                        None => self.other_text(i).trim().to_owned(),
                    })
                    .collect()
            })
            .collect()
    }

    /// The main button: the next question, the first one left out, or the answers.
    pub fn next(&mut self, qs: &[Question]) -> Act {
        if self.at + 1 < qs.len() {
            self.at += 1;
            Act::Stay
        } else if let Some(left) = (0..qs.len()).find(|&q| !self.done(qs, q)) {
            self.at = left;
            Act::Stay
        } else {
            Act::Send(self.answers(qs))
        }
    }

    /// A key on the card: a number picks, Esc cancels.
    pub fn key(&mut self, qs: &[Question], key: &str) -> Act {
        if key == "Escape" {
            return Act::Cancel;
        }
        if let Ok(n @ 1..=9) = key.parse::<usize>()
            && !self.folded
        {
            self.choose(qs, n - 1);
        }
        Act::Stay
    }
}

const TAB_ON: &str =
    "whitespace-nowrap border-b-2 border-[var(--accent-c)] px-0.5 py-1.5 font-semibold";
const TAB_OFF: &str =
    "whitespace-nowrap border-b-2 border-transparent px-0.5 py-1.5 text-[var(--text-muted)]";
const ICON_BUTTON: &str = "inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md hover:bg-[var(--hover-bg)]";

fn glyph(path: &'static str) -> Element {
    rsx! {
        svg { width: "16", height: "16", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2", stroke_linecap: "round", "aria-hidden": "true",
            path { d: path }
        }
    }
}

#[component]
pub fn AskCard(
    /// Unique on the page: chat and card.
    id: String,
    questions: Vec<Question>,
    /// What was picked before the card left the screen.
    #[props(default)]
    start: AskDraft,
    #[props(default)] chat_name: Option<String>,
    #[props(default)] on_change: EventHandler<AskDraft>,
    /// The pictures of the card, by file name.
    #[props(default)]
    pictures: BTreeMap<String, Arc<str>>,
    on_decide: EventHandler<Decision>,
) -> Element {
    let mut draft = use_signal(move || start);
    let d = draft();
    let qs = std::rc::Rc::new(questions);
    let at = d.at.min(qs.len().saturating_sub(1));
    let Some(q) = qs.get(at).cloned() else {
        return rsx! {};
    };
    let mut change = move |f: &dyn Fn(&mut AskDraft) -> Act| {
        let mut now = draft.peek().clone();
        let was = now.at;
        let act = f(&mut now);
        // The button or tab that moved on may be disabled now: the card takes the keys again.
        if now.at != was {
            document::eval("document.querySelector('[data-role=ask-card]')?.focus()");
        }
        draft.set(now.clone());
        on_change.call(now);
        match act {
            Act::Stay => {}
            Act::Cancel => on_decide.call(Decision::Deny),
            Act::Send(a) => on_decide.call(Decision::Answer(a)),
        }
    };
    let other = q.options.len();
    let other_on = d.picks(at).contains(&other);
    let other_text = d.other_text(at).to_owned();
    let url_of = |p: &Picture| p.file.as_ref().and_then(|f| pictures.get(f).cloned());
    let options: Vec<(usize, String, String, Option<Picture>)> = q
        .options
        .iter()
        .map(|o| (o.label.clone(), o.description.clone(), o.image.clone()))
        .chain([(
            t("assistant.ask_other").to_owned(),
            t("assistant.ask_other_hint").to_owned(),
            None,
        )])
        .enumerate()
        .map(|(i, (l, h, p))| (i, l, h, p))
        .collect();
    let group = format!("{id}-{at}");
    let fold = if d.folded {
        t("assistant.ask_unfold")
    } else {
        t("assistant.ask_fold")
    };
    let keys = qs.clone();
    let typed = qs.clone();
    let next = qs.clone();
    rsx! {
        section {
            class: "mx-2.5 mb-2 min-h-0 overflow-y-auto rounded-xl border border-[var(--border-c)] bg-[var(--surface)] p-3 focus-visible:border-[var(--accent-c)] focus-visible:outline-none",
            "aria-label": t("assistant.ask_title"),
            "data-role": "ask-card",
            tabindex: "0",
            // Takes the keys when the user is not typing anything.
            onmounted: move |_| {
                document::eval("const a=document.activeElement;if(!a||a===document.body||(a.tagName==='TEXTAREA'&&!a.value)){const c=document.querySelector('[data-role=ask-card]');if(c)c.focus();}");
            },
            onkeydown: move |e: KeyboardEvent| {
                let key = e.key().to_string();
                if key == "Escape" {
                    e.stop_propagation();
                }
                change(&|d| d.key(&keys, &key));
            },
            if let Some(name) = chat_name {
                p { class: "text-xs text-[var(--text-muted)]", {t("assistant.confirm_chat").replace("{name}", &name)} }
            }
            div { class: "flex items-center gap-3",
                div { class: "flex min-w-0 flex-1 gap-3.5 overflow-x-auto",
                    for (i, tab) in qs.iter().enumerate() {
                        button {
                            key: "{i}",
                            class: if i == at { TAB_ON } else { TAB_OFF },
                            r#type: "button",
                            "data-role": "ask-tab",
                            "aria-current": if i == at { "true" } else { "false" },
                            onclick: move |_| change(&|d| { d.at = i; Act::Stay }),
                            if d.done(&qs, i) { "● " } else { "○ " }
                            {tab.title.clone()}
                        }
                    }
                }
                button {
                    class: ICON_BUTTON,
                    r#type: "button",
                    "data-role": "ask-fold",
                    "aria-label": fold,
                    title: fold,
                    "aria-expanded": if d.folded { "false" } else { "true" },
                    onclick: move |_| change(&|d| { d.folded = !d.folded; Act::Stay }),
                    {glyph(if d.folded { "M6 15l6-6 6 6" } else { "M6 9l6 6 6-6" })}
                }
                button {
                    class: ICON_BUTTON,
                    r#type: "button",
                    "data-role": "ask-cancel",
                    "aria-label": t("assistant.ask_cancel"),
                    title: t("assistant.ask_cancel"),
                    onclick: move |_| on_decide.call(Decision::Deny),
                    {glyph("M6 6l12 12M18 6 6 18")}
                }
            }
            if !d.folded {
                p { class: "mb-1.5 mt-2 break-words", "data-role": "ask-question", {q.question.clone()} }
                if let Some(picture) = q.image.clone() {
                    div { key: "{at}-picture", class: "mb-1.5",
                        Shown { url: url_of(&picture), picture }
                    }
                }
                for (i, label, hint, picture) in options {
                    // The picture is beside the label, not in it: a click on it picks nothing.
                    div { key: "{at}-{i}", class: "flex items-start gap-2",
                        label { class: "grid min-w-0 flex-1 cursor-pointer grid-cols-[16px_18px_1fr] gap-2 rounded-lg px-1.5 py-1.5 hover:bg-[var(--hover-bg)]", "data-role": "ask-option",
                            span { class: "text-[var(--text-muted)]", {(i + 1).to_string()} }
                            input {
                                class: "mt-1 accent-[var(--accent-c)]",
                                r#type: if q.multi { "checkbox" } else { "radio" },
                                name: group.clone(),
                                checked: d.picks(at).contains(&i),
                                onchange: {
                                    let qs = qs.clone();
                                    move |_| change(&|d| { d.choose(&qs, i); Act::Stay })
                                },
                            }
                            span { class: "min-w-0 break-words",
                                strong { class: "font-semibold", {label} }
                                br {}
                                span { class: "text-xs text-[var(--text-muted)]", {hint} }
                            }
                        }
                        if let Some(picture) = picture {
                            div { class: "max-w-[40%] shrink-0 py-1.5",
                                Shown { url: url_of(&picture), picture, small: true }
                            }
                        }
                    }
                }
                if other_on {
                    input {
                        class: "my-1 w-full rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5",
                        r#type: "text",
                        "aria-label": t("assistant.ask_other_label"),
                        placeholder: t("assistant.ask_other_place"),
                        "data-role": "ask-other",
                        onmounted: |e| async move { let _ = e.set_focus(true).await; },
                        value: other_text,
                        oninput: move |e| {
                            let text = e.value();
                            change(&|d| { d.set_other(&typed, text.clone()); Act::Stay });
                        },
                        // Typing a number here is text, not a pick; Esc still cancels.
                        onkeydown: |e: KeyboardEvent| {
                            if e.key() != Key::Escape {
                                e.stop_propagation();
                            }
                        },
                    }
                }
                button {
                    class: "mt-2 w-full rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1.5 font-semibold text-[var(--accent-fg)] disabled:opacity-45",
                    r#type: "button",
                    "data-role": "ask-next",
                    disabled: !d.done(&qs, at),
                    onclick: move |_| change(&|d| d.next(&next)),
                    {d.button_words(&qs)}
                }
                p { class: "mt-1.5 text-xs text-[var(--text-muted)]", {t("assistant.ask_keys")} }
            }
        }
    }
}
