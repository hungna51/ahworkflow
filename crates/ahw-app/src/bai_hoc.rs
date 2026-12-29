//! Lessons in the window (G31 part 2): the thread that reads corrected orders while none is being
//! done, and the list where the user takes, changes or drops each lesson.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use ahw_core::assistant::app::lessons;
use ahw_core::bai_hoc::{self, Book, Deps, Lesson, Place};
use ahw_core::context::Context;
use ahw_core::donai::board::{self, State};
use ahw_core::donai::tools::outbox_dir;
use ahw_core::format::machine_offset_min;
use ahw_core::plugins::PluginManager;
use dioxus::prelude::*;

use crate::assistant::{self, AssistantCtx};
use crate::company;
use crate::order_beat::now_ms;
use crate::quy_trinh::Installed;
use crate::strings::t;

/// How often the thread looks for something to read.
const TICK: Duration = Duration::from_secs(20);

/// Whether the list is open.
#[derive(Clone, Copy)]
pub struct LessonsOpen(pub Signal<bool>);

/// Whether an order is being done now: orders come first (item 7).
fn orders_run(data_dir: &Path) -> Result<bool, String> {
    let path = outbox_dir(data_dir).join("board.json");
    // Reading the board makes its lock file.
    Ok(path.exists() && (board::states(&path)?.values()).any(|s| *s == State::Running))
}

/// Reads what is in line, one at a time. What the user asked for does not wait for the orders.
fn step(data_dir: &Path, ctx: &Context, manager: &PluginManager) -> Result<(), String> {
    let (now, zone) = (now_ms(), machine_offset_min());
    bai_hoc::look(data_dir, now)?;
    let Some(job) = bai_hoc::next(data_dir, now, zone) else {
        return Ok(());
    };
    if !job.asked() && orders_run(data_dir)? {
        return Ok(());
    }
    let deps = Deps {
        data_dir,
        skills_dir: &crate::quy_trinh::skills_dir(),
        ask: &Installed(data_dir.join("assistant").join("hoc")),
        plugin: crate::order_ai::teams_plugin(manager).map(|(_, run)| run),
        places: manager.lessons(),
        redactor: &assistant::redactor_of(ctx),
        offset_min: zone,
    };
    let how = bai_hoc::run(&deps, &job, now, &AtomicBool::new(false));
    bai_hoc::ended(data_dir, &job, &how, now_ms(), zone)
}

/// Starts the thread; it ends with the app.
pub fn start(data_dir: &Path, ctx: Context, manager: Arc<PluginManager>) {
    let data_dir = data_dir.to_owned();
    std::thread::spawn(move || {
        loop {
            if let Err(e) = step(&data_dir, &ctx, &manager) {
                eprintln!("bai-hoc: {e}");
            }
            std::thread::sleep(TICK);
        }
    });
}

#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// With the user's own words in place of the new ones.
    Take(u64, Option<String>),
    Drop(u64),
    Undo(u64),
}

fn place_words(place: &Place) -> String {
    match place {
        Place::Skill(name) => t("lesson.into_skill").replace("{name}", name),
        Place::Rules => t("lesson.into_rules").to_owned(),
        Place::Plugin {
            title,
            subject,
            company,
            ..
        } => {
            let words = t("lesson.into_plugin")
                .replace("{title}", title)
                .replace("{subject}", subject);
            let store = |c: &(String, String)| t("lesson.of_store").replace("{name}", &c.1);
            words + &company.as_ref().map_or_else(String::new, store)
        }
    }
}

const PLAIN: &str = "rounded-md border border-[var(--border-c)] px-3 py-1 hover:bg-[var(--hover-bg)] disabled:opacity-45";
const PRIMARY: &str = "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)] disabled:opacity-45";
const TEXT: &str = "w-full min-w-0 whitespace-pre-wrap break-words rounded-md border border-[var(--border-c)] bg-[var(--bg)] p-2 text-xs";

