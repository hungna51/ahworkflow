//! "Làm tới khi đạt" in the window (G31 part 3): the check after each turn, off the interface
//! thread, and the card of the goal above the box.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ahw_core::assistant::muc_tieu::{self, Check, End, Goal, MAX_TURNS, Next, State};
use ahw_core::assistant::session::SessionEvent as E;
use dioxus::prelude::*;

use super::{Assistant, lock};
use crate::quy_trinh::Installed;
use crate::strings::t;

#[derive(Debug, Clone, PartialEq)]
pub enum GoalAct {
    /// The card as the user left it.
    Start(Box<Goal>),
    Stop,
    Resume,
    /// The card, or a goal that waits, is thrown away.
    Drop,
}

impl Assistant {
    pub fn goal(&self, id: &str) -> Option<Goal> {
        muc_tieu::of(&self.data_dir, id)
    }

    fn note(&self, id: &str, text: &str) {
        if let Ok(log) = self.sessions().open(id) {
            // The chat goes on without the line.
            let _ = log.append(&E::SystemNote {
                text: self.redactor().redact(text),
            });
        }
    }

    pub fn act_goal(&self, id: &str, act: GoalAct) -> Result<(), String> {
        let dir = &self.data_dir;
        let goal = match act {
            GoalAct::Start(g) => {
                let events = self.lines(id);
                // Where the chat works; one without Claude Code works in the data folder.
                let cwd = (events.iter().rev())
                    .find_map(|l| match &l.event {
                        E::ClaudeSession { cwd, .. } => Some(cwd.into()),
                        _ => None,
                    })
                    .unwrap_or_else(|| dir.clone());
                muc_tieu::begin(dir, id, *g, &cwd, events.len())?
            }
            GoalAct::Resume => muc_tieu::resume(dir, id, self.lines(id).len())?,
            GoalAct::Stop | GoalAct::Drop => {
                let gone = muc_tieu::drop_goal(dir, id)?;
                if let Some(g) = gone.filter(|g| g.state != State::Offered) {
                    self.note(id, &End::Stopped.words(&g));
                    self.stop(id);
                }
                return Ok(());
            }
        };
        self.post(id, &goal.message(), &[], "")
            .map(drop)
            .inspect_err(|_| {
                let _ = muc_tieu::drop_goal(dir, id);
            })
    }

    /// Checks each goal whose chat came to rest. Called by the polling loop, shown panel or not.
    pub fn check_goals(self: &Arc<Self>) {
        for id in muc_tieu::running(&self.data_dir) {
            let works = self.pool.active().iter().any(|(c, _)| *c == id)
                || self.pool.resting(&id)
                || !self.queued(&id).is_empty();
            if works || !lock(&self.checking).insert(id.clone()) {
                continue;
            }
            let me = Arc::clone(self);
            std::thread::spawn(move || {
                me.check_goal(&id);
                lock(&me.checking).remove(&id);
            });
        }
    }

    fn check_goal(&self, id: &str) {
        let ask = Installed(self.data_dir.join("assistant").join("hoc"));
        let next = muc_tieu::after_turn(
            &self.data_dir,
            id,
            &self.lines(id),
            &ask,
            &self.redactor(),
            &AtomicBool::new(false),
        );
        match next {
            Ok(Next::Wait) => {}
            Ok(Next::Go(g)) => {
                self.note(id, &g.progress());
                if let Err(why) = self.post(id, &g.message(), &[], "") {
                    let _ = muc_tieu::drop_goal(&self.data_dir, id);
                    self.note(id, &End::Failed(why).words(&g));
                }
            }
            Ok(Next::Over(g, end)) => self.note(id, &end.words(&g)),
            Err(e) => eprintln!("muc-tieu: {e}"),
        }
    }
}

const FIELD: &str = "w-full rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1";
const PRIMARY: &str = "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)]";
const PLAIN: &str =
    "shrink-0 rounded-md border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)]";
const CARD: &str = "mx-2.5 mb-2 flex shrink-0 flex-col gap-2 rounded-xl border border-[var(--accent-c)] bg-[var(--surface)] p-3";
const PAUSED: &str = "mx-2.5 mb-2 flex shrink-0 flex-col gap-2 rounded-xl border border-[var(--warn)] bg-[var(--surface)] p-3";
const CODE: &str =
    "w-full rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1 font-mono text-xs";

