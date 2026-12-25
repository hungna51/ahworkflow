//! G18j 4.4: the OHTA skills of this machine, only to be read. A skill is shown from the copy the AI
//! uses; its words are never run, fetched or sent to the store.

use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::ai::tool::{self, ToolLevel};
use ahw_core::context::Context;
use ahw_core::plugin_kho::loose;
use ahw_core::plugin_kho_kiem::{Found, FoundPart, FoundRow, FoundTable};
use ahw_core::plugin_kho_skill::{SkillInfo, leads_to, read_all, read_doc};
use ahw_core::plugins::PluginManager;
use ahw_core::quy_trinh::skill::body;
use dioxus::prelude::*;

use crate::assistant::markdown::Doc;
use crate::plugin_kho::{BOX, NOTE, SMALL, focus};
use crate::plugin_kho_bang::facts_of;
use crate::plugin_kho_bc::Desk;
use crate::plugin_kho_ho_so::{Go, grid, head, link, nothing, part};
use crate::plugin_kho_muc::{Facts, Item, Place, Sec, Sheet, Spot, sheet_title};
use crate::quy_trinh::Env;
use crate::strings::t;

/// What the search across the store calls the skills.
pub(crate) const SKILLS: &str = "skill";
/// The plugin whose tools stand beside the skills.
const PLUGIN: &str = "ohta";

/// The groups of the tree and the skills in them, in the order they are worked with.
const GROUPS: [(&str, &[&str]); 5] = [
    (
        "kho.sk_steps",
        &[
            LAMDON,
            "ohta-doc",
            "ohta-hoi",
            "ohta-thamkhao",
            "ohta-ve",
            "ohta-cap",
            "ohta-gui",
        ],
    ),
    ("kho.sk_check", &[CHECK, "ohta-sua"]),
    ("kho.sk_many", &["ohta-dieuphoi", "ohta-phanloai"]),
    ("kho.sk_price", &["ohta-baogia"]),
    (
        "kho.sk_common",
        &["cli-anything-ohta-teams", "mo-ta-dxf-anh"],
    ),
];
const LAMDON: &str = "ohta-lamdon";
const CHECK: &str = "ohta-check";

/// The skills that write to Teams, after a person agreed.
const TO_TEAMS: [&str; 8] = [
    LAMDON,
    "ohta-hoi",
    "ohta-gui",
    CHECK,
    "ohta-dieuphoi",
    "ohta-phanloai",
    "ohta-baogia",
    "cli-anything-ohta-teams",
];

/// The steps of an order and the skill of each.
const STEPS: [(&str, &str); 7] = [
    ("kho.sk_step_1", ""),
    ("kho.sk_step_2", "ohta-doc"),
    ("kho.sk_step_3", ""),
    ("kho.sk_step_4", "ohta-thamkhao"),
    ("kho.sk_step_5", "ohta-ve"),
    ("kho.sk_step_6", "ohta-cap"),
    ("kho.sk_step_7", "ohta-gui"),
];

/// What a skill looks up in the store (spec-4-cap article 8), and the sections that have it. The laws
/// are a table of the levels.
const LOOKS: [(&str, &str, &[Sec]); 5] = [
    (
        "ohta-doc",
        "kho.sk_look_doc",
        &[Sec::Materials, Sec::Terms, Sec::Firms, Sec::Levels],
    ),
    (
        "ohta-thamkhao",
        "kho.sk_look_ref",
        &[Sec::Orders, Sec::Materials, Sec::Firms],
    ),
    ("ohta-ve", "kho.sk_look_draw", &[Sec::Dies, Sec::Levels]),
    (CHECK, "kho.sk_look_check", &[Sec::Levels, Sec::Firms]),
    ("ohta-hoi", "kho.sk_look_ask", &[Sec::Orders]),
];

/// A tool of the plugin: its name, what it does and how much harm it can do.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tool {
    pub name: String,
    pub about: String,
    pub level: ToolLevel,
}

/// The skills and the tools of this machine.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Skills {
    dir: PathBuf,
    pub all: Vec<SkillInfo>,
    pub tools: Vec<Tool>,
}

