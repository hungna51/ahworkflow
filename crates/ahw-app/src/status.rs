//! The Inspector's status tab (G2 V28): the selected block's state and pause
//! reason, its queue, the workflow's jobs a page at a time, the block's event
//! log kept current from the engine events, and a button to its workspace.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use ahw_core::engine::BlockState;
use ahw_core::events::{Event, EventKind};
use ahw_core::snapshot::{self, LOG_LINES};
use dioxus::html::geometry::PixelsVector2D;
use dioxus::prelude::*;

use crate::canvas::draw::BlockStates;
use crate::job_view::JobView;
use crate::run::{PaneHost, switch_block};
use crate::state::{BlockLog, UiState};
use crate::strings::t;
use crate::tabs::{OpenFolder, SystemOpener};

/// Within this many px of the end counts as reading the end of the log.
const BOTTOM_SLACK: f64 = 4.0;

/// The folder the engine runs block `id`'s jobs in (`workspaces/<id>/<job>`).
pub fn workspace(dir: &Path, id: &str) -> PathBuf {
    dir.join("workspaces").join(id)
}

/// The folder of block `id` under the workflow folder: what "Xem trong khung Files" asks the pane to show.
pub fn workspace_rel(id: &str) -> PathBuf {
    PathBuf::from("workspaces").join(id)
}

/// What the Open folder button does (V31-04).
pub fn open_workspace(opener: &dyn OpenFolder, dir: &Path, id: &str) {
    opener.open_folder(&workspace(dir, id));
}

/// The log is scrolled to (or near) its end, so new lines should keep it there.
pub fn at_bottom(scroll_top: f64, scroll_height: i32, client_height: i32) -> bool {
    f64::from(scroll_height - client_height) - scroll_top <= BOTTOM_SLACK
}

/// What the tab shows of one block, read from disk then fed the live events.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockView {
    pub id: String,
    pub state: BlockState,
    pub queued: Vec<String>,
    pub inflight: Vec<String>,
    /// Top-level jobs, newest first, as many pages as were asked for.
    pub jobs: Vec<String>,
    /// Older jobs remain past `jobs`.
    pub more: bool,
    /// Oldest first, at most [`LOG_LINES`].
    pub log: VecDeque<Event>,
    /// Lines cut from the front of `log` so far. Plus a line's index it keys
    /// that line for good, so cutting the top removes nodes rather than
    /// shifting text, and the webview's scroll anchoring keeps the reader's place.
    pub dropped: u64,
    /// The block's live event count already folded in ([`BlockLog::total`]).
    seen: u64,
}

impl BlockView {
    /// Reads block `id` from disk. `seen` is its live event count right now,
    /// so later live events are added on top.
    pub fn load(dir: &Path, id: &str, seen: u64) -> io::Result<Self> {
        let q = snapshot::block(dir, id)?;
        let page = snapshot::jobs(dir, None)?;
        Ok(Self {
            id: id.to_owned(),
            state: q.state,
            queued: q.queued,
            inflight: q.inflight,
            jobs: page.jobs,
            more: page.more,
            log: snapshot::block_log(dir, id)?.into(),
            dropped: 0,
            seen,
        })
    }

    /// Adds the next page of older jobs.
    pub fn load_more(&mut self, dir: &Path) -> io::Result<()> {
        let page = snapshot::jobs(dir, self.jobs.last().map(String::as_str))?;
        self.jobs.extend(page.jobs);
        self.more = page.more;
        Ok(())
    }

    /// Folds in the live events not seen yet, then rereads the state, the
    /// queue and the newest jobs. Nothing new: nothing is read.
    pub fn catch_up(&mut self, dir: &Path, live: &BlockLog) -> io::Result<()> {
        let fresh = live.total.saturating_sub(self.seen);
        if fresh == 0 {
            return Ok(());
        }
        self.seen = live.total;
        let skip = live
            .lines
            .len()
            .saturating_sub(usize::try_from(fresh).unwrap_or(usize::MAX));
        for ev in live.lines.iter().skip(skip) {
            // An event can be on disk at load and arrive live just after; keep it once.
            let dup = self
                .log
                .iter()
                .rev()
                .take_while(|e| e.time_ms >= ev.time_ms)
                .any(|e| e == ev);
            if !dup {
                self.log.push_back(ev.clone());
            }
        }
        while self.log.len() > LOG_LINES {
            self.log.pop_front();
            self.dropped += 1;
        }
        let mut q = snapshot::block(dir, &self.id)?;
        // The engine sends `Finished` before it clears the job from in-flight,
        // and no later event rereads it, so trust the event over the disk.
        q.inflight.retain(|j| {
            !self
                .log
                .iter()
                .any(|e| e.job == *j && matches!(e.kind, EventKind::Finished))
        });
        (self.state, self.queued, self.inflight) = (q.state, q.queued, q.inflight);
        let page = snapshot::jobs(dir, None)?;
        match self.jobs.first().cloned() {
            None => (self.jobs, self.more) = (page.jobs, page.more),
            Some(newest) => {
                let newer: Vec<String> = page.jobs.into_iter().filter(|j| *j > newest).collect();
                self.jobs.splice(0..0, newer);
            }
        }
        Ok(())
    }
}

