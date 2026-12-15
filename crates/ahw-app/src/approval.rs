//! The Inspector panel of an `approval` block (G3): the jobs waiting for a person, the data
//! each carries (read-only), and the buttons that approve, reject or cancel them.

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::engine::{Pending, pending_in};
use dioxus::prelude::*;

use crate::run::PaneHost;
use crate::state::UiState;
use crate::status::{clock_in, workspace};
use crate::strings::t;
use crate::tabs::{OpenFolder, SystemOpener};

/// The most of a job's data shown inline; the rest is in its folder.
const PREVIEW_CHARS: usize = 2000;

/// The most waiting jobs listed at once; the newest ones, as in the job list (G2).
const MAX_SHOWN: usize = 200;

/// The newest [`MAX_SHOWN`] of `list` (oldest first), and how many were left out.
pub fn newest(mut list: Vec<Pending>) -> (Vec<Pending>, usize) {
    let hidden = list.len().saturating_sub(MAX_SHOWN);
    list.drain(..hidden);
    (list, hidden)
}

/// The waiting jobs of `block` in the workflow at `dir`, oldest first.
pub fn waiting(dir: &Path, block: &str) -> Vec<Pending> {
    pending_in(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.block == block)
        .collect()
}

/// What `job` carries into `block`: the json value of its input, or the names of its files.
pub fn preview(dir: &Path, block: &str, job: &str) -> String {
    let input = workspace(dir, block).join(job).join("in");
    let mut parts = Vec::new();
    if let Ok(ports) = fs::read_dir(&input) {
        let mut ports: Vec<_> = ports.flatten().collect();
        ports.sort_by_key(fs::DirEntry::file_name);
        for port in ports {
            match fs::read_to_string(port.path().join("value.json")) {
                Ok(v) => parts.push(v),
                Err(_) => parts.extend(
                    fs::read_dir(port.path())
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|f| f.file_name().to_string_lossy().into_owned()),
                ),
            }
        }
    }
    let text = parts.join("\n");
    match text.char_indices().nth(PREVIEW_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[component]
pub fn ApprovalPanel(dir: PathBuf, block: String) -> Element {
    let shown = crate::display::use_display();
    let host = try_use_context::<PaneHost>();
    let ui = try_use_context::<Signal<UiState>>();
    // Bumped after each decision, so the list reads again.
    let mut tick = use_signal(|| 0u32);
    let mut error = use_signal(|| None::<String>);
    let mut reason = use_signal(String::new);
    // The job whose Cancel was pressed once; a second press cancels.
    let mut confirm = use_signal(|| None::<String>);
    let all = use_memo({
        let (dir, block) = (dir.clone(), block.clone());
        move || {
            // Any engine event can add or take a waiting job.
            if let Some(ui) = ui {
                let _ = ui.read().logs.values().map(|l| l.total).sum::<u64>();
            }
            let _ = tick();
            waiting(&dir, &block)
        }
    });
    let (list, hidden) = {
        let (list, hidden) = newest(all());
        (list, hidden)
    };
    let button = "rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]";
    rsx! {
        section {
            class: "flex flex-col gap-2 border-t border-[var(--border-c)] p-3",
            "aria-label": t("approval.label"),
            "data-role": "approval-panel",
            h3 { class: "text-xs font-semibold text-[var(--text-muted)]", {t("approval.label")} " ({all().len()})" }
            if let Some(e) = error() {
                p { class: "text-[var(--err)]", role: "alert", "data-role": "approval-error", "{t(\"approval.error\")} {e}" }
            }
            if hidden > 0 {
                p { class: "text-xs text-[var(--text-muted)]", "data-role": "approval-hidden", "{hidden} {t(\"approval.hidden\")}" }
            }
            if list.is_empty() {
                p { class: "text-[var(--text-muted)]", "data-role": "approval-none", {t("approval.none")} }
            } else {
                label { class: "flex flex-col gap-1",
                    span { class: "text-xs text-[var(--text-muted)]", {t("approval.reason")} }
                    input {
                        class: "rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                        "data-role": "approval-reason",
                        value: "{reason}",
                        oninput: move |e| reason.set(e.value()),
                    }
                }
            }
            for p in list {
                {
                    let job = p.job.clone();
                    let decide = {
                        let (host, block, job) = (host.clone(), block.clone(), job.clone());
                        move |approve: bool| {
                            let Some(PaneHost(host)) = &host else {
                                error.set(Some(t("approval.no_run").to_owned()));
                                return;
                            };
                            let why = reason();
                            let done = if approve {
                                host.approve(&block, &job)
                            } else {
                                host.reject(&block, &job, (!why.trim().is_empty()).then_some(why.trim()))
                            };
                            error.set(done.err().map(|e| e.to_string()));
                            tick += 1;
                        }
                    };
                    let (mut approve, mut reject) = (decide.clone(), decide);
                    let cancel = {
                        let (host, job) = (host.clone(), job.clone());
                        move |_| {
                            if confirm().as_deref() != Some(job.as_str()) {
                                confirm.set(Some(job.clone()));
                                return;
                            }
                            confirm.set(None);
                            let Some(PaneHost(host)) = &host else { return };
                            error.set(host.cancel(&job).err().map(|e| e.to_string()));
                            tick += 1;
                        }
                    };
                    let open = {
                        let (dir, block, job) = (dir.clone(), block.clone(), job.clone());
                        move |_| SystemOpener.open_folder(&workspace(&dir, &block).join(&job))
                    };
                    let data = preview(&dir, &block, &job);
                    let armed = confirm().as_deref() == Some(job.as_str());
                    rsx! {
                        article {
                            key: "{job}",
                            class: "flex flex-col gap-1 rounded border border-[var(--border-c)] p-2",
                            "data-role": "approval-job",
                            p { class: "font-mono break-all", {job.as_str()} }
                            p { class: "text-xs text-[var(--text-muted)]", "{t(\"approval.since\")} {clock_in(p.since_ms, &shown)} · {p.prompt}" }
                            h4 { class: "text-xs font-semibold text-[var(--text-muted)]", {t("approval.data")} }
                            pre { class: "max-h-40 overflow-auto whitespace-pre-wrap break-words rounded bg-[var(--bg)] p-1", "data-role": "approval-data", {data} }
                            div { class: "flex flex-wrap gap-2",
                                button { class: button, r#type: "button", "data-role": "approval-approve", onclick: move |_| approve(true), {t("approval.approve")} }
                                button { class: button, r#type: "button", "data-role": "approval-reject", onclick: move |_| reject(false), {t("approval.reject")} }
                                button { class: button, r#type: "button", "data-role": "approval-cancel", onclick: cancel,
                                    if armed { {t("approval.confirm_cancel")} } else { {t("approval.cancel")} }
                                }
                                button { class: button, r#type: "button", "data-role": "approval-open", onclick: open, {t("approval.open")} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::engine::{Actor, Engine};
    use serde_json::json;

    /// `src` -> `ap` (approval); three jobs wait there.
    fn waiting_workflow() -> (tempfile::TempDir, Vec<String>) {
        let tmp = tempfile::tempdir().unwrap();
        let wf = json!({ "schema_version": 1, "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
            { "id": "ap", "kind": "approval", "inputs": [{ "name": "in", "type": "json" }],
              "outputs": [{ "name": "approved", "type": "json" }, { "name": "rejected", "type": "json" }] }
        ], "wires": [{ "from": "src.text", "to": "ap.in" }] });
        std::fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
        let engine = Engine::open(tmp.path()).unwrap();
        let jobs = (0..3)
            .map(|i| {
                engine
                    .trigger("src", Some(&format!("data {i}")), None)
                    .unwrap()
            })
            .collect();
        while engine.step().unwrap() > 0 {}
        (tmp, jobs)
    }

    fn render(dir: &Path) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            dir: PathBuf,
        }
        let mut dom = VirtualDom::new_with_props(
            |p: P| rsx! { ApprovalPanel { dir: p.dir, block: "ap".to_owned() } },
            P {
                dir: dir.to_owned(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// W-22: the panel lists the waiting jobs with their data and the four buttons, and has
    /// nothing to edit the data with.
    #[test]
    fn w22_01_panel_lists_waiting_jobs_with_data_and_buttons_but_no_editor() {
        let (tmp, jobs) = waiting_workflow();
        let html = render(tmp.path());
        assert_eq!(html.matches("data-role=\"approval-job\"").count(), 3);
        for job in &jobs {
            assert!(html.contains(job.as_str()));
        }
        assert!(html.contains("data 1"), "the job's data is shown");
        for role in ["approve", "reject", "cancel", "open"] {
            assert_eq!(
                html.matches(&format!("data-role=\"approval-{role}\""))
                    .count(),
                3,
                "{role}"
            );
        }
        assert!(!html.contains("<textarea"), "data is read-only");
        // A decided job leaves the list.
        Engine::open(tmp.path())
            .unwrap()
            .approve("ap", &jobs[0], Actor::User)
            .unwrap();
        assert_eq!(
            render(tmp.path())
                .matches("data-role=\"approval-job\"")
                .count(),
            2
        );
    }

    /// E-06: the waiting list shows its times in the display time zone.
    #[test]
    fn e06_waiting_jobs_show_the_display_time_zone() {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            dir: PathBuf,
            offset: i32,
        }
        let (tmp, _) = waiting_workflow();
        let at = |offset| {
            let mut dom = VirtualDom::new_with_props(
                |p: P| rsx! { crate::display::At { offset_min: p.offset, ApprovalPanel { dir: p.dir, block: "ap".to_owned() } } },
                P {
                    dir: tmp.path().to_owned(),
                    offset,
                },
            );
            dom.rebuild_in_place();
            let h = dioxus_ssr::render(&dom);
            let from = h.find(t("approval.since")).unwrap() + t("approval.since").len() + 1;
            h[from..from + 8].to_owned()
        };
        let (utc, tokyo) = (at(0), at(540));
        let hour = |s: &str| s[..2].parse::<u32>().unwrap();
        assert_eq!(hour(&tokyo), (hour(&utc) + 9) % 24, "{utc} / {tokyo}");
        assert_eq!(utc[2..5], tokyo[2..5]);
    }

    #[test]
    fn w22_04_only_the_newest_200_waiting_jobs_are_listed() {
        let job = |n: u64| Pending {
            block: "ap".to_owned(),
            job: format!("j{n:03}"),
            since_ms: n,
            prompt: String::new(),
        };
        let (kept, hidden) = newest((0..205).map(job).collect());
        assert_eq!((kept.len(), hidden), (200, 5));
        assert_eq!(
            (kept[0].job.as_str(), kept[199].job.as_str()),
            ("j005", "j204")
        );
        assert_eq!(newest((0..3).map(job).collect()).1, 0);
    }

    #[test]
    fn w22_02_empty_panel_says_nothing_waits_and_preview_is_cut() {
        let (tmp, _) = waiting_workflow();
        let other = tempfile::tempdir().unwrap();
        assert!(render(other.path()).contains("data-role=\"approval-none\""));
        let long = "é".repeat(PREVIEW_CHARS + 50);
        let ws = tmp.path().join("workspaces/ap/long/in/in");
        std::fs::create_dir_all(&ws).unwrap();
        std::fs::write(ws.join("value.json"), &long).unwrap();
        let shown = preview(tmp.path(), "ap", "long");
        assert_eq!(shown.chars().count(), PREVIEW_CHARS + 1);
        assert!(shown.ends_with('…'));
    }
}
