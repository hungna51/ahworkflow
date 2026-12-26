//! What stands beside the diagram of a process.

use ahw_core::quy_trinh::mo_ta;
use ahw_core::quy_trinh::plain_name;
use ahw_core::quy_trinh::skill::{DiffLine, diff, installed};
use ahw_core::quy_trinh::so_do::{Dir, IN_WORK, ITEMS, Kind, Link, Step, Store, item_of};
use dioxus::prelude::*;

use super::hinh::{CONFIRMS, OPENS, Paint, Whole, item_key, item_name};
use super::mo_hinh::{self, Opened};
use super::trang::{Page, Panel};
use super::{Env, OpenItem, Runner, dieu_kien, stamp_words};
use crate::strings::t;

const KINDS: [(Kind, &str, &str); 3] = [
    (Kind::Main, "main", "qt.kind_main"),
    (Kind::Wait, "wait", "qt.kind_wait"),
    (Kind::Split, "split", "qt.kind_split"),
];

fn store_words(name: &str) -> &'static str {
    match item_of(name).map(|i| i.store) {
        Some(Store::Data) => t("qt.store_data"),
        _ => t("qt.store_knowledge"),
    }
}

#[component]
pub fn Side(page: Page, skill: Option<String>) -> Element {
    // In a narrow window the box stands below the picture, out of sight.
    use_effect(move || {
        if (page.panel)() != Panel::Links {
            document::eval(
                "document.querySelector('[data-role=qt-side]')?.scrollIntoView({block:'nearest'})",
            );
        }
    });
    let mut panel = page.panel;
    let tab = move |to: Panel, words: &'static str| {
        rsx! {
            button {
                r#type: "button",
                "aria-pressed": if *panel.read() == to { "true" } else { "false" },
                onclick: move |_| panel.set(to.clone()),
                {t(words)}
            }
        }
    };
    let chosen = page.place.read().chosen.clone();
    let now = panel.read().clone();
    let tasks = super::don::use_tasks();
    let followed = (skill.as_deref()).and_then(|s| page.followed(&tasks, s));
    let body = match (skill.clone(), now) {
        (_, Panel::Add) => rsx! { Add { page } },
        (None, _) => rsx! { WholeSide { page, chosen } },
        (Some(skill), Panel::Links) => match chosen.as_deref() {
            Some(OPENS) => rsx! { dieu_kien::Rules { page, skill } },
            Some(k) if item_name(k).is_some() => {
                rsx! { ItemSide { page, item: item_name(k).unwrap_or_default().to_owned() } }
            }
            None if followed.is_some() => rsx! {
                for row in followed {
                    super::don::Progress { key: "{row.task.id}", page, row }
                }
            },
            _ => rsx! { StepSide { page, skill, chosen } },
        },
        (Some(skill), Panel::Rules) => rsx! { dieu_kien::Rules { page, skill } },
        (Some(skill), Panel::Run) => rsx! { Run { key: "{skill}", page, skill } },
        (Some(skill), Panel::Text) => rsx! { SkillText { page, skill, chosen } },
        (Some(skill), Panel::Old(stamp)) => rsx! { OldText { page, skill, stamp } },
        (Some(skill), Panel::NewSkill(text)) => rsx! { NewSkill { page, skill, text } },
        (Some(skill), Panel::AskRedraw) => rsx! { AskRedraw { page, skill } },
        (Some(skill), Panel::Compare(asked, edits)) => {
            if asked.skill.as_ref().is_ok_and(|s| s.name == skill) {
                let lines = edits
                    .iter()
                    .map(|e| (e.step.clone(), diff(&e.old, &e.new)))
                    .collect::<Vec<_>>();
                rsx! {
                    h3 { {t("qt.compare").replace("{skill}", &skill)} }
                    for (step, lines) in lines {
                        h4 { "{step}" }
                        Lines { lines }
                    }
                    p { class: "qt-m qt-gap", {t("qt.compare_note")} }
                    div { class: "qt-row qt-act",
                        button {
                            class: "qt-main",
                            r#type: "button",
                            "data-role": "qt-agree",
                            onclick: {
                                let env = consume_context::<Env>();
                                let skill = skill.clone();
                                move |_| page.agree(&env, &skill, &asked, &edits)
                            },
                            {t("qt.agree")}
                        }
                        button { r#type: "button", onclick: move |_| panel.set(Panel::Links), {t("qt.not_yet")} }
                        DropEdits { page, skill: skill.clone() }
                    }
                }
            } else {
                rsx! { StepSide { page, skill, chosen } }
            }
        }
    };
    let error = page.work.error_of(skill.as_deref().unwrap_or_default());
    rsx! {
        section { class: "qt-box", "data-role": "qt-side", "aria-label": t("qt.details"),
            header {
                b { {t("qt.details")} }
                if skill.is_some() {
                    {tab(Panel::Links, "qt.panel_links")}
                    {tab(Panel::Text, "qt.panel_text")}
                }
            }
            div { class: "qt-scroll",
                if let Some(w) = page.notice.read().as_ref() {
                    p { class: "qt-note", role: "status", style: "margin-bottom:12px", "{w}" }
                }
                {body}
                // Beside the button that was pressed, too.
                if let (Some(e), Panel::Compare(..) | Panel::NewSkill(_) | Panel::Old(_)) = (error, &*panel.read()) {
                    p { class: "qt-e qt-gap", "{e}" }
                }
            }
        }
    }
}