/// One lesson: what, why, where, the piece before and after, and the three buttons.
#[component]
fn LessonCard(lesson: Lesson, busy: bool, on: EventHandler<Act>) -> Element {
    let mut typed = use_signal(|| None::<String>);
    let l = lesson;
    let (id, new) = (l.id, l.new.clone());
    let mut place = place_words(&l.place);
    if l.seen_in() > 1 {
        place = format!(
            "{place} · {}",
            t("lesson.seen").replace("{n}", &l.seen_in().to_string())
        );
    }
    rsx! {
        li { class: "flex flex-col gap-2 rounded-xl border border-[var(--border-c)] p-3", "data-role": "lesson",
            h3 { class: "break-words font-semibold", {l.words.clone()} }
            p { class: "text-xs text-[var(--text-muted)]", "data-role": "lesson-place", {place} }
            ul { class: "flex flex-col gap-1", "aria-label": t("lesson.proofs"),
                for (i, p) in l.proofs.iter().enumerate() {
                    li { key: "{i}", class: "border-l-2 border-[var(--border-c)] pl-2", "data-role": "lesson-proof",
                        q { class: "break-words", {p.text.clone()} }
                        p { class: "text-xs text-[var(--text-muted)]",
                            {p.who.clone()} ", " {p.at.clone()}
                            if !p.order.is_empty() {
                                {t("lesson.of_order").replace("{code}", &p.order)}
                            }
                        }
                    }
                }
            }
            div { class: "grid grid-cols-1 gap-2 sm:grid-cols-2",
                div { class: "flex min-w-0 flex-col gap-1",
                    p { class: "text-xs text-[var(--text-muted)]", {t("lesson.old")} }
                    div { class: TEXT, "data-role": "lesson-old",
                        if l.old.trim().is_empty() { {t("lesson.old_none")} } else { {l.old.clone()} }
                    }
                }
                div { class: "flex min-w-0 flex-col gap-1",
                    p { class: "text-xs text-[var(--text-muted)]", {t("lesson.new")} }
                    if let Some(text) = typed() {
                        textarea {
                            class: TEXT,
                            rows: "6",
                            "aria-label": t("lesson.new"),
                            "data-role": "lesson-edit",
                            value: text,
                            oninput: move |e| typed.set(Some(e.value())),
                        }
                    } else {
                        div { class: TEXT, "data-role": "lesson-new", {l.new.clone()} }
                    }
                }
            }
            div { class: "flex flex-wrap gap-2",
                if typed.read().is_some() {
                    button { class: PRIMARY, r#type: "button", disabled: busy, "data-role": "lesson-take-edited",
                        onclick: move |_| on.call(Act::Take(id, typed.peek().clone())),
                        {t("lesson.take_edited")}
                    }
                    button { class: PLAIN, r#type: "button", disabled: busy, "data-role": "lesson-edit-cancel",
                        onclick: move |_| typed.set(None),
                        {t("lesson.edit_cancel")}
                    }
                } else {
                    button { class: PRIMARY, r#type: "button", disabled: busy, "data-role": "lesson-take",
                        onclick: move |_| on.call(Act::Take(id, None)),
                        {t("lesson.take")}
                    }
                    button { class: PLAIN, r#type: "button", disabled: busy, "data-role": "lesson-change",
                        onclick: move |_| typed.set(Some(new.clone())),
                        {t("lesson.change")}
                    }
                    button { class: PLAIN, r#type: "button", disabled: busy, "data-role": "lesson-drop",
                        onclick: move |_| on.call(Act::Drop(id)),
                        {t("lesson.drop")}
                    }
                }
            }
        }
    }
}

