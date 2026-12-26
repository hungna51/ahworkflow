//! The SKILL page: the processes, the diagram of one, and what stands beside it.

use std::rc::Rc;

use ahw_core::quy_trinh::skill::{Edit, Skill};
use ahw_core::quy_trinh::so_do::{Kind, Step};
use dioxus::prelude::*;

use super::chay::{Live, Phase, Task};
use super::don::{self, Row};
use super::hinh::{self, Beat, OPENS, Paint, Picture};
use super::mo_hinh::{self, Model, Opened};
use super::ve::{Drawing, Lit, PlayButton, Show};
use super::{Env, Place, Work, dieu_kien, khung, ngang};
use crate::dialogs::ConfirmCard;
use crate::listbox::{Listbox, Opt};
use crate::strings::t;

/// The row of the list that adds a process; no skill can have a slash in its name.
const ADD: &str = "/add";

/// What the box on the right shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Panel {
    Links,
    Text,
    /// What the skill would become, waiting for a yes: the diagram asked about, and the edits.
    Compare(Box<Opened>, Vec<Edit>),
    /// A whole new skill, waiting for a yes.
    NewSkill(String),
    /// A kept text of the skill, by its stamp.
    Old(String),
    /// Drawing anew would lose what was changed.
    AskRedraw,
    Rules,
    Run,
    Add,
}

/// What the parts of the page share.
#[derive(Clone, Copy, PartialEq)]
pub struct Page {
    pub place: Signal<Place>,
    /// The processes, and what is being changed.
    pub model: Signal<Model>,
    pub panel: Signal<Panel>,
    pub notice: Signal<Option<String>>,
    /// The process whose conditions are being changed and not saved.
    pub rules_draft: Signal<Option<String>>,
    /// The line of the list whose way is shown, by its id.
    pub order: Signal<Option<String>>,
    pub work: Work,
    pub show: Show,
}

impl Page {
    pub fn go(mut self, skill: Option<String>, chosen: Option<String>) {
        self.show.stop();
        let mut p = self.place.write();
        p.documents = false;
        p.skill = skill;
        p.chosen = chosen;
        drop(p);
        self.panel.set(Panel::Links);
        self.notice.set(None);
        self.order.set(None);
    }

    /// The order whose way is shown, while it is in the list of `skill`.
    pub fn followed(&self, tasks: &[Task], skill: &str) -> Option<Row> {
        let order = self.order.read();
        let id = order.as_ref()?;
        let rows = don::rows(tasks, &self.model.read(), Some(skill));
        rows.into_iter().find(|r| r.task.id == *id)
    }

    pub fn choose(mut self, key: Option<String>) {
        self.order.set(None);
        self.place.write().chosen = key;
    }

    pub fn open_document(mut self, id: String) {
        self.show.stop();
        let mut p = self.place.write();
        p.documents = true;
        p.document = Some(id);
        p.chosen = None;
    }

    pub fn edit<T>(mut self, change: impl FnOnce(&mut Model) -> T) -> T {
        change(&mut self.model.write())
    }

    /// Shows what the assistant made for `skill`, also when another process is on screen.
    fn show_made(mut self, skill: String, panel: Panel) {
        if self.place.peek().skill.as_ref() != Some(&skill) {
            self.place.write().skill = Some(skill);
            self.choose(None);
        }
        self.panel.set(panel);
    }

    pub fn redraw(self, env: Env, skill: String) {
        let name = skill.clone();
        self.work.run(
            "qt.busy_draw",
            &skill.clone(),
            move |stop| mo_hinh::redraw(&env, &name, stop),
            move |opened| {
                self.edit(|m| m.skills.insert(skill.clone(), opened));
                self.choose(None);
                self.show_made(skill, Panel::Links);
            },
        );
    }

    /// Asks for the new pieces, or for a whole skill when there is none yet.
    pub fn make_skill(self, env: Env, skill: String) {
        let Some(opened) = self.model.peek().skills.get(&skill).cloned() else {
            return;
        };
        if opened.skill.is_err() {
            self.write_wish(env, skill, String::new());
            return;
        }
        let asked = opened.clone();
        self.work.run(
            "qt.busy_write",
            &skill.clone(),
            move |stop| mo_hinh::rewrite(&env, &asked, stop),
            move |edits| self.show_made(skill, Panel::Compare(Box::new(opened), edits)),
        );
    }

