//! The Workflow tab (G20): the processes the AI runs by their skills, and description diagrams.

pub mod bo;
pub mod chay;
pub mod cua_so;
pub mod dieu_kien;
pub mod don;
pub mod hinh;
mod khung;
pub mod mo_hinh;
mod mo_ta;
pub mod ngang;
pub mod nho;
pub(crate) mod trang;
pub(crate) mod ve;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ahw_core::quy_trinh::tro_ly::{Answer, Ask};
use dioxus::prelude::*;

use crate::strings::t;

/// Where the page reads and writes, and who draws for it.
#[derive(Clone)]
pub struct Env {
    pub data_dir: PathBuf,
    pub skills_dir: PathBuf,
    pub ask: Arc<dyn Ask>,
}

impl PartialEq for Env {
    fn eq(&self, other: &Self) -> bool {
        (&self.data_dir, &self.skills_dir) == (&other.data_dir, &other.skills_dir)
    }
}

/// `~/.claude/skills`, where Claude Code reads its skills.
pub fn skills_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    PathBuf::from(home.unwrap_or_default())
        .join(".claude")
        .join("skills")
}

/// Where a file goes that the assistant exports and nobody named a place for.
pub fn downloads_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads")
}

/// Asks the installed Claude Code, looked up when it is needed; it runs in this folder.
pub struct Installed(pub PathBuf);

impl Ask for Installed {
    fn ask(&self, prompt: &str, cancel: &AtomicBool) -> Result<String, String> {
        self.asked(prompt, cancel).map(|a| a.text)
    }

    fn asked(&self, prompt: &str, cancel: &AtomicBool) -> Result<Answer, String> {
        // The stand-in of a debug build, else the installed one of any version.
        let program = match crate::assistant::find_claude() {
            crate::assistant::ClaudeStatus::Ready { program, .. } => Some(program),
            _ => ahw_core::claude::find(),
        };
        let program = program.ok_or_else(|| t("qt.no_claude").to_owned())?;
        std::fs::create_dir_all(&self.0).map_err(|e| format!("{}: {e}", self.0.display()))?;
        let once = ahw_core::quy_trinh::tro_ly::ClaudeOnce {
            program,
            cwd: self.0.clone(),
        };
        once.asked(prompt, cancel)
    }
}

/// Moves the three processes drawn with the old blocks to `cu` (spec 35). Nothing is deleted:
/// their folders hold the history of their runs.
pub fn put_away_old(workflows: &std::path::Path) -> Result<(), String> {
    for name in ["234", "lam-don", "ohta-lam-don"] {
        let (from, to) = (workflows.join(name), workflows.join("cu").join(name));
        if !from.join("workflow.json").is_file() || to.exists() {
            continue;
        }
        std::fs::create_dir_all(workflows.join("cu"))
            .and_then(|()| std::fs::rename(&from, &to))
            .map_err(|e| format!("{}: {e}", from.display()))?;
    }
    Ok(())
}

/// Where the tab stands; kept by the app, so that other screens can lead here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    pub documents: bool,
    /// The skill of the process on screen; `None` is the whole picture.
    pub skill: Option<String>,
    /// The step or item chosen.
    pub chosen: Option<String>,
    /// The description diagram on screen.
    pub document: Option<String>,
}

/// Opens an item of a store in its own tab.
#[derive(Clone, Copy, PartialEq)]
pub struct OpenItem(pub Callback<String>);

/// Opens a session for a process.
#[derive(Clone, Copy, PartialEq)]
pub struct Runner {
    /// The orders it can be run for: key and words.
    pub orders: Callback<(), Vec<(String, String)>>,
    /// The skill and the order; what is said when it began.
    pub run: Callback<(String, Option<String>), Result<String, String>>,
}

/// Something the assistant is doing.
#[derive(Clone)]
pub struct Busy {
    pub words: &'static str,
    cancel: Arc<AtomicBool>,
}

impl Busy {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// The assistant does one thing at a time for this tab, and goes on while others are open.
#[derive(Clone, Copy, PartialEq)]
pub struct Work {
    pub busy: Signal<Option<Busy>>,
    /// What went wrong, and for which skill or diagram.
    pub error: Signal<Option<(String, String)>>,
}

impl Work {
    pub fn error_of(self, of: &str) -> Option<String> {
        let e = self.error.read();
        e.as_ref().filter(|e| e.0 == of).map(|e| e.1.clone())
    }

    pub fn fail(mut self, of: &str, words: String) {
        self.error.set(Some((of.to_owned(), words)));
    }