/// Puts the diagram back as it is on disk.
#[component]
fn DropEdits(page: Page, skill: String) -> Element {
    rsx! {
        button {
            r#type: "button",
            onclick: move |_| {
                page.edit(|m| {
                    if let Some(o) = m.skills.get_mut(&skill) {
                        o.draft = o.old.clone();
                    }
                });
                page.go(Some(skill.clone()), None);
            },
            {t("qt.drop_edits")}
        }
    }
}

#[component]
fn Lines(lines: Vec<DiffLine>) -> Element {
    rsx! {
        div { class: "qt-diff",
            for l in lines {
                match l {
                    DiffLine::Same(x) => rsx! { div { "  {x}" } },
                    DiffLine::Out(x) => rsx! { div { class: "qt-out", "- {x}" } },
                    DiffLine::In(x) => rsx! { div { class: "qt-in", "+ {x}" } },
                }
            }
        }
    }
}

/// The name of an item with its colour; pressed, the item is chosen on the diagram.
#[component]
fn Chip(page: Page, item: String) -> Element {
    let paint = item_of(&item).map_or(Paint::Knowledge, |i| Paint::of_store(i.store));
    rsx! {
        button {
            class: "qt-chip",
            style: "--c:{paint.var()}",
            r#type: "button",
            onclick: {
                let item = item.clone();
                move |_| page.choose(Some(item_key(&item)))
            },
            i { class: "qt-dot" }
            "{item}"
        }
    }
}

/// The links of a block in one direction. `skill` and `step` when they can be changed.
#[component]
fn Links(page: Page, links: Vec<Link>, dir: Dir, at: Option<(String, String)>) -> Element {
    let mine: Vec<(usize, Link)> = (links.into_iter().enumerate())
        .filter(|l| l.1.dir == dir)
        .collect();
    let empty = mine.is_empty();
    rsx! {
        h4 {
            match dir {
                Dir::Read => t("qt.reads"),
                Dir::Write => t("qt.writes"),
            }
        }
        if empty {
            p { class: "qt-m", {t("qt.none")} }
        }
        for (i, l) in mine {
            div { key: "{i}-{l.item}", class: "qt-line",
                div { class: "qt-row",
                    Chip { page, item: l.item.clone() }
                    span { class: "qt-m", {store_words(&l.item)} }
                    if let Some((skill, step)) = at.clone() {
                        button {
                            class: "qt-small qt-end",
                            r#type: "button",
                            "aria-label": t("qt.link_drop").replace("{item}", &l.item),
                            onclick: move |_| page.edit(|m| m.with_step(&skill, &step, |s| {
                                s.links.remove(i);
                            })),
                            {t("qt.drop")}
                        }
                    }
                }
                if let Some((skill, step)) = at.clone() {
                    LinkWords { page, skill, step, i, link: l.clone() }
                } else if !l.what.is_empty() {
                    p { "{l.what}" }
                }
                // Until the store keeps what each run relied on.
                if at.is_some() {
                    p { class: "qt-m", {t("qt.no_trace")} }
                }
            }
        }
    }
}