impl Skills {
    fn group(&self, name: &str) -> &'static str {
        if self.tools.iter().any(|t| t.name == name) {
            return t("kho.sk_tools");
        }
        (GROUPS.iter())
            .find(|g| g.1.contains(&name))
            .map_or(t("kho.sk_others"), |g| t(g.0))
    }

    /// Name and summary of each, in the order of the groups: skills nobody put in one after them, the
    /// tools last.
    fn lines(&self) -> Vec<(&str, &str)> {
        let place = |s: &SkillInfo| {
            let mut known = GROUPS.iter().flat_map(|g| g.1);
            known.position(|n| *n == s.name).unwrap_or(usize::MAX)
        };
        let mut skills: Vec<&SkillInfo> = self.all.iter().collect();
        skills.sort_by_key(|s| place(s));
        (skills.iter().map(|s| (&*s.name, &*s.about)))
            .chain(self.tools.iter().map(|t| (&*t.name, &*t.about)))
            .collect()
    }

    /// The names and summaries that have the words of `find`.
    fn matches(&self, find: &str) -> Vec<(&str, &str)> {
        let find = loose(find);
        let mut all = self.lines();
        all.retain(|(name, about)| loose(name).contains(&find) || loose(about).contains(&find));
        all
    }

    /// Those whose name or summary has `find`, read as loosely as the search across the store reads.
    pub fn items(&self, find: &str) -> Vec<Item> {
        (self.matches(find).into_iter())
            .map(|(name, _)| Item {
                id: name.to_owned(),
                name: name.to_owned(),
                note: if TO_TEAMS.contains(&name) {
                    t("kho.sk_teams").to_owned()
                } else {
                    String::new()
                },
                inner: false,
                branch: self.group(name).to_owned(),
                twig: None,
            })
            .collect()
    }
}

/// `found` with the skills this machine has for the same words: the store knows nothing of them.
pub(crate) fn with_skills(mut found: Found, skills: Option<&Skills>, words: &str) -> Found {
    let all = skills.map_or(vec![], |s| s.matches(words));
    if all.is_empty() {
        return found;
    }
    let row = |(name, about): &(&str, &str)| FoundRow {
        ma_id: String::new(),
        ten: (*name).to_owned(),
        khop: (*about).to_owned(),
    };
    let so = all.len() as u64;
    found.tong += so;
    found.muc.push(FoundPart {
        nhan: t("kho.part_skills").to_owned(),
        bang: vec![FoundTable {
            bang: SKILLS.to_owned(),
            nhan: t("kho.part_skills").to_owned(),
            so,
            // As many as the store sends of a table.
            dong: all.iter().take(3).map(row).collect(),
        }],
    });
    found
}

/// Reads the skills when the screen opens and each time a person comes to their section.
pub(crate) fn use_skills(here: bool) -> Signal<Option<Skills>> {
    let mut out: Signal<Option<Skills>> = use_signal(|| None);
    let env = try_use_context::<Env>();
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let manager = try_use_context::<Arc<PluginManager>>();
    use_effect(use_reactive!(|here| {
        if !here && out.peek().is_some() {
            return;
        }
        let Some(dir) = env.as_ref().map(|e| e.skills_dir.clone()) else {
            return out.set(Some(Skills::default()));
        };
        let infos = manager.as_ref().map(|m| m.infos()).unwrap_or_default();
        // A plugin that is off has no tools the AI could call.
        let tools = (infos.iter().filter(|i| i.id == PLUGIN))
            .flat_map(|i| &i.tools)
            .filter_map(|name| tool::get(&ctx, name))
            .map(|d| Tool {
                name: d.name.clone(),
                about: d.description.clone(),
                level: d.level,
            })
            .collect();
        spawn(async move {
            let from = dir.clone();
            let all = tokio::task::spawn_blocking(move || read_all(&from, is_ours)).await;
            let next = Skills {
                dir,
                all: all.unwrap_or_default(),
                tools,
            };
            if out.peek().as_ref() != Some(&next) {
                out.set(Some(next));
            }
        });
    }));
    out
}

fn is_ours(name: &str) -> bool {
    name.starts_with("ohta-") || GROUPS.iter().any(|g| g.1.contains(&name))
}

