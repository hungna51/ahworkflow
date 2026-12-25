//! The Mô tả page: diagrams to read, with an article beside each. Nothing here runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ahw_core::quy_trinh::hash;
use ahw_core::quy_trinh::mo_ta::{Arrow, Block, Doc, Kind, SourceFile, list};
use ahw_core::quy_trinh::skill::{Skill, installed};
use ahw_core::quy_trinh::tro_ly;
use dioxus::prelude::*;

use super::hinh::{self, Paint};
use super::trang::{BusyLine, Page};
use super::ve::{Drawing, PlayBar, Show};
use super::{Env, Place, Work, khung, stamp, stamp_words};
use crate::strings::t;

const KINDS: [(Kind, &str, &str); 5] = [
    (Kind::Step, "step", "qt.d_step"),
    (Kind::Choice, "choice", "qt.d_choice"),
    (Kind::Data, "data", "qt.d_data"),
    (Kind::Idea, "idea", "qt.d_idea"),
    (Kind::Note, "note", "qt.d_note"),
];

/// One diagram that is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Open {
    /// As it is on disk; `None` when it was never saved.
    pub saved: Option<Doc>,
    pub draft: Doc,
    /// What it was drawn from changed.
    pub stale: bool,
}

impl Open {
    fn of(doc: Doc) -> Self {
        Self {
            stale: doc.stale(),
            saved: Some(doc.clone()),
            draft: doc,
        }
    }

    pub fn edited(&self) -> bool {
        self.saved.as_ref() != Some(&self.draft)
    }
}

/// A group and its diagrams: id, name, not saved.
type Group = (String, Vec<(String, String, bool)>);

/// Every diagram, by id, and what is wrong with the files that cannot be read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shelf {
    pub docs: BTreeMap<String, Open>,
    pub bad: Vec<String>,
}

impl Shelf {
    pub fn load(data_dir: &Path) -> Self {
        let (docs, bad) = list(data_dir);
        Self {
            docs: docs
                .into_iter()
                .map(|d| (d.id.clone(), Open::of(d)))
                .collect(),
            bad,
        }
    }

    /// Reads what changed on disk; what is being changed stays.
    pub fn refresh(&mut self, data_dir: &Path) {
        let mut now = Self::load(data_dir);
        for (id, o) in std::mem::take(&mut self.docs) {
            if o.edited() {
                now.docs.insert(id, o);
            }
        }
        *self = now;
    }

    /// The diagrams with `search` in their name.
    fn groups(&self, search: &str) -> Vec<Group> {
        let search = search.trim().to_lowercase();
        let mut out: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for (id, o) in &self.docs {
            if o.draft.name.to_lowercase().contains(&search) {
                let row = (id.clone(), o.draft.name.clone(), o.edited());
                out.entry(o.draft.group.clone()).or_default().push(row);
            }
        }
        for rows in out.values_mut() {
            rows.sort_by_key(|r| r.1.to_lowercase());
        }
        out.into_iter().collect()
    }
}

/// What the box on the right shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Panel {
    Article,
    Add,
}

/// The state of the page, held by the app.
#[derive(Clone, Copy, PartialEq)]
pub struct Desk {
    pub place: Signal<Place>,
    pub shelf: Signal<Shelf>,
    pub panel: Signal<Panel>,
    /// The block an arrow is being drawn from.
    pub linking: Signal<Option<String>>,
    pub notice: Signal<Option<String>>,
    pub work: Work,
    pub show: Show,
}

impl Desk {
    fn open(mut self, id: Option<String>) {
        self.show.stop();
        let mut p = self.place.write();
        p.document = id;
        p.chosen = None;
        drop(p);
        self.linking.set(None);
        self.panel.set(Panel::Article);
        self.notice.set(None);
    }

    fn choose(mut self, key: Option<String>) {
        self.place.write().chosen = key;
    }

    /// Goes to a diagram from anywhere.
    pub fn show_document(mut self, id: String) {
        self.place.write().documents = true;
        self.open(Some(id));
    }

    /// Changes the draft of a diagram.
    fn edit<T: Default>(mut self, id: &str, change: impl FnOnce(&mut Doc) -> T) -> T {
        (self.shelf.write().docs.get_mut(id)).map_or_else(T::default, |o| change(&mut o.draft))
    }

