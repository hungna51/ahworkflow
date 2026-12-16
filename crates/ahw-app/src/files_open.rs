//! G10: Per-extension external open rules, validation, program runner, and "Files" Settings UI.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

pub use ahw_core::settings::{FileOpenRule, normalize_ext};
use ahw_core::settings::{Settings, SettingsStore};
use dioxus::prelude::*;

use crate::strings::t;

/// Returns the lowercased extension after the last dot of a file name, or `None` for dotfiles,
/// names without a dot, or names ending with a dot.
pub fn ext_of_filename(name: &str) -> Option<String> {
    let file_name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (stem, ext) = file_name.rsplit_once('.')?;
    if stem.is_empty() || ext.is_empty() {
        return None;
    }
    Some(ext.to_ascii_lowercase())
}

fn strip_windows_verbatim(path: PathBuf) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

/// Validates that `path` points to an existing `.exe` file and returns its normalized full path.
pub fn check_program(path: &Path) -> Result<PathBuf, String> {
    if path.is_dir() {
        return Err(t("files.prog_is_dir").to_owned());
    }
    if !path.is_file() {
        return Err(t("files.prog_not_found").to_owned());
    }
    let is_exe = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
    if !is_exe {
        return Err(t("files.prog_not_exe").to_owned());
    }
    fs::canonicalize(path)
        .map(strip_windows_verbatim)
        .map_err(|_| t("files.prog_not_found").to_owned())
}

pub trait ProgramRunner {
    fn run(&self, program: &Path, file: &Path) -> io::Result<()>;
}

pub struct SystemRunner;

impl ProgramRunner for SystemRunner {
    fn run(&self, program: &Path, file: &Path) -> io::Result<()> {
        Command::new(program).arg(file).spawn().map(|_| ())
    }
}

pub trait PickProgram {
    fn pick_program(&self) -> Option<PathBuf>;
}

pub struct SystemExePicker;

impl PickProgram for SystemExePicker {
    fn pick_program(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Programs", &["exe"])
            .pick_file()
    }
}

pub fn program_file_name(program: &str) -> String {
    Path::new(program)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(program)
        .to_owned()
}

