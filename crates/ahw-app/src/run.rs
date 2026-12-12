//! Run controls of a workflow tab (G2 V30): Run, Stop, Step, the engine status badge, and
//! view-only mode while another process holds the engine lock.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::context::Context;
use ahw_core::engine::BlockState;
use ahw_core::host::{Host, HostError, Status};
use ahw_core::snapshot;
use dioxus::prelude::*;

use crate::canvas::draw::WorkflowCanvas;
use crate::palette::BlockPalette;
use crate::strings::t;

/// How often the badge asks the host for its status.
const POLL: Duration = Duration::from_millis(500);

/// Which controls can be used in a status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Controls {
    pub run: bool,
    pub stop: bool,
    pub step: bool,
    /// The workflow can be edited (false only while another process runs it).
    pub edit: bool,
}

/// The button table of V30-01. An engine that failed is stopped: it can run again.
pub fn controls(s: &Status) -> Controls {
    let (run, stop, step, edit) = match s {
        Status::Stopped | Status::Failed(_) => (true, false, true, true),
        Status::Running => (false, true, false, true),
        Status::Stopping => (false, false, false, true),
        Status::LockedElsewhere => (false, false, false, false),
    };
    Controls {
        run,
        stop,
        step,
        edit,
    }
}

/// The badge text of a status.
pub fn badge(s: &Status) -> &'static str {
    t(match s {
        Status::Stopped => "engine.stopped",
        Status::Running => "engine.running",
        Status::Stopping => "engine.stopping",
        Status::LockedElsewhere => "engine.elsewhere",
        Status::Failed(_) => "engine.failed",
    })
}

/// A host error as the run bar shows it.
fn reason(e: &HostError) -> String {
    match e {
        HostError::LockedElsewhere => t("engine.elsewhere").to_owned(),
        e => format!("{} {e}", t("run.error")),
    }
}

/// Starts the engine; a workflow that does not pass `validate` does not start (V30-04).
pub fn run(host: &Host) -> Result<(), String> {
    host.start().map_err(|e| reason(&e))
}

/// The chip a block card shows (V31-02); a running block shows none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    /// Switched off by hand.
    Off,
    /// Paused on an error, with its waiting jobs.
    Error(usize),
    /// An `approval` block with this many jobs waiting for a person; not an error.
    Awaiting(usize),
}

pub fn chip(state: &BlockState, queued: usize) -> Option<Chip> {
    match state {
        BlockState::Running => None,
        BlockState::PausedManual => Some(Chip::Off),
        BlockState::PausedError { .. } => Some(Chip::Error(queued)),
    }
}

/// The chip of a block of `kind`: its pause chip, else, for an `approval` block, the jobs it
/// holds for a person (they stay inflight there).
pub fn block_chip(kind: &str, state: &BlockState, queued: usize, inflight: usize) -> Option<Chip> {
    chip(state, queued)
        .or_else(|| (kind == "approval" && inflight > 0).then_some(Chip::Awaiting(inflight)))
}

/// Resumes (`on`) or pauses block `id` through the host, then reads the state back,
/// so the UI shows what the host did, not what was asked (V31-01, V31-03).
pub fn switch_block(host: &Host, dir: &Path, id: &str, on: bool) -> Result<BlockState, String> {
    let done = if on { host.resume(id) } else { host.pause(id) };
    let why = |e: String| format!("{} {e}", t("block.switch_error"));
    done.map_err(|e| why(e.to_string()))?;
    Ok(snapshot::block(dir, id)
        .map_err(|e| why(e.to_string()))?
        .state)
}

/// The host of the open workflow tab, for the block switch and Resume (V31).
#[derive(Clone)]
pub struct PaneHost(pub Arc<Host>);

/// One host per workflow folder for the whole app, so switching tabs keeps an engine running.
#[derive(Clone, Default)]
pub struct Hosts(Rc<RefCell<HashMap<PathBuf, Arc<Host>>>>);

impl Hosts {
    fn get(&self, dir: &Path, ctx: Context) -> Arc<Host> {
        Arc::clone(
            self.0
                .borrow_mut()
                .entry(dir.to_owned())
                .or_insert_with(|| Arc::new(Host::new(dir, ctx))),
        )
    }