/// What a link reads or writes, in fields that change the draft.
#[component]
fn LinkWords(page: Page, skill: String, step: String, i: usize, link: Link) -> Element {
    let set = move |f: fn(&mut Link, String), v: String| {
        page.edit(|m| {
            m.with_step(&skill, &step, |s| {
                if let Some(l) = s.links.get_mut(i) {
                    f(l, v);
                }
            });
        });
    };
    let reads = link.dir == Dir::Read;
    rsx! {
        input {
            class: "qt-f",
            style: "margin-top:6px",
            value: "{link.what}",
            "aria-label": if reads { t("qt.link_what_read") } else { t("qt.link_what_write") },
            placeholder: if reads { t("qt.link_what_read") } else { t("qt.link_what_write") },
            onchange: {
                let set = set.clone();
                move |e| set(|l, v| l.what = v, e.value())
            },
        }
        if reads {
            input {
                class: "qt-f",
                style: "margin-top:6px",
                value: "{link.missing}",
                "aria-label": t("qt.link_missing"),
                placeholder: t("qt.link_missing"),
                onchange: {
                    let set = set.clone();
                    move |e| set(|l, v| l.missing = v, e.value())
                },
            }
        }
    }
}

/// The first page: what a process uses, or how what is known goes round.
#[component]
fn WholeSide(page: Page, chosen: Option<String>) -> Element {
    if let Some(item) = chosen.as_deref().and_then(item_name) {
        return rsx! { ItemSide { page, item: item.to_owned() } };
    }
    let all: Vec<Whole> = page.model.read().whole();
    let Some(w) = all.into_iter().find(|w| Some(&w.key) == chosen.as_ref()) else {
        return rsx! {
            h3 { {t("qt.whole")} }
            p { class: "qt-m", {t("qt.whole_note")} }
            p { class: "qt-m qt-gap", {t("qt.how_to")} }
        };
    };
    let process = w.key != CONFIRMS;
    rsx! {
        h3 { "{w.name}" }
        p { class: "qt-m", "{w.line}" }
        if process {
            div { class: "qt-row qt-act",
                button {
                    class: "qt-main",
                    r#type: "button",
                    onclick: {
                        let key = w.key.clone();
                        move |_| page.go(Some(key.clone()), None)
                    },
                    {t("qt.open_process").replace("{name}", &w.name)}
                }
            }
        }
        Links { page, links: w.links.clone(), dir: Dir::Read, at: None }
        Links { page, links: w.links, dir: Dir::Write, at: None }
    }
}

#[component]
fn ItemSide(page: Page, item: String) -> Element {
    let open = try_use_context::<OpenItem>();
    let Some(i) = item_of(&item) else {
        return rsx! {};
    };
    let users = page.model.read().users(&item);
    let of = |dir: Dir, title: &'static str| {
        let mine: Vec<_> = users.iter().filter(|u| u.4.dir == dir).cloned().collect();
        rsx! {
            h4 { {t(title)} }
            if mine.is_empty() {
                p { class: "qt-m", {t("qt.no_step")} }
            }
            for (process, skill, n, step, link) in mine {
                div { class: "qt-line",
                    button {
                        class: "qt-link",
                        r#type: "button",
                        onclick: move |_| page.go(Some(skill.clone()), Some(step.id.clone())),
                        {step_words(&process, n, &step)}
                    }
                    p { class: "qt-m", "{link.what}" }
                }
            }
        }
    };
    let note = match i.name {
        IN_WORK => Some("qt.item_in_work"),
        "Chờ xác nhận" => Some("qt.item_waiting"),
        _ => None,
    };
    rsx! {
        h3 { "{i.name}" }
        p { class: "qt-m", "{store_words(i.name)}. {i.at}." }
        if let Some(n) = note {
            p { class: "qt-note qt-gap", {crate::strings::try_t(n)} }
        }
        {of(Dir::Read, "qt.item_read_by")}
        {of(Dir::Write, "qt.item_written_by")}
        // Orders in work are a folder, not a page of the store.
        if let Some(OpenItem(open)) = open.filter(|_| i.name != IN_WORK) {
            div { class: "qt-row qt-act",
                button {
                    class: "qt-main",
                    r#type: "button",
                    "data-role": "qt-open-item",
                    onclick: move |_| open.call(i.name.to_owned()),
                    {t("qt.open_in").replace("{store}", store_words(i.name))}
                }
            }
        }
    }
}

