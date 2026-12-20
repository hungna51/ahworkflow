//! G17 A10 (item 24): the AI tab of the order window. The plugin only says where the `job` frame goes
//! (`doc.tab`); the data is AHW's: the state file `<workflow>/state/don/<ma_don>.json` and the job's
//! log, read through the core every 2 s while the window lives, and the buttons that start, pause and
//! resume the order's job (`Host::trigger_don`, `pause_don`, `resume_don`).
//!
//! Not in the core yet (item 24.4/24.6): a question shared with the assistant (`ChatState::WaitingConfirm`),
//! the choice buttons of a step, the "Xác nhận của bạn" list, step durations. A block that waits for an
//! approval shows its prompt with "Đồng ý" / "Từ chối" (`Host::approve` / `reject`) instead.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ahw_core::catalog;
use ahw_core::engine::{BlockState, Pending, don_in, pending_in};
use ahw_core::host::HostError;
use ahw_core::report::{self, JobReport};
use dioxus::prelude::*;

use crate::job_view::JobView;
use crate::run::Hosts;
use crate::strings::t;

/// What the window needs to reach the app's workflows; absent in tests.
#[derive(Clone)]
pub struct AiEnv {
    pub hosts: Hosts,
    pub ctx: ahw_core::context::Context,
    /// `<data dir>\workflows`.
    pub root: PathBuf,
}