/// The list as it is drawn. `said` tells what the last press did, with the change it can take back.
#[component]
pub fn LessonsView(
    lessons: Vec<Lesson>,
    said: Option<(bool, String, Option<u64>)>,
    busy: bool,
    on: EventHandler<Act>,
    on_close: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-3",
            section {
                class: "flex max-h-full w-full max-w-3xl flex-col gap-3 rounded-xl bg-[var(--surface)] p-4 text-sm shadow-lg ring-1 ring-[var(--border-c)]",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "lessons-title",
                "data-role": "lessons",
                header { class: "flex items-start justify-between gap-2",
                    div { class: "min-w-0",
                        h2 { id: "lessons-title", class: "text-base font-semibold", {t("lesson.title")} }
                        p { class: "text-xs text-[var(--text-muted)]", {t("lesson.about")} }
                    }
                    button {
                        class: PLAIN,
                        r#type: "button",
                        "data-role": "lessons-close",
                        onmounted: move |e| {
                            spawn(async move {
                                let _ = e.set_focus(true).await;
                            });
                        },
                        onclick: move |_| on_close.call(()),
                        {t("lesson.close")}
                    }
                }
                if let Some((ok, words, undo)) = said {
                    div { class: "flex flex-wrap items-center gap-2", role: if ok { "status" } else { "alert" }, "data-role": "lessons-said",
                        p { class: if ok { "min-w-0 break-words" } else { "min-w-0 break-words text-[var(--err)]" }, {words} }
                        if let Some(id) = undo {
                            button { class: PLAIN, r#type: "button", disabled: busy, "data-role": "lessons-undo",
                                onclick: move |_| on.call(Act::Undo(id)),
                                {t("lesson.undo")}
                            }
                        }
                    }
                }
                if lessons.is_empty() {
                    p { class: "text-[var(--text-muted)]", "data-role": "lessons-none", {t("lesson.none")} }
                }
                ul { class: "flex min-h-0 flex-col gap-3 overflow-y-auto",
                    for l in lessons {
                        LessonCard { key: "{l.id}", lesson: l.clone(), busy, on }
                    }
                }
            }
        }
    }
}