/// "Làm đơn, bước 2: Vẽ".
pub fn step_words(process: &str, n: usize, step: &Step) -> String {
    t("qt.step_of")
        .replace("{process}", process)
        .replace("{n}", &n.to_string())
        .replace("{title}", &step.title)
}

#[component]
fn StepSide(page: Page, skill: String, chosen: Option<String>) -> Element {
    let env = use_context::<Env>();
    let model = page.model.read();
    let steps = model.steps(&skill).to_vec();
    let name = (model.process(&skill)).map_or_else(String::new, |p| p.name.clone());
    let edited = model.skills.get(&skill).is_some_and(Opened::edited);
    drop(model);
    let at = steps
        .iter()
        .position(|s| Some(&s.id) == chosen.as_ref())
        .map(|i| (i, steps[i].clone()));
    let mut ask_drop = use_signal(|| false);
    let Some((i, s)) = at else {
        return rsx! {
            h3 { "{name}" }
            p { class: "qt-m", {t("qt.runs_skill").replace("{skill}", &skill)} }
            p { class: "qt-m qt-gap", {t("qt.how_to")} }
            if edited {
                p { class: "qt-w qt-gap", {t("qt.edited")} }
            }
            div { class: "qt-row qt-act",
                if edited {
                    DropEdits { page, skill: skill.clone() }
                }
                if ask_drop() {
                    span { {t("qt.drop_process_ask")} }
                    button {
                        r#type: "button",
                        onclick: {
                            let skill = skill.clone();
                            move |_| match mo_hinh::drop_process(&env, &skill) {
                                Ok(()) => {
                                    page.edit(|m| m.refresh(&env));
                                    page.go(None, None);
                                }
                                Err(e) => page.work.fail(&skill, e),
                            }
                        },
                        {t("qt.drop_process_yes")}
                    }
                    button { r#type: "button", onclick: move |_| ask_drop.set(false), {t("qt.no")} }
                } else {
                    button { r#type: "button", onclick: move |_| ask_drop.set(true), {t("qt.drop_process")} }
                }
            }
        };
    };
    let key = (skill.clone(), s.id.clone());
    rsx! {
        h3 { {t("qt.step_n").replace("{n}", &(i + 1).to_string())} " {s.title}" }
        if s.source.is_empty() {
            p { class: "qt-w", {t("qt.unclear")} }
        }
        p { class: "qt-m", "{s.work}" }
        if !s.when.is_empty() {
            p { class: "qt-m", {t("qt.only_when")} " {s.when}" }
        }
        StepDocument { page, skill: skill.clone(), step: s.clone() }
        Links { page, links: s.links.clone(), dir: Dir::Read, at: Some(key.clone()) }
        Links { page, links: s.links.clone(), dir: Dir::Write, at: Some(key) }
        AddLink { page, skill: skill.clone(), step: s.clone() }
        // A new one for each step, so no field keeps the words of another.
        {rsx! {
            StepForm { key: "{s.id}", page, skill, step: s, before: steps[..i].to_vec() }
        }}
    }
}

#[component]
fn AddLink(page: Page, skill: String, step: Step) -> Element {
    let dirs = [(Dir::Read, "r", "qt.read"), (Dir::Write, "w", "qt.write")];
    let has = |item: &str, dir: Dir| step.links.iter().any(|l| l.item == item && l.dir == dir);
    let id = step.id.clone();
    rsx! {
        select {
            class: "qt-f qt-gap",
            "aria-label": t("qt.link_add"),
            value: "",
            onchange: move |e| {
                let v = e.value();
                let Some((d, item)) = v.split_once('|') else { return };
                let Some(dir) = dirs.iter().find(|x| x.1 == d).map(|x| x.0) else { return };
                page.edit(|m| m.with_step(&skill, &id, |s| s.links.push(Link {
                    item: item.to_owned(),
                    dir,
                    what: String::new(),
                    missing: String::new(),
                })));
            },
            option { value: "", {t("qt.link_add")} }
            for (dir, d, words) in dirs {
                for it in ITEMS.iter().filter(|it| !has(it.name, dir)) {
                    option { value: "{d}|{it.name}", {t(words)} ": {it.name}" }
                }
            }
        }
    }
}

/// The description diagram of a step. It is not of the skill, so it is kept at once.
#[component]
fn StepDocument(page: Page, skill: String, step: Step) -> Element {
    let env = use_context::<Env>();
    let docs = use_hook(|| mo_ta::list(&env.data_dir).0);
    let doc = (step.doc.as_ref())
        .and_then(|id| docs.iter().find(|d| d.id == *id))
        .cloned();
    let gone = step.doc.is_some() && doc.is_none();
    rsx! {
        div { class: "qt-row qt-gap",
            if let Some(d) = doc {
                button {
                    r#type: "button",
                    "data-role": "qt-open-doc",
                    onclick: move |_| page.open_document(d.id.clone()),
                    {t("qt.open_doc")}
                }
            }
            if !docs.is_empty() || gone {
                select {
                    class: "qt-f",
                    "aria-label": t("qt.step_doc"),
                    onchange: move |e| {
                        let doc = Some(e.value()).filter(|v| !v.is_empty());
                        let done = page.edit(|m| match m.skills.get_mut(&skill) {
                            Some(o) => mo_hinh::link_document(o, &step.id, doc),
                            None => Ok(()),
                        });
                        if let Err(e) = done {
                            page.work.fail(&skill, e);
                        }
                    },
                    option { value: "", selected: step.doc.is_none(), {t("qt.no_doc")} }
                    if gone {
                        option { value: step.doc.clone(), selected: true, {t("qt.doc_gone")} }
                    }
                    for d in docs.iter() {
                        option { value: "{d.id}", selected: step.doc.as_ref() == Some(&d.id), "{d.name}" }
                    }
                }
            }
        }
    }
}

#[component]
fn StepForm(page: Page, skill: String, step: Step, before: Vec<Step>) -> Element {
    let set = {
        let (skill, id) = (skill.clone(), step.id.clone());
        move |f: fn(&mut Step, String), v: String| {
            page.edit(|m| m.with_step(&skill, &id, |s| f(s, v.trim().to_owned())));
        }
    };
    let field = |label: &'static str, value: &str, f: fn(&mut Step, String)| {
        let set = set.clone();
        rsx! {
            dt { {t(label)} }
            dd {
                input { class: "qt-f", "aria-label": t(label), value: "{value}", onchange: move |e| set(f, e.value()) }
            }
        }
    };
    let act = |words: &'static str, on: fn(&mut mo_hinh::Model, &str, &str) -> Option<String>| {
        let (skill, id) = (skill.clone(), step.id.clone());
        rsx! {
            button {
                r#type: "button",
                onclick: move |_| {
                    let to = page.edit(|m| on(m, &skill, &id));
                    page.choose(to);
                },
                {t(words)}
            }
        }
    };
    rsx! {
        details { style: "margin-top:16px",
            summary { {t("qt.edit_step")} }
            dl {
                dt { {t("qt.f_kind")} }
                dd {
                    select {
                        class: "qt-f",
                        "aria-label": t("qt.f_kind"),
                        onchange: {
                            let set = set.clone();
                            move |e: FormEvent| set(
                                |s, v| if let Some(k) = KINDS.iter().find(|k| k.1 == v) { s.kind = k.0 },
                                e.value(),
                            )
                        },
                        for (kind, value, words) in KINDS {
                            option { value, selected: kind == step.kind, {t(words)} }
                        }
                    }
                }
                {field("qt.f_title", &step.title, |s, v| if !v.is_empty() { s.title = v })}
                dt { {t("qt.f_work")} }
                dd {
                    textarea {
                        class: "qt-f",
                        "aria-label": t("qt.f_work"),
                        value: "{step.work}",
                        onchange: {
                            let set = set.clone();
                            move |e: FormEvent| set(|s, v| s.work = v, e.value())
                        },
                    }
                }
                {field("qt.only_when", &step.when, |s, v| s.when = v)}
                {field("qt.f_skills", &step.skills.join(", "), |s, v| {
                    s.skills = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_owned).collect();
                })}
                dt { {t("qt.f_back")} }
                dd {
                    select {
                        class: "qt-f",
                        "aria-label": t("qt.f_back"),
                        onchange: {
                            let set = set.clone();
                            move |e: FormEvent| set(|s, v| s.back = Some(v).filter(|v| !v.is_empty()), e.value())
                        },
                        option { value: "", selected: step.back.is_none(), {t("qt.none")} }
                        for b in before.iter() {
                            option { value: "{b.id}", selected: step.back.as_ref() == Some(&b.id), "{b.title}" }
                        }
                    }
                }
            }
            div { class: "qt-row qt-act",
                {act("qt.step_add", |m, skill, id| m.add_step(skill, Some(id)))}
                {act("qt.step_up", |m, skill, id| { m.move_step(skill, id, true); Some(id.to_owned()) })}
                {act("qt.step_down", |m, skill, id| { m.move_step(skill, id, false); Some(id.to_owned()) })}
                {act("qt.step_drop", |m, skill, id| { m.drop_step(skill, id); None })}
            }
        }
    }
}