/// `HH:MM:SS` of an event time in UTC.
#[cfg(test)]
pub fn clock(time_ms: u64) -> String {
    let s = time_ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}

/// `HH:MM:SS` of an event time in the user's display time zone.
pub fn clock_in(time_ms: u64, d: &ahw_core::format::Display) -> String {
    ahw_core::format::fmt_clock(time_ms, d)
}

fn event_text(kind: &EventKind) -> String {
    match kind {
        EventKind::Queued => t("status.ev_queued").to_owned(),
        EventKind::Started => t("status.ev_started").to_owned(),
        EventKind::Finished => t("status.ev_finished").to_owned(),
        EventKind::BlockPaused { error } => format!("{} {error}", t("status.ev_paused")),
        EventKind::AwaitingApproval { .. } => t("status.ev_awaiting").to_owned(),
        EventKind::Approved { by } => format!("{} ({by})", t("status.ev_approved")),
        EventKind::Rejected { by, reason } => {
            format!("{} ({by}) {reason}", t("status.ev_rejected"))
        }
        EventKind::Cancelled { .. } => t("status.ev_cancelled").to_owned(),
        EventKind::ToolRun {
            exit_code,
            duration_ms,
            outcome,
            ..
        } => format!(
            "{} {outcome}, {} {}, {duration_ms} ms",
            t("status.ev_tool_run"),
            t("status.ev_exit"),
            exit_code.map_or("-".to_owned(), |c| c.to_string()),
        ),
        EventKind::WorkflowChanged { revision } => format!("{} {revision}", t("status.ev_changed")),
        EventKind::AiCall {
            model,
            tokens_in,
            tokens_out,
            ..
        } => format!(
            "{} {model}: {tokens_in} / {tokens_out} token",
            t("status.ev_ai_call")
        ),
        EventKind::AiToolCall { tool, .. } => format!("{} {tool}", t("status.ev_ai_tool")),
        EventKind::AiToolResult { tool, summary, .. } => {
            format!("{} {tool}: {summary}", t("status.ev_ai_tool_result"))
        }
        EventKind::AiFinal { steps } => format!("{} {steps} lượt", t("status.ev_ai_final")),
        EventKind::AiCache {
            cache_read,
            cache_write,
            ..
        } => format!("{}: {cache_read} / {cache_write}", t("status.ev_ai_cache")),
        EventKind::AiCliCost { usd } => format!("{}: {usd:.4} USD", t("status.ev_ai_cli_cost")),
        EventKind::AiKeep {
            action,
            key,
            turns,
            reason,
        } => ahw_core::ai::keep::keep_text(action, reason, key, *turns),
        EventKind::AwaitingPlugin { reason } => {
            format!("{} {reason}", t("status.ev_awaiting_plugin"))
        }
        EventKind::Resumed { .. } => t("status.ev_resumed").to_owned(),
        EventKind::CalledWorkflow {
            target_workflow,
            target_block,
            ..
        } => format!(
            "{} {target_workflow}, module {target_block}",
            t("status.ev_called_workflow")
        ),
        EventKind::CalledBy {
            caller_workflow,
            caller_block,
            ..
        } => format!(
            "{} {caller_workflow}, module {caller_block}",
            t("status.ev_called_by")
        ),
        EventKind::ListenerExited { plugin, error } => {
            format!("{} {plugin}: {error}", t("status.ev_listener_exited"))
        }
        EventKind::PluginNotify { plugin, message } => {
            format!("{} {plugin}: {message}", t("status.ev_plugin_notify"))
        }
    }
}

/// The classes of a log line: the four AI events each have a colour (G4), the rest none.
fn tone(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::AiCall { .. } => "whitespace-pre-wrap break-words text-[var(--accent-c)]",
        EventKind::AiToolCall { .. } => "whitespace-pre-wrap break-words text-[var(--warn)]",
        EventKind::AiToolResult { ok: false, .. } => {
            "whitespace-pre-wrap break-words text-[var(--err)]"
        }
        EventKind::AiToolResult { .. } | EventKind::AiFinal { .. } => {
            "whitespace-pre-wrap break-words text-[var(--ok)]"
        }
        _ => "whitespace-pre-wrap break-words",
    }
}

/// The newest `ToolRun` event of a block log, if the block ran a tool.
pub fn last_tool_run(log: &VecDeque<Event>) -> Option<&Event> {
    log.iter()
        .rev()
        .find(|e| matches!(e.kind, EventKind::ToolRun { .. }))
}

/// The most jobs that get a Cancel button in the tab: the ones nearest the front.
const CANCELABLE: usize = 5;

/// The tab for block `id` of the workflow in `dir`. Choosing another block
/// starts it over with that block's data.
#[component]
pub fn StatusTab(dir: PathBuf, id: String) -> Element {
    // A key resets a component only inside a list, so the list holds just this block.
    rsx! {
        for id in [id] {
            Status { key: "{id}", dir: dir.clone(), id }
        }
    }
}