    /// Runs `work` off the interface thread.
    pub fn run<T: Send + 'static>(
        mut self,
        words: &'static str,
        of: &str,
        work: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
        then: impl FnOnce(T) + 'static,
    ) {
        if self.busy.peek().is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.error.set(None);
        self.busy.set(Some(Busy {
            words,
            cancel: Arc::clone(&cancel),
        }));
        let of = of.to_owned();
        dioxus::core::spawn_forever(async move {
            let flag = Arc::clone(&cancel);
            let got = tokio::task::spawn_blocking(move || work(&flag)).await;
            self.busy.set(None);
            match got {
                // Stopped just as it ended: the user does not want it.
                _ if cancel.load(Ordering::Relaxed) => {}
                Ok(Ok(v)) => then(v),
                Ok(Err(e)) => self.fail(&of, e),
                Err(e) => self.fail(&of, e.to_string()),
            }
        });
    }
}

pub use ahw_core::quy_trinh::stamp;

/// "24/12/2026 17:05" of a [`stamp`].
pub fn stamp_words(stamp: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S").map_or_else(
        |_| stamp.to_owned(),
        |t| t.format("%d/%m/%Y %H:%M").to_string(),
    )
}

/// The state of the tab, held by the app: what is being changed stays while other tabs are open.
pub fn use_workflow(env: impl FnOnce() -> Env) -> trang::Page {
    let env = use_context_provider(env);
    let work = Work {
        busy: use_signal(|| None),
        error: use_signal(|| None),
    };
    let place = use_signal(Place::default);
    let page = trang::Page {
        place,
        model: use_signal(|| mo_hinh::Model::load(&env)),
        panel: use_signal(|| trang::Panel::Links),
        notice: use_signal(|| None),
        rules_draft: use_signal(|| None),
        order: use_signal(|| None),
        work,
        show: ve::use_show(),
    };
    use_context_provider(|| page);
    let desk = mo_ta::Desk {
        place,
        shelf: use_signal(|| mo_ta::Shelf::load(&env.data_dir)),
        panel: use_signal(|| mo_ta::Panel::Article),
        linking: use_signal(|| None),
        notice: use_signal(|| None),
        work,
        show: ve::use_show(),
    };
    use_context_provider(|| desk);
    page
}