    fn save(mut self, env: &Env, id: &str) {
        let Some(o) = self.shelf.peek().docs.get(id).cloned() else {
            return;
        };
        match o.draft.save(&env.data_dir, o.saved.as_ref(), &stamp()) {
            Ok(()) => {
                self.shelf
                    .write()
                    .docs
                    .insert(id.to_owned(), Open::of(o.draft));
                self.work.error.set(None);
                self.notice.set(Some(t("qt.doc_saved").into()));
            }
            Err(e) => self.work.fail(id, e),
        }
    }

    /// Draws `doc` from `texts`; what comes is not saved until the user says so.
    fn draw(mut self, env: Env, doc: Doc, wish: String, texts: Vec<(String, String)>) {
        let id = doc.id.clone();
        self.work.run(
            "qt.busy_doc",
            &id.clone(),
            move |stop| tro_ly::draw_doc(&*env.ask, &doc, &wish, &texts, stop),
            move |made| {
                let stale = made.stale();
                let mut shelf = self.shelf.write();
                match shelf.docs.get_mut(&id) {
                    Some(o) => (o.draft, o.stale) = (made, stale),
                    None => {
                        let open = Open {
                            saved: None,
                            draft: made,
                            stale,
                        };
                        shelf.docs.insert(id.clone(), open);
                    }
                }
                drop(shelf);
                self.open(Some(id));
                self.notice.set(Some(t("qt.doc_drawn").into()));
            },
        );
    }
}

/// Where files are, and their texts by name.
type Texts = (Vec<SourceFile>, Vec<(String, String)>);

/// The texts of files and where they are, for a drawing.
fn read_files(paths: &[PathBuf]) -> Result<Texts, String> {
    let (mut files, mut texts) = (Vec::new(), Vec::new());
    for p in paths {
        let text = std::fs::read_to_string(p).map_err(|e| {
            t("qt.not_text").replace("{file}", &p.display().to_string()) + &format!(" {e}")
        })?;
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        files.push(SourceFile {
            path: p.clone(),
            hash: hash(&text),
        });
        texts.push((name.into_owned(), text));
    }
    Ok((files, texts))
}

/// A skill and the files its text leads to.
fn skill_files(skills_dir: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    let s = Skill::open(skills_dir, name).map_err(|e| e.to_string())?;
    let more = s.led_to().into_iter().map(|(n, _)| s.folder().join(n));
    Ok([s.folder().join("SKILL.md")]
        .into_iter()
        .chain(more)
        .collect())
}

/// A move of the mouse in whole tens, so that blocks line up.
fn snap(at: i32, by: f64) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    let to = ((f64::from(at) + by) / 10.0).round() as i32 * 10;
    to.max(0)
}