    /// Every host opened so far, for closing the app (V38).
    pub fn all(&self) -> Vec<Arc<Host>> {
        self.0.borrow().values().cloned().collect()
    }

    /// The folder of every host opened so far: only these can send engine events.
    pub fn dirs(&self) -> Vec<PathBuf> {
        self.0.borrow().keys().cloned().collect()
    }
}

/// Covers the window while closing waits for engines to stop (V38-01).
#[component]
pub fn ClosingNotice() -> Element {
    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-center justify-center bg-[var(--bg)] text-sm",
            role: "status",
            "data-role": "closing",
            {badge(&Status::Stopping)}
        }
    }
}

/// The run bar: three buttons, the engine badge and the last error.
#[component]
pub fn RunBar(
    status: Status,
    error: Option<String>,
    on_run: EventHandler<()>,
    on_stop: EventHandler<()>,
    on_step: EventHandler<()>,
) -> Element {
    let c = controls(&status);
    let step_note = (status == Status::Running).then(|| t("run.step_note"));
    let detail = match &status {
        Status::Failed(e) => Some(e.clone()),
        _ => None,
    };
    let button =
        "rounded border border-[var(--border-c)] px-3 py-1.5 text-sm hover:bg-[var(--hover-bg)]";
    rsx! {
        div {
            class: "flex shrink-0 items-center gap-2 border-b border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-sm",
            role: "toolbar",
            "aria-label": t("run.label"),
            "data-role": "run-bar",
            button { class: button, r#type: "button", "data-role": "run", disabled: !c.run,
                onclick: move |_| on_run.call(()), {t("run.run")}
            }
            button { class: button, r#type: "button", "data-role": "stop", disabled: !c.stop,
                onclick: move |_| on_stop.call(()), {t("run.stop")}
            }
            button { class: button, r#type: "button", "data-role": "step", disabled: !c.step,
                title: step_note, onclick: move |_| on_step.call(()), {t("run.step")}
            }
            span { class: "text-[var(--text-muted)]", role: "status", "data-role": "engine-status",
                title: detail, {badge(&status)}
            }
            if let Some(e) = error {
                span { class: "text-[var(--err)]", role: "alert", "data-role": "run-error", {e} }
            }
        }
    }
}