    /// A new skill from the user's own words and the steps drawn so far.
    pub fn write_wish(self, env: Env, skill: String, wish: String) {
        let steps = self.model.peek().steps(&skill).to_vec();
        let name = skill.clone();
        self.work.run(
            "qt.busy_write",
            &skill.clone(),
            move |stop| mo_hinh::write_new(&env, &name, &wish, &steps, stop),
            move |text| self.show_made(skill, Panel::NewSkill(text)),
        );
    }

    /// Writes the pieces the user agreed to.
    pub fn agree(mut self, env: &Env, skill: &str, asked: &Opened, edits: &[Edit]) {
        let same = self.model.peek().skills.get(skill).map(|o| &o.draft) == Some(&asked.draft);
        if !same {
            self.work.fail(skill, t("qt.draft_moved").to_owned());
            return;
        }
        match mo_hinh::agree(env, asked, edits) {
            Ok((now, warning)) => {
                self.edit(|m| m.skills.insert(skill.to_owned(), now));
                self.work.error.set(None);
                self.panel.set(Panel::Text);
                self.notice.set(Some(
                    warning.unwrap_or_else(|| t("qt.skill_saved").to_owned()),
                ));
            }
            Err(e) => self.work.fail(skill, e),
        }
    }

    /// Writes the new skill the user agreed to, then draws it.
    pub fn agree_new(mut self, env: &Env, skill: &str, text: &str) {
        match Skill::create(&env.skills_dir, skill, text) {
            Ok(_) => {
                self.edit(|m| m.refresh(env));
                self.panel.set(Panel::Text);
                self.redraw(env.clone(), skill.to_owned());
            }
            Err(e) => self.work.fail(skill, e.to_string()),
        }
    }
}

/// Everything about one process that its picture shows.
pub fn picture_of(model: &Model, skill: &str, room: (f64, f64)) -> Option<Picture> {
    let opens = dieu_kien::opening(model.process(skill)?);
    Some(ngang::process(&opens, model.steps(skill), room))
}

#[component]
pub fn Processes(parts: Element) -> Element {
    let env = use_context::<Env>();
    let page = use_context::<Page>();
    let mut model = page.model;
    // A skill or a setting may have changed while another tab was open.
    use_hook(|| {
        let env = env.clone();
        model.write().refresh(&env);
    });
    let mut panel = page.panel;
    let book = model.read().book.clone();
    // A process that is no longer there: back to the whole picture.
    let skill = (page.place.read().skill.clone()).filter(|s| model.read().process(s).is_some());
    let mut options = vec![Opt {
        label: t("qt.whole").to_owned(),
        ..Opt::default()
    }];
    options.extend(model.read().processes().iter().map(|p| Opt {
        value: p.skill.clone(),
        label: p.name.clone(),
        remove: format!("{} {}", t("qt.drop_process"), p.name),
        ..Opt::default()
    }));
    options.push(Opt {
        value: ADD.to_owned(),
        label: t("qt.add").to_owned(),
        icon: "M12 5v14M5 12h14",
        icon_only: true,
        ..Opt::default()
    });
    let pick = use_signal(|| None);
    let mut dropping = use_signal(|| None::<String>);
    rsx! {
        div { class: "qt-top",
            {parts}
            Listbox {
                id: "qt-pick",
                label: t("qt.pick"),
                options,
                selected: Some(skill.clone().unwrap_or_default()),
                btn: Some(pick),
                on_select: move |v: String| match v.as_str() {
                    ADD => panel.set(Panel::Add),
                    "" => page.go(None, None),
                    _ => page.go(Some(v), None),
                },
                on_remove: move |v: String| dropping.set(Some(v)),
            }
            if skill.is_some() {
                button {
                    class: "qt-main qt-end",
                    r#type: "button",
                    "data-role": "qt-run",
                    onclick: move |_| panel.set(Panel::Run),
                    {t("qt.run")}
                }
            }
        }
        if let Some(of) = dropping() {
            DropBox {
                page,
                skill: of,
                on_done: move |()| {
                    dropping.set(None);
                    spawn(async move {
                        let el: Option<Rc<MountedData>> = pick();
                        if let Some(el) = el {
                            let _ = el.set_focus(true).await;
                        }
                    });
                },
            }
        }
        if let Err(e) = book {
            p { class: "qt-note qt-w", role: "alert", {t("qt.book_broken")} " {e}" }
        }
        div { class: "qt-body",
            Diagram { page, skill: skill.clone() }
            div { class: "qt-col",
                don::Tasks { page, skill: skill.clone() }
                khung::Side { page, skill: skill.clone() }
            }
        }
    }
}