/// `SKILL.md`, with the piece of each step to press.
#[component]
fn SkillText(page: Page, skill: String, chosen: Option<String>) -> Element {
    use_effect(use_reactive!(|chosen| {
        let _ = &chosen;
        document::eval(
            "document.querySelector('.qt-md [aria-pressed=true]')?.scrollIntoView({block:'nearest'})",
        );
    }));
    let Some(o) = page.model.read().skills.get(&skill).cloned() else {
        return rsx! {};
    };
    let mut panel = page.panel;
    let (text, kept) = match &o.skill {
        Ok(s) => (s.text.clone(), s.kept()),
        Err(e) => return rsx! { p { class: "qt-w", "{e}" } },
    };
    let pieces = mo_hinh::pieces(&text, &o.old.steps);
    rsx! {
        h3 { "{skill}/SKILL.md" }
        if o.edited() {
            p { class: "qt-w", {t("qt.edited")} }
        }
        if !kept.is_empty() {
            details { style: "margin:8px 0",
                summary { {t("qt.kept").replace("{n}", &kept.len().to_string())} }
                for s in kept {
                    p {
                        button {
                            class: "qt-link",
                            r#type: "button",
                            onclick: {
                                let s = s.clone();
                                move |_| panel.set(Panel::Old(s.clone()))
                            },
                            {stamp_words(&s)}
                        }
                    }
                }
            }
        }
        div { class: "qt-md", "data-role": "qt-skill-text",
            for (words, step) in pieces {
                if let Some(id) = step {
                    button {
                        class: "qt-piece",
                        r#type: "button",
                        "aria-pressed": if chosen.as_ref() == Some(&id) { "true" } else { "false" },
                        onclick: move |_| page.choose(Some(id.clone())),
                        "{words}"
                    }
                } else {
                    "{words}"
                }
            }
        }
    }
}