#[component]
fn Status(dir: PathBuf, id: String) -> Element {
    let shown = crate::display::use_display();
    let ui = try_use_context::<Signal<UiState>>();
    let live_total = move |id: &str| ui.map_or(0, |u| u.peek().logs.get(id).map_or(0, |l| l.total));
    let mut view = use_signal({
        let (dir, id) = (dir.clone(), id.clone());
        move || BlockView::load(&dir, &id, live_total(&id)).map_err(|e| e.to_string())
    });
    let mut error = use_signal(|| None::<String>);
    let mut picked = use_signal(|| None::<String>);
    // The job whose Cancel was pressed once; a second press cancels.
    let mut confirm = use_signal(|| None::<String>);
    // The canvas's block states are the freshest: they follow the switch too.
    let states = try_use_context::<BlockStates>();
    let host = try_use_context::<PaneHost>();
    use_effect({
        let (dir, id) = (dir.clone(), id.clone());
        move || {
            let Some(ui) = ui else { return };
            let ui = ui.read();
            let Some(live) = ui.logs.get(&id) else { return };
            if let Ok(v) = view.write().as_mut()
                && let Err(e) = v.catch_up(&dir, live)
            {
                error.set(Some(e.to_string()));
            }
        }
    });
    let mut log_el = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let mut follow = use_signal(|| true);
    let to_end = move || {
        if let Some(el) = log_el() {
            spawn(async move {
                // Clamped to the end by the webview.
                let _ = el
                    .scroll(PixelsVector2D::new(0.0, 1e9), ScrollBehavior::Instant)
                    .await;
            });
        }
    };
    use_effect(move || {
        let _lines = view.read().as_ref().map_or(0, |v| v.log.len());
        if *follow.peek() {
            to_end();
        }
    });

    let v = match &*view.read() {
        Ok(v) => v.clone(),
        Err(e) => {
            return rsx! {
                p { class: "p-3 text-[var(--err)]", role: "alert", "data-role": "status-error",
                    "{t(\"status.read_error\")} {e}"
                }
            };
        }
    };
    let head = "text-xs font-semibold text-[var(--text-muted)]";
    // Any engine event can move a job, so the job view reads again after each one.
    let rev = ui.map_or(0, |u| u.read().logs.values().map(|l| l.total).sum());
    let state = states
        .and_then(|s| {
            s.0.read()
                .iter()
                .find(|b| b.id == id)
                .map(|b| b.state.clone())
        })
        .unwrap_or_else(|| v.state.clone());
    let resume = {
        let (dir, id, host) = (dir.clone(), id.clone(), host.clone());
        move |_| {
            let Some(PaneHost(host)) = &host else { return };
            match switch_block(host, &dir, &id, true) {
                Ok(_) => {
                    if let Some(mut s) = states {
                        s.reload(&dir);
                    }
                    view.set(
                        BlockView::load(&dir, &id, live_total(&id)).map_err(|e| e.to_string()),
                    );
                }
                Err(e) => error.set(Some(e)),
            }
        }
    };
    // Read on every render: any engine event draws this again (`rev` below).
    let parked: Vec<_> = (ahw_core::engine::parked_in(&dir).into_iter())
        .filter(|p| p.block == id)
        .collect();
    let (state_key, chip) = match &state {
        BlockState::Running => ("status.running", "font-semibold text-[var(--ok)]"),
        BlockState::PausedError { .. } => {
            ("status.paused_error", "font-semibold text-[var(--err)]")
        }
        BlockState::PausedManual => ("status.paused_manual", "font-semibold text-[var(--warn)]"),
    };
    let more = {
        let dir = dir.clone();
        move |_| {
            if let Ok(v) = view.write().as_mut()
                && let Err(e) = v.load_more(&dir)
            {
                error.set(Some(e.to_string()));
            }
        }
    };
    let folder_text = workspace(&dir, &id).display().to_string();
    let show_in_files = {
        let id = id.clone();
        move |_| {
            // Without the canvas around (a bare render) there is no pane to ask.
            if let Some(mut req) = try_use_context::<crate::files_dock::FilesRequest>() {
                req.0.set(Some(workspace_rel(&id)));
            }
        }
    };
    let open = {
        let (dir, id) = (dir.clone(), id.clone());
        move |_| open_workspace(&SystemOpener, &dir, &id)
    };
    rsx! {
        div { class: "flex flex-col gap-3 p-3", "data-role": "status-tab",
            if let Some(e) = error() {
                p { class: "text-[var(--err)]", role: "alert", "data-role": "status-error",
                    "{t(\"status.read_error\")} {e}"
                }
            }
            section { class: "flex flex-col gap-1",
                h3 { class: head, {t("status.state")} }
                p { class: chip, "data-role": "status-state", "data-state": state_key,
                    {t(state_key)}
                }
                if let BlockState::PausedError { error } = &state {
                    p {
                        class: "whitespace-pre-wrap break-words rounded border border-[var(--err)] p-2",
                        "data-role": "status-reason",
                        span { class: "font-semibold", "{t(\"status.reason\")} " }
                        {error.as_str()}
                    }
                }
                if state != BlockState::Running {
                    button {
                        class: "self-start rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "status-resume",
                        onclick: resume,
                        {t("status.resume")}
                    }
                }
            }
            if !parked.is_empty() {
                // Jobs the plugin holds: nobody approves them here, so there are no buttons.
                section { class: "flex flex-col gap-1", "data-role": "status-parked",
                    h3 { class: head, {t("status.parked_title")} }
                    ul {
                        for p in parked.iter() {
                            li { key: "{p.job}", "data-role": "status-parked-job",
                                "{crate::run::waiting_text(&p.reason, &id)} "
                                span { class: "font-mono text-xs text-[var(--text-muted)]", {p.job.as_str()} }
                            }
                        }
                    }
                }
            }
            section { class: "flex flex-col gap-1",
                h3 { class: head, {t("status.queue")} }
                p { "data-role": "status-counts",
                    "{v.queued.len()} {t(\"status.waiting\")} · {v.inflight.len()} {t(\"status.inflight\")}"
                }
                if let Some(first) = v.queued.first() {
                    p { "data-role": "status-head",
                        "{t(\"status.head\")} "
                        span { class: "font-mono", {first.as_str()} }
                    }
                }
                for j in v.inflight.iter().chain(v.queued.iter()).take(CANCELABLE) {
                    {
                        let armed = confirm().as_deref() == Some(j.as_str());
                        let (host, job) = (host.clone(), j.clone());
                        rsx! {
                            button {
                                key: "{j}",
                                class: "self-start rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                                r#type: "button",
                                "data-role": "status-cancel",
                                title: "{job}",
                                onclick: move |_| {
                                    if confirm().as_deref() != Some(job.as_str()) {
                                        confirm.set(Some(job.clone()));
                                        return;
                                    }
                                    confirm.set(None);
                                    let Some(PaneHost(host)) = &host else { return };
                                    error.set(host.cancel(&job).err().map(|e| e.to_string()));
                                },
                                if armed { {t("approval.confirm_cancel")} } else { "{t(\"approval.cancel\")} {j}" }
                            }
                        }
                    }
                }
            }
            section { class: "flex flex-col gap-1",
                h3 { class: head, {t("status.jobs")} }
                if v.jobs.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("status.no_jobs")} }
                } else {
                    ul { class: "max-h-48 overflow-y-auto font-mono text-xs", "data-role": "status-jobs",
                        for j in v.jobs.iter() {
                            li { key: "{j}",
                                button {
                                    class: "w-full rounded px-1 text-left hover:bg-[var(--hover-bg)] aria-pressed:bg-[var(--hover-bg)]",
                                    r#type: "button",
                                    "aria-pressed": "{picked().as_ref() == Some(j)}",
                                    "data-role": "status-job",
                                    onclick: {
                                        let j = j.clone();
                                        move |_| {
                                            let same = picked.peek().as_ref() == Some(&j);
                                            picked.set((!same).then(|| j.clone()));
                                        }
                                    },
                                    {j.as_str()}
                                }
                            }
                        }
                    }
                }
                if let Some(job) = picked() {
                    JobView { dir: dir.clone(), job, rev }
                }
                if v.more {
                    button {
                        class: "self-start rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "status-more",
                        onclick: more,
                        {t("status.more")}
                    }
                }
            }
            if let Some(Event { kind: EventKind::ToolRun { command, exit_code, duration_ms, outcome, stdout, stderr, truncated }, job, .. }) = last_tool_run(&v.log) {
                section { class: "flex flex-col gap-1", "data-role": "status-tool-run",
                    h3 { class: head, {t("status.tool_run")} }
                    p { class: "font-mono break-all", "{command.join(\" \")}" }
                    p { "{job} · {outcome} · {t(\"status.ev_exit\")} {exit_code.map_or(\"-\".to_owned(), |c| c.to_string())} · {duration_ms} ms" }
                    if *truncated {
                        p { class: "text-[var(--warn)]", {t("status.cut")} }
                    }
                    if !stdout.is_empty() {
                        pre { class: "max-h-32 overflow-auto whitespace-pre-wrap break-words rounded bg-[var(--bg)] p-1 text-xs", "data-role": "status-stdout", {stdout.as_str()} }
                    }
                    if !stderr.is_empty() {
                        pre { class: "max-h-32 overflow-auto whitespace-pre-wrap break-words rounded border border-[var(--err)] bg-[var(--bg)] p-1 text-xs", "data-role": "status-stderr", {stderr.as_str()} }
                    }
                }
            }
            section { class: "flex flex-col gap-1",
                h3 { class: head, {t("status.log")} }
                div {
                    class: "max-h-64 overflow-y-auto rounded border border-[var(--border-c)] bg-[var(--surface-2)] p-2 font-mono text-xs",
                    role: "log",
                    tabindex: "0",
                    "aria-label": t("status.log"),
                    "data-role": "status-log",
                    onmounted: move |e| {
                        log_el.set(Some(e.data()));
                        to_end();
                    },
                    onscroll: move |e| follow.set(at_bottom(e.scroll_top(), e.scroll_height(), e.client_height())),
                    if v.log.is_empty() {
                        p { class: "text-[var(--text-muted)]", {t("status.no_log")} }
                    }
                    for (i, ev) in v.log.iter().enumerate() {
                        p { key: "{v.dropped + i as u64}", class: tone(&ev.kind), "data-role": "status-line",
                            "{clock_in(ev.time_ms, &shown)} {ev.job} {event_text(&ev.kind)}"
                        }
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                button {
                    class: "rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    title: "{folder_text}",
                    "data-role": "status-open-folder",
                    onclick: open,
                    {t("status.open_folder")}
                }
                button {
                    class: "rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "status-view-in-files",
                    onclick: show_in_files,
                    {t("status.view_in_files")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::engine::Engine;
    use dioxus::dioxus_core::NoOpMutations;
    use std::fs;

    /// A temp copy of `examples/5-broken` after one run: `c` paused on its
    /// error with the job back in its queue, `after` switched off by hand.
    fn broken() -> (tempfile::TempDir, String) {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/5-broken");
        let tmp = tempfile::tempdir().unwrap();
        fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
        let engine = Engine::open(tmp.path()).unwrap();
        let job = engine.trigger("src", Some("x"), None).unwrap();
        engine.step().unwrap();
        assert!(engine.step().is_err());
        engine.pause("after").unwrap();
        (tmp, job)
    }

    fn html(dir: &Path, id: &str) -> String {
        #[component]
        fn Page(dir: PathBuf, id: String) -> Element {
            rsx! { StatusTab { dir, id } }
        }
        let props = PageProps {
            dir: dir.to_path_buf(),
            id: id.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(Page, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("no {role}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..at + html[at..].find('>').unwrap()]
    }

    fn ev(time_ms: u64, kind: EventKind) -> Event {
        Event {
            time_ms,
            job: "01J".into(),
            block: "c".into(),
            kind,
        }
    }

    #[test]
    fn h06_the_block_log_is_a_terminal_frame_of_the_real_events() {
        let (tmp, _job) = broken();
        let h = html(tmp.path(), "c");
        let log = tag(&h, "status-log");
        for class in ["font-mono", "bg-[var(--surface-2)]", "overflow-y-auto"] {
            assert!(log.contains(class), "{class}: {log}");
        }
        let lines = snapshot::block_log(tmp.path(), "c").unwrap();
        assert!(!lines.is_empty());
        assert_eq!(
            h.matches("data-role=\"status-line\"").count(),
            lines.len(),
            "one line per logged event"
        );
    }

    #[test]
    fn v39_01_every_control_of_the_status_tab_has_a_name() {
        let (tmp, _job) = broken();
        for block in ["c", "after"] {
            crate::a11y::assert_controls_named(&html(tmp.path(), block));
        }
    }

    /// W-24: the tab shows how the last tool run ended and what it printed, and a Cancel
    /// button for each job at the front of the block.
    #[test]
    fn w24_01_tool_run_details_and_cancel_buttons_show() {
        let (tmp, job) = broken();
        ahw_core::events::append(
            tmp.path(),
            &Event::now(
                &job,
                "c",
                EventKind::ToolRun {
                    command: vec!["tool".to_owned(), "--x".to_owned()],
                    exit_code: Some(3),
                    duration_ms: 42,
                    outcome: "exit".to_owned(),
                    stdout: "out text".to_owned(),
                    stderr: "boom".to_owned(),
                    truncated: true,
                },
            ),
        )
        .unwrap();
        let html = html(tmp.path(), "c");
        assert!(html.contains("data-role=\"status-tool-run\""));
        for part in ["tool --x", "42 ms", "exit"] {
            assert!(html.contains(part), "{part}");
        }
        assert!(html.contains("data-role=\"status-stdout\"") && html.contains("out text"));
        assert!(html.contains("data-role=\"status-stderr\"") && html.contains("boom"));
        assert!(html.contains(t("status.cut")));
        assert!(html.contains("data-role=\"status-cancel\""));
        // A block that never ran a tool shows no such section.
        assert!(!self::html(tmp.path(), "src").contains("status-tool-run"));
    }

    #[test]
    fn v28_01_the_three_block_states_and_the_pause_reason_show() {
        let (tmp, job) = broken();
        let c = html(tmp.path(), "c");
        assert!(tag(&c, "status-state").contains("data-state=\"status.paused_error\""));
        assert!(c.contains(t("status.paused_error")));
        let reason = &c[c.find("data-role=\"status-reason\"").unwrap()..];
        assert!(reason.contains(t("status.reason")) && reason.contains("no matching overload"));
        // The failed job waits in front of the queue.
        assert!(c[c.find("data-role=\"status-head\"").unwrap()..].contains(&job));
        assert!(c.contains(&format!("1 {}", t("status.waiting"))));

        let after = html(tmp.path(), "after");
        assert!(tag(&after, "status-state").contains("data-state=\"status.paused_manual\""));
        assert!(after.contains(t("status.paused_manual")));
        assert!(!after.contains("data-role=\"status-reason\""));

        let src = html(tmp.path(), "src");
        assert!(tag(&src, "status-state").contains("data-state=\"status.running\""));
        assert!(src.contains(t("status.running")));
        assert!(!src.contains("data-role=\"status-reason\""));
        assert!(!src.contains("data-role=\"status-head\""));
    }

    #[test]
    fn v28_02_job_list_shows_200_and_load_more_takes_the_next_page() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        // Ids sort like ULIDs: creation order.
        let mut all: Vec<String> = (0..450).map(|i| format!("01J{i:05}")).collect();
        for j in &all {
            fs::create_dir_all(dir.join("runs").join(j)).unwrap();
        }
        all.reverse(); // newest first

        let h = html(dir, "c");
        assert_eq!(h.matches("<li").count(), 200);
        assert!(h.contains(&all[0]) && h.contains(&all[199]) && !h.contains(&all[200]));
        let more = tag(&h, "status-more");
        assert!(more.contains("<button") && h.contains(t("status.more")));

        let mut v = BlockView::load(dir, "c", 0).unwrap();
        assert_eq!((v.jobs.len(), v.more), (200, true));
        v.load_more(dir).unwrap();
        assert_eq!((v.jobs.len(), v.more), (400, true));
        assert_eq!(v.jobs[..], all[..400]);
        v.load_more(dir).unwrap();
        assert_eq!((v.jobs.len(), v.more), (450, false));
        assert_eq!(v.jobs, all);

        // 200 jobs or fewer: no button.
        let few = tempfile::tempdir().unwrap();
        for j in &all[..200] {
            fs::create_dir_all(few.path().join("runs").join(j)).unwrap();
        }
        assert!(!html(few.path(), "c").contains("data-role=\"status-more\""));
    }

    #[test]
    fn v29_each_job_in_the_list_is_a_button_and_none_is_open_at_first() {
        let (tmp, job) = broken();
        let h = html(tmp.path(), "c");
        let button = tag(&h, "status-job");
        assert!(button.contains("<button") && button.contains("aria-pressed=\"false\""));
        assert!(h[h.find("data-role=\"status-job\"").unwrap()..].contains(&job));
        assert!(!h.contains("data-role=\"job-view\""));
    }

    #[test]
    fn v28_03_the_log_keeps_500_lines_and_adds_live_ones_at_the_end() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for i in 0..520 {
            ahw_core::events::append(dir, &ev(i, EventKind::Queued)).unwrap();
        }
        let h = html(dir, "c");
        assert_eq!(h.matches("data-role=\"status-line\"").count(), LOG_LINES);
        assert!(tag(&h, "status-log").contains("role=\"log\""));

        let mut v = BlockView::load(dir, "c", 0).unwrap();
        assert_eq!(v.log.front().unwrap().time_ms, 20);
        // The last disk line also arrives live (it raced the load): kept once.
        let mut live = BlockLog::default();
        for e in [
            ev(519, EventKind::Queued),
            ev(520, EventKind::Started),
            ev(521, EventKind::Finished),
        ] {
            live.total += 1;
            live.lines.push_back(e);
        }
        v.catch_up(dir, &live).unwrap();
        assert_eq!(v.log.len(), LOG_LINES);
        let tail: Vec<u64> = v.log.iter().rev().take(3).map(|e| e.time_ms).collect();
        assert_eq!(tail, [521, 520, 519]);
        assert_eq!(v.log.front().unwrap().time_ms, 22);
        // Two lines cut from the top: each line keeps its key (`dropped + index`),
        // so the webview drops nodes instead of shifting text under the reader.
        assert_eq!(v.dropped, 2);
        // Seen already: nothing changes.
        let before = v.clone();
        v.catch_up(dir, &live).unwrap();
        assert_eq!(v, before);

        // Follow new lines only when the user is at the end.
        assert!(at_bottom(600.0, 800, 200), "at the end");
        assert!(at_bottom(597.0, 800, 200), "within slack");
        assert!(!at_bottom(300.0, 800, 200), "reading above");
        assert!(at_bottom(0.0, 100, 200), "shorter than the box");
    }

    #[test]
    fn a_finished_job_is_not_counted_in_flight_while_the_engine_clears_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let q = ahw_core::store::Queue::open(dir, "c").unwrap();
        q.push("01J", b"{}").unwrap();
        q.take().unwrap();
        let mut v = BlockView::load(dir, "c", 0).unwrap();
        assert_eq!(v.inflight, ["01J"]);
        // `Finished` arrives while the job is still in flight on disk.
        let live = BlockLog {
            total: 1,
            lines: [ev(1, EventKind::Finished)].into(),
        };
        v.catch_up(dir, &live).unwrap();
        assert!(v.inflight.is_empty());
    }

    /// E-06: the log follows the display time zone without the window being rebuilt.
    #[test]
    fn e06_log_lines_show_the_display_time_zone() {
        #[component]
        fn Page(dir: PathBuf, offset: i32) -> Element {
            rsx! { crate::display::At { offset_min: offset, StatusTab { dir, id: "c".to_owned() } } }
        }
        let tmp = tempfile::tempdir().unwrap();
        ahw_core::events::append(tmp.path(), &ev(3_723_000, EventKind::Queued)).unwrap();
        let at = |offset| {
            let mut dom = VirtualDom::new_with_props(
                Page,
                PageProps {
                    dir: tmp.path().to_path_buf(),
                    offset,
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        assert!(at(0).contains("01:02:03"));
        assert!(at(540).contains("10:02:03") && !at(540).contains("01:02:03"));
    }

    #[test]
    fn clock_in_moves_by_the_offset_and_clock_stays_utc() {
        let d = ahw_core::format::Display {
            offset_min: 420,
            date: Default::default(),
        };
        assert_eq!(clock_in(3_723_000, &d), "08:02:03");
        assert_eq!(clock(3_723_000), "01:02:03");
    }

    #[test]
    fn v28_03_log_lines_read_in_vietnamese_with_time_and_job() {
        assert_eq!(clock(3_723_000), "01:02:03");
        let paused = event_text(&EventKind::BlockPaused {
            error: "hỏng".into(),
        });
        assert_eq!(paused, format!("{} hỏng", t("status.ev_paused")));
        let (tmp, job) = broken();
        let h = html(tmp.path(), "c");
        assert!(h.contains(&format!("{job} {}", t("status.ev_queued"))));
        assert!(h.contains(&format!("{job} {}", t("status.ev_paused"))));
    }

    #[test]
    fn v28_04_open_folder_points_at_the_block_workspace() {
        let (tmp, _) = broken();
        let want = tmp.path().join("workspaces").join("src");
        assert_eq!(workspace(tmp.path(), "src"), want);
        assert!(want.is_dir(), "the engine ran src's job in that folder");
        let h = html(tmp.path(), "src");
        let button = tag(&h, "status-open-folder");
        assert!(button.contains("<button"));
        assert!(button.contains(&format!("title=\"{}\"", want.display())));
        assert!(h.contains(t("status.open_folder")));
    }

    /// FL-17: the status tab has "Xem trong khung Files" beside the button that opens the File
    /// Explorer, and the request is the block's workspace folder.
    #[test]
    fn fl17_the_status_tab_has_a_view_in_files_button_beside_open_folder() {
        let (tmp, _) = broken();
        let h = html(tmp.path(), "src");
        let open = h.find("status-open-folder").unwrap();
        let view = h.find("status-view-in-files").unwrap();
        assert!(open < view, "beside it, after it");
        assert!(tag(&h, "status-view-in-files").starts_with("<button"));
        assert!(h.contains("Xem trong khung Files"));
        // The two buttons are one row's neighbours: no other control between them.
        assert!(!h[open..view].contains("<input") && h[open..view].matches("<button").count() == 1);
        assert_eq!(
            workspace_rel("src"),
            PathBuf::from("workspaces").join("src")
        );
        assert_eq!(
            workspace(tmp.path(), "src"),
            tmp.path().join(workspace_rel("src"))
        );
        crate::a11y::assert_controls_named(&h);
    }

    /// FL-18: a block that has not run has no workspace; the button still works (it is not
    /// disabled) and the pane tells the user there is no data.
    #[test]
    fn fl18_a_block_with_no_workspace_still_has_the_button_enabled() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("workflow.json"),
            r#"{"schema_version":1,"blocks":[{"id":"idle","kind":"manual_input"}],"wires":[]}"#,
        )
        .unwrap();
        assert!(!workspace(tmp.path(), "idle").exists());
        let h = html(tmp.path(), "idle");
        let button = tag(&h, "status-view-in-files");
        assert!(
            button.starts_with("<button") && !button.contains("disabled"),
            "{button}"
        );
    }

    #[test]
    fn v31_03_resume_shows_only_while_paused_and_resumes_the_block() {
        let (tmp, _) = broken();
        for id in ["c", "after"] {
            let h = html(tmp.path(), id);
            assert!(tag(&h, "status-resume").starts_with("<button"), "{id}");
            assert!(h.contains(t("status.resume")));
        }
        assert!(!html(tmp.path(), "src").contains("status-resume"));

        let ctx = ahw_core::context::Context::new();
        let _regs = ahw_core::registry::register_builtins(&ctx).unwrap();
        let host = ahw_core::host::Host::new(tmp.path(), ctx);
        assert_eq!(
            switch_block(&host, tmp.path(), "c", true).unwrap(),
            BlockState::Running
        );
        assert!(!html(tmp.path(), "c").contains("status-resume"));
    }

    #[derive(Default)]
    struct FakeOpener(std::cell::RefCell<Vec<PathBuf>>);

    impl OpenFolder for FakeOpener {
        fn open_folder(&self, dir: &Path) {
            self.0.borrow_mut().push(dir.to_owned());
        }
    }

    #[test]
    fn v31_04_open_folder_calls_the_opener_with_the_block_workspace() {
        let (tmp, _) = broken();
        let fake = FakeOpener::default();
        open_workspace(&fake, tmp.path(), "src");
        assert_eq!(
            *fake.0.borrow(),
            [tmp.path().join("workspaces").join("src")]
        );
        assert!(tag(&html(tmp.path(), "src"), "status-open-folder").starts_with("<button"));
    }

    #[test]
    fn v28_05_choosing_another_block_reloads_everything() {
        #[component]
        fn Switch(dir: PathBuf) -> Element {
            let id = use_context::<Signal<String>>();
            rsx! { StatusTab { dir, id: id() } }
        }
        let (tmp, job) = broken();
        let mut dom = VirtualDom::new_with_props(
            Switch,
            SwitchProps {
                dir: tmp.path().to_path_buf(),
            },
        );
        let mut id = dom.in_runtime(|| Signal::new_in_scope("c".to_owned(), ScopeId::ROOT));
        dom.provide_root_context(id);
        dom.rebuild_in_place();
        let c = dioxus_ssr::render(&dom);
        assert!(c.contains("status.paused_error") && c.contains(&job));

        dom.in_runtime(|| id.set("after".to_owned()));
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate(&mut NoOpMutations);
        let after = dioxus_ssr::render(&dom);
        assert!(after.contains("data-state=\"status.paused_manual\""));
        assert!(!after.contains("data-role=\"status-reason\""));
        assert!(!after.contains("data-role=\"status-head\""));
    }

    /// A-24: the log of an `ai` block shows its four kinds of event, each in its own colour,
    /// and a tool that failed in the error colour.
    #[test]
    fn a24_02_the_log_shows_the_ai_events_with_a_colour_each() {
        let (tmp, job) = broken();
        let kinds = [
            EventKind::AiCall {
                model: "m1".into(),
                tokens_in: 12,
                tokens_out: 3,
                price_in: 1.0,
                price_out: 2.0,
                duration_ms: 5,
            },
            EventKind::AiToolCall {
                tool: "read".into(),
                args: "{}".into(),
            },
            EventKind::AiToolResult {
                tool: "read".into(),
                ok: false,
                summary: "không đọc được".into(),
            },
            EventKind::AiFinal { steps: 2 },
        ];
        for kind in &kinds {
            ahw_core::events::append(tmp.path(), &Event::now(&job, "c", kind.clone())).unwrap();
        }
        let h = html(tmp.path(), "c");
        for kind in &kinds {
            assert!(h.contains(&event_text(kind)), "{kind:?}");
        }
        let line = |needle: &str| {
            let at = h.find(needle).unwrap();
            let start = h[..at].rfind("<p ").unwrap();
            h[start..at].to_owned()
        };
        let tones: Vec<_> = kinds.iter().map(|k| tone(k)).collect();
        assert_eq!(tones.len(), 4);
        assert!(tones[2].contains("--err"));
        assert!(line(&event_text(&kinds[2])).contains("--err"));
        assert!(line(&event_text(&kinds[3])).contains("--ok"));
    }
}

/// G7 L5, LN-34 and LN-35 (docs/specs/G7-tien-trinh-nghe-cua-plugin/tests.md).
#[cfg(test)]
mod g7_tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    /// A workflow folder with one wait block `m`, never run.
    fn flow() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let port = |name: &str| json!([{ "name": name, "type": "json" }]);
        let flow = json!({ "schema_version": 1, "wires": [], "blocks": [
            { "id": "m", "kind": "ln-cho", "inputs": port("in"), "outputs": port("out") },
        ] });
        fs::write(tmp.path().join("workflow.json"), flow.to_string()).unwrap();
        tmp
    }

    fn html(dir: &Path, id: &str) -> String {
        #[component]
        fn Page(dir: PathBuf, id: String) -> Element {
            rsx! { StatusTab { dir, id } }
        }
        let props = PageProps {
            dir: dir.to_path_buf(),
            id: id.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(Page, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn ln_34_a_job_waiting_for_the_plugin_shows_waiting_with_the_reason() {
        let tmp = flow();
        let marks = tmp.path().join("state/parked/m");
        fs::create_dir_all(&marks).unwrap();
        let mark = |job: &str, reason: &str, at: u64| {
            let json = json!({ "key": job, "reason": reason, "since_ms": at });
            fs::write(marks.join(format!("{job}.json")), json.to_string()).unwrap();
        };
        mark("J1", "chờ người check trả lời", 1);
        mark("J2", "", 2);
        let h = html(tmp.path(), "m");
        let section = &h[h
            .find("data-role=\"status-parked\"")
            .expect("the waiting section")..];
        assert!(
            section.contains("Đang chờ: chờ người check trả lời"),
            "{section}"
        );
        assert!(section.contains("J1") && section.contains("J2"));
        assert!(
            section.contains("Đang chờ: m"),
            "no reason: the name of the module"
        );
        // Not a job waiting for approval: no list entry and no buttons for a person.
        assert!(ahw_core::engine::pending_in(tmp.path()).unwrap().is_empty());
        assert!(!h.contains("approval-approve") && !h.contains("approval-reject"));
        assert!(!h.contains(t("approval.approve")) && !h.contains(t("approval.reject")));
        crate::a11y::assert_controls_named(&h);

        assert_eq!(crate::run::waiting_text("lý do", "m"), "Đang chờ: lý do");
        assert_eq!(
            crate::run::waiting_text("  ", "Chờ check"),
            "Đang chờ: Chờ check"
        );
    }

    #[test]
    fn ln_35_a_block_paused_by_a_dead_listener_shows_the_reason_and_resume() {
        let tmp = flow();
        let error = "tiến trình nghe của plugin `p` đã thoát, mã thoát 3\nstderr:\nhong roi";
        fs::create_dir_all(tmp.path().join("state/blocks")).unwrap();
        let state = json!({ "state": "paused_error", "error": error });
        fs::write(tmp.path().join("state/blocks/m.json"), state.to_string()).unwrap();
        let h = html(tmp.path(), "m");
        let reason = &h[h.find("data-role=\"status-reason\"").expect("the reason")..];
        assert!(
            reason.contains("mã thoát 3") && reason.contains("hong roi"),
            "{reason}"
        );
        let at = h
            .find("data-role=\"status-resume\"")
            .expect("the resume button");
        assert!(
            h[..at]
                .rfind("<button")
                .is_some_and(|b| !h[b..at].contains('>'))
        );
        crate::a11y::assert_controls_named(&h);

        // What the button does: the block runs again.
        let host = ahw_core::host::Host::open(tmp.path()).unwrap();
        let state = crate::run::switch_block(&host, tmp.path(), "m", true).unwrap();
        assert_eq!(state, BlockState::Running);
    }
}