/// The card of the goal of the chat on screen.
#[component]
pub fn GoalCard(goal: Goal, on: EventHandler<GoalAct>) -> Element {
    match goal.state {
        State::Offered => rsx! { GoalForm { goal, on } },
        State::Running => {
            let mut words = t("goal.turn")
                .replace("{n}", &goal.turn.to_string())
                .replace("{most}", &goal.most.to_string());
            if !goal.missing.is_empty() {
                words = format!("{words}: {} {}", t("goal.missing"), goal.missing.join("; "));
            }
            rsx! {
                section { class: CARD, "aria-label": t("goal.title"), "data-role": "goal-card",
                    div { class: "flex items-start gap-2",
                        div { class: "min-w-0 flex-1",
                            h3 { class: "break-words font-semibold line-clamp-2", {goal.want.clone()} }
                            p { class: "break-words text-xs text-[var(--text-muted)] line-clamp-2", role: "status", "data-role": "goal-turn", {words} }
                        }
                        button { class: PLAIN, r#type: "button", "data-role": "goal-stop", onclick: move |_| on.call(GoalAct::Stop), {t("assistant.stop")} }
                    }
                }
            }
        }
        State::Paused => rsx! {
            section { class: PAUSED, role: "alertdialog", "aria-label": t("goal.paused"), "data-role": "goal-card",
                h3 { class: "font-semibold", {t("goal.paused")} }
                p { class: "break-words line-clamp-2", {goal.want.clone()} }
                div { class: "flex flex-wrap gap-2",
                    button { class: PRIMARY, r#type: "button", "data-role": "goal-resume", onclick: move |_| on.call(GoalAct::Resume), {t("goal.resume")} }
                    button { class: PLAIN, r#type: "button", "data-role": "goal-drop", onclick: move |_| on.call(GoalAct::Drop), {t("goal.drop")} }
                }
            }
        },
    }
}

fn check_of(kind: &str, value: String) -> Check {
    match kind {
        "command" => Check::Command(value),
        "file" => Check::File(value),
        _ => Check::Read(value),
    }
}

fn kind_of(check: &Check) -> &'static str {
    match check {
        Check::Command(_) => "command",
        Check::File(_) => "file",
        Check::Read(_) => "read",
    }
}

#[component]
fn GoalForm(goal: Goal, on: EventHandler<GoalAct>) -> Element {
    let first = goal.clone();
    let mut g = use_signal(move || first);
    // Shown again with other words: the assistant changed its proposal.
    let mut was = use_signal(|| goal.clone());
    if *was.peek() != goal {
        was.set(goal.clone());
        g.set(goal);
    }
    let kind = kind_of(&g.read().check);
    let files = g.read().files.join(", ");
    rsx! {
        section { class: CARD, "aria-label": t("goal.title"), "data-role": "goal-card",
            h3 { class: "font-semibold", {t("goal.title")} }
            label { class: "flex flex-col gap-1 text-xs", {t("goal.want")}
                textarea { class: FIELD, rows: "2", "data-role": "goal-want", value: g.read().want.clone(), oninput: move |e| g.write().want = e.value() }
            }
            label { class: "flex flex-col gap-1 text-xs", {t("goal.check")}
                select { class: FIELD, "data-role": "goal-kind",
                    onchange: move |e| {
                        let value = g.peek().check.value().to_owned();
                        g.write().check = check_of(&e.value(), value);
                    },
                    for (k, words) in [("command", "goal.command"), ("file", "goal.file"), ("read", "goal.read")] {
                        option { key: "{k}", value: k, selected: k == kind, {t(words)} }
                    }
                }
            }
            textarea { class: CODE, rows: "2", "aria-label": t("goal.check_value"), "data-role": "goal-check",
                value: g.read().check.value().to_owned(),
                oninput: move |e| {
                    let kind = kind_of(&g.peek().check);
                    g.write().check = check_of(kind, e.value());
                },
            }
            if !files.is_empty() {
                p { class: "break-words text-xs text-[var(--text-muted)]", {t("goal.files").replace("{files}", &files)} }
            }
            label { class: "flex flex-col gap-1 text-xs", {t("goal.never")}
                textarea { class: FIELD, rows: "1", "data-role": "goal-never", value: g.read().never.clone(), oninput: move |e| g.write().never = e.value() }
            }
            label { class: "flex items-center justify-between gap-2 text-xs", {t("goal.most")}
                input { class: "rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1", r#type: "number", min: "1", max: "{MAX_TURNS}", "data-role": "goal-most",
                    value: "{g.read().most}",
                    onchange: move |e| {
                        if let Ok(n) = e.value().trim().parse::<u32>() {
                            g.write().most = n.clamp(1, MAX_TURNS);
                        }
                    },
                }
            }
            div { class: "flex flex-wrap gap-2",
                button { class: PRIMARY, r#type: "button", "data-role": "goal-start", onclick: move |_| on.call(GoalAct::Start(Box::new(g.peek().clone()))), {t("goal.start")} }
                button { class: PLAIN, r#type: "button", "data-role": "goal-drop", onclick: move |_| on.call(GoalAct::Drop), {t("goal.drop")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goal(state: State) -> Goal {
        let dir = tempfile::tempdir().unwrap();
        let args = serde_json::json!({ "want": "Bảng giá đủ 12 dòng", "check_kind": "command", "check": "node kiem.js",
            "files": ["mau.csv"], "never": "không sửa giá cũ" });
        let mut g = muc_tieu::offer(dir.path(), "c", &args, 10).unwrap();
        (g.state, g.turn) = (state, 3);
        g.missing = vec!["dòng 7".into(), "dòng 9".into()];
        g
    }

    fn draw(goal: Goal) -> String {
        #[component]
        fn Frame(goal: Goal) -> Element {
            rsx! { GoalCard { goal, on: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { goal });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(crate::a11y::unnamed_controls(&h).is_empty(), "{h}");
        h
    }

    #[test]
    fn g31_28_the_card_shows_every_part_and_the_user_may_change_it() {
        let h = draw(goal(State::Offered));
        for part in [
            "Bảng giá đủ 12 dòng",
            "node kiem.js",
            "không sửa giá cũ",
            "mau.csv",
            "value=\"10\"",
        ] {
            assert!(h.contains(part), "{part}: {h}");
        }
        for role in ["want", "kind", "check", "never", "most", "start", "drop"] {
            assert!(
                h.contains(&format!("data-role=\"goal-{role}\"")),
                "{role}: {h}"
            );
        }
    }

    #[test]
    fn g31_31_a_running_goal_says_its_turn_and_what_is_missing() {
        let h = draw(goal(State::Running));
        assert!(h.contains("Lượt 3/10: còn thiếu dòng 7; dòng 9"), "{h}");
        assert!(h.contains("goal-stop") && !h.contains("goal-start"));
    }

    #[test]
    fn g31_35_a_goal_that_was_cut_off_asks_to_go_on_or_drop_it() {
        let h = draw(goal(State::Paused));
        assert!(
            h.contains("goal-resume") && h.contains("goal-drop") && !h.contains("goal-stop"),
            "{h}"
        );
    }
}