/// Asks, then takes a process off the page; its skill stays.
#[component]
fn DropBox(page: Page, skill: String, on_done: EventHandler<()>) -> Element {
    let env = use_context::<Env>();
    let name =
        (page.model.read().process(&skill)).map_or_else(|| skill.clone(), |p| p.name.clone());
    let answer = move |yes: bool| {
        if yes {
            let on_screen = page.place.peek().skill.clone();
            match mo_hinh::drop_process(&env, &skill) {
                Ok(()) => {
                    page.edit(|m| m.refresh(&env));
                    // Another process stays on screen; the whole picture may have had this one chosen.
                    if on_screen.is_none() || on_screen.as_ref() == Some(&skill) {
                        page.go(None, None);
                    }
                }
                Err(e) => page.work.fail(&on_screen.unwrap_or_default(), e),
            }
        }
        on_done.call(());
    };
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40",
            ConfirmCard {
                prefix: "qt-drop",
                title: format!("{} \"{name}\"?", t("qt.drop_process")),
                ok: t("qt.drop_process"),
                on_answer: answer,
                p { {t("qt.drop_process_ask")} }
            }
        }
    }
}

#[component]
fn Diagram(page: Page, skill: Option<String>) -> Element {
    let env = use_context::<Env>();
    // The room of the picture; until it is known, that of a common window.
    let mut room = use_signal(|| (1200.0, 640.0));
    let tasks = don::use_tasks();
    let followed = (skill.as_deref()).and_then(|s| page.followed(&tasks, s));
    let model = page.model.read();
    let opened = skill.as_ref().and_then(|s| model.skills.get(s)).cloned();
    let picture = match &skill {
        Some(s) => picture_of(&model, s, room()).unwrap_or_default(),
        None => hinh::whole(&model.whole()),
    };
    let steps = skill
        .as_deref()
        .map_or(&[][..], |s| model.steps(s))
        .to_vec();
    let beats = if let Some(s) = &skill {
        let opens = (model.process(s)).map(|p| dieu_kien::opening(p).title);
        let mut order = vec![(OPENS.to_owned(), opens.unwrap_or_default())];
        order.extend(steps.iter().map(|s| (s.id.clone(), s.title.clone())));
        let waits: Vec<String> = (steps.iter())
            .filter(|s| s.kind == Kind::Wait)
            .map(|s| s.id.clone())
            .collect();
        hinh::show_process(&picture, &order, &waits)
    } else {
        let order: Vec<(String, String)> = (model.whole().into_iter())
            .map(|w| (w.key, w.name))
            .collect();
        hinh::show_process(&picture, &order, &[hinh::CONFIRMS.to_owned()])
    };
    let mut lit = (page.show.lit)();
    let waits = |w: &Task| matches!(w.phase, Phase::Queued(_) | Phase::Later(_));
    let live: Vec<Live> = (don::rows(&tasks, &model, None).into_iter())
        .filter(|r| !waits(&r.task) && r.task.fire().is_none())
        .map(|r| r.task.live)
        .collect();
    // The show is an example: while it plays, the real sessions wait.
    let (mut said, mut glow) = (Vec::new(), None);
    if let (Some(row), false) = (&followed, lit.playing) {
        let told = model.told_steps(&row.task.live.skill);
        glow = Some(don::follow(&mut lit, row, told));
        said.push(format!("{}: {}", row.task.live.name, row.words));
    } else if !lit.playing {
        let told = skill.as_deref().map_or(&[][..], |s| model.told_steps(s));
        said = light(&mut lit, &live, skill.as_deref(), told);
    }
    let name = (skill.as_ref())
        .and_then(|s| model.process(s))
        .map_or_else(|| t("qt.whole").to_owned(), |p| p.name.clone());
    let rules = (skill.as_ref())
        .and_then(|s| model.process(s))
        .map(dieu_kien::summary);
    drop(model);
    let chosen = page.place.read().chosen.clone();
    let busy = page.work.busy.read().is_some();
    let error = page.work.error_of(skill.as_deref().unwrap_or_default());
    let (stale, edited) = (opened.as_ref()).map_or((false, false), |o| (o.stale(), o.edited()));
    let empty = skill.is_some() && steps.is_empty();
    let mut panel = page.panel;
    let on_pick = {
        let picture = picture.clone();
        move |key: Option<String>| {
            page.choose(key.clone());
            // The text of the skill stays beside the diagram: its piece lights up.
            if key.as_deref() == Some(OPENS) {
                panel.set(Panel::Rules);
            } else if *panel.peek() != Panel::Text {
                panel.set(Panel::Links);
            }
            match key {
                Some(k) => {
                    let mine = picture.wires.iter().filter(|w| w.touches(&k));
                    page.show.once(mine.map(|w| w.id.clone()).collect());
                }
                None => page.show.stop(),
            }
        }
    };
    let redraw = {
        let (env, skill) = (env.clone(), skill.clone());
        move |_| {
            let Some(s) = skill.clone() else { return };
            if edited {
                panel.set(Panel::AskRedraw);
            } else {
                page.redraw(env.clone(), s);
            }
        }
    };
    // What is lit is said too, for those who do not see it.
    let label = ([t("qt.diagram_of").replace("{name}", &name)].into_iter())
        .chain(said)
        .collect::<Vec<_>>()
        .join(". ");
    rsx! {
        section { class: "qt-box qt-draw", "aria-label": t("qt.diagram"),
            header {
                b { {t("qt.diagram")} }
                if let Some(s) = skill.clone() {
                    button {
                        r#type: "button",
                        "data-role": "qt-make",
                        disabled: busy || !edited,
                        title: if edited { "" } else { t("qt.make_same") },
                        onclick: {
                            let env = env.clone();
                            move |_| page.make_skill(env.clone(), s.clone())
                        },
                        {t("qt.make")}
                    }
                    button {
                        r#type: "button",
                        "data-role": "qt-redraw",
                        disabled: busy || opened.as_ref().is_none_or(|o| o.skill.is_err()),
                        onclick: redraw.clone(),
                        {t("qt.redraw")}
                    }
                }
            }
            if let Some(words) = rules {
                div { class: "qt-when",
                    b { {t("qt.when")} }
                    span { class: "qt-m", "{words}" }
                    button {
                        r#type: "button",
                        "data-role": "qt-rules",
                        onclick: move |_| {
                            page.choose(Some(OPENS.into()));
                            panel.set(Panel::Rules);
                        },
                        {t("qt.rules_open")}
                    }
                }
            }
            if stale {
                p { class: "qt-when qt-w", role: "status", {t("qt.stale")} }
            }
            BusyLine { work: page.work }
            if let Some(e) = error {
                p { class: "qt-when qt-e", role: "alert", "{e}" }
            }
            div {
                class: "qt-scroll qt-fit",
                onresize: move |e| {
                    // A scroll bar that comes or goes must not lay it out over and over.
                    if let Ok(s) = e.get_content_box_size()
                        && ((s.width - room.peek().0).abs() > 4.0
                            || (s.height - room.peek().1).abs() > 4.0)
                    {
                        room.set((s.width, s.height));
                    }
                },
                if empty {
                    Empty { page, skill: skill.clone().unwrap_or_default(), opened: opened.clone() }
                } else {
                    Drawing {
                        zoom: ngang::zoom(&picture, room()),
                        picture,
                        label,
                        chosen,
                        lit,
                        glow,
                        on_pick,
                    }
                }
            }
            Legend { page, whole: skill.is_none(), beats: (!empty).then_some(beats) }
        }
    }
}