pub fn program_app_name(program: &str) -> String {
    Path::new(program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(program)
        .to_owned()
}

pub fn find_rule<'a>(rules: &'a [FileOpenRule], name: &str) -> Option<&'a FileOpenRule> {
    let ext = ext_of_filename(name)?;
    rules.iter().find(|r| r.ext == ext)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingReplace {
    pub ext: String,
    pub program: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesRulesController {
    pub ext_input: String,
    pub ext_error: Option<String>,
    pub pending_replace: Option<PendingReplace>,
}

fn save_settings(settings: &Settings, store: Option<&SettingsStore>) {
    if let Some(s) = store
        && let Err(e) = s.save(settings.clone())
    {
        eprintln!("settings.json: {e}");
    }
}

impl FilesRulesController {
    pub fn try_add(
        &mut self,
        settings: &mut Settings,
        store: Option<&SettingsStore>,
        picker: &dyn PickProgram,
    ) -> bool {
        let ext = match normalize_ext(&self.ext_input) {
            Ok(ext) => ext,
            Err(err) => {
                self.ext_error = Some(err.reason().to_owned());
                return false;
            }
        };
        let Some(picked) = picker.pick_program() else {
            return false;
        };
        let full = match check_program(&picked) {
            Ok(p) => p,
            Err(msg) => {
                self.ext_error = Some(msg);
                return false;
            }
        };
        let prog_str = full.to_string_lossy().into_owned();
        self.ext_error = None;
        if settings.file_open_rules.iter().any(|r| r.ext == ext) {
            self.pending_replace = Some(PendingReplace {
                ext,
                program: prog_str,
            });
            return false;
        }
        settings.file_open_rules.push(FileOpenRule {
            ext,
            program: prog_str,
        });
        self.ext_input.clear();
        self.pending_replace = None;
        save_settings(settings, store);
        true
    }

    pub fn confirm_replace(
        &mut self,
        settings: &mut Settings,
        store: Option<&SettingsStore>,
    ) -> bool {
        let Some(pending) = self.pending_replace.take() else {
            return false;
        };
        if let Some(existing) = settings
            .file_open_rules
            .iter_mut()
            .find(|r| r.ext == pending.ext)
        {
            existing.program = pending.program;
        } else {
            settings.file_open_rules.push(FileOpenRule {
                ext: pending.ext,
                program: pending.program,
            });
        }
        self.ext_input.clear();
        self.ext_error = None;
        save_settings(settings, store);
        true
    }

    pub fn cancel_replace(&mut self) {
        self.pending_replace = None;
    }

    pub fn change_program(
        &mut self,
        settings: &mut Settings,
        store: Option<&SettingsStore>,
        ext: &str,
        picker: &dyn PickProgram,
    ) -> bool {
        let Some(picked) = picker.pick_program() else {
            return false;
        };
        let full = match check_program(&picked) {
            Ok(p) => p,
            Err(msg) => {
                self.ext_error = Some(msg);
                return false;
            }
        };
        let Some(rule) = settings.file_open_rules.iter_mut().find(|r| r.ext == ext) else {
            return false;
        };
        rule.program = full.to_string_lossy().into_owned();
        self.ext_error = None;
        save_settings(settings, store);
        true
    }

    pub fn remove_rule(
        &mut self,
        settings: &mut Settings,
        store: Option<&SettingsStore>,
        ext: &str,
    ) -> bool {
        let before = settings.file_open_rules.len();
        settings.file_open_rules.retain(|r| r.ext != ext);
        if settings.file_open_rules.len() == before {
            return false;
        }
        if self.pending_replace.as_ref().is_some_and(|p| p.ext == ext) {
            self.pending_replace = None;
        }
        save_settings(settings, store);
        true
    }
}

#[component]
pub fn FilesSettingsView(
    settings: Settings,
    state: FilesRulesController,
    #[props(default)] on_ext_input: EventHandler<String>,
    #[props(default)] on_add: EventHandler<()>,
    #[props(default)] on_confirm_replace: EventHandler<()>,
    #[props(default)] on_cancel_replace: EventHandler<()>,
    #[props(default)] on_change_program: EventHandler<String>,
    #[props(default)] on_remove: EventHandler<String>,
) -> Element {
    let field_cls = "w-full min-w-0 rounded border border-[var(--border-c)] bg-[var(--surface)] px-2.5 py-1.5 text-sm text-[var(--text)] sm:w-44";
    let btn_cls = "inline-flex shrink-0 items-center justify-center rounded border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 text-xs font-medium text-[var(--text)] hover:bg-[var(--hover-bg)]";
    let ask_text = state
        .pending_replace
        .as_ref()
        .map(|p| t("files.rule_replace_ask").replace("{ext}", &p.ext));

    rsx! {
        div { class: "flex min-w-0 flex-col gap-4 text-[var(--text)]", "data-role": "files-rules-section",
            div { class: "flex min-w-0 flex-col gap-2",
                h2 { class: "text-sm font-medium text-[var(--text)]", {t("files.rules_title")} }
                div { class: "flex min-w-0 flex-wrap items-end gap-2",
                    label { class: "flex min-w-0 flex-col gap-1 text-xs text-[var(--text-muted)]",
                        {t("files.rule_ext_label")}
                        input {
                            class: field_cls,
                            r#type: "text",
                            value: "{state.ext_input}",
                            placeholder: t("files.rule_ext_placeholder"),
                            "aria-invalid": if state.ext_error.is_some() { "true" } else { "false" },
                            "data-role": "files-rule-ext",
                            oninput: move |e| on_ext_input.call(e.value()),
                        }
                    }
                    button {
                        class: btn_cls,
                        r#type: "button",
                        "data-role": "files-rule-pick",
                        onclick: move |_| on_add.call(()),
                        {t("files.rule_pick_program")}
                    }
                }
                if let Some(err) = &state.ext_error {
                    p {
                        class: "text-xs text-[var(--err)]",
                        role: "alert",
                        "data-role": "files-rule-error",
                        "{err}"
                    }
                }
            }

            if let Some(question) = ask_text {
                div {
                    class: "flex min-w-0 flex-col gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3",
                    role: "region",
                    "aria-label": "{question}",
                    "data-role": "files-rule-replace-card",
                    p { class: "text-xs text-[var(--text)]", "{question}" }
                    div { class: "flex flex-wrap gap-2",
                        button {
                            class: btn_cls,
                            r#type: "button",
                            "data-role": "files-rule-replace-confirm",
                            onclick: move |_| on_confirm_replace.call(()),
                            {t("files.rule_replace_confirm")}
                        }
                        button {
                            class: btn_cls,
                            r#type: "button",
                            "data-role": "files-rule-replace-cancel",
                            onclick: move |_| on_cancel_replace.call(()),
                            {t("files.rule_replace_cancel")}
                        }
                    }
                }
            }

            if settings.file_open_rules.is_empty() {
                p {
                    class: "text-sm text-[var(--text-muted)]",
                    "data-role": "files-rules-empty",
                    {t("files.rules_empty")}
                }
            } else {
                ul { class: "flex min-w-0 flex-col gap-2", "data-role": "files-rules-list",
                    for rule in &settings.file_open_rules {
                        {
                            let ext = rule.ext.clone();
                            let ext_for_change = ext.clone();
                            let ext_for_remove = ext.clone();
                            let prog_name = program_file_name(&rule.program);
                            let missing = !Path::new(&rule.program).is_file();
                            rsx! {
                                li {
                                    key: "{ext}",
                                    class: "flex min-w-0 flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
                                    "data-role": "files-rule-row",
                                    div { class: "min-w-0 flex-1 space-y-0.5",
                                        p { class: "text-sm font-medium text-[var(--text)]", ".{ext} · {prog_name}" }
                                        p {
                                            class: "truncate text-xs text-[var(--text-muted)]",
                                            title: "{rule.program}",
                                            "{rule.program}"
                                        }
                                        if missing {
                                            p {
                                                class: "text-xs text-[var(--err)]",
                                                "data-role": "files-rule-missing",
                                                {t("files.rule_missing")}
                                            }
                                        }
                                    }
                                    div { class: "flex shrink-0 flex-wrap items-center gap-2",
                                        button {
                                            class: btn_cls,
                                            r#type: "button",
                                            "aria-label": format!("{} .{ext}", t("files.rule_change")),
                                            "data-role": "files-rule-change",
                                            onclick: move |_| on_change_program.call(ext_for_change.clone()),
                                            {t("files.rule_change")}
                                        }
                                        button {
                                            class: btn_cls,
                                            r#type: "button",
                                            "aria-label": format!("{} .{ext}", t("files.rule_remove")),
                                            "data-role": "files-rule-remove",
                                            onclick: move |_| on_remove.call(ext_for_remove.clone()),
                                            {t("files.rule_remove")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn FilesSettingsPage(settings: Settings) -> Element {
    let store = try_use_context::<Arc<SettingsStore>>();
    let mut ctl = use_signal(FilesRulesController::default);
    let mut current = use_signal(move || settings.clone());
    if let Some(s) = &store {
        let latest = s.get();
        if *current.read() != latest {
            current.set(latest);
        }
    }

    let snapshot = current.read().clone();
    let state = ctl.read().clone();

    rsx! {
        FilesSettingsView {
            settings: snapshot,
            state,
            on_ext_input: move |val: String| {
                let mut guard = ctl.write();
                guard.ext_input = val;
                guard.ext_error = None;
            },
            on_add: {
                let store = store.clone();
                move |_| {
                    let mut s = store.as_ref().map_or_else(|| current.read().clone(), |st| st.get());
                    let picker = SystemExePicker;
                    let mut guard = ctl.write();
                    if guard.try_add(&mut s, store.as_deref(), &picker) {
                        current.set(s);
                    }
                }
            },
            on_confirm_replace: {
                let store = store.clone();
                move |_| {
                    let mut s = store.as_ref().map_or_else(|| current.read().clone(), |st| st.get());
                    let mut guard = ctl.write();
                    if guard.confirm_replace(&mut s, store.as_deref()) {
                        current.set(s);
                    }
                }
            },
            on_cancel_replace: move |_| {
                ctl.write().cancel_replace();
            },
            on_change_program: {
                let store = store.clone();
                move |ext: String| {
                    let mut s = store.as_ref().map_or_else(|| current.read().clone(), |st| st.get());
                    let picker = SystemExePicker;
                    let mut guard = ctl.write();
                    if guard.change_program(&mut s, store.as_deref(), &ext, &picker) {
                        current.set(s);
                    }
                }
            },
            on_remove: {
                let store = store.clone();
                move |ext: String| {
                    let mut s = store.as_ref().map_or_else(|| current.read().clone(), |st| st.get());
                    let mut guard = ctl.write();
                    if guard.remove_rule(&mut s, store.as_deref(), &ext) {
                        current.set(s);
                    }
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;
    use std::time::Duration;

    use ahw_core::settings::Theme;

    use crate::settings::{Page, SettingsFrame};
    use crate::strings::t;

    struct FakePicker(Option<PathBuf>);

    impl PickProgram for FakePicker {
        fn pick_program(&self) -> Option<PathBuf> {
            self.0.clone()
        }
    }

    fn render_files_view(settings: Settings, state: FilesRulesController) -> String {
        #[component]
        fn Harness(settings: Settings, state: FilesRulesController) -> Element {
            rsx! { FilesSettingsView { settings, state } }
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let mut dom = VirtualDom::new_with_props(Harness, HarnessProps { settings, state });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn render_settings_frame(page: Page, settings: Settings) -> String {
        #[component]
        fn Frame(page: Page, settings: Settings) -> Element {
            rsx! {
                SettingsFrame {
                    settings,
                    page,
                    on_select: |_| {},
                    on_change: |_| {},
                    on_close: |_| {},
                }
            }
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { page, settings });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn fl_g10_01_normalize_ext_accepts_valid_and_rejects_invalid_with_vietnamese_reasons() {
        assert_eq!(normalize_ext("DXF").unwrap(), "dxf");
        assert_eq!(normalize_ext(".dxf").unwrap(), "dxf");
        assert_eq!(normalize_ext(" .Dxf ").unwrap(), "dxf");
        assert_eq!(normalize_ext("exe").unwrap(), "exe");
        assert_eq!(normalize_ext(".bat").unwrap(), "bat");
        assert_eq!(normalize_ext("CMD").unwrap(), "cmd");

        let exact_20 = "a".repeat(20);
        assert_eq!(normalize_ext(&exact_20).unwrap(), exact_20);

        let too_long = "a".repeat(21);
        for bad in [
            "",
            ".",
            "   ",
            "d xf",
            "a.b",
            "..dxf",
            r"a\b",
            "a/b",
            "c:d",
            too_long.as_str(),
        ] {
            let err = normalize_ext(bad).expect_err(&format!("expected error for {bad:?}"));
            let msg = err.reason();
            assert!(!msg.trim().is_empty(), "empty reason for {bad:?}");
            assert!(
                !msg.is_ascii(),
                "expected Vietnamese reason for {bad:?}: {msg}"
            );
        }
    }

    #[test]
    fn fl_g10_02_ext_of_filename_matches_last_dot_and_ignores_dotfiles_or_trailing_dot() {
        assert_eq!(ext_of_filename("BANVE.DXF").as_deref(), Some("dxf"));
        assert_eq!(ext_of_filename("a.tar.gz").as_deref(), Some("gz"));
        assert_eq!(ext_of_filename("Makefile"), None);
        assert_eq!(ext_of_filename(".gitignore"), None);
        assert_eq!(ext_of_filename("file."), None);
    }

    #[test]
    fn fl_g10_04_check_program_accepts_existing_exe_and_rejects_others() {
        let dir = tempfile::tempdir().unwrap();
        let exe_lower = dir.path().join("cad.exe");
        let exe_upper = dir.path().join("VIEW.EXE");
        let bat = dir.path().join("run.bat");
        let txt = dir.path().join("note.txt");
        let sub = dir.path().join("folder");
        fs::write(&exe_lower, b"MZ").unwrap();
        fs::write(&exe_upper, b"MZ").unwrap();
        fs::write(&bat, b"@echo off").unwrap();
        fs::write(&txt, b"hello").unwrap();
        fs::create_dir(&sub).unwrap();

        let got1 = check_program(&exe_lower).expect("cad.exe valid");
        assert!(got1.is_absolute());
        assert!(
            !got1.to_string_lossy().starts_with(r"\\?\"),
            "non-verbatim full path expected: {got1:?}"
        );
        assert!(check_program(&exe_upper).is_ok());

        for invalid in [
            sub.as_path(),
            dir.path().join("missing.exe").as_path(),
            bat.as_path(),
            txt.as_path(),
        ] {
            let msg = check_program(invalid).expect_err(&format!("expected err for {invalid:?}"));
            assert!(!msg.trim().is_empty() && !msg.is_ascii(), "{msg}");
        }
    }

    #[test]
    fn fl_g10_05_system_runner_passes_single_verbatim_arg_without_shell_and_returns_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("probe.rs");
        let exe = dir.path().join("probe.exe");
        let arg_out = dir.path().join("args.txt");
        let done_out = dir.path().join("done.txt");
        let sample_real = dir.path().join("has space & %100%.txt");
        fs::write(&sample_real, b"data").unwrap();

        // Child writes its args, sleeps 1.5s, then writes `done_out` so we assert `run` returned before exit.
        let src_code = format!(
            r#"
use std::{{env, fs, thread, time::Duration}};
fn main() {{
    let out = {:?};
    let done = {:?};
    let args: Vec<String> = env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()).collect();
    fs::write(out, format!("{{}}\n{{}}", args.len(), args.join("\n"))).unwrap();
    thread::sleep(Duration::from_millis(1500));
    fs::write(done, b"done").unwrap();
}}
"#,
            arg_out.to_string_lossy(),
            done_out.to_string_lossy(),
        );
        fs::write(&src, src_code).unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let compiled = Command::new(rustc)
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "rustc failed: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );

        // 1. Existing file on disk containing space, &, %.
        SystemRunner.run(&exe, &sample_real).expect("run real file");
        assert!(
            !done_out.exists(),
            "SystemRunner must return before child finishes sleeping"
        );

        for _ in 0..80 {
            if done_out.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let recorded = fs::read_to_string(&arg_out).unwrap();
        let lines: Vec<&str> = recorded.lines().collect();
        assert_eq!(lines[0], "1", "expected exact 1 argument: {recorded:?}");
        assert_eq!(lines[1], sample_real.to_string_lossy());

        // 2. Quote character inside argument (testing verbatim CreateProcessW arg handling without cmd.exe).
        fs::remove_file(&arg_out).unwrap();
        fs::remove_file(&done_out).unwrap();
        let quoted_path = Path::new(r#"C:\dir\name with "quote" & %PATH%.txt"#);
        SystemRunner
            .run(&exe, quoted_path)
            .expect("run quoted path");
        assert!(
            !done_out.exists(),
            "SystemRunner must return before child finishes sleeping"
        );
        for _ in 0..80 {
            if done_out.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let recorded2 = fs::read_to_string(&arg_out).unwrap();
        let lines2: Vec<&str> = recorded2.lines().collect();
        assert_eq!(lines2[0], "1", "expected exact 1 argument: {recorded2:?}");
        assert_eq!(lines2[1], quoted_path.to_string_lossy());
    }

    #[test]
    fn fl_g10_06_empty_files_settings_shows_default_windows_notice() {
        let html = render_files_view(Settings::default(), FilesRulesController::default());
        assert!(
            html.contains(t("files.rules_empty")),
            "empty rules message missing: {html}"
        );
    }

    #[test]
    fn fl_g10_07_add_rule_cancel_and_invalid_input_errors() {
        let dir = tempfile::tempdir().unwrap();
        let store_path = dir.path().join("settings.json");
        let (store, _) = SettingsStore::open(&store_path);
        let exe = dir.path().join("cad.exe");
        let bat = dir.path().join("cad.bat");
        fs::write(&exe, b"MZ").unwrap();
        fs::write(&bat, b"@echo off").unwrap();

        let mut settings = store.get();
        let mut ctl = FilesRulesController {
            ext_input: ".DXF".into(),
            ..Default::default()
        };

        // Cancel picker adds nothing.
        assert!(!ctl.try_add(&mut settings, Some(&store), &FakePicker(None)));
        assert!(settings.file_open_rules.is_empty());

        // Bad ext sets alert error and adds nothing.
        ctl.ext_input = "a/b".into();
        assert!(!ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(exe.clone()))));
        assert!(settings.file_open_rules.is_empty());
        assert!(ctl.ext_error.is_some());
        let err_html = render_files_view(settings.clone(), ctl.clone());
        assert!(err_html.contains("role=\"alert\""), "{err_html}");

        // Non-.exe program rejected with alert error.
        ctl.ext_input = ".DXF".into();
        ctl.ext_error = None;
        assert!(!ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(bat))));
        assert!(settings.file_open_rules.is_empty());
        assert!(ctl.ext_error.is_some());

        // Valid ext + valid .exe saves normalized rule "dxf" into SettingsStore.
        ctl.ext_input = ".DXF".into();
        assert!(ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(exe))));
        assert_eq!(store.get().file_open_rules.len(), 1);
        assert_eq!(store.get().file_open_rules[0].ext, "dxf");
        assert!(ctl.ext_error.is_none());
    }

    #[test]
    fn fl_g10_08_files_nav_button_exists_and_page_all_stays_7() {
        assert_eq!(Page::ALL.len(), 7, "Page::ALL must stay 7 items");
        let h = render_settings_frame(Page::Files, Settings::default());
        assert!(
            h.contains("data-role=\"settings-nav-files\""),
            "settings-nav-files missing: {h}"
        );
        assert!(
            h.contains("data-role=\"settings-page-files\""),
            "settings-page-files missing: {h}"
        );
        assert_eq!(
            h.matches("data-role=\"settings-nav\"").count(),
            7,
            "Page::ALL nav count must stay 7"
        );
    }

    #[test]
    fn fl_g10_09_duplicate_ext_asks_confirmation_then_replaces_or_cancels() {
        let dir = tempfile::tempdir().unwrap();
        let store_path = dir.path().join("settings.json");
        let (store, _) = SettingsStore::open(&store_path);
        let cad1 = dir.path().join("cad1.exe");
        let cad2 = dir.path().join("cad2.exe");
        fs::write(&cad1, b"MZ").unwrap();
        fs::write(&cad2, b"MZ").unwrap();

        let mut settings = store.get();
        let mut ctl = FilesRulesController {
            ext_input: "dxf".into(),
            ..Default::default()
        };
        assert!(ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(cad1.clone()))));

        // Adding duplicate prompts confirmation without overwriting yet.
        ctl.ext_input = ".DXF".into();
        assert!(!ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(cad2.clone()))));
        assert!(ctl.pending_replace.is_some());
        assert_eq!(settings.file_open_rules.len(), 1);
        assert!(settings.file_open_rules[0].program.ends_with("cad1.exe"));

        let ask_html = render_files_view(settings.clone(), ctl.clone());
        assert!(ask_html.contains(".dxf"), "{ask_html}");
        assert!(
            ask_html.contains("data-role=\"files-rule-replace-confirm\"")
                && ask_html.contains("data-role=\"files-rule-replace-cancel\""),
            "{ask_html}"
        );

        // Cancel keeps old rule.
        ctl.cancel_replace();
        assert!(ctl.pending_replace.is_none());
        assert!(store.get().file_open_rules[0].program.ends_with("cad1.exe"));

        // Confirm replaces with cad2 and keeps count == 1.
        ctl.ext_input = "dxf".into();
        ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(cad2)));
        assert!(ctl.confirm_replace(&mut settings, Some(&store)));
        assert!(ctl.pending_replace.is_none());
        assert_eq!(store.get().file_open_rules.len(), 1);
        assert!(store.get().file_open_rules[0].program.ends_with("cad2.exe"));
    }

    #[test]
    fn fl_g10_10_rule_row_shows_ext_name_truncated_title_and_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let cad = dir.path().join("cad.exe");
        fs::write(&cad, b"MZ").unwrap();
        let full = check_program(&cad).unwrap().to_string_lossy().into_owned();
        let mut s = Settings::default();
        s.file_open_rules.push(FileOpenRule {
            ext: "dxf".into(),
            program: full.clone(),
        });

        let html = render_files_view(s, FilesRulesController::default());
        assert!(html.contains(".dxf"), "{html}");
        assert!(html.contains("cad.exe"), "{html}");
        assert!(
            html.contains("truncate") && html.contains(&format!("title=\"{full}\"")),
            "{html}"
        );
        assert!(html.contains(t("files.rule_change")), "{html}");
        assert!(html.contains(t("files.rule_remove")), "{html}");
    }

    #[test]
    fn fl_g10_11_change_program_updates_or_cancels_cleanly() {
        let dir = tempfile::tempdir().unwrap();
        let store_path = dir.path().join("settings.json");
        let (store, _) = SettingsStore::open(&store_path);
        let cad1 = dir.path().join("cad1.exe");
        let cad2 = dir.path().join("cad2.exe");
        fs::write(&cad1, b"MZ").unwrap();
        fs::write(&cad2, b"MZ").unwrap();

        let mut settings = store.get();
        let mut ctl = FilesRulesController {
            ext_input: "dxf".into(),
            ..Default::default()
        };
        ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(cad1)));
        let old = store.get().file_open_rules[0].program.clone();

        // Cancel leaves old program intact.
        assert!(!ctl.change_program(&mut settings, Some(&store), "dxf", &FakePicker(None)));
        assert_eq!(store.get().file_open_rules[0].program, old);

        // Selecting new .exe updates rule.
        assert!(ctl.change_program(&mut settings, Some(&store), "dxf", &FakePicker(Some(cad2))));
        assert!(store.get().file_open_rules[0].program.ends_with("cad2.exe"));
    }

    #[test]
    fn fl_g10_12_remove_rule_deletes_only_rule_never_disk_files() {
        let dir = tempfile::tempdir().unwrap();
        let store_path = dir.path().join("settings.json");
        let (store, _) = SettingsStore::open(&store_path);
        let cad = dir.path().join("cad.exe");
        let sample = dir.path().join("sample.dxf");
        fs::write(&cad, b"MZ").unwrap();
        fs::write(&sample, b"0\nEOF").unwrap();

        let mut settings = store.get();
        let mut ctl = FilesRulesController {
            ext_input: "dxf".into(),
            ..Default::default()
        };
        ctl.try_add(&mut settings, Some(&store), &FakePicker(Some(cad.clone())));
        assert_eq!(store.get().file_open_rules.len(), 1);

        assert!(ctl.remove_rule(&mut settings, Some(&store), "dxf"));
        assert!(store.get().file_open_rules.is_empty());
        assert!(cad.exists(), "program on disk must not be deleted");
        assert!(sample.exists(), "user sample file must not be deleted");
    }

    #[test]
    fn fl_g10_13_missing_program_on_disk_keeps_rule_and_shows_warning() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("gone.exe");
        let mut s = Settings::default();
        s.file_open_rules.push(FileOpenRule {
            ext: "dxf".into(),
            program: missing.to_string_lossy().into_owned(),
        });

        let html = render_files_view(s.clone(), FilesRulesController::default());
        assert!(html.contains(".dxf"), "{html}");
        assert!(html.contains("gone.exe"), "{html}");
        assert!(
            html.contains(t("files.rule_missing")),
            "missing program warning not shown: {html}"
        );
        assert_eq!(s.file_open_rules.len(), 1);
    }

    #[test]
    fn fl_g10_14_a11y_names_and_vietnamese_strings_without_khoi() {
        let dir = tempfile::tempdir().unwrap();
        let cad = dir.path().join("cad.exe");
        fs::write(&cad, b"MZ").unwrap();
        let mut s = Settings::default();
        s.file_open_rules.push(FileOpenRule {
            ext: "dxf".into(),
            program: cad.to_string_lossy().into_owned(),
        });
        let ctl = FilesRulesController {
            ext_input: "dxf".into(),
            ext_error: Some(t("files.prog_not_exe").to_owned()),
            pending_replace: Some(PendingReplace {
                ext: "dxf".into(),
                program: cad.to_string_lossy().into_owned(),
            }),
        };
        let html = render_files_view(s, ctl);
        assert!(html.contains("data-role=\"files-rule-ext\""), "{html}");
        crate::a11y::assert_controls_named(&html);

        // No positive tabindex breaks Tab reading order.
        let mut from = 0;
        while let Some(i) = html[from..].find("tabindex=\"") {
            let at = from + i + "tabindex=\"".len();
            let val: i32 = html[at..at + html[at..].find('"').unwrap()]
                .parse()
                .unwrap();
            assert!(val <= 0, "positive tabindex={val}");
            from = at;
        }

        // Strings are translated in Vietnamese and never use "khối".
        for key in [
            "settings.files",
            "files.rules_empty",
            "files.rule_change",
            "files.rule_remove",
            "files.rule_missing",
            "files.prog_not_exe",
        ] {
            let val = t(key);
            assert_ne!(val, key, "missing translation for {key}");
            assert!(!val.to_lowercase().contains("khối"), "{key}: {val}");
        }
    }

    #[test]
    fn fl_g10_15_theme_variables_and_responsive_layout_without_fixed_width() {
        let dir = tempfile::tempdir().unwrap();
        let cad = dir.path().join("cad.exe");
        fs::write(&cad, b"MZ").unwrap();
        let mut s = Settings {
            theme: Theme::Dark,
            file_open_rules: vec![FileOpenRule {
                ext: "dxf".into(),
                program: cad.to_string_lossy().into_owned(),
            }],
            ..Settings::default()
        };
        let dark = render_settings_frame(Page::Files, s.clone());
        s.theme = Theme::Light;
        let light = render_settings_frame(Page::Files, s);

        for html in [&dark, &light] {
            assert!(html.contains("var(--surface)"), "{html}");
            assert!(html.contains("var(--text)"), "{html}");
            assert!(html.contains("var(--border-c)"), "{html}");
            assert!(
                !html.split(['"', ' ']).any(|c| c == "w-56"),
                "fixed w-56 below sm"
            );
            assert!(!html.contains("min-w-[4"), "{html}");
        }
    }
}