/// What going back to a kept text would change.
#[component]
fn OldText(page: Page, skill: String, stamp: String) -> Element {
    let env = use_context::<Env>();
    let mut panel = page.panel;
    let now = page
        .model
        .read()
        .skills
        .get(&skill)
        .map(|o| o.skill.clone());
    let Some(Ok(s)) = now else { return rsx! {} };
    let old = match s.kept_text(&stamp) {
        Ok(o) => o,
        Err(e) => return rsx! { p { class: "qt-e", "{e}" } },
    };
    let lines = diff(&s.text, &old)
        .into_iter()
        .filter(|l| !matches!(l, DiffLine::Same(_)))
        .collect::<Vec<_>>();
    rsx! {
        h3 { {t("qt.old_of").replace("{at}", &stamp_words(&stamp))} }
        p { class: "qt-m", {t("qt.old_note")} }
        Lines { lines }
        div { class: "qt-row qt-act",
            button {
                class: "qt-main",
                r#type: "button",
                onclick: move |_| match s.restore(&stamp, &super::stamp()) {
                    Ok(saved) => {
                        page.edit(|m| m.refresh(&env));
                        panel.set(Panel::Text);
                        let words = if saved.installed { "qt.old_back" } else { "qt.saved_not_installed" };
                        let mut notice = page.notice;
                        notice.set(crate::strings::try_t(words).map(str::to_owned));
                    }
                    Err(e) => page.work.fail(&skill, e.to_string()),
                },
                {t("qt.old_use")}
            }
            button { r#type: "button", onclick: move |_| panel.set(Panel::Text), {t("qt.not_yet")} }
        }
    }
}

#[component]
fn NewSkill(page: Page, skill: String, text: String) -> Element {
    let env = use_context::<Env>();
    let mut panel = page.panel;
    let mut draft = use_signal(|| text.clone());
    rsx! {
        h3 { {t("qt.new_skill").replace("{skill}", &skill)} }
        p { class: "qt-m", {t("qt.new_skill_note")} }
        textarea {
            class: "qt-f qt-gap",
            style: "min-height:380px",
            "aria-label": "SKILL.md",
            value: "{draft}",
            oninput: move |e| draft.set(e.value()),
        }
        div { class: "qt-row qt-act",
            button {
                class: "qt-main",
                r#type: "button",
                "data-role": "qt-agree-new",
                onclick: move |_| page.agree_new(&env, &skill, &draft.peek()),
                {t("qt.agree")}
            }
            button { r#type: "button", onclick: move |_| panel.set(Panel::Links), {t("qt.not_yet")} }
        }
    }
}

#[component]
fn AskRedraw(page: Page, skill: String) -> Element {
    let env = use_context::<Env>();
    let mut panel = page.panel;
    rsx! {
        h3 { {t("qt.redraw")} }
        p { {t("qt.redraw_ask")} }
        div { class: "qt-row qt-act",
            button {
                class: "qt-main",
                r#type: "button",
                onclick: move |_| {
                    panel.set(Panel::Links);
                    page.redraw(env.clone(), skill.clone());
                },
                {t("qt.redraw_yes")}
            }
            button { r#type: "button", onclick: move |_| panel.set(Panel::Links), {t("qt.no")} }
        }
    }
}

#[component]
fn Run(page: Page, skill: String) -> Element {
    let runner = try_use_context::<Runner>();
    let model = page.model.read();
    let Some(p) = model.process(&skill).cloned() else {
        return rsx! {};
    };
    let ready = model.skills.get(&skill).is_some_and(|o| o.skill.is_ok());
    drop(model);
    let orders = use_hook(|| match runner {
        Some(r) if p.per_order => r.orders.call(()),
        _ => Vec::new(),
    });
    let mut order = use_signal(|| orders.first().map(|o| o.0.clone()));
    let mut said = use_signal(|| None::<Result<String, String>>);
    let none = p.per_order && orders.is_empty();
    rsx! {
        h3 { {t("qt.run_of").replace("{name}", &p.name)} }
        p {
            if p.per_order { {t("qt.run_order_note")} } else { {t("qt.run_note")} }
            " "
            b { "{skill}" }
            "."
        }
        if none {
            p { class: "qt-m qt-gap", {t("qt.run_no_order")} }
        } else if p.per_order {
            dl {
                dt { {t("qt.run_order")} }
                dd {
                    select {
                        class: "qt-f",
                        "aria-label": t("qt.run_order"),
                        onchange: move |e| order.set(Some(e.value())),
                        for (key, words) in orders.iter() {
                            option { value: "{key}", selected: order().as_ref() == Some(key), "{words}" }
                        }
                    }
                }
            }
        }
        if !ready {
            p { class: "qt-w qt-gap", {t("qt.run_no_skill")} }
        }
        if let Some(r) = runner {
            div { class: "qt-row qt-act",
                button {
                    class: "qt-main",
                    r#type: "button",
                    "data-role": "qt-open-session",
                    disabled: none || !ready,
                    onclick: {
                        let skill = skill.clone();
                        move |_| said.set(Some(r.run.call((skill.clone(), order()))))
                    },
                    {t("qt.run_open")}
                }
            }
        }
        match said() {
            Some(Ok(w)) => rsx! { p { class: "qt-m qt-gap", role: "status", "{w}" } },
            Some(Err(w)) => rsx! { p { class: "qt-e qt-gap", role: "alert", "{w}" } },
            None => rsx! {},
        }
    }
}

/// How a process is added.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Skill,
    Words,
    Blank,
}

#[component]
fn Add(page: Page) -> Element {
    let env = use_context::<Env>();
    let skills = use_hook(|| {
        let have: Vec<String> = (page.model.peek().processes().iter())
            .map(|p| p.skill.clone())
            .collect();
        let mut all = installed(&env.skills_dir);
        all.retain(|s| !have.contains(s));
        all
    });
    let mut how = use_signal(|| None::<How>);
    let mut name = use_signal(String::new);
    let mut skill = use_signal(String::new);
    let mut wish = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let busy = page.work.busy.read().is_some();
    let ways = [
        (How::Skill, "qt.add_skill", "qt.add_skill_note"),
        (How::Words, "qt.add_words", "qt.add_words_note"),
        (How::Blank, "qt.add_blank", "qt.add_blank_note"),
    ];
    let Some(way) = how() else {
        return rsx! {
            h3 { {t("qt.add")} }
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
        && plain_name(&skill.read())
        && (way != How::Words || !wish.read().trim().is_empty())
        && (way == How::Blank || !busy);
    let add = move |_| {
        let (name, skill, wish) = (
            name.peek().clone(),
            skill.peek().clone(),
            wish.peek().clone(),
        );
        if way != How::Skill && env.skills_dir.join(&skill).exists() {
            error.set(Some(t("qt.add_there").replace("{skill}", &skill)));
            return;
        }
        if let Err(e) = mo_hinh::add_process(&env, &name, &skill) {
            error.set(Some(e));
            return;
        }
        page.edit(|m| m.refresh(&env));
        page.go(Some(skill.clone()), None);
        let drawn = page
            .model
            .peek()
            .skills
            .get(&skill)
            .is_some_and(|o| o.drawn);
        match way {
            // It may come with its diagram.
            How::Skill if !drawn => page.redraw(env.clone(), skill),
            How::Words => page.write_wish(env.clone(), skill, wish),
            How::Skill | How::Blank => {}
        }
    };
    rsx! {
        h3 { {crate::strings::try_t(title)} }
        dl {
            dt { {t("qt.f_name")} }
            dd {
                input { class: "qt-f", "aria-label": t("qt.f_name"), value: "{name}", oninput: move |e| name.set(e.value()) }
            }
            dt { {t("qt.f_skill")} }
            dd {
                if way == How::Skill {
                    select {
                        class: "qt-f",
                        "aria-label": t("qt.f_skill"),
                        onchange: move |e| skill.set(e.value()),
                        option { value: "", {t("qt.pick_skill")} }
                        for s in skills.iter() {
                            option { value: "{s}", selected: *skill.read() == *s, "{s}" }
                        }
                    }
                } else {
                    input {
                        class: "qt-f",
                        "aria-label": t("qt.f_skill"),
                        "aria-invalid": if skill.read().is_empty() || plain_name(&skill.read()) { "false" } else { "true" },
                        value: "{skill}",
                        oninput: move |e| skill.set(e.value()),
                    }
                    p { class: "qt-m", {t("qt.f_skill_note")} }
                }
            }
            if way == How::Words {
                dt { {t("qt.f_wish")} }
                dd {
                    textarea { class: "qt-f", "aria-label": t("qt.f_wish"), value: "{wish}", oninput: move |e| wish.set(e.value()) }
                }
            }
        }
        div { class: "qt-row qt-act",
            button { class: "qt-main", r#type: "button", "data-role": "qt-add-go", disabled: !ready, onclick: add, {t("qt.add_go")} }
            button { r#type: "button", onclick: move |_| how.set(None), {t("qt.back")} }
        }
        if let Some(e) = error() {
            p { class: "qt-e qt-gap", role: "alert", "{e}" }
        }
    }
}