#[component]
pub fn WorkflowPage() -> Element {
    let mut place = use_context::<trang::Page>().place;
    let documents = place.read().documents;
    let part = move |on: bool, words: &'static str, to: bool| {
        rsx! {
            button {
                r#type: "button",
                "aria-pressed": if on { "true" } else { "false" },
                onclick: move |_| {
                    let mut p = place.write();
                    if p.documents != to {
                        p.documents = to;
                        p.chosen = None;
                    }
                },
                {t(words)}
            }
        }
    };
    let parts = rsx! {
        div { class: "qt-seg", role: "group", "aria-label": t("qt.parts"),
            {part(!documents, "qt.part_skill", false)}
            {part(documents, "qt.part_docs", true)}
        }
    };
    rsx! {
        div { class: "qt", "data-role": "qt-page",
            if documents {
                mo_ta::Documents { parts }
            } else {
                trang::Processes { parts }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wf_97_the_old_processes_are_put_away_whole_and_nothing_is_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let make = |at: &str, text: &str| {
            let at = dir.path().join(at);
            std::fs::create_dir_all(at.join("jobs")).unwrap();
            std::fs::write(at.join("workflow.json"), text).unwrap();
            std::fs::write(at.join("jobs").join("1.jsonl"), text).unwrap();
        };
        make("234", "a");
        make("lam-don", "b");
        make("cu/lam-don", "older");
        make("cua-toi", "c");
        put_away_old(dir.path()).unwrap();
        put_away_old(dir.path()).unwrap();
        let has = |at: &str| std::fs::read_to_string(dir.path().join(at)).ok();
        assert_eq!(has("cu/234/jobs/1.jsonl").as_deref(), Some("a"));
        assert!(!dir.path().join("234").exists());
        assert_eq!(has("cu/lam-don/workflow.json").as_deref(), Some("older"));
        assert_eq!(has("lam-don/workflow.json").as_deref(), Some("b"));
        assert_eq!(has("cua-toi/workflow.json").as_deref(), Some("c"));
    }
    use ahw_core::quy_trinh::skill::Skill;
    use ahw_core::quy_trinh::so_do::{Diagram, Step};

    struct Nobody;

    impl Ask for Nobody {
        fn ask(&self, _: &str, _: &AtomicBool) -> Result<String, String> {
            Err("không gọi ở đây".into())
        }
    }

    #[component]
    fn Shown(env: Env, at: Place) -> Element {
        let page = use_workflow(|| env);
        let mut place = page.place;
        use_hook(|| place.set(at));
        rsx! { WorkflowPage {} }
    }

    fn html(env: &Env, at: Place) -> String {
        let props = ShownProps {
            env: env.clone(),
            at,
        };
        let mut dom = VirtualDom::new_with_props(Shown, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn wf_80_a_new_machine_shows_three_processes_and_says_what_is_missing() {
        let d = tempfile::tempdir().unwrap();
        let env = Env {
            data_dir: d.path().join("data"),
            skills_dir: d.path().join("skills"),
            ask: Arc::new(Nobody),
        };
        let first = html(&env, Place::default());
        for name in ["Toàn cảnh", "Làm đơn", "Check hằng ngày", "Báo giá"] {
            assert!(first.contains(name), "{name}");
        }
        let at = |skill: &str| Place {
            skill: Some(skill.into()),
            ..Place::default()
        };
        let empty = html(&env, at("ohta-lamdon"));
        assert!(empty.contains(t("qt.empty")) && empty.contains("Không thấy skill"));

        let s = Skill::create(&env.skills_dir, "ohta-lamdon", "---\n---\n1. Đọc.\n").unwrap();
        let step = Step {
            id: "b1".into(),
            title: "Đọc đơn của khách".into(),
            source: "1. Đọc.".into(),
            ..Step::default()
        };
        let drawn = Diagram::new(&s.text, vec![step]).unwrap();
        drawn.save(s.folder()).unwrap();
        let page = html(&env, at("ohta-lamdon"));
        assert!(page.contains("Đọc đơn của khách") && !page.contains(t("qt.stale")));
        std::fs::write(s.folder().join("SKILL.md"), "---\n---\n1. Đọc. Xong.\n").unwrap();
        assert!(html(&env, at("ohta-lamdon")).contains(t("qt.stale")));

        // Each process has its ×, whatever is on screen; the whole picture and the plus have none.
        for h in [&first, &page] {
            assert_eq!(h.matches("qt-pick-remove-").count(), 3);
            assert!(h.contains("qt-pick-remove-ohta-lamdon"));
            assert!(h.contains("aria-label=\"Thêm quy trình\"") && !h.contains(">Thêm quy trình<"));
        }

        let docs = Place {
            documents: true,
            ..Place::default()
        };
        assert!(html(&env, docs).contains(t("qt.doc_none")));
    }

    #[test]
    fn wf_115_a_process_goes_from_the_list_after_a_yes_and_its_skill_stays() {
        static HOME: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
        fn env() -> Env {
            let d = HOME.get_or_init(|| tempfile::tempdir().unwrap()).path();
            Env {
                data_dir: d.join("data"),
                skills_dir: d.join("skills"),
                ask: Arc::new(Nobody),
            }
        }
        fn app() -> Element {
            let at = Place {
                skill: Some("ohta-lamdon".into()),
                ..Place::default()
            };
            rsx! { Shown { env: env(), at } }
        }
        let has = |skill: &str| {
            let book = ahw_core::quy_trinh::dieu_kien::Book::load(&env().data_dir).unwrap();
            book.processes.iter().any(|p| p.skill == skill)
        };
        let s = Skill::create(&env().skills_dir, "ohta-lamdon", "---\n---\n1. Đọc.\n").unwrap();
        let mut page = crate::hands::Page::new(app);
        let shows = |page: &crate::hands::Page, name: &str| {
            (page.html()).contains(&format!("<span>{name}</span><svg"))
        };
        // The × of a process that is not on screen: a window asks; no leaves everything.
        page.press("qt-pick-remove-ohta-check");
        let asked = page.html();
        assert!(
            asked.contains("Bỏ quy trình &#34;Check hằng ngày&#34;?"),
            "{asked}"
        );
        assert!(asked.contains(t("qt.drop_process_ask")));
        page.press("qt-drop-cancel");
        assert!(!page.html().contains("qt-drop-confirm") && has("ohta-check"));
        // Yes takes that one only, and the process on screen stays there.
        page.press("qt-pick-remove-ohta-check");
        page.press("qt-drop-ok");
        assert!(!has("ohta-check") && has("ohta-lamdon") && shows(&page, "Làm đơn"));
        // The one on screen goes: back to the whole picture.
        page.press("qt-pick-remove-ohta-lamdon");
        page.press("qt-drop-ok");
        assert!(!has("ohta-lamdon") && shows(&page, t("qt.whole")));
        assert!(!page.html().contains("qt-pick-remove-ohta-lamdon"));
        assert!(s.folder().join("SKILL.md").is_file());
    }
}
