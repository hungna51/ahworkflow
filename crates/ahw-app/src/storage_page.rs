//! The "Lưu trữ và lưu giữ" page of Settings (G5a T8): the data folder, how long finished jobs
//! are kept, and "Dọn ngay", which shows what would move to the Recycle Bin and asks first.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5a-plan.md` section 6.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ahw_core::actions::Actor;
use ahw_core::command::{purge_as, set_retention_as};
use ahw_core::context::Context;
use ahw_core::retention::{self, CHOICES, Plan, Remover};
use ahw_core::settings::{Settings, SettingsStore};
use dioxus::prelude::*;

use crate::dialogs::ConfirmCard;
use crate::run::Hosts;
use crate::strings::t;

/// Where cleaned job folders go; the app provides the Recycle Bin, tests a fake.
#[derive(Clone)]
pub struct Remove(pub Arc<dyn Remover + Send + Sync>);

/// What the page shows under "Dọn ngay".
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Step {
    #[default]
    Idle,
    /// The plan, waiting for the user to confirm or cancel.
    Confirm(Plan),
    Done(Report),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    pub moved: usize,
    pub skipped: usize,
    /// The job and why it could not be moved.
    pub failed: Vec<(String, String)>,
}

/// Runs `plan` through `remover` as the user, one line in `actions.jsonl`.
pub fn clean(ctx: &Context, data_dir: &Path, plan: &Plan, remover: &dyn Remover) -> Report {
    let done = purge_as(ctx, Actor::User, data_dir, plan, remover);
    Report {
        moved: done.removed.len(),
        skipped: done.skipped.len(),
        failed: done
            .failed
            .into_iter()
            .map(|(item, why)| (format!("{}/{}", item.workflow, item.job), why))
            .collect(),
    }
}

/// The page after the user answers the confirmation box: Cancel (or no plan) removes nothing.
pub fn answer(
    step: Step,
    ok: bool,
    ctx: &Context,
    data_dir: &Path,
    remover: Option<&dyn Remover>,
) -> Result<Step, String> {
    match (step, ok, remover) {
        (Step::Confirm(plan), true, Some(r)) => Ok(Step::Done(clean(ctx, data_dir, &plan, r))),
        (Step::Confirm(_), true, None) => Err(t("storage.no_bin").to_owned()),
        (Step::Confirm(_), false, _) => Ok(Step::Idle),
        (other, _, _) => Ok(other),
    }
}

/// `value` of the select: `7`, `30`, `90` or `forever`.
pub fn days_of(value: &str) -> Option<Option<u32>> {
    match value {
        "forever" => Some(None),
        v => v.parse().ok().filter(|d| CHOICES.contains(d)).map(Some),
    }
}

fn mb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_048_576.0).replace('.', ",")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The page, with the contexts of the app (all optional, so a bare render works).
#[component]
pub fn StoragePage(settings: Settings) -> Element {
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let store = try_use_context::<Arc<SettingsStore>>();
    let remover = try_use_context::<Remove>();
    let hosts = try_use_context::<Hosts>();
    let data_dir = crate::data_dir();
    let mut step = use_signal(Step::default);
    let mut error = use_signal(|| None::<String>);
    let running = hosts.map_or(0, |h| {
        h.all()
            .iter()
            .filter(|h| h.status() == ahw_core::host::Status::Running)
            .count()
    });
    let (days, dir) = (settings.retention_days, data_dir.clone());
    let (ctx2, dir2) = (ctx.clone(), data_dir.clone());
    rsx! {
        StorageView {
            retention: settings.retention_days,
            data_dir: data_dir.clone(),
            step: step(),
            running,
            error: error(),
            on_retention: move |value: Option<u32>| {
                error.set(None);
                match &store {
                    Some(s) => {
                        if let Err(e) = set_retention_as(&ctx, Actor::User, s, value) {
                            error.set(Some(e.to_string()));
                        }
                    }
                    None => error.set(Some(t("storage.no_store").to_owned())),
                }
            },
            on_open: move |()| crate::tabs::open_folder(&dir),
            on_clean: move |()| {
                error.set(None);
                let Some(d) = days else { return };
                match retention::plan(&dir2, now_ms(), d) {
                    Ok(plan) => step.set(Step::Confirm(plan)),
                    Err(e) => error.set(Some(e.to_string())),
                }
            },
            on_answer: move |ok: bool| {
                let r = remover.as_ref().map(|r| &*r.0 as &dyn Remover);
                match answer(step(), ok, &ctx2, &data_dir, r) {
                    Ok(next) => step.set(next),
                    Err(e) => {
                        step.set(Step::Idle);
                        error.set(Some(e));
                    }
                }
            },
            on_dismiss: move |()| step.set(Step::Idle),
        }
    }
}

