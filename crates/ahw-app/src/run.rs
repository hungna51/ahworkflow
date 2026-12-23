//! Run controls of a workflow tab (G2 V30): Run, Stop, Step, the engine status badge, and
//! view-only mode while another process holds the engine lock.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::catalog;
use ahw_core::context::Context;
use ahw_core::engine::BlockState;
use ahw_core::host::{Host, HostError, Status};
use ahw_core::snapshot;
use dioxus::prelude::*;

use crate::canvas::draw::WorkflowCanvas;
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

/// What a job waiting for its plugin shows: "Đang chờ:" and the plugin's reason, or the
/// name of the module when the plugin gave none (G7 item 30).
pub fn waiting_text(reason: &str, module: &str) -> String {
    let why = if reason.trim().is_empty() {
        module
    } else {
        reason
    };
    format!("{} {why}", t("status.parked"))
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
pub struct Hosts(Arc<Mutex<HashMap<PathBuf, Arc<Host>>>>);

impl Hosts {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, Arc<Host>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn get(&self, dir: &Path, ctx: Context) -> Arc<Host> {
        Arc::clone(
            self.lock()
                .entry(dir.to_owned())
                .or_insert_with(|| Arc::new(Host::new(dir, ctx))),
        )
    }

    /// Every host opened so far, for closing the app (V38).
    pub fn all(&self) -> Vec<Arc<Host>> {
        self.lock().values().cloned().collect()
    }

    /// The folder of every host opened so far: only these can send engine events.
    pub fn dirs(&self) -> Vec<PathBuf> {
        self.lock().keys().cloned().collect()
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

/// Classes of a header button; an off button is dimmed. Not a `disabled:` variant, so the
/// `disabled` attribute stays the only "disabled" in the tag. The hover class goes on only
/// while the button is on: `:hover` outranks `.opacity-50` and would light an off button.
fn button_class(base: &str, hover: &str, on: bool) -> String {
    let state = if on {
        hover
    } else {
        "cursor-not-allowed opacity-50"
    };
    format!(
        "inline-flex h-7 items-center gap-1.5 rounded-md px-3 text-xs font-semibold {base} {state}"
    )
}

/// The workflow header: name, optional description, then the run bar (three buttons, the
/// engine badge and the last error).
#[component]
pub fn RunBar(
    status: Status,
    error: Option<String>,
    #[props(default)] name: String,
    #[props(default)] description: String,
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
    let plain = "border border-[var(--border-c)] bg-[var(--surface-2)]";
    let plain_hover = "hover:bg-[var(--hover-bg)]";
    let accent = "bg-[var(--accent-c)] text-[var(--accent-fg)]";
    rsx! {
        div {
            class: "flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
            "data-role": "workflow-header",
            div { class: "flex min-w-0 flex-1 basis-40 flex-col",
                h2 { class: "flex min-w-0 items-center gap-1.5 text-sm font-semibold",
                    title: "{name}",
                    "data-role": "workflow-name",
                    svg { class: "shrink-0 text-[var(--text-muted)]", width: "14", height: "14",
                        view_box: "0 0 14 14", "aria-hidden": "true",
                        path { d: "M2 3h4l1 1.5h5v6.5H2z", fill: "none", stroke: "currentColor", stroke_width: "1.2" }
                    }
                    span { class: "truncate", {name.as_str()} }
                }
                if !description.is_empty() {
                    p { class: "truncate text-xs text-[var(--text-muted)]", title: "{description}",
                        "data-role": "workflow-description", {description.as_str()}
                    }
                }
            }
            div {
                class: "flex flex-wrap items-center gap-2 text-xs",
                role: "toolbar",
                "aria-label": t("run.label"),
                "data-role": "run-bar",
                button { class: button_class(accent, "hover:opacity-90", c.run), r#type: "button", "data-role": "run", disabled: !c.run,
                    onclick: move |_| on_run.call(()),
                    svg { width: "10", height: "10", view_box: "0 0 10 10", "aria-hidden": "true",
                        path { d: "M2 1l7 4-7 4z", fill: "currentColor" }
                    }
                    {t("run.run")}
                }
                button { class: button_class(plain, plain_hover, c.stop), r#type: "button", "data-role": "stop", disabled: !c.stop,
                    onclick: move |_| on_stop.call(()), {t("run.stop")}
                }
                button { class: button_class(plain, plain_hover, c.step), r#type: "button", "data-role": "step", disabled: !c.step,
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
}

/// Under 720 px the page cannot hold the board and the Inspector side by side: the Inspector
/// moves below (a container query: the page's own width, which the side panels eat into).
const GIVE_WAY: &str = "[data-role=board-page]{container-type:inline-size}\
@container (max-width:719px){\
[data-role=board-row]{flex-direction:column!important;overflow-y:auto!important}\
[data-role=board-row]>[data-role=canvas-frame]{flex:none!important}\
[data-role=board-row] [data-role=canvas]{min-height:20rem}\
[data-role=board-row] [data-role=inspector]{width:auto!important;max-width:none!important;max-height:none!important;margin:0 .75rem .75rem!important}\
}";

/// A workflow tab: run bar and canvas. While another process runs the workflow
/// the canvas applies no edit and cannot add blocks (V30-03).
/// `name` is the catalog's name of the workflow; empty means "read it from `workflow.json`".
#[component]
pub fn WorkflowPane(dir: PathBuf, grid: bool, #[props(default)] name: String) -> Element {
    // Only the name changes while the tab is open (rename); the pane is keyed by folder.
    let (own_name, description) = use_hook(|| {
        let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
        match catalog::open(&dir) {
            Ok(wf) if !wf.name.is_empty() => (wf.name, wf.description),
            Ok(wf) => (folder.unwrap_or_default(), wf.description),
            Err(_) => (folder.unwrap_or_default(), String::new()),
        }
    });
    let name = if name.is_empty() { own_name } else { name };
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
                name,
                description,
                on_run: move |()| {
                    error.set(run(&for_run).err());
                    status.set(for_run.status());
                },
                on_stop: move |()| blocking(for_stop.clone(), Host::stop),
                on_step: move |()| blocking(for_step.clone(), |h| h.step().map(drop)),
            }
            // Below sm (375px) the board and the Inspector stack instead of sitting side by side,
            // and the pane scrolls rather than squeeze the board to nothing. The same when the
            // Files dock and the assistant leave the page too narrow, whatever the window is.
            style { {GIVE_WAY} }
            div { class: "flex min-h-0 flex-1 flex-col",
                "data-role": "board-page",
                div { class: "flex min-h-0 flex-1 flex-col overflow-x-hidden overflow-y-auto sm:flex-row sm:overflow-visible",
                    "data-role": "board-row",
                    WorkflowCanvas { dir, grid, editable: c.edit }
                }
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

    /// G2c-7: in a 375px window the three buttons wrap onto a second line instead of running off.
    #[test]
    fn g2c7_the_run_bar_wraps_instead_of_running_off_a_narrow_window() {
        let h = bar(Status::Stopped, None);
        let classes = |role: &str| -> Vec<String> {
            tag(&h, role).split(['"', ' ']).map(str::to_owned).collect()
        };
        assert!(classes("workflow-header").contains(&"flex-wrap".into()));
        let bar = classes("run-bar");
        assert!(bar.contains(&"flex-wrap".into()), "{bar:?}");
        assert!(!bar.contains(&"shrink-0".into()), "{bar:?}");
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
        // The button's class carries `disabled:` variants, so look for the attribute.
        let add_off = |h: &str| tag(h, "add-block").contains(" disabled=");
        assert!(!add_off(&h), "editable pane offers Add block");
        assert!(enabled(&h, "run"));

        let held = EngineLock::acquire(dir.path()).unwrap();
        let h = pane(dir.path());
        assert!(add_off(&h), "a view-only pane offers no block to add");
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

    #[component]
    fn Head(status: Status, name: String, description: String) -> Element {
        rsx! {
            RunBar { status, error: None, name, description, on_run: |()| {}, on_stop: |()| {}, on_step: |()| {} }
        }
    }

    fn head(status: Status, name: &str, description: &str) -> String {
        let props = HeadProps {
            status,
            name: name.to_owned(),
            description: description.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(Head, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn h01_the_header_shows_the_workflow_name_cut_with_an_ellipsis_and_a_full_title() {
        let long = "Báo giá kim loại tấm cho đơn hàng rất dài của khách Nhật";
        let h = head(Status::Stopped, long, "");
        let name = tag(&h, "workflow-name");
        assert!(name.contains(&format!("title=\"{long}\"")), "{name}");
        assert!(h.contains(&format!(">{long}<")), "{h}");
        let at = h.find("data-role=\"workflow-name\"").unwrap();
        assert!(
            h[at..].contains("truncate"),
            "the name is cut with an ellipsis"
        );
    }

    #[test]
    fn h02_run_stop_step_and_status_in_order_named_run_in_accent_with_an_icon() {
        let h = head(Status::Stopped, "Alpha", "");
        let at = |role: &str| h.find(&format!("data-role=\"{role}\"")).unwrap();
        assert!(at("workflow-name") < at("run"));
        assert!(at("run") < at("stop") && at("stop") < at("step"));
        assert!(at("step") < at("engine-status"));
        crate::a11y::assert_controls_named(&h);
        let run = tag(&h, "run");
        assert!(
            run.contains("bg-[var(--accent-c)]") && run.contains("text-[var(--accent-fg)]"),
            "{run}"
        );
        let body = &h[at("run")..];
        let body = &body[..body.find("</button>").unwrap()];
        assert!(
            body.contains("<svg") && body.contains("aria-hidden=\"true\""),
            "{body}"
        );
        assert!(body.contains(t("run.run")));
    }

    #[test]
    fn h03_the_header_buttons_follow_the_engine_like_v30_01() {
        let h = head(Status::Stopped, "Alpha", "");
        assert!(enabled(&h, "run") && enabled(&h, "step") && !enabled(&h, "stop"));
        let h = head(Status::Running, "Alpha", "");
        assert!(enabled(&h, "stop") && !enabled(&h, "run") && !enabled(&h, "step"));
        let h = head(Status::LockedElsewhere, "Alpha", "");
        assert!(!enabled(&h, "run") && !enabled(&h, "stop") && !enabled(&h, "step"));
    }

    #[test]
    fn an_off_header_button_does_not_light_up_on_hover() {
        let h = head(Status::Running, "Alpha", "");
        assert!(!tag(&h, "run").contains("hover:"), "{}", tag(&h, "run"));
        assert!(!tag(&h, "step").contains("hover:"), "{}", tag(&h, "step"));
        assert!(tag(&h, "stop").contains("hover:"), "{}", tag(&h, "stop"));
        let h = head(Status::Stopped, "Alpha", "");
        assert!(tag(&h, "run").contains("hover:"), "{}", tag(&h, "run"));
        assert!(!tag(&h, "stop").contains("hover:"), "{}", tag(&h, "stop"));
    }

    #[test]
    fn h04_the_description_line_shows_only_when_there_is_one() {
        let h = head(Status::Stopped, "Alpha", "");
        assert!(!h.contains("data-role=\"workflow-description\""), "{h}");
        let h = head(Status::Stopped, "Alpha", "Tính giá từ bản vẽ");
        assert!(tag(&h, "workflow-description").contains("<p"));
        assert!(h.contains(">Tính giá từ bản vẽ<"), "{h}");

        // The pane reads it from `workflow.json`.
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let dir = workflow("");
        assert!(!pane(dir.path()).contains("workflow-description"));
        std::fs::write(
            dir.path().join("workflow.json"),
            r#"{"schema_version":1,"name":"Alpha","description":"Mô tả thật","blocks":[]}"#,
        )
        .unwrap();
        let h = pane(dir.path());
        assert!(h.contains(">Mô tả thật<") && h.contains(">Alpha<"), "{h}");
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