#[component]
pub fn Documents(parts: Element) -> Element {
    let env = use_context::<Env>();
    let desk = use_context::<Desk>();
    let page = use_context::<Page>();
    use_hook(|| {
        let mut shelf = desk.shelf;
        shelf.write().refresh(&env.data_dir);
        // The steps that open a diagram are said beside it.
        page.edit(|m| m.refresh(&env));
    });
    let mut search = use_signal(String::new);
    let mut panel = desk.panel;
    let shelf = desk.shelf.read();
    let first = || shelf.groups("").first().map(|g| g.1[0].0.clone());
    let id = (desk.place.read().document.clone())
        .filter(|d| shelf.docs.contains_key(d))
        .or_else(first);
    let groups = shelf.groups(&search.read());
    let bad = shelf.bad.clone();
    let empty = shelf.docs.is_empty();
    drop(shelf);
    rsx! {
        div { class: "qt-top",
            {parts}
            span { class: "qt-m", {t("qt.docs_note")} }
        }
        for b in bad {
            p { class: "qt-note qt-w", role: "alert", "{b}" }
        }
        div { class: "qt-body qt-three",
            section { class: "qt-box", "aria-label": t("qt.docs"),
                header {
                    b { {t("qt.docs")} }
                    button {
                        r#type: "button",
                        "data-role": "qt-doc-add",
                        onclick: move |_| panel.set(Panel::Add),
                        {t("qt.doc_add")}
                    }
                }
                div { class: "qt-scroll qt-list",
                    input {
                        class: "qt-f",
                        placeholder: t("qt.doc_search"),
                        "aria-label": t("qt.doc_search"),
                        value: "{search}",
                        oninput: move |e| search.set(e.value()),
                    }
                    if empty {
                        p { class: "qt-m qt-gap", {t("qt.doc_none")} }
                    }
                    for (group, rows) in groups {
                        h4 { "{group}" }
                        for (of, name, unsaved) in rows {
                            button {
                                key: "{of}",
                                r#type: "button",
                                "aria-current": if id.as_ref() == Some(&of) { "true" } else { "false" },
                                onclick: move |_| desk.open(Some(of.clone())),
                                "{name}"
                                if unsaved {
                                    span { class: "qt-m", " " {t("qt.unsaved")} }
                                }
                            }
                        }
                    }
                }
            }
            DocDrawing { desk, id: id.clone() }
            section { class: "qt-box", "aria-label": t("qt.article"),
                header {
                    b { {t("qt.article")} }
                    if *panel.read() == Panel::Add {
                        button { r#type: "button", onclick: move |_| panel.set(Panel::Article), {t("qt.back")} }
                    } else if desk.place.read().chosen.is_some() {
                        button {
                            r#type: "button",
                            onclick: move |_| {
                                let mut linking = desk.linking;
                                linking.set(None);
                                desk.choose(None);
                            },
                            {t("qt.whole_doc")}
                        }
                    }
                }
                div { class: "qt-scroll",
                    if let Some(w) = desk.notice.read().as_ref() {
                        p { class: "qt-note", role: "status", style: "margin-bottom:12px", "{w}" }
                    }
                    match (panel.read().clone(), id) {
                        (Panel::Article, Some(id)) => rsx! { DocSide { key: "{id}", desk, page, id } },
                        _ => rsx! { AddDoc { desk } },
                    }
                }
            }
        }
    }
}

#[component]
fn DocDrawing(desk: Desk, id: Option<String>) -> Element {
    let shelf = desk.shelf.read();
    let open = id.as_ref().and_then(|i| shelf.docs.get(i)).cloned();
    drop(shelf);
    let error = desk.work.error_of(id.as_deref().unwrap_or_default());
    let title = open
        .as_ref()
        .map_or_else(|| t("qt.diagram").to_owned(), |o| o.draft.name.clone());
    let picture = open.as_ref().map(|o| hinh::document(&o.draft));
    let of = id.clone().unwrap_or_default();
    let on_move = {
        let of = of.clone();
        move |(key, dx, dy): (String, f64, f64)| {
            desk.edit(&of, |d| {
                if let Some(b) = d.blocks.iter_mut().find(|b| b.id == key) {
                    (b.x, b.y) = (snap(b.x, dx), snap(b.y, dy));
                }
            });
            desk.choose(Some(key));
        }
    };
    let on_pick = {
        let (of, picture) = (of.clone(), picture.clone());
        move |key: Option<String>| {
            let mut linking = desk.linking;
            let from = linking.take();
            if let (Some(from), Some(to)) = (from, &key)
                && from != *to
            {
                desk.edit(&of, |d| {
                    if !d.arrows.iter().any(|a| a.from == from && a.to == *to) {
                        d.arrows.push(Arrow {
                            from,
                            to: to.clone(),
                            words: String::new(),
                        });
                    }
                });
            }
            let mut panel = desk.panel;
            panel.set(Panel::Article);
            desk.choose(key.clone());
            match (&key, &picture) {
                (Some(k), Some(p)) => {
                    let mine = p.wires.iter().filter(|w| w.touches(k));
                    desk.show.once(mine.map(|w| w.id.clone()).collect());
                }
                _ => desk.show.stop(),
            }
        }
    };
    rsx! {
        section { class: "qt-box qt-draw", "aria-label": t("qt.diagram"),
            header {
                b { "{title}" }
                if open.is_some() {
                    span { class: "qt-m", {t("qt.doc_drag")} }
                }
            }
            if open.as_ref().is_some_and(|o| o.stale) {
                p { class: "qt-when qt-w", role: "status", {t("qt.doc_stale")} }
            }
            BusyLine { work: desk.work }
            if let Some(e) = error {
                p { class: "qt-when qt-e", role: "alert", "{e}" }
            }
            div { class: "qt-scroll",
                if let Some(p) = picture.clone() {
                    Drawing {
                        picture: p,
                        label: t("qt.diagram_of").replace("{name}", &title),
                        chosen: desk.place.read().chosen.clone(),
                        lit: (desk.show.lit)(),
                        least: 600,
                        on_pick,
                        on_move,
                    }
                } else {
                    div { class: "qt-empty", p { {t("qt.doc_none")} } }
                }
            }
            if let Some(p) = picture {
                PlayBar { show: desk.show, beats: hinh::show_document(&p) }
            }
            div { class: "qt-legend",
                for (kind, _, words) in KINDS {
                    span { style: "--c:{Paint::of_block(kind).var()}",
                        i { class: "qt-dot" }
                        {t(words)}
                    }
                }
            }
        }
    }
}

#[component]
fn DocSide(desk: Desk, page: Page, id: String) -> Element {
    let Some(o) = desk.shelf.read().docs.get(&id).cloned() else {
        return rsx! {};
    };
    let chosen = desk.place.read().chosen.clone();
    match chosen.and_then(|c| o.draft.block(&c).cloned()) {
        Some(block) => rsx! { BlockSide { key: "{block.id}", desk, id, doc: o.draft, block } },
        None => rsx! { Article { desk, page, id, open: o } },
    }
}

#[component]
fn Article(desk: Desk, page: Page, id: String, open: Open) -> Element {
    let env = use_context::<Env>();
    let mut kept_shown = use_signal(|| false);
    let mut ask_drop = use_signal(|| false);
    let steps = page.model.read().opens_document(&id);
    let parents: Vec<(String, String)> = (desk.shelf.read().docs.values())
        .filter(|o| o.draft.blocks.iter().any(|b| b.child.as_ref() == Some(&id)))
        .map(|o| (o.draft.id.clone(), o.draft.name.clone()))
        .collect();
    let d = open.draft.clone();
    let busy = desk.work.busy.read().is_some();
    let text = move |label: &'static str, value: &str, f: fn(&mut Doc, String)| {
        let id = id.clone();
        rsx! {
            dt { {t(label)} }
            dd {
                input {
                    class: "qt-f",
                    "aria-label": t(label),
                    value: "{value}",
                    onchange: move |e| desk.edit(&id, |d| f(d, e.value().trim().to_owned())),
                }
            }
        }
    };
    let id = d.id.clone();
    let redraw = {
        let (env, d) = (env.clone(), d.clone());
        move |_| {
            let paths: Vec<PathBuf> = d.source.files.iter().map(|f| f.path.clone()).collect();
            match read_files(&paths) {
                Ok((files, texts)) => {
                    let mut doc = d.clone();
                    doc.source.files = files;
                    desk.draw(env.clone(), doc, String::new(), texts);
                }
                Err(e) => desk.work.fail(&d.id, e),
            }
        }
    };
    let kept = if kept_shown() {
        Doc::kept(&env.data_dir, &id)
    } else {
        Vec::new()
    };
    rsx! {
        h3 { "{d.name}" }
        if !d.source.words.is_empty() {
            p { class: "qt-m", {t("qt.source")} " {d.source.words}" }
        }
        textarea {
            class: "qt-f qt-gap",
            style: "min-height:190px",
            "aria-label": t("qt.article"),
            placeholder: t("qt.article_hint"),
            value: "{d.text}",
            onchange: {
                let id = id.clone();
                move |e| desk.edit(&id, |d| d.text = e.value())
            },
        }
        h4 { {t("qt.used_at")} }
        if steps.is_empty() && parents.is_empty() {
            p { class: "qt-m", {t("qt.used_nowhere")} }
        }
        for (process, skill, n, step) in steps {
            p {
                button {
                    class: "qt-link",
                    r#type: "button",
                    onclick: {
                        let id = step.id.clone();
                        move |_| page.go(Some(skill.clone()), Some(id.clone()))
                    },
                    {khung::step_words(&process, n, &step)}
                }
            }
        }
        for (of, name) in parents {
            p {
                button {
                    class: "qt-link",
                    r#type: "button",
                    onclick: move |_| desk.open(Some(of.clone())),
                    {t("qt.diagram_named").replace("{name}", &name)}
                }
            }
        }
        div { class: "qt-row qt-act",
            button {
                class: "qt-main",
                r#type: "button",
                "data-role": "qt-doc-save",
                disabled: !open.edited(),
                onclick: {
                    let (env, id) = (env.clone(), id.clone());
                    move |_| desk.save(&env, &id)
                },
                {t("qt.save")}
            }
            button { r#type: "button", onclick: move |_| kept_shown.toggle(), {t("qt.doc_kept")} }
            button { r#type: "button", onclick: {
                let d = d.clone();
                move |_| export(desk, d.clone(), false)
            }, {t("qt.export_png")} }
            button { r#type: "button", onclick: {
                let d = d.clone();
                move |_| export(desk, d.clone(), true)
            }, {t("qt.export_html")} }
        }
        if kept_shown() {
            if kept.is_empty() {
                p { class: "qt-m qt-gap", {t("qt.doc_kept_none")} }
            }
            for s in kept {
                p {
                    button {
                        class: "qt-link",
                        r#type: "button",
                        onclick: {
                            let (env, id, s) = (env.clone(), id.clone(), s.clone());
                            move |_| match Doc::load_kept(&env.data_dir, &id, &s) {
                                Ok(old) => {
                                    desk.edit(&id, |d| *d = old);
                                    let mut notice = desk.notice;
                                    notice.set(Some(t("qt.doc_old_shown").replace("{at}", &stamp_words(&s))));
                                }
                                Err(e) => desk.work.fail(&id, e),
                            }
                        },
                        {stamp_words(&s)}
                    }
                }
            }
        }
        details { style: "margin-top:16px",
            summary { {t("qt.doc_edit")} }
            dl {
                {text("qt.f_name", &d.name, |d, v| if !v.is_empty() { d.name = v })}
                {text("qt.f_group", &d.group, |d, v| if !v.is_empty() { d.group = v })}
            }
            div { class: "qt-row qt-act",
                button {
                    r#type: "button",
                    onclick: {
                        let id = id.clone();
                        move |_| {
                            let new = desk.edit(&id, |d| {
                                let new = Block {
                                    id: d.free_id(),
                                    title: t("qt.new_block").into(),
                                    x: 330,
                                    y: if d.blocks.is_empty() { 40 } else { d.size().1 },
                                    ..Block::default()
                                };
                                d.blocks.push(new.clone());
                                new.id
                            });
                            desk.choose(Some(new));
                        }
                    },
                    {t("qt.block_add")}
                }
                button {
                    r#type: "button",
                    onclick: {
                        let id = id.clone();
                        move |_| desk.edit(&id, Doc::arrange)
                    },
                    {t("qt.arrange")}
                }
                if !d.source.files.is_empty() {
                    button { r#type: "button", disabled: busy, onclick: redraw, {t("qt.doc_redraw")} }
                }
                if ask_drop() {
                    span { {t("qt.doc_drop_ask")} }
                    button {
                        r#type: "button",
                        onclick: {
                            let (env, id, saved) = (env.clone(), id.clone(), open.saved.is_some());
                            move |_| {
                                let gone = if saved { Doc::remove(&env.data_dir, &id, &stamp()) } else { Ok(()) };
                                match gone {
                                    Ok(()) => {
                                        let mut shelf = desk.shelf;
                                        shelf.write().docs.remove(&id);
                                        desk.open(None);
                                    }
                                    Err(e) => desk.work.fail(&id, e),
                                }
                            }
                        },
                        {t("qt.doc_drop_yes")}
                    }
                    button { r#type: "button", onclick: move |_| ask_drop.set(false), {t("qt.no")} }
                } else {
                    button { r#type: "button", onclick: move |_| ask_drop.set(true), {t("qt.doc_drop")} }
                }
            }
        }
    }
}

#[component]
fn BlockSide(desk: Desk, id: String, doc: Doc, block: Block) -> Element {
    let mut linking = desk.linking;
    let from_here = linking.read().as_ref() == Some(&block.id);
    let others: Vec<(String, String)> = (desk.shelf.read().docs.values())
        .filter(|o| o.draft.id != id)
        .map(|o| (o.draft.id.clone(), o.draft.name.clone()))
        .collect();
    let set = {
        let (id, key) = (id.clone(), block.id.clone());
        move |f: fn(&mut Block, String), v: String| {
            desk.edit(&id, |d| {
                if let Some(b) = d.blocks.iter_mut().find(|b| b.id == key) {
                    f(b, v);
                }
            });
        }
    };
    let set = std::rc::Rc::new(set);
    let at = |f: fn(&mut Block, String)| {
        let set = std::rc::Rc::clone(&set);
        move |e: FormEvent| set(f, e.value())
    };
    let out: Vec<(usize, Arrow, String)> = (doc.arrows.iter().enumerate())
        .filter(|(_, a)| a.from == block.id)
        .map(|(i, a)| {
            let to = doc
                .block(&a.to)
                .map_or_else(String::new, |b| b.title.clone());
            (i, a.clone(), to)
        })
        .collect();
    rsx! {
        h3 { "{block.title}" }
        if let Some(child) = block.child.clone().filter(|c| others.iter().any(|o| o.0 == *c)) {
            div { class: "qt-row",
                button {
                    class: "qt-main",
                    r#type: "button",
                    "data-role": "qt-open-child",
                    onclick: move |_| desk.open(Some(child.clone())),
                    {t("qt.open_child")}
                }
            }
        }
        dl {
            dt { {t("qt.f_kind")} }
            dd {
                select {
                    class: "qt-f",
                    "aria-label": t("qt.f_kind"),
                    onchange: at(|b, v| if let Some(k) = KINDS.iter().find(|k| k.1 == v) { b.kind = k.0 }),
                    for (kind, value, words) in KINDS {
                        option { value, selected: kind == block.kind, {t(words)} }
                    }
                }
            }
            dt { {t("qt.f_title")} }
            dd {
                input {
                    class: "qt-f",
                    "aria-label": t("qt.f_title"),
                    value: "{block.title}",
                    onchange: at(|b, v| if !v.trim().is_empty() { b.title = v.trim().to_owned() }),
                }
            }
            dt { {t("qt.f_note")} }
            dd {
                textarea {
                    class: "qt-f",
                    "aria-label": t("qt.f_note"),
                    value: "{block.note}",
                    onchange: at(|b, v| b.note = v.trim().to_owned()),
                }
            }
            dt { {t("qt.f_child")} }
            dd {
                select {
                    class: "qt-f",
                    "aria-label": t("qt.f_child"),
                    onchange: at(|b, v| b.child = Some(v).filter(|v| !v.is_empty())),
                    option { value: "", selected: block.child.is_none(), {t("qt.none")} }
                    for (of, name) in others.iter() {
                        option { value: "{of}", selected: block.child.as_ref() == Some(of), "{name}" }
                    }
                }
            }
        }
        h4 { {t("qt.arrows")} }
        if out.is_empty() {
            p { class: "qt-m", {t("qt.none")} }
        }
        for (i, a, to) in out {
            div { key: "{a.to}", class: "qt-line",
                div { class: "qt-row",
                    span { {t("qt.arrow_to").replace("{title}", &to)} }
                    button {
                        class: "qt-small qt-end",
                        r#type: "button",
                        onclick: {
                            let id = id.clone();
                            move |_| desk.edit(&id, |d| if i < d.arrows.len() { d.arrows.remove(i); })
                        },
                        {t("qt.drop")}
                    }
                }
                input {
                    class: "qt-f",
                    style: "margin-top:6px",
                    value: "{a.words}",
                    placeholder: t("qt.arrow_words"),
                    "aria-label": t("qt.arrow_words"),
                    onchange: {
                        let id = id.clone();
                        move |e: FormEvent| desk.edit(&id, |d| if let Some(a) = d.arrows.get_mut(i) {
                            a.words = e.value().trim().to_owned();
                        })
                    },
                }
            }
        }
        if from_here {
            p { class: "qt-w qt-gap", role: "status", {t("qt.link_pick")} }
        }
        div { class: "qt-row qt-act",
            button {
                r#type: "button",
                "data-role": "qt-link-from",
                onclick: {
                    let key = block.id.clone();
                    move |_| linking.set((!from_here).then(|| key.clone()))
                },
                if from_here { {t("qt.link_stop")} } else { {t("qt.link_from")} }
            }
            button {
                r#type: "button",
                "data-role": "qt-block-after",
                onclick: {
                    let (id, b) = (id.clone(), block.clone());
                    move |_| {
                        let new = desk.edit(&id, |d| {
                            let new = d.free_id();
                            d.blocks.push(Block {
                                id: new.clone(),
                                title: t("qt.new_block").into(),
                                x: b.x,
                                y: b.y + 110,
                                ..Block::default()
                            });
                            d.arrows.push(Arrow { from: b.id.clone(), to: new.clone(), words: String::new() });
                            new
                        });
                        desk.choose(Some(new));
                    }
                },
                {t("qt.block_after")}
            }
            button {
                r#type: "button",
                onclick: move |_| {
                    linking.set(None);
                    desk.edit(&id, |d| d.drop_block(&block.id));
                    desk.choose(None);
                },
                {t("qt.block_drop")}
            }
        }
    }
}

/// How a diagram is made.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Read,
    Words,
    Blank,
}

#[component]
fn AddDoc(desk: Desk) -> Element {
    let env = use_context::<Env>();
    let skills = use_hook(|| installed(&env.skills_dir));
    let mut how = use_signal(|| None::<How>);
    let mut name = use_signal(String::new);
    let mut group = use_signal(|| t("qt.group_mine").to_owned());
    let mut wish = use_signal(String::new);
    let mut skill = use_signal(String::new);
    let mut files = use_signal(Vec::<PathBuf>::new);
    let mut error = use_signal(|| None::<String>);
    let busy = desk.work.busy.read().is_some();
    let ways = [
        (How::Read, "qt.doc_read", "qt.doc_read_note"),
        (How::Words, "qt.doc_words", "qt.doc_words_note"),
        (How::Blank, "qt.doc_blank", "qt.doc_blank_note"),
    ];
    let Some(way) = how() else {
        return rsx! {
            h3 { {t("qt.doc_new")} }
            div { class: "qt-choices",
                for (to, words, note) in ways {
                    button { r#type: "button", onclick: move |_| how.set(Some(to)),
                        b { {t(words)} }
                        p { class: "qt-m", {t(note)} }
                    }
                }
            }
        };
    };
    let title = ways.iter().find(|w| w.0 == way).map_or("", |w| w.1);
    let ready = !name.read().trim().is_empty()
        && match way {
            How::Read => !busy && (!skill.read().is_empty() || !files.read().is_empty()),
            How::Words => !busy && !wish.read().trim().is_empty(),
            How::Blank => true,
        };
    let make = move |_| {
        let id = format!("mt-{}", stamp());
        let group = Some(group.peek().trim().to_owned()).filter(|g| !g.is_empty());
        let mut doc = Doc::new(
            &id,
            name.peek().trim(),
            &group.unwrap_or_else(|| t("qt.group_mine").into()),
        );
        if way == How::Blank {
            doc.source.words = t("qt.source_mine").into();
            doc.blocks.push(Block {
                id: "k1".into(),
                title: t("qt.first_block").into(),
                x: 330,
                y: 40,
                ..Block::default()
            });
            let mut shelf = desk.shelf;
            let open = Open {
                saved: None,
                draft: doc,
                stale: false,
            };
            shelf.write().docs.insert(id.clone(), open);
            desk.open(Some(id));
            return;
        }
        let mut texts = Vec::new();
        if way == How::Read {
            let mut paths = files.peek().clone();
            let mut from: Vec<String> = (paths.iter())
                .map(|p| {
                    p.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            let of = skill.peek().clone();
            if !of.is_empty() {
                match skill_files(&env.skills_dir, &of) {
                    Ok(more) => paths.splice(0..0, more),
                    Err(e) => return error.set(Some(e)),
                };
                from.insert(0, format!("skill {of}"));
            }
            match read_files(&paths) {
                Ok((f, x)) => (doc.source.files, texts) = (f, x),
                Err(e) => return error.set(Some(e)),
            }
            doc.source.words = from.join(", ");
        } else {
            doc.source.words = t("qt.source_words").into();
        }
        error.set(None);
        desk.draw(env.clone(), doc, wish.peek().clone(), texts);
    };
    rsx! {
        h3 { {crate::strings::try_t(title)} }
        dl {
            dt { {t("qt.f_name")} }
            dd {
                input { class: "qt-f", "aria-label": t("qt.f_name"), value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            dt { {t("qt.f_group")} }
            dd {
                input { class: "qt-f", "aria-label": t("qt.f_group"), value: "{group}", oninput: move |e| group.set(e.value()) }
            }
            if way == How::Read {
                dt { {t("qt.f_skill")} }
                dd {
                    select {
                        class: "qt-f",
                        "aria-label": t("qt.f_skill"),
                        onchange: move |e| skill.set(e.value()),
                        option { value: "", {t("qt.none")} }
                        for s in skills.iter() {
                            option { value: "{s}", selected: *skill.read() == *s, "{s}" }
                        }
                    }
                }
                dt { {t("qt.f_files")} }
                dd {
                    for f in files.read().iter() {
                        p { "{f.display()}" }
                    }
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            spawn(async move {
                                let picked = rfd::AsyncFileDialog::new().set_title(t("qt.pick_files")).pick_files().await;
                                if let Some(p) = picked {
                                    files.set(p.iter().map(|f| f.path().to_path_buf()).collect());
                                }
                            });
                        },
                        {t("qt.pick_files")}
                    }
                }
            }
            if way != How::Blank {
                dt { {if way == How::Words { t("qt.f_wish") } else { t("qt.f_focus") }} }
                dd {
                    textarea { class: "qt-f", "aria-label": t("qt.f_wish"), value: "{wish}", oninput: move |e| wish.set(e.value()) }
                }
            }
        }
        div { class: "qt-row qt-act",
            button { class: "qt-main", r#type: "button", "data-role": "qt-doc-make", disabled: !ready, onclick: make,
                if way == How::Blank { {t("qt.doc_open_blank")} } else { {t("qt.doc_draw")} }
            }
            button { r#type: "button", onclick: move |_| how.set(None), {t("qt.back")} }
        }
        if let Some(e) = error() {
            p { class: "qt-e qt-gap", role: "alert", "{e}" }
        }
    }
}

/// The picture as PNG bytes; the web view draws it.
const PNG_JS: &str = r"
const svg = await dioxus.recv();
const img = new Image();
const url = URL.createObjectURL(new Blob([svg], {type: 'image/svg+xml'}));
try {
  await new Promise((ok, no) => { img.onload = ok; img.onerror = no; img.src = url; });
  const c = document.createElement('canvas');
  c.width = img.naturalWidth * 2; c.height = img.naturalHeight * 2;
  c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
  const blob = await new Promise(ok => c.toBlob(ok, 'image/png'));
  dioxus.send(Array.from(new Uint8Array(await blob.arrayBuffer())));
} catch { dioxus.send([]); }
URL.revokeObjectURL(url);
";

/// `svg` as PNG bytes.
pub async fn png(svg: &str) -> Result<Vec<u8>, String> {
    let mut js = document::eval(PNG_JS);
    let sent = js.send(svg);
    match (sent, js.recv::<Vec<u8>>().await) {
        (Ok(()), Ok(b)) if !b.is_empty() => Ok(b),
        _ => Err(t("qt.export_failed").into()),
    }
}

/// Writes the diagram where the user says.
fn export(desk: Desk, doc: Doc, html: bool) {
    spawn(async move {
        let (kind, ext) = if html {
            ("HTML", "html")
        } else {
            ("PNG", "png")
        };
        let bytes = if html {
            doc.html().into_bytes()
        } else {
            match png(&doc.svg()).await {
                Ok(b) => b,
                Err(e) => return desk.work.fail(&doc.id, e),
            }
        };
        // Windows refuses these in a file name.
        let name: String = (doc.name.chars())
            .map(|c| {
                if "<>:\"/\\|?*".contains(c) || c.is_control() {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let picked = rfd::AsyncFileDialog::new()
            .set_file_name(format!("{}.{ext}", name.trim()))
            .add_filter(kind, &[ext])
            .save_file()
            .await;
        let Some(to) = picked else { return };
        let mut notice = desk.notice;
        match std::fs::write(to.path(), bytes) {
            Ok(()) => notice.set(Some(
                t("qt.exported").replace("{file}", &to.path().display().to_string()),
            )),
            Err(e) => desk
                .work
                .fail(&doc.id, format!("{}: {e}", to.path().display())),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wf_70_a_refresh_keeps_what_is_not_saved_and_reads_the_rest() {
        let d = tempfile::tempdir().unwrap();
        for id in ["a", "b"] {
            Doc::new(id, id, "Kho").save(d.path(), None, "s1").unwrap();
        }
        let mut s = Shelf::load(d.path());
        s.docs.get_mut("a").unwrap().draft.name = "Đang sửa".into();
        let b = Doc::load(d.path(), "b").unwrap();
        let mut new = b.clone();
        new.name = "Mới".into();
        new.save(d.path(), Some(&b), "s2").unwrap();
        s.refresh(d.path());
        assert_eq!(s.docs["a"].draft.name, "Đang sửa");
        assert!(s.docs["a"].edited() && !s.docs["b"].edited());
        assert_eq!(s.docs["b"].draft.name, "Mới");
        let found = s.groups("ĐANG");
        assert_eq!(
            found,
            [(
                "Kho".to_owned(),
                vec![("a".to_owned(), "Đang sửa".to_owned(), true)]
            )]
        );
    }

    #[test]
    fn wf_71_a_diagram_from_files_knows_when_they_change() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("nguon.md");
        std::fs::write(&path, "một").unwrap();
        let (files, texts) = read_files(std::slice::from_ref(&path)).unwrap();
        assert_eq!(texts, [("nguon.md".to_owned(), "một".to_owned())]);
        let mut doc = Doc::new("a", "A", "Kho");
        doc.source.files = files;
        assert!(!Open::of(doc.clone()).stale);
        std::fs::write(&path, "hai").unwrap();
        assert!(Open::of(doc).stale);
        std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(read_files(&[path]).is_err(), "not a text");
    }

    #[test]
    fn wf_72_blocks_snap_to_tens_and_never_leave_the_page() {
        assert_eq!(
            (snap(330, 14.0), snap(330, 16.0), snap(20, -90.0)),
            (340, 350, 0)
        );
    }
}
