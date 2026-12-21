//! Input blocks in the Inspector (G2 V32): the manual input form that creates jobs
//! from text and files, and the folder a folder-watch block watches.

use std::path::{Path, PathBuf};

use ahw_core::host::Host;
use dioxus::prelude::*;
use serde_json::Value;

use crate::run::PaneHost;
use crate::strings::t;

/// Create is on only when there is something to send (V32-03).
pub fn can_create(text: &str, files: &[PathBuf]) -> bool {
    !text.trim().is_empty() || !files.is_empty()
}

/// Triggers block `block` with the text and files, as its `files_per_job` says.
/// A file that is gone is named and no job is made (V32-04).
pub fn create_jobs(
    host: &Host,
    block: &str,
    text: &str,
    files: &[PathBuf],
) -> Result<Vec<String>, String> {
    let gone: Vec<String> = files
        .iter()
        .filter(|f| !f.exists())
        .map(|f| f.display().to_string())
        .collect();
    if !gone.is_empty() {
        return Err(format!("{} {}", t("manual.missing"), gone.join(", ")));
    }
    let text = (!text.trim().is_empty()).then_some(text);
    let files: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    host.trigger(block, text, &files)
        .map_err(|e| format!("{} {e}", t("manual.error")))
}

/// The manual input form: text, dropped or picked files, and Create.
#[component]
pub fn ManualInput(block: String) -> Element {
    let host = try_use_context::<PaneHost>();
    let mut text = use_signal(String::new);
    let mut files = use_signal(Vec::<PathBuf>::new);
    let mut outcome = use_signal(|| None::<Result<usize, String>>);
    // Off while a create is running, so a double click cannot make the jobs twice.
    let mut busy = use_signal(|| false);
    let mut add = move |more: Vec<PathBuf>| {
        let mut list = files.write();
        for f in more {
            if !list.contains(&f) {
                list.push(f);
            }
        }
    };
    let create = move |_| {
        let Some(PaneHost(host)) = host.clone() else {
            let why = format!("{} {}", t("manual.error"), t("manual.no_run"));
            outcome.set(Some(Err(why)));
            return;
        };
        let (block, body, list) = (block.clone(), text(), files());
        outcome.set(None);
        busy.set(true);
        // Copying files can take a while, so it runs off the UI thread.
        spawn(async move {
            let made =
                tokio::task::spawn_blocking(move || create_jobs(&host, &block, &body, &list)).await;
            let made = made.unwrap_or_else(|e| Err(format!("{} {e}", t("manual.error"))));
            if made.is_ok() {
                text.set(String::new());
                files.set(Vec::new());
            }
            outcome.set(Some(made.map(|jobs| jobs.len())));
            busy.set(false);
        });
    };
    let button = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]";
    rsx! {
        section {
            class: "flex flex-col gap-2 border-t border-[var(--border-c)] p-3",
            "aria-label": t("manual.label"),
            "data-role": "manual-input",
            label { class: "flex flex-col gap-1",
                span { class: "text-xs font-semibold text-[var(--text-muted)]", {t("manual.text")} }
                textarea {
                    class: "min-h-16 w-full rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                    "data-role": "manual-text",
                    value: "{text}",
                    oninput: move |e| text.set(e.value()),
                }
            }
            div {
                class: "rounded border border-dashed border-[var(--border-c)] p-3 text-center text-[var(--text-muted)]",
                "data-role": "manual-drop",
                ondragover: move |e| e.prevent_default(),
                ondrop: move |e| {
                    e.prevent_default();
                    add(e.data_transfer().files().iter().map(|f| f.path()).collect());
                },
                {t("manual.drop")}
            }
            if !files().is_empty() {
                ul { class: "flex flex-col gap-0.5", "data-role": "manual-files",
                    for f in files() {
                        li { key: "{f.display()}", class: "truncate", title: "{f.display()}",
                            {f.file_name().map_or_else(|| f.display().to_string(), |n| n.to_string_lossy().into_owned())}
                        }
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                button { class: button, r#type: "button", "data-role": "manual-pick",
                    onclick: move |_| {
                        spawn(async move {
                            if let Some(picked) = rfd::AsyncFileDialog::new()
                                .set_title(t("manual.pick"))
                                .pick_files()
                                .await
                            {
                                add(picked.into_iter().map(|h| h.path().to_path_buf()).collect());
                            }
                        });
                    },
                    {t("manual.pick")}
                }
                if !files().is_empty() {
                    button { class: button, r#type: "button", "data-role": "manual-clear",
                        onclick: move |_| files.set(Vec::new()),
                        {t("manual.clear")}
                    }
                }
                button { class: button, r#type: "button", "data-role": "manual-create",
                    disabled: busy() || !can_create(&text(), &files()),
                    onclick: create,
                    {t("manual.create")}
                }
            }
            match outcome() {
                Some(Ok(n)) => rsx! {
                    p { role: "status", "data-role": "manual-created", "{t(\"manual.created\")} {n}" }
                },
                Some(Err(e)) => rsx! {
                    p { class: "text-[var(--err)]", role: "alert", "data-role": "manual-error", {e} }
                },
                None => rsx! {},
            }
        }
    }
}

/// The folder a folder-watch block watches, from its config (V32-05).
pub fn watch_path(config: &Value) -> Element {
    let path = config
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty());
    let shown = path.map_or_else(
        || t("watch.none").to_owned(),
        |p| format!("{} {p}", t("watch.path")),
    );
    rsx! {
        p {
            class: "break-all border-t border-[var(--border-c)] p-3 text-[var(--text-muted)]",
            "data-role": "watch-path",
            {shown}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::context::{Context, Registration};
    use ahw_core::registry;
    use ahw_core::snapshot;
    use serde_json::json;
    use std::fs;

    /// A workflow with one manual input block `a` set to `files_per_job`.
    fn setup(files_per_job: &str) -> (tempfile::TempDir, Host, Vec<Registration>) {
        let dir = tempfile::tempdir().unwrap();
        let wf = json!({ "schema_version": 1, "blocks": [{
            "id": "a", "kind": "manual_input", "config": { "files_per_job": files_per_job },
            "outputs": [{ "name": "text", "type": "text" }, { "name": "file", "type": "file" }] }] });
        fs::write(dir.path().join("workflow.json"), wf.to_string()).unwrap();
        let ctx = Context::new();
        let regs = registry::register_builtins(&ctx).unwrap();
        let host = Host::new(dir.path(), ctx);
        (dir, host, regs)
    }

    fn queued(dir: &Path) -> Vec<String> {
        snapshot::block(dir, "a").unwrap().queued
    }

    fn inbox(dir: &Path, job: &str) -> PathBuf {
        dir.join("workspaces/a").join(job).join("in")
    }

    fn text_of(dir: &Path, job: &str) -> Value {
        serde_json::from_slice(&fs::read(inbox(dir, job).join("text/value.json")).unwrap()).unwrap()
    }

    fn files_of(dir: &Path, job: &str) -> usize {
        fs::read_dir(inbox(dir, job).join("file")).unwrap().count()
    }

    fn three_files(dir: &Path) -> Vec<PathBuf> {
        (1..=3)
            .map(|i| {
                let f = dir.join(format!("f{i}.txt"));
                fs::write(&f, format!("{i}")).unwrap();
                f
            })
            .collect()
    }

    #[test]
    fn v32_01_create_with_text_triggers_one_job() {
        let (dir, host, _regs) = setup("each");
        let jobs = create_jobs(&host, "a", "đơn 1", &[]).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(queued(dir.path()), jobs);
        assert_eq!(text_of(dir.path(), &jobs[0]), json!("đơn 1"));
    }

    #[test]
    fn v32_02_three_files_each_makes_three_jobs_all_makes_one_text_on_every_job() {
        let src = tempfile::tempdir().unwrap();
        let files = three_files(src.path());

        let (dir, host, _regs) = setup("each");
        let jobs = create_jobs(&host, "a", "ghi chú", &files).unwrap();
        assert_eq!(jobs.len(), 3);
        assert_eq!(queued(dir.path()).len(), 3);
        for job in &jobs {
            assert_eq!(files_of(dir.path(), job), 1);
            assert_eq!(text_of(dir.path(), job), json!("ghi chú"));
        }

        let (dir, host, _regs) = setup("all");
        let jobs = create_jobs(&host, "a", "ghi chú", &files).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(queued(dir.path()), jobs);
        assert_eq!(files_of(dir.path(), &jobs[0]), 3);
        assert_eq!(text_of(dir.path(), &jobs[0]), json!("ghi chú"));
    }

    #[test]
    fn v32_qa_text_alone_makes_one_job_in_all_mode_too() {
        let (dir, host, _regs) = setup("all");
        let jobs = create_jobs(&host, "a", "đơn 2", &[]).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(queued(dir.path()), jobs);
        assert_eq!(text_of(dir.path(), &jobs[0]), json!("đơn 2"));
    }

    #[test]
    fn v32_qa_files_without_text_make_jobs_with_no_text_input() {
        let src = tempfile::tempdir().unwrap();
        let files = three_files(src.path());
        let (dir, host, _regs) = setup("each");
        let jobs = create_jobs(&host, "a", "  ", &files).unwrap();
        assert_eq!(jobs.len(), 3);
        for job in &jobs {
            assert_eq!(files_of(dir.path(), job), 1);
            assert!(!inbox(dir.path(), job).join("text").exists(), "{job}");
        }
    }

    #[component]
    fn Form() -> Element {
        rsx! { ManualInput { block: "a" } }
    }

    #[test]
    fn v32_03_no_text_no_file_turns_create_off() {
        assert!(!can_create("", &[]));
        assert!(!can_create("  \n", &[]), "blank text is no text");
        assert!(can_create("x", &[]));
        assert!(can_create("", &[PathBuf::from("a.txt")]));

        let mut dom = VirtualDom::new(Form);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        let at = h.find("data-role=\"manual-create\"").unwrap();
        let open = &h[h[..at].rfind('<').unwrap()..at + h[at..].find('>').unwrap()];
        assert!(open.contains("disabled"), "{open}");
        assert!(h.contains(t("manual.drop")) && h.contains(t("manual.pick")));
    }

    #[test]
    fn v39_01_every_control_of_the_manual_input_has_a_name() {
        let mut dom = VirtualDom::new(Form);
        dom.rebuild_in_place();
        crate::a11y::assert_controls_named(&dioxus_ssr::render(&dom));
    }

    #[test]
    fn v32_04_a_gone_file_is_named_and_no_job_is_made() {
        let src = tempfile::tempdir().unwrap();
        let mut files = three_files(src.path());
        let gone = src.path().join("đã xóa.txt");
        files.insert(1, gone.clone());
        for mode in ["each", "all"] {
            let (dir, host, _regs) = setup(mode);
            let why = create_jobs(&host, "a", "x", &files).unwrap_err();
            assert!(why.starts_with(t("manual.missing")), "{why}");
            assert!(why.contains(&gone.display().to_string()), "{why}");
            assert!(queued(dir.path()).is_empty(), "{mode}: no job");
        }
    }

    #[component]
    fn Watch(config: Value) -> Element {
        watch_path(&config)
    }

    fn watch(config: Value) -> String {
        let mut dom = VirtualDom::new_with_props(Watch, WatchProps { config });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn v32_05_folder_watch_shows_the_path_from_its_config() {
        let h = watch(json!({ "path": "D:\\don\\vao", "settle_ms": 2000 }));
        assert!(
            h.contains(t("watch.path")) && h.contains("D:\\don\\vao"),
            "{h}"
        );
        assert!(watch(json!({ "path": null })).contains(t("watch.none")));
    }
}