#[component]
pub fn StorageView(
    retention: Option<u32>,
    data_dir: PathBuf,
    step: Step,
    running: usize,
    error: Option<String>,
    on_retention: EventHandler<Option<u32>>,
    on_open: EventHandler<()>,
    on_clean: EventHandler<()>,
    on_answer: EventHandler<bool>,
    on_dismiss: EventHandler<()>,
) -> Element {
    let field = "mt-1 block rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5";
    let btn = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] disabled:opacity-50";
    let options = [
        (Some(7), "7"),
        (Some(30), "30"),
        (Some(90), "90"),
        (None, "forever"),
    ];
    rsx! {
        div { class: "space-y-6",
            div {
                p { class: "mb-1 text-[var(--text-muted)]", {t("storage.data_dir")} }
                p { class: "break-all font-mono", "data-role": "data-dir", {data_dir.display().to_string()} }
                button {
                    class: "mt-3 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "open-data-dir",
                    onclick: move |_| on_open.call(()),
                    {t("storage.open")}
                }
            }
            div { "data-role": "retention",
                label { class: "block",
                    {t("storage.keep")}
                    select {
                        class: field,
                        "data-role": "retention-select",
                        onchange: move |e| {
                            if let Some(v) = days_of(&e.value()) {
                                on_retention.call(v);
                            }
                        },
                        for (days, value) in options {
                            option {
                                key: "{value}",
                                value,
                                selected: retention == days,
                                {days.map_or_else(|| t("storage.forever").to_owned(), |d| format!("{d} {}", t("storage.days")))}
                            }
                        }
                    }
                }
                p { class: "mt-2 text-[var(--text-muted)]", "data-role": "retention-note", {t("storage.note")} }
            }
            div { "data-role": "purge",
                button {
                    class: btn,
                    r#type: "button",
                    disabled: retention.is_none(),
                    "data-role": "purge-now",
                    onclick: move |_| on_clean.call(()),
                    {t("storage.purge")}
                }
                if retention.is_none() {
                    p { class: "mt-2 text-[var(--text-muted)]", "data-role": "purge-forever", {t("storage.keep_forever")} }
                }
                if let Some(e) = &error {
                    p { class: "mt-2 text-[var(--err)]", role: "alert", "data-role": "purge-error", {e.as_str()} }
                }
                match &step {
                    Step::Idle => rsx! {},
                    Step::Confirm(plan) => rsx! { ConfirmBox { plan: plan.clone(), running, on_answer } },
                    Step::Done(report) => rsx! { PurgeResult { report: report.clone(), on_dismiss } },
                }
            }
        }
    }
}

#[component]
fn ConfirmBox(plan: Plan, running: usize, on_answer: EventHandler<bool>) -> Element {
    let mut per: Vec<(String, usize)> = Vec::new();
    for item in &plan.jobs {
        match per.last_mut() {
            Some((w, n)) if *w == item.workflow => *n += 1,
            _ => per.push((item.workflow.clone(), 1)),
        }
    }
    rsx! {
        div { class: "mt-3",
            ConfirmCard { prefix: "purge", title: t("storage.confirm_title").to_owned(), ok: t("storage.confirm_ok"), on_answer,
                p { "data-role": "purge-summary",
                    "{plan.jobs.len()} job, {mb(plan.total_bytes)} MB {t(\"storage.to_bin\")}"
                }
                if !per.is_empty() {
                    ul { class: "mt-2 list-disc pl-5 text-[var(--text-muted)]", "data-role": "purge-list",
                        for (wf, n) in per {
                            li { key: "{wf}", "{wf}: {n} job" }
                        }
                    }
                }
                p { class: "mt-2 text-[var(--text-muted)]", "data-role": "purge-running",
                    "{running} {t(\"storage.running\")}"
                }
                p { class: "mt-2 text-[var(--text-muted)]", "data-role": "purge-unwired", {t("storage.note")} }
                p { class: "mt-2 text-[var(--text-muted)]", "data-role": "purge-bin", {t("storage.bin_note")} }
            }
        }
    }
}

