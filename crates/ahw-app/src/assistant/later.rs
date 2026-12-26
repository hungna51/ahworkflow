//! What a chat does after its answer (G25 articles 24 to 28): the work that runs behind it, and
//! what it planned.

use dioxus::prelude::*;

use ahw_core::assistant::pool::MAX_RUNNING;
use ahw_core::assistant::rest::Job;
use ahw_core::assistant::schedule::{self, Planned};

use super::Assistant;
use super::claude::now_ms;
use crate::strings::t;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Later {
    pub jobs: Vec<Job>,
    /// Id, when and what.
    pub plans: Vec<(u64, String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaterAct {
    StopJob(String),
    Cancel(u64),
}

impl Assistant {
    /// What chat `id` still does or will do.
    pub fn later(&self, id: &str) -> Later {
        let (now, r) = (now_ms(), self.redactor());
        let plans = schedule::list(&self.data_dir, id).unwrap_or_default();
        Later {
            jobs: self.pool.jobs(id),
            plans: (plans.into_iter())
                .map(|p| (p.id, p.when(now), r.redact(&p.text)))
                .collect(),
        }
    }

    pub fn act_later(&self, id: &str, act: LaterAct) -> Result<(), String> {
        match act {
            // It may have ended a moment ago.
            LaterAct::StopJob(job) => {
                self.pool.stop_job(id, &job);
                Ok(())
            }
            LaterAct::Cancel(plan) => schedule::cancel(&self.data_dir, id, plan).map(drop),
        }
    }

    /// What quitting the app stops.
    pub fn all_jobs(&self) -> Vec<String> {
        let r = self.redactor();
        (self.pool.all_jobs().iter())
            .map(|j| r.redact(&j.what))
            .collect()
    }

    /// Sends what is due at `now` into its chat, like a message of the user. A chat that works or
    /// has messages waiting gets it later: until then it stays in the file.
    pub fn run_due(&self, now: u64) -> Result<(), String> {
        let ready = |p: &Planned| {
            let active = self.pool.active();
            active.len() < MAX_RUNNING
                && active.iter().all(|(c, _)| *c != p.chat)
                && self.queued(&p.chat).is_empty()
        };
        for p in schedule::due(&self.data_dir, now, ready)? {
            // A chat that is gone takes its plans with it.
            if self.sessions().open(&p.chat).is_err() {
                let _ = schedule::cancel(&self.data_dir, &p.chat, p.id);
                continue;
            }
            self.post_planned(&p, now);
        }
        Ok(())
    }

    fn post_planned(&self, p: &Planned, now: u64) {
        let text = (t("assistant.plan_message").replace("{when}", &p.when(now)))
            .replace("{text}", &p.text);
        if let Err(why) = self.post(&p.chat, &text, &[], "") {
            self.keep_waiting(&p.chat, text, why);
        }
    }
}

const ROW: &str = "mx-2.5 mb-2 flex shrink-0 items-center gap-2 rounded-[10px] border border-dashed border-[var(--border-c)] py-1 pl-3 pr-1.5";
const BUTTON: &str = "shrink-0 rounded-md border border-[var(--border-c)] px-2 py-0.5 text-xs hover:bg-[var(--hover-bg)]";

/// One row for each piece of work and each plan, with the button that ends it.
pub fn rows(later: Later, on: EventHandler<LaterAct>) -> Element {
    let jobs = (later.jobs.into_iter()).map(|j| {
        let label = t("assistant.job_label").to_owned();
        (
            "job",
            label,
            j.what,
            t("assistant.job_stop"),
            LaterAct::StopJob(j.id),
        )
    });
    let plans = (later.plans.into_iter()).map(|(id, when, text)| {
        let label = t("assistant.plan_label").replace("{when}", &when);
        (
            "plan",
            label,
            text,
            t("assistant.plan_cancel"),
            LaterAct::Cancel(id),
        )
    });
    rsx! {
        for (i, (role, label, text, button, act)) in jobs.chain(plans).enumerate() {
            div { key: "{role}{i}", class: ROW, "data-role": role,
                span { class: "min-w-0 flex-1 break-words line-clamp-2", title: "{text}",
                    span { class: "text-xs text-[var(--text-muted)]", {label} " " }
                    {text.clone()}
                }
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "{role}-end",
                    "aria-label": "{button}: {text}",
                    onclick: move |_| on.call(act.clone()),
                    {button}
                }
            }
        }
    }
}
