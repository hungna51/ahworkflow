//! One job in the Inspector's status tab (G2 V29): the blocks it passed, where it waits
//! now and why, and its child jobs. It shows what `ahw job` prints, from
//! [`ahw_core::report::job`].

use std::io::ErrorKind;
use std::path::PathBuf;

use ahw_core::engine::BlockState;
use ahw_core::report::{self, JobReport};
use dioxus::prelude::*;

use crate::strings::t;

/// The report of `job` in the workflow in `dir`. `rev` changes whenever the engine
/// reports something, so the report is read again then and not on other redraws.
#[component]
pub fn JobView(dir: PathBuf, job: String, rev: u64) -> Element {
    let _ = rev;
    let body = match report::job(&dir, &job) {
        Ok(r) => node(&r),
        // A job whose log is gone (or never written) is not an error.
        Err(e) if e.kind() == ErrorKind::NotFound => rsx! {
            p { class: "text-[var(--text-muted)]", "data-role": "job-no-data", {t("job.no_data")} }
        },
        Err(e) => rsx! {
            p { class: "text-[var(--err)]", role: "alert", "data-role": "job-error",
                "{t(\"status.read_error\")} {e}"
            }
        },
    };
    rsx! {
        div { class: "flex flex-col gap-1", "data-role": "job-view", "data-job": "{job}",
            h3 { class: "text-xs font-semibold text-[var(--text-muted)]", {t("job.title")} }
            {body}
        }
    }
}

/// One job and, nested below it, its child jobs.
fn node(r: &JobReport) -> Element {
    rsx! {
        div { class: "flex flex-col gap-1", "data-role": "job-node", "data-job": "{r.job}",
            p { class: "font-mono text-xs font-semibold", {r.job.as_str()} }
            p { "data-role": "job-passed",
                span { class: "font-semibold", "{t(\"job.passed\")} " }
                if r.passed.is_empty() {
                    {t("job.none_passed")}
                } else {
                    span { class: "font-mono", {r.passed.join(", ")} }
                }
            }
            if r.waiting.is_empty() {
                p { "data-role": "job-waiting", {t("job.no_waiting")} }
            }
            for (block, state) in r.waiting.iter() {
                {waiting(block, state)}
            }
            if !r.children.is_empty() {
                h4 { class: "text-xs font-semibold text-[var(--text-muted)]", {t("job.children")} }
                div { class: "ml-2 flex flex-col gap-2 border-l border-[var(--border-c)] pl-2",
                    for c in r.children.iter() {
                        {node(c)}
                    }
                }
            }
        }
    }
}