#[component]
fn PurgeResult(report: Report, on_dismiss: EventHandler<()>) -> Element {
    rsx! {
        div { class: "mt-3 max-w-xl", role: "status", "data-role": "purge-result",
            p { "{t(\"storage.moved\")} {report.moved} job" if report.skipped > 0 { ", {t(\"storage.skipped\")} {report.skipped}" } }
            if !report.failed.is_empty() {
                p { class: "mt-2 text-[var(--err)]", {t("storage.failed")} }
                ul { class: "list-disc pl-5 text-[var(--err)]", "data-role": "purge-failed",
                    for (job, why) in report.failed.iter() {
                        li { key: "{job}", "{job}: {why}" }
                    }
                }
            }
            button {
                class: "mt-2 rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                r#type: "button",
                "data-role": "purge-dismiss",
                onclick: move |_| on_dismiss.call(()),
                {t("storage.dismiss")}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Mutex;

    use ahw_core::events::{self, Event, EventKind};
    use ahw_core::retention::Item;

    #[component]
    fn Frame(retention: Option<u32>, step: Step, running: usize) -> Element {
        rsx! {
            StorageView {
                retention,
                data_dir: crate::data_dir(),
                step,
                running,
                error: None,
                on_retention: |_| {},
                on_open: |_| {},
                on_clean: |_| {},
                on_answer: |_| {},
                on_dismiss: |_| {},
            }
        }
    }

    fn html(retention: Option<u32>, step: Step, running: usize) -> String {
        let mut dom = VirtualDom::new_with_props(
            Frame,
            FrameProps {
                retention,
                step,
                running,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("{role}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..html[at..].find('>').unwrap() + at]
    }

    fn item(wf: &str, job: &str, bytes: u64) -> Item {
        Item {
            workflow: wf.into(),
            job: job.into(),
            bytes,
            files: 1,
            paths: vec![PathBuf::from(job)],
        }
    }

    #[test]
    fn e24_page_shows_folder_four_choices_and_the_plan_with_a_confirm_and_cancel() {
        let h = html(None, Step::Idle, 0);
        assert!(h.contains(&crate::data_dir().display().to_string()));
        assert!(tag(&h, "open-data-dir").starts_with("<button"));
        assert!(
            !h.contains("<input") && !h.contains("<textarea"),
            "no box to change the folder"
        );
        for text in ["7 ngày", "30 ngày", "90 ngày", "Vĩnh viễn"] {
            assert!(h.contains(&format!(">{text}</option>")), "{text}");
        }
        assert!(h.contains("selected=true") && h.contains("Đầu ra của module cuối không nối dây"));
        assert!(
            tag(&h, "purge-now").contains(" disabled=true"),
            "forever: nothing to clean"
        );
        assert!(h.contains("Đang giữ vĩnh viễn"));

        let plan = Plan {
            jobs: vec![
                item("a", "j1", 1_572_864),
                item("a", "j2", 1_572_864),
                item("b", "j3", 0),
            ],
            total_bytes: 3_145_728,
        };
        let h = html(Some(30), Step::Confirm(plan), 2);
        assert!(!tag(&h, "purge-now").contains(" disabled="));
        assert!(h.contains("3 job, 3,0 MB sẽ chuyển vào Thùng rác"), "{h}");
        assert!(h.contains("a: 2 job") && h.contains("b: 1 job"));
        assert!(h.contains("2 workflow đang chạy cũng được quét"));
        assert!(h.contains("Đầu ra của module cuối không nối dây") && h.contains("đổ Thùng rác"));
        assert!(
            tag(&h, "purge-ok").starts_with("<button")
                && tag(&h, "purge-cancel").starts_with("<button")
        );
        assert!(h.contains("role=\"dialog\"") && h.contains("aria-modal=\"true\""));
    }

    #[test]
    fn e24_the_select_takes_only_the_four_values() {
        assert_eq!(days_of("7"), Some(Some(7)));
        assert_eq!(days_of("90"), Some(Some(90)));
        assert_eq!(days_of("forever"), Some(None));
        assert_eq!(days_of("5"), None);
        assert_eq!(days_of(""), None);
    }

    #[derive(Default)]
    struct Fake {
        seen: Mutex<Vec<PathBuf>>,
        bad: Option<String>,
    }

    impl Remover for Fake {
        fn remove(&self, path: &Path) -> std::io::Result<()> {
            if self.bad.as_deref().is_some_and(|b| path.ends_with(b)) {
                return Err(std::io::Error::other("busy"));
            }
            self.seen.lock().unwrap().push(path.to_owned());
            Ok(())
        }
    }

    /// A data folder with two jobs of `wf`, both finished in 1970.
    fn old_jobs() -> (tempfile::TempDir, Plan) {
        let dir = tempfile::tempdir().unwrap();
        let wf = dir.path().join("workflows").join("wf");
        for job in ["j1", "j2"] {
            let ev = Event {
                time_ms: 1,
                job: job.into(),
                block: "a".into(),
                kind: EventKind::Finished,
            };
            events::append(&wf, &ev).unwrap();
        }
        let plan = retention::plan(dir.path(), now_ms(), 30).unwrap();
        assert_eq!(plan.jobs.len(), 2);
        (dir, plan)
    }

    #[test]
    fn e25_cancel_removes_nothing_and_confirm_removes_the_plan_and_reports() {
        let (dir, plan) = old_jobs();
        let ctx = Context::new();

        let none = Fake::default();
        let next = answer(
            Step::Confirm(plan.clone()),
            false,
            &ctx,
            dir.path(),
            Some(&none),
        )
        .unwrap();
        assert_eq!(next, Step::Idle);
        assert!(
            none.seen.lock().unwrap().is_empty(),
            "Cancel: no call at all"
        );

        let fake = Fake::default();
        let Step::Done(report) = answer(
            Step::Confirm(plan.clone()),
            true,
            &ctx,
            dir.path(),
            Some(&fake),
        )
        .unwrap() else {
            panic!("done");
        };
        let mut want: Vec<PathBuf> = plan.jobs.iter().flat_map(|i| i.paths.clone()).collect();
        let mut got = fake.seen.lock().unwrap().clone();
        want.sort();
        got.sort();
        assert_eq!(got, want, "exactly the plan's folders");
        assert_eq!((report.moved, report.failed.len()), (2, 0));
        let h = html(Some(30), Step::Done(report), 0);
        assert!(h.contains("Đã chuyển 2 job"), "{h}");

        // One job fails: it is listed and the other still moved.
        let (dir, plan) = old_jobs();
        let flaky = Fake {
            bad: Some("j1".into()),
            ..Fake::default()
        };
        let Step::Done(report) =
            answer(Step::Confirm(plan), true, &ctx, dir.path(), Some(&flaky)).unwrap()
        else {
            panic!("done");
        };
        assert_eq!(report.moved, 1);
        assert_eq!(report.failed.len(), 1);
        let h = html(Some(30), Step::Done(report), 0);
        assert!(
            h.contains("Đã chuyển 1 job") && h.contains("wf/j1: busy"),
            "{h}"
        );
    }

    #[test]
    fn e25_without_a_bin_confirm_is_an_error_not_a_delete() {
        let (dir, plan) = old_jobs();
        let err = answer(Step::Confirm(plan), true, &Context::new(), dir.path(), None).unwrap_err();
        assert!(err.contains("Thùng rác"));
    }

    #[test]
    fn purge_confirm_card_registers_modal_and_closes_on_esc() {
        use crate::state::{ModalEscape, OpenModals};
        let (_, plan) = old_jobs();

        #[component]
        fn Host(initial: Step) -> Element {
            let mut step = use_signal(|| initial);
            use_context_provider(OpenModals::default);
            use_context_provider(|| ModalEscape(Signal::new(0)));
            rsx! {
                StorageView {
                    retention: Some(30),
                    data_dir: crate::data_dir(),
                    step: step(),
                    running: 0,
                    error: None,
                    on_retention: |_| {},
                    on_open: |_| {},
                    on_clean: |_| {},
                    on_answer: move |ok: bool| {
                        if !ok {
                            step.set(Step::Idle);
                        }
                    },
                    on_dismiss: |_| {},
                }
            }
        }

        let mut dom = VirtualDom::new_with_props(
            Host,
            HostProps {
                initial: Step::Confirm(plan),
            },
        );
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains("purge-confirm"));
        assert!(dom.in_scope(ScopeId::APP, || consume_context::<OpenModals>().is_open()));

        dom.in_scope(ScopeId::APP, || consume_context::<ModalEscape>().press());
        dom.render_immediate(&mut dioxus_core::NoOpMutations);
        assert!(!dioxus_ssr::render(&dom).contains("purge-confirm"));
        assert!(!dom.in_scope(ScopeId::APP, || consume_context::<OpenModals>().is_open()));
    }
}