#[derive(Clone)]
pub struct AiCtx(pub Option<AiEnv>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiStatus {
    None,
    Running,
    Waiting,
    Paused,
    Done,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Done,
    Running,
    Waiting,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub block: String,
    pub title: String,
    pub state: StepState,
    /// The prompt of an approval this step waits for.
    pub ask: Option<String>,
    pub error: Option<String>,
}

/// A workflow that can make the order, and the block that starts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wf {
    pub name: String,
    pub dir: PathBuf,
    pub block: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snap {
    /// The workflow holding the order's job.
    pub dir: Option<PathBuf>,
    pub job: String,
    pub status: AiStatus,
    pub steps: Vec<Step>,
    pub workflows: Vec<Wf>,
}

fn flat(r: &JobReport, passed: &mut Vec<String>, waiting: &mut Vec<(String, BlockState)>) {
    passed.extend(r.passed.iter().cloned());
    waiting.extend(r.waiting.iter().cloned());
    for c in &r.children {
        flat(c, passed, waiting);
    }
}

/// The status and the steps of a job. Pure: `paused` is the state file's, `asks` the approvals the
/// job waits at (block, prompt), `title` the block's display name.
pub fn analyze(
    paused: bool,
    ended: bool,
    passed: &[String],
    waiting: &[(String, BlockState)],
    asks: &[(String, String)],
    title: impl Fn(&str) -> String,
) -> (AiStatus, Vec<Step>) {
    let mut steps: Vec<Step> = Vec::new();
    for b in passed {
        if !steps.iter().any(|s| &s.block == b) {
            steps.push(step(b, StepState::Done, None, None, &title));
        }
    }
    for (b, st) in waiting {
        let ask = asks.iter().find(|a| &a.0 == b).map(|a| a.1.clone());
        let (state, error) = match st {
            _ if ask.is_some() => (StepState::Waiting, None),
            BlockState::PausedError { error } => (StepState::Failed, Some(error.clone())),
            _ => (StepState::Running, None),
        };
        steps.retain(|s| &s.block != b);
        steps.push(step(b, state, ask, error, &title));
    }
    let has = |s: StepState| steps.iter().any(|x| x.state == s);
    let status = if has(StepState::Waiting) {
        AiStatus::Waiting
    } else if has(StepState::Failed) {
        AiStatus::Failed
    } else if paused {
        AiStatus::Paused
    } else if ended && waiting.is_empty() && !passed.is_empty() {
        AiStatus::Done
    } else {
        AiStatus::Running
    };
    (status, steps)
}

fn step(
    b: &str,
    state: StepState,
    ask: Option<String>,
    error: Option<String>,
    title: &impl Fn(&str) -> String,
) -> Step {
    Step {
        block: b.to_owned(),
        title: title(b),
        state,
        ask,
        error,
    }
}

/// The block that starts a workflow for an order: a manual input, else one with no input port.
fn start_block(wf: &ahw_core::model::Workflow) -> Option<String> {
    let b = wf
        .blocks
        .iter()
        .find(|b| b.kind == "manual_input")
        .or_else(|| wf.blocks.iter().find(|b| b.inputs.is_empty()))?;
    Some(b.id.clone())
}

/// Reads the whole picture of order `ma_don` from disk; blocking.
pub fn read(root: &Path, ma_don: &str) -> Snap {
    let list = catalog::list(root).unwrap_or_default();
    let mut workflows = Vec::new();
    for e in list.iter().filter(|e| e.error.is_none()) {
        if let Ok(Some(st)) = don_in(&e.dir, ma_don) {
            let wf = catalog::open(&e.dir).ok();
            let title = |b: &str| {
                wf.as_ref()
                    .and_then(|w| w.blocks.iter().find(|x| x.id == b))
                    .map(|x| {
                        if x.title.is_empty() {
                            x.id.clone()
                        } else {
                            x.title.clone()
                        }
                    })
                    .unwrap_or_else(|| b.to_owned())
            };
            // No log yet (the job is queued): nothing passed, nothing waited at.
            let (mut passed, mut waiting) = (Vec::new(), Vec::new());
            if let Ok(r) = report::job(&e.dir, &st.job) {
                flat(&r, &mut passed, &mut waiting);
            }
            let asks: Vec<(String, String)> = pending_in(&e.dir)
                .unwrap_or_default()
                .into_iter()
                .filter(|p: &Pending| p.job.split('.').next() == Some(st.job.as_str()))
                .map(|p| (p.block, p.prompt))
                .collect();
            // A job that passed a block with a wire out is on its way, though no event says where yet.
            let ended = passed.last().is_some_and(|l| {
                wf.as_ref().is_some_and(|w| {
                    !w.wires
                        .iter()
                        .any(|x| x.from.split('.').next() == Some(l.as_str()))
                })
            });
            let (status, steps) = analyze(st.paused, ended, &passed, &waiting, &asks, title);
            return Snap {
                dir: Some(e.dir.clone()),
                job: st.job,
                status,
                steps,
                workflows,
            };
        }
        if let Some(block) = catalog::open(&e.dir).ok().as_ref().and_then(start_block) {
            workflows.push(Wf {
                name: e.name.clone(),
                dir: e.dir.clone(),
                block,
            });
        }
    }
    Snap {
        dir: None,
        job: String::new(),
        status: AiStatus::None,
        steps: Vec::new(),
        workflows,
    }
}

/// What a button does.
#[derive(Clone)]
enum Do {
    Start(Wf),
    Pause,
    Resume,
    Approve(String, bool),
}

fn act(env: &AiEnv, snap: &Snap, ma_don: &str, what: Do) -> Result<(), String> {
    let dir = match (&what, &snap.dir) {
        (Do::Start(w), _) => w.dir.clone(),
        (_, Some(d)) => d.clone(),
        _ => return Err(t("order.ai.err_none").to_owned()),
    };
    let host = env.hosts.get(&dir, env.ctx.clone());
    let e = |e: HostError| e.to_string();
    match what {
        Do::Start(w) => {
            // The engine must run for the job to move; one already running is fine.
            match host.start() {
                Ok(()) | Err(HostError::Running) => {}
                Err(x) => return Err(e(x)),
            }
            host.trigger_don(&w.block, Some(ma_don), None, ma_don)
                .map(drop)
                .map_err(e)
        }
        Do::Pause => host.pause_don(ma_don).map_err(e),
        Do::Resume => host.resume_don(ma_don).map_err(e),
        Do::Approve(block, yes) => {
            if yes {
                host.approve(&block, &snap.job).map_err(e)
            } else {
                host.reject(&block, &snap.job, None).map_err(e)
            }
        }
    }
}

fn status_key(s: AiStatus) -> &'static str {
    match s {
        AiStatus::None => "order.ai.none",
        AiStatus::Running => "order.ai.running",
        AiStatus::Waiting => "order.ai.waiting",
        AiStatus::Paused => "order.ai.paused",
        AiStatus::Done => "order.ai.done",
        AiStatus::Failed => "order.ai.failed",
    }
}

