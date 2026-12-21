//! The create, rename and delete dialogs, and Import from folder (G2 V18).
//! The decisions are plain functions over the catalog so tests drive them
//! without a window; the components only draw a dialog and pass the answer on.

use std::path::{Path, PathBuf};

use ahw_core::catalog::{self, CatalogError, Trash};
use ahw_core::registry::PathKind;
use dioxus::prelude::*;

use crate::strings::t;

/// Characters Windows does not allow in a folder name.
const FORBIDDEN: &str = r#"<>:"/\|?*"#;

/// The open dialog and what the user typed so far.
#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    Create { name: String },
    Rename { dir: PathBuf, name: String },
    Delete { dir: PathBuf, name: String },
}

/// What a confirmed dialog changed, so the caller can update tabs.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    Created(PathBuf),
    Renamed,
    Deleted(PathBuf),
}

/// Chooses a folder; tests pass a fake.
#[cfg(test)]
pub trait PickFolder {
    fn pick_folder(&self) -> Option<PathBuf>;
}

/// The system dialog for a config path: a folder or a file, run off the WebView2 UI thread so
/// Win32 modal message pumping never re-enters a Dioxus event callback.
pub async fn pick_path_async(kind: PathKind) -> Option<PathBuf> {
    let dialog = rfd::AsyncFileDialog::new();
    let picked = match kind {
        PathKind::Dir => dialog.set_title(t("config.pick_dir")).pick_folder().await,
        PathKind::File => dialog.set_title(t("config.pick_file")).pick_file().await,
    };
    picked.map(|h| h.path().to_path_buf())
}

/// The system folder picker with `title`, run off the WebView2 UI thread.
pub async fn pick_folder_async(title: &str) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title(title)
        .pick_folder()
        .await
        .map(|h| h.path().to_path_buf())
}

/// A workflow name the user may type: not empty, no character Windows forbids.
pub fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(t("name.empty").to_owned());
    }
    if name
        .chars()
        .any(|c| c.is_control() || FORBIDDEN.contains(c))
    {
        return Err(format!("{} {FORBIDDEN}", t("name.forbidden")));
    }
    Ok(name)
}

fn reason(e: CatalogError) -> String {
    match e {
        CatalogError::Locked(_) => t("delete.locked").to_owned(),
        e => format!("{}: {e}", t("op.failed")),
    }
}

impl Dialog {
    /// Carries out the dialog when `ok`, against the catalog in `root`.
    /// Cancel touches nothing. An `Err` is the reason to show in the dialog.
    pub fn answer(&self, ok: bool, root: &Path, trash: &dyn Trash) -> Result<Option<Done>, String> {
        if !ok {
            return Ok(None);
        }
        let done = match self {
            Self::Create { name, .. } => {
                Done::Created(catalog::create(root, check_name(name)?).map_err(reason)?)
            }
            Self::Rename { dir, name, .. } => {
                catalog::rename(dir, check_name(name)?).map_err(reason)?;
                Done::Renamed
            }
            Self::Delete { dir, .. } => {
                catalog::delete(dir, trash).map_err(reason)?;
                Done::Deleted(dir.clone())
            }
        };
        Ok(Some(done))
    }
}

/// An imported workflow, and the notice to show when its name got a number.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub dir: PathBuf,
    pub notice: Option<String>,
}

/// Copies the workflow in `src` into `root`.
pub fn import_from(root: &Path, src: &Path) -> Result<Imported, String> {
    let dir = catalog::import(root, src).map_err(reason)?;
    let notice = (dir.file_name() != src.file_name()).then(|| {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        format!("{} {name}", t("import.renamed"))
    });
    Ok(Imported { dir, notice })
}

/// Asks for a folder and copies its workflow into `root`. `Ok(None)` when the user cancels.
#[cfg(test)]
pub fn import(root: &Path, picker: &dyn PickFolder) -> Result<Option<Imported>, String> {
    let Some(src) = picker.pick_folder() else {
        return Ok(None);
    };
    import_from(root, &src).map(Some)
}