/// Where the job waits, and the reason when that block stopped on an error.
fn waiting(block: &str, state: &BlockState) -> Element {
    let (key, chip) = match state {
        BlockState::Running => ("status.running", "text-[var(--ok)]"),
        BlockState::PausedError { .. } => ("status.paused_error", "text-[var(--err)]"),
        BlockState::PausedManual => ("status.paused_manual", "text-[var(--warn)]"),
    };
    rsx! {
        p { "data-role": "job-waiting", "data-block": "{block}",
            span { class: "font-semibold", "{t(\"job.at\")} " }
            span { class: "font-mono", {block} }
            " · "
            span { class: chip, {t(key)} }
        }
        if let BlockState::PausedError { error } = state {
            p {
                class: "whitespace-pre-wrap break-words rounded border border-[var(--err)] p-2",
                "data-role": "job-reason",
                span { class: "font-semibold", "{t(\"status.reason\")} " }
                {error.as_str()}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::engine::Engine;
    use std::fs;
    use std::path::Path;

    fn example(name: &str) -> tempfile::TempDir {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(name);
        let tmp = tempfile::tempdir().unwrap();
        fs::copy(src.join("workflow.json"), tmp.path().join("workflow.json")).unwrap();
        tmp
    }

    fn html(dir: &Path, job: &str) -> String {
        #[component]
        fn Page(dir: PathBuf, job: String) -> Element {
            rsx! { JobView { dir, job, rev: 0 } }
        }
        let props = PageProps {
            dir: dir.to_path_buf(),
            job: job.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(Page, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The job and the block the broken example stops at, as `ahw job` sees them.
    fn broken() -> (tempfile::TempDir, String) {
        let tmp = example("5-broken");
        let engine = Engine::open(tmp.path()).unwrap();
        let job = engine.trigger("src", Some("x"), None).unwrap();
        engine.step().unwrap();
        assert!(engine.step().is_err());
        (tmp, job)
    }

    #[test]
    fn v39_01_every_control_of_the_job_view_has_a_name() {
        let (tmp, job) = broken();
        crate::a11y::assert_controls_named(&html(tmp.path(), &job));
    }

    #[test]
    fn v29_01_a_job_shows_passed_blocks_where_it_waits_and_why() {
        let (tmp, job) = broken();
        let h = html(tmp.path(), &job);
        let r = report::job(tmp.path(), &job).unwrap();
        let [(block, BlockState::PausedError { error })] = r.waiting.as_slice() else {
            panic!("{r:?}");
        };
        assert!(h.contains(&format!("data-job=\"{job}\"")));
        let passed = &h[h.find("data-role=\"job-passed\"").unwrap()..];
        assert!(passed.contains(t("job.passed")) && passed.contains("src"));
        let at = &h[h.find("data-role=\"job-waiting\"").unwrap()..];
        assert!(at.contains(t("job.at")) && at.contains(block.as_str()));
        assert!(at.contains(t("status.paused_error")));
        let reason = &h[h.find("data-role=\"job-reason\"").unwrap()..];
        assert!(reason.contains(t("status.reason")) && reason.contains("no matching overload"));
        assert!(error.contains("no matching overload"));
        // `ahw job` prints the same facts in one line.
        let line = report::render(tmp.path(), &job).unwrap();
        assert!(
            line.contains("passed src") && line.contains(&format!("at `{block}`, paused: {error}"))
        );
    }

    #[test]
    fn v29_01_a_job_paused_by_hand_and_one_not_started_read_right() {
        let tmp = example("5-broken");
        let engine = Engine::open(tmp.path()).unwrap();
        let job = engine.trigger("src", Some("x"), None).unwrap();
        engine.pause("src").unwrap();
        let h = html(tmp.path(), &job);
        assert!(h.contains(t("job.none_passed")));
        assert!(h.contains(t("status.paused_manual")));
        assert!(!h.contains("data-role=\"job-reason\""));
    }

    #[test]
    fn v29_02_child_jobs_list_in_numeric_order() {
        let tmp = example("4-split-gather");
        let engine = Engine::open(tmp.path()).unwrap();
        let items: Vec<String> = (0..11).map(|i| format!("\"i{i}\"")).collect();
        let job = engine
            .trigger("src", Some(&format!("[{}]", items.join(","))), None)
            .unwrap();
        engine.step().unwrap();
        engine.step().unwrap();

        let h = html(tmp.path(), &job);
        let at = |n: u32| {
            h.find(&format!("data-job=\"{job}.{n}\""))
                .unwrap_or_else(|| panic!(".{n}"))
        };
        assert!(at(1) < at(2) && at(2) < at(10) && at(10) < at(11));
        assert!(h.contains(t("job.children")));
        // The parent comes first, its children nested after it.
        assert!(h.find("data-role=\"job-node\"").unwrap() < at(1));
        assert_eq!(h.matches("data-role=\"job-node\"").count(), 12);
    }

    #[test]
    fn v29_03_a_job_with_no_log_says_there_is_no_data() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("runs/01JGONE")).unwrap();
        for job in ["01JGONE", "01JNEVER"] {
            let h = html(tmp.path(), job);
            assert!(h.contains("data-role=\"job-no-data\"") && h.contains(t("job.no_data")));
            assert!(!h.contains("data-role=\"job-error\"") && !h.contains("alert"));
        }
    }
}