const BTN: &str = "rounded-lg border border-[var(--border-c)] px-3 py-1.5 text-xs font-semibold hover:bg-[var(--hover-bg)]";
const BTN_ON: &str =
    "rounded-lg bg-[var(--accent-c)] px-3 py-1.5 text-xs font-semibold text-[var(--accent-fg)]";

/// The tab strip entry and the panel of the `job` frame for order `ma_don`. Draws nothing without [`AiCtx`].
#[component]
pub fn AiTab(ma_don: String, label: String) -> Element {
    let Some(AiCtx(Some(env))) = try_use_context::<AiCtx>() else {
        return rsx! {};
    };
    let mut snap = use_signal(|| None::<Snap>);
    let mut tick = use_signal(|| 0u64);
    let mut note = use_signal(|| None::<String>);
    let mut pick = use_signal(|| 0usize);
    let mut busy = use_signal(|| false);
    // Every 2 s while the window lives: the future ends with the component.
    let poll = {
        let (env, ma) = (env.clone(), ma_don.clone());
        move || {
            let (env, ma) = (env.clone(), ma.clone());
            async move {
                loop {
                    let (root, ma) = (env.root.clone(), ma.clone());
                    if let Ok(s) = tokio::task::spawn_blocking(move || read(&root, &ma)).await
                        && snap.peek().as_ref() != Some(&s)
                    {
                        snap.set(Some(s));
                        *tick.write() += 1;
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    };
    use_future(poll);
    let run = {
        let (env, ma) = (env.clone(), ma_don.clone());
        move |what: Do| {
            let Some(s) = snap.peek().clone() else { return };
            let (env, ma) = (env.clone(), ma.clone());
            busy.set(true);
            spawn(async move {
                let (e2, m2, s2) = (env.clone(), ma.clone(), s.clone());
                let r = tokio::task::spawn_blocking(move || act(&e2, &s2, &m2, what)).await;
                note.set(match r {
                    Ok(Ok(())) => None,
                    Ok(Err(e)) => Some(e),
                    Err(e) => Some(e.to_string()),
                });
                let root = env.root.clone();
                if let Ok(s) = tokio::task::spawn_blocking(move || read(&root, &ma)).await {
                    snap.set(Some(s));
                    *tick.write() += 1;
                }
                busy.set(false);
            });
        }
    };
    let cur = snap.read().clone();
    let status = cur.as_ref().map_or(AiStatus::None, |s| s.status);
    let title = format!("{} {ma_don}", t("order.ai.title"));
    let (dir, job) = cur
        .as_ref()
        .map_or((None, String::new()), |s| (s.dir.clone(), s.job.clone()));
    let wfs = cur
        .as_ref()
        .map(|s| s.workflows.clone())
        .unwrap_or_default();
    let chosen = wfs.get(pick()).or(wfs.first()).cloned();
    let live = matches!(status, AiStatus::Running | AiStatus::Waiting);
    rsx! {
        div { class: "flex min-h-0 flex-1 flex-col gap-3", "data-role": "ai-tab", "data-ma-don": "{ma_don}",
            div { class: "flex items-start justify-between gap-2",
                div { class: "flex flex-col",
                    h2 { class: "text-sm font-bold", "data-role": "ai-title", {title} }
                    p { class: "text-xs text-[var(--text-muted)]", {t("order.ai.sub")} }
                }
                span {
                    class: if status == AiStatus::Failed { "shrink-0 rounded-full px-2 py-0.5 text-xs font-semibold text-[var(--err)] ring-1 ring-[var(--err)]" } else if status == AiStatus::Done { "shrink-0 rounded-full px-2 py-0.5 text-xs font-semibold text-[var(--ok)] ring-1 ring-[var(--ok)]" } else { "shrink-0 rounded-full px-2 py-0.5 text-xs font-semibold text-[var(--warn)] ring-1 ring-[var(--warn)]" },
                    role: "status", "aria-live": "polite", "data-role": "ai-status", "data-status": "{status:?}",
                    {t(status_key(status))}
                }
            }
            if let Some(n) = note() {
                p { class: "text-xs text-[var(--err)]", role: "alert", "data-role": "ai-note", {n} }
            }
            if status == AiStatus::None {
                div { class: "flex flex-col gap-2", "data-role": "ai-empty",
                    p { class: "text-sm text-[var(--text-muted)]", {t("order.ai.empty")} }
                    if cur.is_none() {
                        div { class: "ahw-skel h-8 w-1/2" }
                    } else if wfs.is_empty() {
                        p { class: "text-xs text-[var(--text-muted)]", "data-role": "ai-no-wf", {t("order.ai.no_wf")} }
                    } else {
                        label { class: "text-xs font-semibold", r#for: "ai-wf", {t("order.ai.pick")} }
                        select {
                            id: "ai-wf", class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] px-2 py-1.5 text-sm",
                            "data-role": "ai-wf",
                            onchange: move |e| pick.set(e.value().parse().unwrap_or(0)),
                            for (i, w) in wfs.iter().enumerate() {
                                option { key: "{i}", value: "{i}", selected: Some(&w.name) == chosen.as_ref().map(|c| &c.name), {w.name.clone()} }
                            }
                        }
                        button {
                            class: BTN_ON, r#type: "button", disabled: busy(), "data-role": "ai-start",
                            onclick: {
                                let (mut run, chosen) = (run.clone(), chosen.clone());
                                move |_| if let Some(w) = chosen.clone() { run(Do::Start(w)) }
                            },
                            {t("order.ai.start")}
                        }
                    }
                }
            } else {
                ol { class: "flex flex-col gap-2 overflow-y-auto", "data-role": "ai-steps",
                    if let Some(s) = &cur {
                        for st in s.steps.iter() {
                            li { key: "{st.block}", "data-role": "ai-step", "data-state": "{st.state:?}",
                                class: match st.state {
                                    StepState::Done => "rounded-lg border border-[var(--ok)] p-3",
                                    StepState::Waiting => "rounded-lg border border-[var(--warn)] p-3",
                                    StepState::Failed => "rounded-lg border border-[var(--err)] p-3",
                                    StepState::Running => "rounded-lg border border-[var(--accent-c)] p-3",
                                },
                                div { class: "flex items-center justify-between gap-2",
                                    span { class: "text-sm font-semibold", {st.title.clone()} }
                                    span { class: "text-xs font-bold", "aria-hidden": "true",
                                        match st.state {
                                            StepState::Done => rsx! { span { class: "text-[var(--ok)]", "✓" } },
                                            StepState::Waiting => rsx! { span { class: "text-[var(--warn)]", "!" } },
                                            StepState::Failed => rsx! { span { class: "text-[var(--err)]", "✕" } },
                                            StepState::Running => rsx! { span { class: "inline-block h-3 w-3 animate-spin rounded-full border-2 border-[var(--accent-c)] border-t-transparent motion-reduce:animate-none" } },
                                        }
                                    }
                                }
                                if let Some(e) = &st.error {
                                    p { class: "mt-1 whitespace-pre-wrap break-words text-xs text-[var(--err)]", {e.clone()} }
                                }
                                if let Some(q) = &st.ask {
                                    div { class: "mt-2 flex flex-col gap-2 rounded-lg bg-[var(--surface-2)] p-2", "data-role": "ai-ask",
                                        p { class: "text-sm", {q.clone()} }
                                        div { class: "flex gap-2",
                                            button {
                                                class: BTN_ON, r#type: "button", disabled: busy(), "data-role": "ai-yes",
                                                onclick: { let (mut run, b) = (run.clone(), st.block.clone()); move |_| run(Do::Approve(b.clone(), true)) },
                                                {t("order.ai.yes")}
                                            }
                                            button {
                                                class: BTN, r#type: "button", disabled: busy(), "data-role": "ai-no",
                                                onclick: { let (mut run, b) = (run.clone(), st.block.clone()); move |_| run(Do::Approve(b.clone(), false)) },
                                                {t("order.ai.no")}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div { class: "flex gap-2",
                    if live {
                        button { class: BTN, r#type: "button", disabled: busy(), "data-role": "ai-pause", onclick: { let mut run = run.clone(); move |_| run(Do::Pause) }, {t("order.ai.pause")} }
                    }
                    if status == AiStatus::Paused {
                        button { class: BTN_ON, r#type: "button", disabled: busy(), "data-role": "ai-resume", onclick: { let mut run = run.clone(); move |_| run(Do::Resume) }, {t("order.ai.resume")} }
                    }
                }
                if status == AiStatus::Done {
                    p { class: "text-sm text-[var(--ok)]", "data-role": "ai-done", {t("order.ai.done_note")} }
                }
                if let Some(dir) = dir {
                    details { class: "text-xs", "data-role": "ai-log",
                        summary { class: "cursor-pointer font-semibold", {t("order.ai.log")} }
                        JobView { dir, job, rev: tick() }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(b: &str) -> String {
        b.to_uppercase()
    }
    fn run() -> (String, BlockState) {
        ("b".to_owned(), BlockState::Running)
    }

    #[test]
    fn aj_10_status_reads_from_the_job_and_the_state_file() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let st = |paused,
                  passed: &[&str],
                  waiting: &[(String, BlockState)],
                  asks: &[(String, String)]| {
            analyze(paused, true, &p(passed), waiting, asks, name).0
        };
        assert_eq!(st(false, &["a"], &[run()], &[]), AiStatus::Running);
        assert_eq!(
            st(false, &[], &[], &[]),
            AiStatus::Running,
            "queued, no log yet"
        );
        assert_eq!(st(true, &["a"], &[run()], &[]), AiStatus::Paused);
        assert_eq!(st(false, &["a", "b"], &[], &[]), AiStatus::Done);
        assert_eq!(
            analyze(false, false, &p(&["a"]), &[], &[], name).0,
            AiStatus::Running,
            "a wire leads on"
        );
        let bad = [(
            "b".to_owned(),
            BlockState::PausedError { error: "x".into() },
        )];
        assert_eq!(st(false, &["a"], &bad, &[]), AiStatus::Failed);
        let ask = [("b".to_owned(), "ok?".to_owned())];
        let (s, steps) = analyze(true, true, &p(&["a"]), &[run()], &ask, name);
        assert_eq!(s, AiStatus::Waiting, "a question wins over a pause");
        assert_eq!(steps[1].ask.as_deref(), Some("ok?"));
        assert_eq!(
            (steps[0].title.as_str(), steps[0].state),
            ("A", StepState::Done)
        );
    }

    #[test]
    fn aj_10_a_job_found_by_its_order_and_an_order_without_one() {
        let tmp = tempfile::tempdir().unwrap();
        let wf = tmp.path().join("w");
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(
            wf.join("workflow.json"),
            r#"{"schema_version":1,"name":"Làm đơn","blocks":[{"id":"src","kind":"manual_input","outputs":[{"name":"text","type":"json"}]}],"wires":[]}"#,
        )
        .unwrap();
        let none = read(tmp.path(), "126165");
        assert_eq!((none.status, none.dir.is_some()), (AiStatus::None, false));
        assert_eq!(none.workflows.len(), 1);
        assert_eq!(none.workflows[0].block, "src");
        let engine = ahw_core::engine::Engine::open(&wf).unwrap();
        let job = engine
            .trigger_don("src", Some("x"), None, "126165")
            .unwrap();
        let got = read(tmp.path(), "126165");
        assert_eq!((got.status, got.job), (AiStatus::Running, job));
        engine.pause_don("126165").unwrap();
        assert_eq!(read(tmp.path(), "126165").status, AiStatus::Paused);
        engine.resume_don("126165").unwrap();
        assert_eq!(read(tmp.path(), "126165").status, AiStatus::Running);
        assert_eq!(read(tmp.path(), "other").status, AiStatus::None);
    }
}