/// The record of a skill or of a tool.
#[component]
pub(crate) fn SkillRecord(name: String, facts: Facts, on_go: Callback<Go>) -> Element {
    let desk = try_use_context::<Desk>();
    // The file the link that led here named; none is the summary.
    let mut page: Signal<Option<String>> = use_signal(|| {
        let mut next = desk?.page;
        let file = next.peek().clone()?;
        next.set(None);
        Some(file)
    });
    let skills = facts.skills.clone().unwrap_or_default();
    let (dir, whose) = (skills.dir.clone(), name.clone());
    let text = use_memo(move || read_doc(&dir, &whose, page.read().as_ref()?));
    let (all, at) = (skills.all.clone(), name.clone());
    let to = use_callback(move |words: String| {
        let file = page.peek().clone()?;
        leads_to(&all, &at, &file, &words)
    });
    let knows = use_callback(move |words: String| to.call(words).is_some());
    let here = name.clone();
    let open = use_callback(move |words: String| match to.call(words) {
        Some((skill, file)) if skill == here => {
            page.set(Some(file));
            focus("#kho-ho-so-ten");
        }
        Some((skill, file)) => {
            if let Some(mut next) = desk.map(|d| d.page) {
                next.set(Some(file));
            }
            on_go.call(record_of(skill));
        }
        None => {}
    });
    let group = skills.group(&name);
    let title = rsx! {
        header {
            h2 { id: "kho-ho-so-ten", tabindex: "-1", {name.clone()} }
        }
    };
    let dl = |rows: Vec<(&'static str, String)>| {
        facts_of(
            (rows.into_iter())
                .map(|(k, v)| (t(k).to_owned(), v))
                .collect(),
        )
    };
    if let Some(tool) = skills.tools.iter().find(|t| t.name == name) {
        let kind = match tool.level {
            ToolLevel::Read => "kho.sk_read",
            ToolLevel::Undoable => "kho.sk_undoable",
            ToolLevel::Irreversible => "kho.sk_asks",
        };
        return rsx! {
            {title}
            {dl(vec![
                ("kho.sk_does", tool.about.clone()),
                ("kho.sk_kind", t(kind).to_owned()),
                ("kho.sk_where", t("kho.sk_in_plugin").to_owned()),
            ])}
        };
    }
    let Some(skill) = skills.all.iter().find(|s| s.name == name) else {
        return rsx! {
            {title}
            {nothing(t("kho.list_none"))}
        };
    };
    let now = page();
    let tabs = std::iter::once(None).chain(skill.docs.iter().cloned().map(Some));
    let bar = rsx! {
        div { class: "flex flex-wrap gap-2", role: "group", "aria-label": t("kho.sk_read_docs"),
            for (i, file) in tabs.enumerate() {
                button {
                    key: "{i}",
                    class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                    r#type: "button",
                    "data-role": if i == 1 { "kho-sk-dau" },
                    "aria-pressed": (file == now).to_string(),
                    onclick: {
                        let file = file.clone();
                        move |_| page.set(file.clone())
                    },
                    {file.clone().unwrap_or_else(|| t("kho.sk_summary").to_owned())}
                }
            }
        }
    };
    if now.is_some() {
        let same = match skill.same {
            Some(true) => t("kho.sk_copy_same"),
            Some(false) => t("kho.sk_copy_differs"),
            None => "",
        };
        let about = [t("kho.sk_copy"), same, t("kho.sk_only_seen")];
        let about: Vec<&str> = about.into_iter().filter(|s| !s.is_empty()).collect();
        return rsx! {
            {title}
            {bar}
            p { class: NOTE, {about.join(" ")} }
            match text() {
                Some(text) => rsx! { Doc { text: body(&text).to_owned(), knows, go: open } },
                None => rsx! { p { class: "text-[var(--err)]", {t("kho.sk_unread")} } },
            }
        };
    }
    let is = |name: &str| skills.all.iter().any(|s| s.name == name);
    let to_skill = |name: &str| link(name.to_owned(), record_of(name.to_owned()), on_go);
    let teams = if TO_TEAMS.contains(&&*name) {
        "kho.sk_teams_yes"
    } else {
        "kho.sk_teams_no"
    };
    let same = match skill.same {
        Some(true) => "kho.sk_same",
        Some(false) => "kho.sk_differs",
        None => "kho.sk_no_source",
    };
    let files = if skill.files.is_empty() {
        t("kho.sk_beside_none").to_owned()
    } else {
        skill.files.join(", ")
    };
    let calls = skill.calls();
    rsx! {
        {title}
        {bar}
        {dl(vec![
            ("kho.sk_does", skill.about.clone()),
            ("kho.sk_group", group.to_owned()),
            ("kho.sk_writes", t(teams).to_owned()),
        ])}
        if !skill.when.is_empty() {
            {part(t("kho.sk_calls"), None, rsx! {
                if calls.is_empty() {
                    p { {skill.when.clone()} }
                } else {
                    ul { class: "list-disc space-y-1 pl-5",
                        for (i, call) in calls.iter().enumerate() {
                            li { key: "{i}", {*call} }
                        }
                    }
                }
            })}
        }
        if name == LAMDON {
            {part(t("kho.sk_steps_title"), None, rsx! {
                ol { class: "list-decimal space-y-1 pl-5",
                    for (step, by) in STEPS {
                        li { key: "{step}",
                            {t(step)}
                            if is(by) {
                                ": "
                                {to_skill(by)}
                            }
                        }
                    }
                }
                {nothing(t("kho.sk_steps_end"))}
            })}
        }
        {part(t("kho.sk_uses"), None, uses(skill, &facts, on_go))}
        if !skill.mentions.is_empty() {
            {part(t("kho.sk_mentions"), None, rsx! {
                div { class: "flex flex-wrap gap-x-4 gap-y-1",
                    for other in &skill.mentions {
                        span { key: "{other}", {to_skill(other)} }
                    }
                }
            })}
        }
        {part(t("kho.sk_files"), None, dl(vec![
            ("kho.sk_source", format!("OHTA_TOOL\\.claude\\skills\\{name}")),
            ("kho.sk_beside", files),
            ("kho.sk_installed", t(same).to_owned()),
        ]))}
    }
}