/// The list over the window, while [`LessonsOpen`] says so.
#[component]
pub fn LessonsDialog() -> Element {
    let LessonsOpen(mut open) = use_context();
    let ctx = use_context::<AssistantCtx>();
    let mut lessons = use_signal(Vec::<Lesson>::new);
    let mut said = use_signal(|| None::<(bool, String, Option<u64>)>);
    let mut busy = use_signal(|| false);
    let data_dir = ctx.assistant.data_dir().to_owned();
    let read = use_callback(move |()| match Book::load(&data_dir) {
        Ok(book) => {
            let now = book.shown();
            if *lessons.peek() != now {
                lessons.set(now);
            }
        }
        Err(e) => said.set(Some((false, e, None))),
    });
    use_future(move || async move {
        loop {
            read.call(());
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
    // Esc closes it, as every card over the window.
    let modals = try_use_context::<crate::state::OpenModals>();
    use_hook(|| modals.map(|m| m.enter()));
    let esc = try_use_context::<crate::state::ModalEscape>();
    let seen = use_hook(|| esc.map_or(0, |e| *e.0.peek()));
    use_effect(move || {
        if esc.is_some_and(|e| (e.0)() > seen) {
            open.set(false);
        }
    });
    let manager = try_use_context::<Arc<PluginManager>>();
    let on = move |act: Act| {
        if *busy.peek() {
            return;
        }
        busy.set(true);
        let a = Arc::clone(&ctx.assistant);
        let manager = manager.clone();
        let plugin = |l: &Lesson| matches!(l.place, Place::Plugin { .. });
        let of_store = |id: u64| lessons.peek().iter().any(|l| l.id == id && plugin(l));
        let signs = matches!(&act, Act::Take(id, _) if of_store(*id));
        spawn(async move {
            // The tools ask this window whether the user is changing the skill: not on its thread.
            let done = tokio::task::spawn_blocking(move || {
                let tools = a.tools();
                let person = match manager.filter(|_| signs).map(|m| company::who(&m)) {
                    Some(company::Who::Named(name)) => name,
                    _ => String::new(),
                };
                match act {
                    Act::Take(id, new) => lessons::accept_as(&tools, id, new, &person)
                        .map(|d| (t("lesson.taken").replace("{place}", &d.place), d.undo_id)),
                    Act::Drop(id) => bai_hoc::turn_down(a.data_dir(), id)
                        .map(|()| (t("lesson.dropped").to_owned(), None)),
                    Act::Undo(id) => tools
                        .call("undo_change", &serde_json::json!({ "id": id }))
                        .map(|_| (t("lesson.undone").to_owned(), None)),
                }
            })
            .await;
            said.set(Some(
                match done.map_err(|e| e.to_string()).and_then(|r| r) {
                    Ok((words, undo)) => (true, words, undo),
                    Err(e) => (false, e, None),
                },
            ));
            read.call(());
            busy.set(false);
        });
    };
    rsx! {
        LessonsView {
            lessons: lessons(),
            said: said(),
            busy: busy(),
            on,
            on_close: move |()| open.set(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::bai_hoc::{Proof, Source};

    fn lesson(id: u64, from: usize) -> Lesson {
        Lesson {
            id,
            at_ms: 1,
            words: "Ô trống điền số của tháng trước.".into(),
            place: Place::Skill("bao-cao".into()),
            old: "Điền số 0.".into(),
            new: "Điền số tháng trước.".into(),
            skill_hash: String::new(),
            proofs: vec![Proof {
                order: "M4512".into(),
                teams: true,
                who: "Tâm".into(),
                at: "2026-12-20 10:04".into(),
                text: "điền số tháng trước nhé".into(),
                message: Some(2),
            }],
            from: (0..from).map(|n| Source::Chat(n.to_string())).collect(),
        }
    }

    fn draw(lessons: Vec<Lesson>, said: Option<(bool, String, Option<u64>)>) -> String {
        #[component]
        fn Frame(lessons: Vec<Lesson>, said: Option<(bool, String, Option<u64>)>) -> Element {
            rsx! { LessonsView { lessons, said, busy: false, on: |_| {}, on_close: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { lessons, said });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn g31_7_an_order_that_is_being_done_goes_first() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(orders_run(dir.path()), Ok(false), "no board yet");
        let at = outbox_dir(dir.path());
        std::fs::create_dir_all(&at).unwrap();
        let board = board::Board::open(&at.join("board.json")).unwrap();
        board.start("[\"teams\",\"x\",\"7\"]").unwrap();
        assert_eq!(orders_run(dir.path()), Ok(true));
        board.set("[\"teams\",\"x\",\"7\"]", State::Done).unwrap();
        assert_eq!(orders_run(dir.path()), Ok(false));
    }

    #[test]
    fn g31_16_each_lesson_shows_its_proof_both_pieces_and_three_buttons() {
        let h = draw(vec![lesson(1, 2), lesson(2, 1)], None);
        for words in [
            "Ô trống điền số của tháng trước.",
            "bao-cao",
            "đã gặp ở 2 đơn",
            "điền số tháng trước nhé",
            "Tâm",
            "2026-12-20 10:04",
            "M4512",
            "Điền số 0.",
            "Điền số tháng trước.",
            ">Nhận<",
            ">Sửa rồi nhận<",
            ">Bỏ<",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert_eq!(h.matches("data-role=\"lesson\"").count(), 2);
        assert_eq!(h.matches("đã gặp ở").count(), 1);
        assert!(crate::a11y::unnamed_controls(&h).is_empty(), "{h}");
        assert!(!h.contains("w-["), "nothing wider than 375 px");
    }

    #[test]
    fn g31_17_what_was_written_can_be_taken_back_and_an_error_is_said() {
        let h = draw(vec![], Some((true, "Đã ghi".into(), Some(3))));
        assert!(
            h.contains("lessons-undo") && h.contains("lessons-none"),
            "{h}"
        );
        let h = draw(vec![], Some((false, "Skill vừa được sửa".into(), None)));
        assert!(h.contains("role=\"alert\"") && !h.contains("lessons-undo"));
    }
}