/// The open dialog: a name field for create and rename, a question for delete.
#[component]
pub fn DialogBox(
    dialog: Dialog,
    /// Why the last confirm was refused.
    #[props(default)]
    error: Option<String>,
    on_edit: EventHandler<String>,
    on_answer: EventHandler<bool>,
) -> Element {
    let (title, ok) = match &dialog {
        Dialog::Create { .. } => (t("create.title"), t("create.ok")),
        Dialog::Rename { .. } => (t("rename.title"), t("rename.ok")),
        Dialog::Delete { .. } => (t("delete.title"), t("delete.ok")),
    };
    let is_delete = matches!(dialog, Dialog::Delete { .. });
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40",
            div {
                class: "w-96 rounded border border-[var(--border-c)] bg-[var(--surface)] p-4 text-sm",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "dialog-title",
                "data-role": "dialog",
                onkeydown: move |e| if e.key() == Key::Escape { on_answer.call(false) },
                h2 { id: "dialog-title", class: "mb-3 font-semibold", {title} }
                match &dialog {
                    Dialog::Delete { name, .. } => rsx! {
                        p { "data-role": "delete-question",
                            {t("delete.question")} " " strong { {name.as_str()} } {t("delete.to_trash")}
                        }
                    },
                    Dialog::Create { name, .. } | Dialog::Rename { name, .. } => rsx! {
                        label { class: "block text-[var(--text-muted)]", r#for: "dialog-name", {t("name.label")} }
                        input {
                            id: "dialog-name",
                            class: "mt-1 w-full rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1",
                            r#type: "text",
                            autofocus: true,
                            value: "{name}",
                            "data-role": "dialog-name",
                            oninput: move |e| on_edit.call(e.value()),
                            onkeydown: move |e| if e.key() == Key::Enter { on_answer.call(true) },
                        }
                    },
                }
                if let Some(e) = &error {
                    p { class: "mt-2 text-[var(--err)]", role: "alert", "data-role": "dialog-error", {e.as_str()} }
                }
                div { class: "mt-4 flex justify-end gap-2",
                    button {
                        class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "dialog-cancel",
                        // Delete has no field: focus Cancel so the keyboard starts inside the dialog.
                        onmounted: move |e| async move {
                            if is_delete {
                                let _ = e.set_focus(true).await;
                            }
                        },
                        onclick: move |_| on_answer.call(false),
                        {t("dialog.cancel")}
                    }
                    button {
                        class: "rounded bg-[var(--accent-c)] px-3 py-1.5 text-[var(--accent-fg)]",
                        r#type: "button",
                        "data-role": "dialog-ok",
                        onclick: move |_| on_answer.call(true),
                        {ok}
                    }
                }
            }
        }
    }
}