fn record_of(name: String) -> Go {
    (Place::new(Sec::Skills, Spot::Main), Some(name))
}

/// What a skill does with the store now, and what it is planned to look up.
fn uses(skill: &SkillInfo, facts: &Facts, on_go: Callback<Go>) -> Element {
    let looks = LOOKS.iter().find(|l| l.0 == skill.name);
    let now = match (skill.name.as_str(), skill.looks_up, looks) {
        (CHECK, _, _) => "kho.sk_uses_check",
        (_, false, _) => "kho.sk_uses_none",
        (_, true, None) => "kho.sk_uses_some",
        (_, true, Some(_)) => "",
    };
    let laws = Sheet::Data("luat".to_owned());
    rsx! {
        if !now.is_empty() {
            p { {t(now)} }
        }
        if let Some((_, words, sections)) = looks {
            p {
                {t(if skill.looks_up { "kho.sk_uses_now" } else { "kho.sk_uses_later" })}
                " "
                {t(words)}
                "."
            }
            div { class: "flex flex-wrap gap-x-4 gap-y-1",
                for sec in sections.iter().copied() {
                    if sec == Sec::Levels {
                        span { {link(sheet_title(&laws, facts), (Place::new(sec, Spot::Sheet(laws.clone())), None), on_go)} }
                    } else {
                        span { {link(sec.title().to_owned(), (Place::new(sec, Spot::Main), None), on_go)} }
                    }
                }
            }
            if !skill.looks_up {
                {nothing(t("kho.sk_later"))}
            }
        }
    }
}

/// The skills that look things up in this section.
pub(crate) fn looked_up_by(sec: Sec, facts: &Facts, on_go: Callback<Go>) -> Element {
    let all: Vec<&SkillInfo> = (facts.skills.iter().flat_map(|s| &s.all))
        .filter(|s| (LOOKS.iter()).any(|(name, _, at)| s.name == *name && at.contains(&sec)))
        .collect();
    if all.is_empty() {
        return rsx! {};
    }
    let every = all.iter().all(|s| s.looks_up);
    let title = if every {
        "kho.sk_looks"
    } else {
        "kho.sk_will_look"
    };
    part(
        t(title),
        None,
        rsx! {
            div { class: "flex flex-wrap gap-x-4 gap-y-1",
                for s in all {
                    span { key: "{s.name}", {link(s.name.clone(), record_of(s.name.clone()), on_go)} }
                }
            }
            if !every {
                {nothing(t("kho.sk_later"))}
            }
        },
    )
}