/// Lights the steps the running sessions are at (spec 23); what is said of each session.
fn light(lit: &mut Lit, live: &[Live], skill: Option<&str>, steps: &[Step]) -> Vec<String> {
    let Some(skill) = skill else {
        lit.now.extend(live.iter().map(|l| l.skill.clone()));
        return Vec::new();
    };
    let mine: Vec<&Live> = live.iter().filter(|l| l.skill == skill).collect();
    let words = (mine.iter()).map(|l| match don::place(&l.at, steps) {
        Some(i) => {
            lit.now.insert(steps[i].id.clone());
            // With several sessions a step is done for one and not for another.
            if mine.len() == 1 {
                lit.done.extend(steps[..i].iter().map(|s| s.id.clone()));
            }
            t("qt.live_at")
                .replace("{name}", &l.name)
                .replace("{n}", &(i + 1).to_string())
                .replace("{title}", &steps[i].title)
        }
        None => t("qt.live_unknown").replace("{name}", &l.name),
    });
    words.collect()
}

/// What the assistant is doing now, and the button that stops it.
#[component]
pub fn BusyLine(work: Work) -> Element {
    let Some(b) = work.busy.read().clone() else {
        return rsx! {};
    };
    rsx! {
        div { class: "qt-when", role: "status",
            span { class: "qt-m", {t(b.words)} }
            button { class: "qt-small", r#type: "button", onclick: move |_| b.stop(), {t("qt.cancel")} }
        }
    }
}

/// A process with no diagram yet: why, and what to do.
#[component]
fn Empty(page: Page, skill: String, opened: Option<Opened>) -> Element {
    let env = use_context::<Env>();
    let busy = page.work.busy.read().is_some();
    let problem = opened.as_ref().and_then(|o| {
        let missing = o.skill.as_ref().err().cloned();
        o.problem.clone().or(missing)
    });
    let has_skill = opened.is_some_and(|o| o.skill.is_ok());
    rsx! {
        div { class: "qt-empty",
            p { {t("qt.empty")} }
            if let Some(p) = problem {
                p { class: "qt-w", "{p}" }
            }
            div { class: "qt-row",
                if has_skill {
                    button {
                        class: "qt-main",
                        r#type: "button",
                        "data-role": "qt-draw-first",
                        disabled: busy,
                        onclick: {
                            let skill = skill.clone();
                            move |_| page.redraw(env.clone(), skill.clone())
                        },
                        {t("qt.draw_first")}
                    }
                }
                button {
                    r#type: "button",
                    onclick: move |_| {
                        let new = page.edit(|m| m.add_step(&skill, None));
                        page.choose(new);
                    },
                    {t("qt.step_first")}
                }
            }
        }
    }
}

/// The button of the show and what the marks mean; while the show speaks, its words alone.
#[component]
fn Legend(page: Page, whole: bool, beats: Option<Vec<Beat>>) -> Element {
    let words = page.show.lit.read().words.clone();
    let dots: &[(Paint, &str)] = if whole {
        &[
            (Paint::Main, "qt.legend_process"),
            (Paint::Wait, "qt.kind_wait"),
        ]
    } else {
        &[
            (Paint::Opens, "qt.kind_opens"),
            (Paint::Main, "qt.kind_main"),
            (Paint::Wait, "qt.kind_wait"),
            (Paint::Split, "qt.kind_split"),
        ]
    };
    rsx! {
        div { class: if words.is_empty() { "qt-legend" } else { "qt-legend says" },
            if let Some(beats) = beats {
                PlayButton {
                    show: page.show,
                    beats,
                    on_start: move |()| page.choose(None),
                }
            }
            span { role: "status", "{words}" }
            for (paint, words) in dots.iter() {
                span { style: "--c:{paint.var()}",
                    i { class: "qt-dot" }
                    {crate::strings::try_t(words)}
                }
            }
            for (dash, words) in [("none", "qt.legend_read"), ("6 5", "qt.legend_write")] {
                span {
                    svg { width: "34", height: "10", view_box: "0 0 34 10", style: "display:inline;vertical-align:middle;margin-right:8px",
                        path { d: "M0 5H28", fill: "none", stroke: "currentColor", stroke_width: "1.6", stroke_dasharray: dash }
                        path { d: "M26 1L34 5L26 9z", fill: "currentColor" }
                    }
                    {t(words)}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::chay::At;
    use super::*;

    #[test]
    fn wf_98_the_step_of_a_running_session_is_lit() {
        let step = |id: &str| Step {
            id: id.into(),
            title: format!("Bước {id}"),
            ..Step::default()
        };
        let steps = [step("a"), step("b"), step("c")];
        let live = |name: &str, step| Live {
            skill: "s".into(),
            name: name.into(),
            at: At {
                step,
                called: Vec::new(),
            },
        };
        let mut lit = Lit::default();
        let said = light(&mut lit, &[live("131", Some(2))], Some("s"), &steps);
        assert!(said[0].contains("131") && said[0].contains("Bước b"));
        assert!(lit.now.contains("b") && lit.done.contains("a") && lit.done.len() == 1);

        let mut lit = Lit::default();
        let said = light(&mut lit, &[live("131", None)], Some("s"), &steps);
        assert!(said[0].contains("Không rõ") && lit.now.is_empty());

        // Another process shows nothing of it; the whole picture lights the process.
        let mut lit = Lit::default();
        assert!(light(&mut lit, &[live("131", Some(1))], Some("x"), &steps).is_empty());
        assert_eq!(lit, Lit::default());
        light(&mut lit, &[live("131", Some(1))], None, &[]);
        assert!(lit.now.contains("s"));
    }
}