/// Shared confirmation card frame for Settings pages (plugin install/remove and storage purge).
/// `prefix` sets `data-role` (`{prefix}-confirm`, `-cancel`, `-ok`) and title id
/// (`{prefix}-title`). Registers itself with [`crate::state::OpenModals`] while mounted so Esc
/// closes only the card without leaving Settings.
#[component]
pub fn ConfirmCard(
    prefix: &'static str,
    title: String,
    ok: &'static str,
    on_answer: EventHandler<bool>,
    children: Element,
) -> Element {
    let modals = try_use_context::<crate::state::OpenModals>();
    use_hook(|| modals.map(|m| m.enter()));
    let esc = try_use_context::<crate::state::ModalEscape>();
    let initial = use_hook(|| esc.map_or(0, |e| *e.0.peek()));
    use_effect(move || {
        if esc.is_some_and(|e| (e.0)() > initial) {
            on_answer.call(false);
        }
    });
    rsx! {
        div {
            class: "max-w-xl rounded border border-[var(--border-c)] bg-[var(--surface)] p-4",
            role: "dialog",
            "aria-modal": "true",
            "aria-labelledby": "{prefix}-title",
            "data-role": "{prefix}-confirm",
            onkeydown: move |e| if e.key() == Key::Escape { on_answer.call(false) },
            h2 { id: "{prefix}-title", class: "mb-2 font-semibold", {title} }
            {children}
            div { class: "mt-4 flex justify-end gap-2",
                button {
                    class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "{prefix}-cancel",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    onclick: move |_| on_answer.call(false),
                    {t("dialog.cancel")}
                }
                button {
                    class: "rounded bg-[var(--accent-c)] px-3 py-1.5 text-[var(--accent-fg)]",
                    r#type: "button",
                    "data-role": "{prefix}-ok",
                    onclick: move |_| on_answer.call(true),
                    {ok}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io;

    use ahw_core::store::EngineLock;

    #[derive(Default)]
    struct FakeTrash(RefCell<Vec<PathBuf>>);

    impl Trash for FakeTrash {
        fn trash(&self, path: &Path) -> io::Result<()> {
            self.0.borrow_mut().push(path.to_owned());
            Ok(())
        }
    }

    struct FakePicker(Option<PathBuf>);

    impl PickFolder for FakePicker {
        fn pick_folder(&self) -> Option<PathBuf> {
            self.0.clone()
        }
    }

    fn names(root: &Path) -> Vec<String> {
        catalog::list(root)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect()
    }

    #[component]
    fn Page(dialog: Dialog, error: Option<String>) -> Element {
        rsx! {
            DialogBox { dialog, error, on_edit: |_| {}, on_answer: |_| {} }
        }
    }

    fn html(dialog: Dialog, error: Option<String>) -> String {
        let mut dom = VirtualDom::new_with_props(Page, PageProps { dialog, error });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn create(name: &str) -> Dialog {
        Dialog::Create { name: name.into() }
    }

    fn delete_of(dir: &Path) -> Dialog {
        Dialog::Delete {
            dir: dir.to_owned(),
            name: "Alpha".into(),
        }
    }

    #[test]
    fn v39_01_every_control_of_every_dialog_has_a_name() {
        let rename = Dialog::Rename {
            dir: "workflows/alpha".into(),
            name: "Alpha".into(),
        };
        for dialog in [create(""), rename, delete_of(Path::new("workflows/alpha"))] {
            crate::a11y::assert_controls_named(&html(dialog, Some("lỗi".into())));
        }
    }

    #[test]
    fn v18_01_create_rejects_empty_and_forbidden_names_with_a_reason() {
        let root = tempfile::tempdir().unwrap();
        let trash = FakeTrash::default();
        for name in ["", "   "] {
            let err = create(name).answer(true, root.path(), &trash).unwrap_err();
            assert_eq!(err, t("name.empty"));
        }
        for c in FORBIDDEN.chars() {
            let err = create(&format!("a{c}b"))
                .answer(true, root.path(), &trash)
                .unwrap_err();
            assert!(err.starts_with(t("name.forbidden")), "{c}: {err}");
        }
        assert!(create("a\tb").answer(true, root.path(), &trash).is_err());
        assert!(names(root.path()).is_empty(), "nothing reached the catalog");

        // The reason is shown in the dialog.
        let h = html(create("a/b"), Some(check_name("a/b").unwrap_err()));
        assert!(h.contains("role=\"alert\"") && h.contains(t("name.forbidden")));
    }

    #[test]
    fn v18_01_a_valid_name_creates_the_workflow_in_the_catalog() {
        let root = tempfile::tempdir().unwrap();
        let done = create("  Ảnh vào  ")
            .answer(true, root.path(), &FakeTrash::default())
            .unwrap();
        let Some(Done::Created(dir)) = done else {
            panic!("{done:?}")
        };
        assert!(dir.join("workflow.json").is_file());
        assert_eq!(names(root.path()), ["Ảnh vào"]);
    }

    #[test]
    fn v18_01_rename_checks_the_name_and_changes_the_display_name() {
        let root = tempfile::tempdir().unwrap();
        let dir = catalog::create(root.path(), "Alpha").unwrap();
        let rename = |name: &str| Dialog::Rename {
            dir: dir.clone(),
            name: name.into(),
        };
        let trash = FakeTrash::default();
        assert!(rename(" ").answer(true, root.path(), &trash).is_err());
        assert!(rename("a|b").answer(true, root.path(), &trash).is_err());
        assert_eq!(names(root.path()), ["Alpha"]);
        let done = rename("Beta").answer(true, root.path(), &trash).unwrap();
        assert_eq!(done, Some(Done::Renamed));
        assert_eq!(names(root.path()), ["Beta"]);
    }

    #[test]
    fn v18_02_delete_names_the_workflow_and_says_recycle_bin() {
        let h = html(delete_of(Path::new("workflows/alpha")), None);
        let q = &h[h.find("data-role=\"delete-question\"").expect("question")..];
        assert!(q.contains("Alpha"), "names the workflow");
        assert!(q.contains(t("delete.to_trash")) && t("delete.to_trash").contains("Thùng rác"));
        assert!(h.contains("role=\"dialog\"") && h.contains("aria-modal=\"true\""));
        assert!(h.contains("data-role=\"dialog-cancel\""));
    }

    #[test]
    fn v18_02_cancel_does_not_touch_the_catalog() {
        let root = tempfile::tempdir().unwrap();
        let dir = catalog::create(root.path(), "Alpha").unwrap();
        let trash = FakeTrash::default();
        for d in [delete_of(&dir), create("Beta")] {
            assert_eq!(d.answer(false, root.path(), &trash), Ok(None));
        }
        assert!(trash.0.borrow().is_empty());
        assert_eq!(names(root.path()), ["Alpha"]);

        // Confirming moves it to the recycle bin.
        let done = delete_of(&dir).answer(true, root.path(), &trash).unwrap();
        assert_eq!(done, Some(Done::Deleted(dir.clone())));
        assert_eq!(*trash.0.borrow(), [dir]);
    }

    #[test]
    fn v18_03_import_copies_the_chosen_folder_and_tells_a_numbered_name() {
        let src_root = tempfile::tempdir().unwrap();
        let src = catalog::create(src_root.path(), "chain").unwrap();
        let root = tempfile::tempdir().unwrap();
        let picker = FakePicker(Some(src.clone()));

        let first = import(root.path(), &picker).unwrap().unwrap();
        assert_eq!(first.dir, root.path().join("chain"));
        assert!(first.dir.join("workflow.json").is_file());
        assert_eq!(first.notice, None);

        let second = import(root.path(), &picker).unwrap().unwrap();
        assert_eq!(second.dir, root.path().join("chain 2"));
        let notice = second.notice.expect("numbered name is shown");
        assert!(notice.contains("chain 2") && notice.starts_with(t("import.renamed")));

        assert_eq!(import(root.path(), &FakePicker(None)), Ok(None));
        let empty = tempfile::tempdir().unwrap();
        let picked = FakePicker(Some(empty.path().to_owned()));
        assert!(import(root.path(), &picked).is_err(), "no workflow.json");
        assert_eq!(catalog::list(root.path()).unwrap().len(), 2);
    }

    #[test]
    fn v18_04_delete_is_refused_while_an_engine_holds_the_lock() {
        let root = tempfile::tempdir().unwrap();
        let dir = catalog::create(root.path(), "Alpha").unwrap();
        let trash = FakeTrash::default();
        // A running engine, here or in another process, holds this lock.
        let lock = EngineLock::acquire(&dir).unwrap();
        let err = delete_of(&dir)
            .answer(true, root.path(), &trash)
            .unwrap_err();
        assert_eq!(err, t("delete.locked"));
        assert!(trash.0.borrow().is_empty());
        assert!(dir.join("workflow.json").is_file());

        drop(lock);
        assert!(delete_of(&dir).answer(true, root.path(), &trash).is_ok());
    }
}