/// A workflow tab: run bar, palette and canvas. While another process runs the workflow
/// the palette is hidden and the canvas applies no edit (V30-03).
#[component]
pub fn WorkflowPane(dir: PathBuf, grid: bool) -> Element {
    let hosts = use_context::<Hosts>();
    let ctx = use_context::<Context>();
    let host = use_hook(|| hosts.get(&dir, ctx));
    use_context_provider(|| PaneHost(host.clone()));
    let mut status = use_signal(|| host.status());
    let mut error = use_signal(|| None::<String>);
    let poll = host.clone();
    use_future(move || {
        let host = poll.clone();
        async move {
            loop {
                tokio::time::sleep(POLL).await;
                let now = host.status();
                if *status.peek() != now {
                    status.set(now);
                }
            }
        }
    });
    // Stop and step wait for jobs, so they run off the UI thread.
    let mut blocking = move |host: Arc<Host>, f: fn(&Host) -> Result<(), HostError>| {
        error.set(None);
        let shown = host.clone();
        spawn(async move {
            let task = tokio::task::spawn_blocking(move || f(&host));
            if let Ok(Err(e)) = task.await {
                error.set(Some(reason(&e)));
            }
            status.set(shown.status());
        });
    };
    let (for_run, for_stop, for_step) = (host.clone(), host.clone(), host.clone());
    let c = controls(&status());
    rsx! {
        div { class: "flex min-h-0 flex-1 flex-col",
            RunBar {
                status: status(),
                error: error(),
                on_run: move |()| {
                    error.set(run(&for_run).err());
                    status.set(for_run.status());
                },
                on_stop: move |()| blocking(for_stop.clone(), Host::stop),
                on_step: move |()| blocking(for_step.clone(), |h| h.step().map(drop)),
            }
            div { class: "flex min-h-0 flex-1",
                if c.edit {
                    BlockPalette {}
                }
                WorkflowCanvas { dir, grid, editable: c.edit }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::context::Registration;
    use ahw_core::registry;
    use ahw_core::store::EngineLock;

    const ALL: [Status; 5] = [
        Status::Stopped,
        Status::Running,
        Status::Stopping,
        Status::LockedElsewhere,
        Status::Failed(String::new()),
    ];

    #[component]
    fn Bar(status: Status, error: Option<String>) -> Element {
        rsx! { RunBar { status, error, on_run: |()| {}, on_stop: |()| {}, on_step: |()| {} } }
    }

    fn bar(status: Status, error: Option<String>) -> String {
        let mut dom = VirtualDom::new_with_props(Bar, BarProps { status, error });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The opening tag of the element with `data-role="<role>"`.
    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("no {role} in {html}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..at + html[at..].find('>').unwrap()]
    }

    fn enabled(html: &str, role: &str) -> bool {
        !tag(html, role).contains("disabled")
    }

    #[test]
    fn v30_01_button_table() {
        let c = controls(&Status::Stopped);
        assert!(c.run && c.step && !c.stop);
        let c = controls(&Status::Running);
        assert!(c.stop && !c.run && !c.step);
        let c = controls(&Status::Stopping);
        assert!(!c.run && !c.stop && !c.step);
        let c = controls(&Status::LockedElsewhere);
        assert!(!c.run && !c.stop && !c.step && !c.edit);

        let h = bar(Status::Stopped, None);
        assert!(enabled(&h, "run") && enabled(&h, "step") && !enabled(&h, "stop"));

        let h = bar(Status::Running, None);
        assert!(enabled(&h, "stop") && !enabled(&h, "run") && !enabled(&h, "step"));
        assert!(
            tag(&h, "step").contains(t("run.step_note")),
            "a disabled step says why while running"
        );

        let h = bar(Status::Stopping, None);
        assert!(!enabled(&h, "run") && !enabled(&h, "stop") && !enabled(&h, "step"));
        assert!(h.contains("Đang dừng..."));

        let h = bar(Status::LockedElsewhere, None);
        assert!(!enabled(&h, "run") && !enabled(&h, "stop") && !enabled(&h, "step"));
        assert!(h.to_lowercase().contains("đang chạy ở nơi khác"));
    }

    #[test]
    fn v30_01_every_status_draws_its_own_badge() {
        let texts: Vec<_> = ALL.iter().map(badge).collect();
        for (i, a) in texts.iter().enumerate() {
            assert!(!texts[i + 1..].contains(a), "badge {a} used twice");
        }
        for s in ALL {
            let h = bar(s.clone(), None);
            assert!(h.contains(badge(&s)));
        }
    }

    fn workflow(wires: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let wf = format!(
            r#"{{"schema_version":1,"blocks":[{{"id":"a","kind":"manual_input",
            "outputs":[{{"name":"text","type":"text"}}]}}],"wires":[{wires}]}}"#
        );
        std::fs::write(dir.path().join("workflow.json"), wf).unwrap();
        dir
    }

    fn host(dir: &Path) -> (Host, Vec<Registration>) {
        let ctx = Context::new();
        let regs = registry::register_builtins(&ctx).unwrap();
        (Host::new(dir, ctx), regs)
    }

    /// The badge drawn for the host's status now.
    fn shown(host: &Host) -> String {
        let h = bar(host.status(), None);
        let open = tag(&h, "engine-status");
        let at = h.find(open).unwrap() + open.len() + 1;
        h[at..at + h[at..].find('<').unwrap()].to_owned()
    }

    #[test]
    fn v30_02_badge_follows_the_host() {
        let dir = workflow("");
        let (host, _regs) = host(dir.path());
        assert_eq!(shown(&host), badge(&Status::Stopped));

        run(&host).unwrap();
        assert_eq!(host.status(), Status::Running);
        assert_eq!(shown(&host), badge(&Status::Running));

        host.stop().unwrap();
        assert_eq!(shown(&host), badge(&Status::Stopped));

        let held = EngineLock::acquire(dir.path()).unwrap();
        assert_eq!(shown(&host), badge(&Status::LockedElsewhere));
        drop(held);
        assert_eq!(shown(&host), badge(&Status::Stopped));
    }

    #[component]
    fn Pane(dir: PathBuf) -> Element {
        use_context_provider(Hosts::default);
        use_context_provider(Context::new);
        rsx! { WorkflowPane { dir, grid: false } }
    }

    fn pane(dir: &Path) -> String {
        let mut dom = VirtualDom::new_with_props(
            Pane,
            PaneProps {
                dir: dir.to_owned(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn v30_03_the_pane_hides_the_palette_while_locked_elsewhere() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let dir = workflow("");

        let h = pane(dir.path());
        assert!(
            h.contains("data-role=\"palette\""),
            "editable pane shows the palette"
        );
        assert!(enabled(&h, "run"));

        let held = EngineLock::acquire(dir.path()).unwrap();
        let h = pane(dir.path());
        assert!(
            !h.contains("data-role=\"palette\""),
            "a view-only pane offers no block to add"
        );
        assert!(!enabled(&h, "run") && !enabled(&h, "stop") && !enabled(&h, "step"));
        assert!(h.contains(badge(&Status::LockedElsewhere)));
        drop(held);
    }

    #[test]
    fn v38_01_closing_shows_stopping_and_finds_the_running_host() {
        let mut dom = VirtualDom::new(ClosingNotice);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(
            h.contains("Đang dừng...") && h.contains("role=\"status\""),
            "{h}"
        );

        let dir = workflow("");
        let hosts = Hosts::default();
        let host = hosts.get(dir.path(), Context::new());
        hosts.get(dir.path(), Context::new());
        assert_eq!(hosts.all().len(), 1, "one host per folder");
        assert!(Arc::ptr_eq(&hosts.all()[0], &host));
    }

    #[test]
    fn v31_01_the_switch_calls_pause_or_resume_and_returns_what_the_host_wrote() {
        let dir = workflow("");
        let (host, _regs) = host(dir.path());
        let off = switch_block(&host, dir.path(), "a", false).unwrap();
        assert_eq!(off, BlockState::PausedManual);
        assert_eq!(snapshot::block(dir.path(), "a").unwrap().state, off);
        assert_eq!(chip(&off, 0), Some(Chip::Off));

        let on = switch_block(&host, dir.path(), "a", true).unwrap();
        assert_eq!(on, BlockState::Running);
        assert_eq!(chip(&on, 4), None);

        // A refusal says why and leaves the state as it was.
        let why = switch_block(&host, dir.path(), "nowhere", false).unwrap_err();
        assert!(why.starts_with(t("block.switch_error")) && why.contains("nowhere"));
        assert_eq!(
            snapshot::block(dir.path(), "a").unwrap().state,
            BlockState::Running
        );
    }

    #[test]
    fn v30_04_an_invalid_workflow_does_not_run_and_says_why() {
        let dir = workflow(r#"{"from":"a.text","to":"nowhere.text"}"#);
        let (host, _regs) = host(dir.path());
        let why = run(&host).unwrap_err();
        assert!(why.starts_with(t("run.error")), "{why}");
        assert!(
            why.contains("nowhere"),
            "the reason names the problem: {why}"
        );
        assert_eq!(host.status(), Status::Stopped);

        let h = bar(host.status(), Some(why.clone()));
        assert!(tag(&h, "run-error").contains("role=\"alert\""));
        assert!(h.contains(t("run.error")) && h.contains("nowhere"), "{h}");
    }
}

#[cfg(test)]
mod g3_tests {
    use super::*;

    /// W-22: jobs held at an approval block show a chip that is not the error chip.
    #[test]
    fn w22_03_approval_block_with_waiting_jobs_shows_the_awaiting_chip_only_when_running() {
        let running = BlockState::Running;
        assert_eq!(
            block_chip("approval", &running, 0, 3),
            Some(Chip::Awaiting(3))
        );
        assert_eq!(block_chip("approval", &running, 0, 0), None);
        assert_eq!(block_chip("process", &running, 0, 3), None);
        // A pause chip still wins: an off or failed block says so first.
        assert_eq!(
            block_chip("approval", &BlockState::PausedManual, 0, 3),
            Some(Chip::Off)
        );
    }
}