/// The skills as a table.
#[component]
pub(crate) fn SkillTable(
    place: Place,
    facts: Facts,
    /// What its search starts with.
    start: String,
    on_go: Callback<Go>,
    children: Element,
) -> Element {
    let mut find = use_signal(|| start);
    let skills = facts.skills.clone().unwrap_or_default();
    let rows: Vec<Vec<Element>> = (skills.items(&find.read()).iter())
        .filter(|i| i.is_in(&place.spot))
        .map(|i| {
            let info = skills.all.iter().find(|s| s.name == i.id);
            let calls = info.map_or(vec![], SkillInfo::calls).join("; ");
            let about = skills.lines().into_iter().find(|l| l.0 == i.id);
            let about = about.map_or(String::new(), |l| l.1.to_owned());
            vec![
                link(i.name.clone(), record_of(i.id.clone()), on_go),
                rsx! { {i.branch.clone()} },
                rsx! { {about} },
                rsx! { {calls} },
            ]
        })
        .collect();
    rsx! {
        div { class: "flex min-h-0 min-w-0 flex-1 flex-col gap-3",
            {children}
            input {
                class: BOX,
                r#type: "search",
                "data-role": "kho-sk-tim",
                "aria-label": format!("{} {}", t("kho.find_in"), t("kho.part_skills")),
                placeholder: format!("{} {}", t("kho.find_in"), t("kho.part_skills")),
                value: "{find}",
                oninput: move |e| find.set(e.value()),
            }
            div { id: "kho-khung", class: "kt-sk min-h-0 flex-1 overflow-auto", role: "group", tabindex: "-1", "aria-label": t("kho.part_skills"),
                if facts.skills.is_none() {
                    {nothing(t("plugintab.loading"))}
                } else if skills.all.is_empty() && skills.tools.is_empty() {
                    {nothing(t("kho.sk_none"))}
                } else if rows.is_empty() {
                    {nothing(t("kho.list_no_match"))}
                } else {
                    {grid(head(&["kho.part_skills", "kho.sk_group", "kho.sk_does", "kho.sk_c_call"]), rows)}
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::hands::Page;
    use crate::plugin_kho::KhoScreen;
    use crate::plugin_kho_muc::tests::{data, kho};
    use crate::plugin_kho_muc::{Nav, branches, items, total};
    use std::cell::RefCell;
    use std::fs;
    use std::path::Path;

    /// Check 28: a tag, code, a picture of another place and paths that leave the skill.
    const ODD: &str = r#"---
name: ohta-doc
description: Đọc thử một đơn. Dùng khi người dùng bảo "đọc thử".
---

# Bài thử

<img src=x onerror="document.title='chay'"> và <script>alert(1)</script>

![Ảnh ngoài](https://vi-du.test/a.png) rồi [trang ngoài](https://vi-du.test/b)

[ra ngoài](../../bi-mat.md), [tệp máy](file:///C:/bi-mat.txt), [skill lạ](../khac/SKILL.md)

```sh
rm -rf thu
```

| Cột | Nghĩa |
|---|---|
| **a** | dùng `ohta-ve` |
| b \| c | <b>chữ</b> |

## Một
1. Đọc
   - ý nhỏ
2. Ghi
## Hai
> nhắc lại
## Ba
Xem [bài thêm](con/them.md).
"#;

    thread_local! {
        static AT: RefCell<(Skills, &'static str)> = RefCell::default();
        static WENT: RefCell<Vec<Option<String>>> = RefCell::default();
    }

    fn put(dir: &Path, file: &str, text: &str) {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn some_skills() -> (tempfile::TempDir, Skills) {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("skills");
        put(&dir, "ohta-doc/SKILL.md", ODD);
        put(
            &dir,
            "ohta-doc/con/them.md",
            "# Bài thêm\nVề [đầu](../SKILL.md).",
        );
        put(&dir, "ohta-doc/doc.py", "print(1)");
        put(
            &dir,
            "ohta-ve/SKILL.md",
            "---\ndescription: Vẽ thử.\n---\nVẽ.",
        );
        put(
            &dir,
            "ohta-lamdon/SKILL.md",
            "---\ndescription: Làm thử từ đầu. Dùng khi có đơn thử.\n---\nGọi ohta-doc, dùng tra_kho.py.",
        );
        put(
            &dir,
            "ohta-moi/SKILL.md",
            "---\ndescription: Chưa xếp.\n---\n",
        );
        put(&dir, "khac/SKILL.md", "Của việc khác");
        put(d.path(), "bi-mat.md", "bí mật ngoài");
        let tools = vec![Tool {
            name: "ohta_thu".into(),
            about: "Xem thử một tệp.".into(),
            level: ToolLevel::Read,
        }];
        let all = read_all(&dir, is_ours);
        (d, Skills { dir, all, tools })
    }

    fn facts() -> Facts {
        let mut f = Facts::read(&data());
        f.skills = Some(AT.with_borrow(|a| a.0.clone()));
        f
    }

    fn record(skills: &Skills, name: &'static str) -> Page {
        AT.set((skills.clone(), name));
        WENT.take();
        Page::new(|| {
            use_context_provider(|| Desk::new(String::new()));
            let on_go = use_callback(|(_, id): Go| WENT.with_borrow_mut(|w| w.push(id)));
            rsx! { SkillRecord { name: AT.with_borrow(|a| a.1), facts: facts(), on_go } }
        })
    }

    #[test]
    fn the_tree_and_the_list_have_the_groups_in_the_order_of_the_work() {
        let (_d, skills) = some_skills();
        AT.set((skills, ""));
        let (kho, facts) = (kho(), facts());
        let all = items(Sec::Skills, &kho, &facts, "");
        let got: Vec<_> = all.iter().map(|i| (&*i.name, &*i.note)).collect();
        let teams = t("kho.sk_teams");
        assert_eq!(
            got,
            [
                ("ohta-lamdon", teams),
                ("ohta-doc", ""),
                ("ohta-ve", ""),
                ("ohta-moi", ""),
                ("ohta_thu", "")
            ]
        );
        let tree = branches(Sec::Skills, &all, &facts);
        let got: Vec<_> = tree.iter().map(|b| (&*b.name, b.count)).collect();
        assert_eq!(
            got,
            [
                ("Làm đơn theo bước", 3),
                ("Skill OHTA khác", 1),
                ("Công cụ của plugin OHTA", 1)
            ]
        );
        assert_eq!(total(Sec::Skills, &kho, &facts), Some(5));
        // A search reads the name and the summary, marks or not, never the text of the skill.
        let names = |find: &str| -> Vec<String> {
            let all = items(Sec::Skills, &kho, &facts, find);
            all.into_iter().map(|i| i.name).collect()
        };
        assert_eq!(names("doc thu"), ["ohta-doc"]);
        assert_eq!(names("OHTA VE"), ["ohta-ve"]);
        assert!(names("alert").is_empty());
        let mut dom = VirtualDom::new(|| {
            let on_go = use_callback(|_: Place| {});
            rsx! { Nav { place: Place::new(Sec::Skills, Spot::Main), kho: kho_of(), facts: super::tests::facts(), on_go } }
        });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        assert!(h.contains("Công cụ của plugin OHTA</span>"), "{h}");
        // Skills are none of the four levels.
        assert!(!h.contains("Cấp 1"), "{h}");
    }

    fn kho_of() -> ahw_core::plugin_kho::Kho {
        kho()
    }

    #[test]
    fn a_skill_says_what_it_does_what_to_type_and_what_it_looks_up() {
        let (_d, skills) = some_skills();
        let h = record(&skills, "ohta-doc").html();
        assert_controls_named(&h);
        for words in [
            "id=\"kho-ho-so-ten\"",
            "Đọc thử một đơn.",
            "Làm đơn theo bước",
            t("kho.sk_teams_no"),
            "<li>đọc thử</li>",
            t("kho.sk_uses_none"),
            "Tên vật liệu, thuật ngữ, quy chuẩn riêng của khách",
            t("kho.sk_later"),
            "ohta-ve</button>",
            "OHTA_TOOL\\.claude\\skills\\ohta-doc",
            "con/them.md, doc.py",
            t("kho.sk_no_source"),
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains(t("kho.sk_steps_title")), "{h}");
        let mut other = skills.clone();
        other.all.iter_mut().for_each(|s| s.same = Some(false));
        let h = record(&other, "ohta-lamdon").html();
        for words in [
            t("kho.sk_steps_title"),
            t("kho.sk_teams_yes"),
            t("kho.sk_differs"),
            // No quoted words to type: when it is used.
            "Dùng khi có đơn thử.",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        let h = record(&skills, "ohta_thu").html();
        for words in ["Xem thử một tệp.", t("kho.sk_read"), t("kho.sk_in_plugin")] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains("aria-pressed"), "{h}");
    }

    /// Letters and digits only.
    fn bare(s: &str) -> String {
        s.chars().filter(|c| c.is_alphanumeric()).collect()
    }

    /// The words a person sees.
    fn seen(html: &str) -> String {
        let mut out = String::new();
        for piece in html.split('<') {
            out.push_str(piece.split_once('>').map_or(piece, |p| p.1));
        }
        for (a, b) in [
            ("&#60;", "<"),
            ("&#62;", ">"),
            ("&#34;", "\""),
            ("&#39;", "'"),
            ("&#38;", "&"),
        ] {
            out = out.replace(a, b);
        }
        out
    }

    /// The words of a line: not the number of a line of a list, nor where a link leads.
    fn pieces(line: &str) -> Vec<String> {
        let line = line.trim_start_matches([' ', '>', '-', '*']);
        let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let line = digits.strip_prefix(". ").unwrap_or(line);
        (line.split("](").enumerate())
            .map(|(i, s)| match s.split_once(')') {
                Some((_, rest)) if i > 0 => bare(rest),
                _ => bare(s),
            })
            .collect()
    }

    /// The lines of `text` whose words are not all among those that are seen.
    fn lost(text: &str, html: &str) -> Vec<String> {
        let seen = bare(&seen(html));
        (text.lines())
            .filter(|l| !l.trim_start().starts_with("```"))
            .filter(|l| !pieces(l).iter().all(|w| seen.contains(w.as_str())))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn check_28_a_file_of_a_skill_is_only_words() {
        let (_d, skills) = some_skills();
        let mut page = record(&skills, "ohta-doc");
        page.press("kho-sk-dau");
        let h = page.html();
        assert_controls_named(&h);
        assert!(
            lost(body(ODD), &h).is_empty(),
            "{:?} {h}",
            lost(body(ODD), &h)
        );
        for no in [
            "<img", "<script", "<a ", "<iframe", " src=\"", " href=\"", "<b>",
        ] {
            assert!(!h.contains(no), "{no}: {h}");
        }
        let words = seen(&h);
        for yes in [
            "<img src=x onerror=\"document.title='chay'\">",
            "<script>alert(1)</script>",
            "https://vi-du.test/a.png",
            "https://vi-du.test/b",
            "../../bi-mat.md",
            "rm -rf thu",
            "b | c",
            "<b>chữ</b>",
            t("kho.sk_copy"),
        ] {
            assert!(words.contains(yes), "{yes}: {words}");
        }
        // Three headings: a table of contents. Two things to press in the text: the other skill, and
        // the file in the folder of this one.
        assert!(words.contains("Mục lục (3)"), "{words}");
        assert_eq!(h.matches("data-role=\"md-tep\"").count(), 2, "{h}");
        assert!(!h.contains("bí mật ngoài"));
        // The last of them opens here, and nothing else moved.
        page.press("md-tep");
        let h = page.html();
        assert!(h.contains("Bài thêm</"), "{h}");
        assert!(WENT.with_borrow(Vec::is_empty));
        page.press("md-tep");
        assert!(page.html().contains("Bài thử"));
    }

    #[test]
    fn the_name_of_another_skill_opens_its_file() {
        let (_d, skills) = some_skills();
        fs::write(skills.dir.join("ohta-ve/SKILL.md"), "Trước đó: `ohta-doc`.").unwrap();
        let mut page = record(&skills, "ohta-ve");
        page.press("kho-sk-dau");
        page.press("md-tep");
        assert_eq!(WENT.take(), [Some("ohta-doc".to_owned())]);
        // A file that went away since the list was read.
        fs::remove_file(skills.dir.join("ohta-ve/SKILL.md")).unwrap();
        let mut page = record(&skills, "ohta-ve");
        page.press("kho-sk-dau");
        assert!(page.html().contains(t("kho.sk_unread")));
    }

    #[test]
    fn a_machine_without_the_skills_says_so_and_the_rest_works() {
        let mut page = Page::new(|| {
            rsx! { KhoScreen { title: "Kho", kho: kho_of(), lost: None, run: |_| {}, on_retry: |()| {}, disabled: false } }
        });
        page.press("kho-tab-sk");
        let h = page.html();
        assert_controls_named(&h);
        assert!(h.contains("Máy này chưa cài skill OHTA"), "{h}");
        page.press("kho-tab-vl");
        assert!(page.html().contains("SUS304 2B"));
    }

    #[test]
    fn the_search_across_the_store_finds_the_skills_too() {
        let (_d, skills) = some_skills();
        let found = Found {
            tong: 2,
            muc: vec![FoundPart::default()],
        };
        let got = with_skills(found.clone(), Some(&skills), "thu");
        assert_eq!((got.tong, got.muc.len()), (6, 2));
        let b = &got.muc[1].bang[0];
        assert_eq!((&*b.bang, &*b.nhan, b.so), (SKILLS, "Skill OHTA", 4));
        let names: Vec<_> = b.dong.iter().map(|r| &*r.ten).collect();
        assert_eq!(names, ["ohta-lamdon", "ohta-doc", "ohta-ve"]);
        assert_eq!(b.dong[1].khop, "Đọc thử một đơn.");
        assert_eq!(with_skills(found.clone(), Some(&skills), "khong co"), found);
        assert_eq!(with_skills(found.clone(), None, "thu"), found);
    }

    #[test]
    fn the_table_starts_with_the_words_it_was_opened_with() {
        let (_d, skills) = some_skills();
        AT.set((skills, ""));
        let mut dom = VirtualDom::new(|| {
            let mut place = Place::new(Sec::Skills, Spot::Main);
            place.as_table = true;
            rsx! { SkillTable { place, facts: super::tests::facts(), start: "doc thu", on_go: |_| {}, h2 { "Đầu" } } }
        });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        for words in ["<h2>Đầu</h2>", "Gõ câu", "ohta-doc</button>", "đọc thử"] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains("ohta-ve"), "{h}");
    }

    #[test]
    fn a_record_of_the_store_names_the_skills_that_look_it_up() {
        let (_d, skills) = some_skills();
        AT.set((skills, ""));
        let mut dom = VirtualDom::new(|| {
            let on_go = use_callback(|_: Go| {});
            rsx! {
                {looked_up_by(Sec::Dies, &super::tests::facts(), on_go)}
                hr {}
                {looked_up_by(Sec::Works, &super::tests::facts(), on_go)}
            }
        });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        let (dies, works) = h.split_once("<hr").unwrap();
        for words in [t("kho.sk_will_look"), "ohta-ve</button>", t("kho.sk_later")] {
            assert!(dies.contains(words), "{words}: {h}");
        }
        assert!(!works.contains("<section"), "{h}");
    }

    /// Check 28 on the skills this machine really has: every line of every file is on the page. Only
    /// names of files and counts are printed.
    #[test]
    #[ignore = "reads the skills installed on this machine"]
    fn check_28_every_file_of_the_installed_skills_is_shown_whole() {
        let dir = crate::quy_trinh::skills_dir();
        let skills = Skills {
            all: read_all(&dir, is_ours),
            dir,
            tools: vec![],
        };
        fn app() -> Element {
            let (knows, go) = (use_callback(|_| false), use_callback(|_| {}));
            rsx! { Doc { text: AT.with_borrow(|a| a.1), knows, go } }
        }
        let mut bad = 0;
        for s in &skills.all {
            for file in &s.docs {
                let text = read_doc(&skills.dir, &s.name, file).unwrap();
                let words = body(&text);
                AT.set((
                    Skills::default(),
                    Box::leak(words.to_owned().into_boxed_str()),
                ));
                let mut dom = VirtualDom::new(app);
                dom.rebuild_in_place();
                let lost = lost(words, &dioxus_ssr::render(&dom)).len();
                println!(
                    "{} {file}: {} lines, {lost} lost",
                    s.name,
                    text.lines().count()
                );
                bad += lost;
            }
        }
        println!("{} skills", skills.all.len());
        assert_eq!(bad, 0);
    }
}
