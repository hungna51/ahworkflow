//! The "Trợ lý" page of Settings (the answer language, the step limit, Claude Code) and the
//! "Skill và công cụ" page (the skills and the level of each tool). What they save goes to
//! `assistant/settings.json`. See `g5d1-plan.md` section 4 and G29.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use ahw_core::ai::skill::{self, MAX_BYTES};
use ahw_core::ai::tool::{self, ToolLevel};
use ahw_core::assistant::muc_tieu::MAX_TURNS;
use ahw_core::assistant::tools::{always_asks, panel_levels};
use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::assistant::{MAX_LEARN, MAX_STEPS, MAX_WARM_CHATS, MAX_WARM_HOURS};
use ahw_core::context::Context;
use ahw_core::plugin_kho::loose;
use ahw_core::settings::Settings;
use dioxus::prelude::*;

use crate::assistant::{AssistantCtx, ClaudeStatus};
use crate::settings::Edit;
use crate::settings_ui::{BUTTON, FIELD, Line, NumberLine, Part, Saved, Switch, Undo, named, say};
use crate::strings::t;

/// One change the user made on the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Language(String),
    Steps(u32),
    Skill(String, bool),
    Level(String, Level),
    WarmHours(u32),
    WarmMax(u32),
    Learn(bool),
    LearnMax(u32),
    GoalTurns(u32),
}

/// Saves `change` to `assistant/settings.json` under `data_dir`. The error is ready to show.
pub fn apply(data_dir: &Path, change: Change) -> Result<(), String> {
    let mut s = AssistantSettings::load(data_dir).map_err(|e| e.to_string())?;
    match change {
        Change::Language(l) => s.language = if l == "user" { l } else { "vi".to_owned() },
        Change::Steps(n) => s.max_steps = n.clamp(1, MAX_STEPS),
        Change::Skill(name, on) => {
            s.skills.retain(|k| *k != name);
            if on {
                s.skills.push(name);
                s.skills.sort();
            }
        }
        Change::WarmHours(n) => s.warm_hours = n.clamp(1, MAX_WARM_HOURS),
        Change::WarmMax(n) => s.warm_max = n.min(MAX_WARM_CHATS),
        Change::Learn(on) => s.learn = on,
        Change::LearnMax(n) => s.learn_max = n.clamp(1, MAX_LEARN),
        Change::GoalTurns(n) => s.goal_turns = n.clamp(1, MAX_TURNS),
        Change::Level(tool, level) => {
            return AssistantSettings::set_level(data_dir, &tool, level).map_err(|e| e.to_string());
        }
    }
    s.save(data_dir).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillRow {
    pub name: String,
    /// What its `SKILL.md` says it is for.
    pub description: String,
    pub on: bool,
    pub too_big: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolRow {
    pub name: String,
    pub description: String,
    pub level: Level,
    /// The tool always asks first and its level cannot be changed.
    pub locked: bool,
}

/// Everything the page shows.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub settings: AssistantSettings,
    pub skills: Vec<SkillRow>,
    pub tools: Vec<ToolRow>,
    pub error: Option<String>,
    /// Whether Claude Code is on this machine; `None` while it is looked for.
    pub claude: Option<ClaudeStatus>,
    /// Lessons that wait for the user.
    pub lessons: usize,
}

/// The skill folders under `assistant/skills/`, those with a `SKILL.md`.
fn skills(dir: &Path, on: &[String]) -> Vec<SkillRow> {
    let mut rows: Vec<SkillRow> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let file = e.path().join("SKILL.md");
            let size = std::fs::metadata(&file).ok()?.len();
            let name = e.file_name().into_string().ok()?;
            Some(SkillRow {
                description: std::fs::read_to_string(&file)
                    .ok()
                    .and_then(|text| skill::description(&text))
                    .unwrap_or_default(),
                on: on.contains(&name),
                too_big: size > MAX_BYTES as u64,
                name,
            })
        })
        .collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    rows
}

/// Reads the page's data from the data folder.
pub fn load(data_dir: &Path, ctx: &Context, error: Option<String>) -> View {
    let settings = AssistantSettings::load(data_dir).unwrap_or_default();
    // A plugin tool that is off is not registered, so it is not listed. One that asks
    // (`irreversible`, or no level) cannot be lowered, as in `Tools::level`.
    let plugin = tool::names(ctx)
        .into_iter()
        .filter_map(|n| tool::get(ctx, &n))
        .map(|d| {
            let (base, locked) = match d.level {
                ToolLevel::Read => (Level::Read, false),
                ToolLevel::Undoable => (Level::Undoable, false),
                ToolLevel::Irreversible => (Level::Ask, true),
            };
            (d.name.clone(), d.description.clone(), base, locked)
        });
    let tools = panel_levels()
        .into_iter()
        .map(|(n, d, base)| (n.to_owned(), d.to_owned(), base, always_asks(n)))
        .chain(plugin)
        .map(|(name, description, base, locked)| {
            let level = if locked {
                Level::Ask
            } else {
                settings.levels.get(&name).copied().unwrap_or(base)
            };
            ToolRow {
                name,
                description,
                level,
                locked,
            }
        })
        .collect();
    View {
        skills: skills(&data_dir.join("assistant").join("skills"), &settings.skills),
        settings,
        tools,
        error,
        claude: None,
        lessons: ahw_core::bai_hoc::Book::load(data_dir).map_or(0, |b| b.waiting.len()),
    }
}

fn level_name(level: Level) -> &'static str {
    match level {
        Level::Read => "read",
        Level::Direct => "direct",
        Level::Undoable => "undoable",
        Level::Ask => "ask",
    }
}

fn level_label(level: Level) -> &'static str {
    match level {
        Level::Read => t("asp.lv_read"),
        Level::Direct => t("asp.lv_direct"),
        Level::Undoable => t("asp.lv_undoable"),
        Level::Ask => t("asp.lv_ask"),
    }
}

fn parse_level(v: &str) -> Option<Level> {
    [Level::Read, Level::Direct, Level::Undoable, Level::Ask]
        .into_iter()
        .find(|l| level_name(*l) == v)
}

/// Puts back the settings from before a change, unless something changed them since.
fn back(data_dir: &Path, before: AssistantSettings) -> Option<Undo> {
    let after = AssistantSettings::load(data_dir).ok()?;
    let dir = data_dir.to_owned();
    Some(Rc::new(move || {
        let now = AssistantSettings::load(&dir).map_err(|e| e.to_string())?;
        if now != after {
            return Err(t("settings.changed_since").to_owned());
        }
        before.save(&dir).map_err(|e| e.to_string())
    }))
}

/// Saves a change, says so with its undo, or gives the error to show.
fn save(data_dir: &Path, change: Change, saved: Option<Saved>) -> Option<String> {
    let before = AssistantSettings::load(data_dir).ok();
    match apply(data_dir, change) {
        Ok(()) => {
            let undo = before.and_then(|b| back(data_dir, b));
            say(saved, t("settings.saved"), undo);
            None
        }
        Err(e) => Some(e),
    }
}

fn error_line(error: &Option<String>) -> Element {
    rsx! {
        if let Some(e) = error {
            p { class: "cd-err", role: "alert", "data-role": "asp-error", {t("asp.error")} ": {e}" }
        }
    }
}

fn claude_state(status: &Option<ClaudeStatus>) -> (&'static str, String) {
    match status {
        None => ("--text-muted", t("assistant.cc_checking").to_owned()),
        Some(ClaudeStatus::Ready { version, .. }) => (
            "--ok",
            t("assistant.cc_found").replace("{version}", version),
        ),
        Some(ClaudeStatus::Old { version }) => (
            "--warn",
            t("assistant.cc_old").replace("{version}", version),
        ),
        Some(ClaudeStatus::Missing) => ("--text-muted", t("assistant.cc_not_found").to_owned()),
    }
}

#[component]
pub fn AssistantForm(
    view: View,
    /// Most conversations of workflow blocks kept warm; it lives in the settings of the app.
    keepwarm: u32,
    on_change: EventHandler<Change>,
    on_keepwarm: EventHandler<u32>,
    on_check: EventHandler<()>,
    #[props(default)] on_lessons: EventHandler<()>,
) -> Element {
    let s = view.settings.clone();
    let (colour, claude) = claude_state(&view.claude);
    rsx! {
        {error_line(&view.error)}
        Part { title: t("asp.answers"),
            Line { id: "language", name: t("asp.language"), stack: true,
                select {
                    class: FIELD,
                    "aria-labelledby": named("language"),
                    "data-role": "asp-language",
                    onchange: move |e| on_change.call(Change::Language(e.value())),
                    option { value: "vi", selected: s.language != "user", {t("asp.lang_vi")} }
                    option { value: "user", selected: s.language == "user", {t("asp.lang_user")} }
                }
            }
            NumberLine { id: "steps", name: t("asp.steps"), note: t("asp.steps_note"), value: s.max_steps, min: 1, max: Some(MAX_STEPS), role: "asp-steps",
                on_change: move |n| on_change.call(Change::Steps(n)),
            }
            NumberLine { id: "goal-turns", name: t("asp.goal_turns"), note: t("asp.goal_turns_hint"), value: s.goal_turns, min: 1, max: Some(MAX_TURNS), role: "asp-goal-turns",
                on_change: move |n| on_change.call(Change::GoalTurns(n)),
            }
        }
        Part { title: t("asp.learn"), note: t("asp.learn_about"), role: "asp-learn",
            Line { id: "learn", name: t("asp.learn_on"),
                Switch { on: s.learn, row: "learn", role: "asp-learn-on",
                    on_change: move |on| on_change.call(Change::Learn(on)),
                }
            }
            NumberLine { id: "learn-max", name: t("asp.learn_max"), note: t("asp.learn_max_hint"), value: s.learn_max, min: 1, max: Some(MAX_LEARN), role: "asp-learn-max",
                on_change: move |n| on_change.call(Change::LearnMax(n)),
            }
            Line { id: "lessons", name: t("asp.learn_waiting"), note: t("asp.learn_count").replace("{n}", &view.lessons.to_string()),
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "asp-learn-see",
                    "aria-label": "{t(\"asp.learn_see\")} {t(\"asp.learn_waiting\")}",
                    onclick: move |_| on_lessons.call(()),
                    {t("asp.learn_see")}
                }
            }
        }
        Part { title: t("asp.cc"), role: "asp-claude",
            Line { id: "claude", name: t("asp.cc_here"), note: t("asp.cc_here_hint"), stack: true,
                span { class: "cd-state", style: "--c: var({colour})", role: "status", {claude} }
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "asp-claude-check",
                    onclick: move |_| on_check.call(()),
                    {t("assistant.cc_recheck")}
                }
            }
        }
        Part { title: t("asp.warm"), note: t("asp.warm_about"),
            NumberLine { id: "warm-max", name: t("asp.warm_max"), note: t("asp.warm_max_note"), value: s.warm_max, min: 0, max: Some(MAX_WARM_CHATS), role: "asp-warm-max",
                on_change: move |n| on_change.call(Change::WarmMax(n)),
            }
            NumberLine { id: "warm-hours", name: t("asp.warm_hours"), note: t("asp.warm_hours_note"), value: s.warm_hours, min: 1, max: Some(MAX_WARM_HOURS), role: "asp-warm-hours",
                on_change: move |n| on_change.call(Change::WarmHours(n)),
            }
            NumberLine { id: "keepwarm", name: t("settings.keepwarm_max"), note: t("settings.keepwarm_note"), value: keepwarm, min: 1, max: None, role: "keepwarm-max-input",
                on_change: move |n| on_keepwarm.call(n),
            }
        }
    }
}

/// The skills of the assistant and what each of its tools may do.
#[component]
pub fn SkillsForm(
    view: View,
    on_change: EventHandler<Change>,
    on_open_skills: EventHandler<()>,
) -> Element {
    let mut word = use_signal(String::new);
    let mut only = use_signal(|| None::<Level>);
    let want = loose(&word.read());
    let shown: Vec<ToolRow> = (view.tools.iter())
        .filter(|r| only().is_none_or(|l| l == r.level))
        .filter(|r| loose(&format!("{} {}", r.description, r.name)).contains(&want))
        .cloned()
        .collect();
    let levels = [Level::Read, Level::Direct, Level::Undoable, Level::Ask];
    rsx! {
        {error_line(&view.error)}
        Part {
            title: t("asp.skills"),
            note: t("asp.skills_hint"),
            role: "asp-skills",
            action: rsx! {
                button {
                    class: BUTTON,
                    r#type: "button",
                    "data-role": "asp-skills-open",
                    onclick: move |_| on_open_skills.call(()),
                    {t("asp.skills_open")}
                }
            },
            div { id: "cd-r-skills",
                if view.skills.is_empty() {
                    p { class: "cd-note", {t("asp.skills_none")} }
                }
                for k in view.skills.clone() {
                    div { key: "{k.name}", class: "cd-line", "data-role": "asp-skill",
                        div {
                            div { "{k.name}" }
                            if !k.description.is_empty() {
                                p { class: "cd-note", "{k.description}" }
                            }
                            if k.too_big {
                                p { class: "cd-err", {t("asp.skill_big")} }
                            }
                        }
                        div { class: "cd-end",
                            Switch { on: k.on, label: t("asp.skill_use").replace("{name}", &k.name), role: "asp-skill-on",
                                on_change: move |on| on_change.call(Change::Skill(k.name.clone(), on)),
                            }
                        }
                    }
                }
            }
        }
        Part { title: t("asp.tools"), note: t("asp.tools_note"), role: "asp-tools",
            div { class: "cd-filter", id: "cd-r-tools",
                input {
                    class: FIELD,
                    r#type: "search",
                    placeholder: t("asp.tool_find"),
                    "aria-label": t("asp.tool_find"),
                    "data-role": "asp-tool-find",
                    value: "{word}",
                    oninput: move |e| word.set(e.value()),
                }
                select {
                    class: FIELD,
                    "aria-label": t("asp.tool_filter"),
                    "data-role": "asp-tool-filter",
                    onchange: move |e| only.set(parse_level(&e.value())),
                    option { value: "", selected: only().is_none(), {t("asp.lv_all")} }
                    for l in levels {
                        option { key: "{level_name(l)}", value: level_name(l), selected: only() == Some(l), {level_label(l)} }
                    }
                }
            }
            if shown.is_empty() {
                p { class: "cd-note", "data-role": "asp-tools-none", {t("asp.tools_none")} }
            }
            for r in shown {
                div { key: "{r.name}", class: "cd-line cd-stack", "data-role": "asp-tool",
                    div {
                        div { "{r.description}" }
                        p { class: "cd-small", "{r.name}" }
                    }
                    div { class: "cd-end",
                        if r.locked {
                            span { class: "cd-note", "data-role": "asp-locked", {t("asp.locked")} }
                        } else {
                            select {
                                class: FIELD,
                                "aria-label": "{t(\"asp.level\")} {r.name}",
                                "data-role": "asp-level",
                                onchange: {
                                    let name = r.name.clone();
                                    move |e| {
                                        if let Some(l) = parse_level(&e.value()) {
                                            on_change.call(Change::Level(name.clone(), l));
                                        }
                                    }
                                },
                                for l in levels {
                                    option { key: "{level_name(l)}", value: level_name(l), selected: l == r.level, {level_label(l)} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The page: reads the data folder, saves each change at once and reads it again.
#[component]
pub fn AssistantPage(settings: Settings, on_change: EventHandler<Edit>) -> Element {
    let data_dir: PathBuf = crate::data_dir();
    let saved = try_use_context::<Saved>();
    let mut error = use_signal(|| None::<String>);
    // Bumped after each save so the page reads the file again.
    let mut rev = use_signal(|| 0u32);
    rev();
    // The assistant changed something while the page is open.
    let _ = try_use_context::<crate::plugins_page::Rev>().map(|r| (r.0)());
    let ctx = try_use_context::<Context>().unwrap_or_default();
    // A lesson taken in the list over the page changes the count.
    let lessons = try_use_context::<crate::bai_hoc::LessonsOpen>();
    let _ = lessons.map(|l| (l.0)());
    let mut found = use_signal(|| None::<ClaudeStatus>);
    let view = View {
        claude: found(),
        ..load(&data_dir, &ctx, error())
    };
    // The check runs a program, so it happens off this thread.
    let hub = try_use_context::<AssistantCtx>().map(|c| c.assistant.claude().clone());
    let check = use_callback(move |()| {
        let Some(hub) = hub.clone() else { return };
        found.set(None);
        spawn(async move {
            found.set(tokio::task::spawn_blocking(move || hub.check()).await.ok());
        });
    });
    use_hook(|| check.call(()));
    rsx! {
        AssistantForm {
            view,
            keepwarm: settings.keepwarm_max,
            on_change: move |c| {
                error.set(save(&data_dir, c, saved));
                *rev.write() += 1;
            },
            on_keepwarm: move |n| on_change.call(Edit::KeepwarmMax(n)),
            on_check: move |()| check.call(()),
            on_lessons: move |()| {
                if let Some(crate::bai_hoc::LessonsOpen(mut open)) = lessons {
                    open.set(true);
                }
            },
        }
    }
}

/// The skills and tools page, on the same file.
#[component]
pub fn SkillsPage() -> Element {
    let data_dir: PathBuf = crate::data_dir();
    let saved = try_use_context::<Saved>();
    let mut error = use_signal(|| None::<String>);
    let mut rev = use_signal(|| 0u32);
    rev();
    let _ = try_use_context::<crate::plugins_page::Rev>().map(|r| (r.0)());
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let view = load(&data_dir, &ctx, error());
    let skills_dir = data_dir.join("assistant").join("skills");
    rsx! {
        SkillsForm {
            view,
            on_change: move |c| {
                error.set(save(&data_dir, c, saved));
                *rev.write() += 1;
            },
            on_open_skills: move |()| {
                // The folder is made first, so there is always one to open and drop skills in.
                let _ = std::fs::create_dir_all(&skills_dir);
                crate::tabs::open_folder(&skills_dir);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::unnamed_controls;
    use ahw_core::assistant::ALWAYS_ASK;
    use ahw_core::assistant::app::RETIRED;

    fn render(view: View) -> String {
        #[component]
        fn Frame(view: View) -> Element {
            rsx! {
                AssistantForm { view: view.clone(), keepwarm: 5, on_change: |_| {}, on_keepwarm: |_| {}, on_check: |_| {} }
                SkillsForm { view, on_change: |_| {}, on_open_skills: |_| {} }
            }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn data() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let skills = dir.path().join("assistant").join("skills");
        for (name, size) in [("tong-hop", 100), ("qua-lon", MAX_BYTES + 1)] {
            std::fs::create_dir_all(skills.join(name)).unwrap();
            std::fs::write(skills.join(name).join("SKILL.md"), "a".repeat(size)).unwrap();
        }
        std::fs::write(
            skills.join("tong-hop").join("SKILL.md"),
            "---\nname: tong-hop\ndescription: Gom các bản vẽ của đơn\n---\nLàm thế này.",
        )
        .unwrap();
        dir
    }

    #[test]
    fn as29_the_two_pages_show_every_control() {
        let d = data();
        let h = render(load(d.path(), &Context::new(), None));
        for role in [
            "asp-language",
            "asp-steps",
            "asp-goal-turns",
            "asp-learn-on",
            "asp-learn-max",
            "asp-learn-see",
            "asp-skills",
            "asp-skills-open",
            "asp-tools",
        ] {
            assert!(h.contains(&format!("data-role=\"{role}\"")), "{role}");
        }
        // G29: the model is chosen in the panel, and the button of the panel always shows.
        assert!(!h.contains("asp-model") && !h.contains("asp-bubble"), "{h}");
        // No switch that suggests things by itself.
        assert!(
            !h.to_lowercase().contains("gợi ý"),
            "no auto-suggest switch"
        );
        // Skills: a box each, the too-big one says so, and the folder button is there.
        assert!(h.contains("tong-hop") && h.contains("qua-lon") && h.contains("quá 20 KB"));
        assert_eq!(h.matches("data-role=\"asp-skill\"").count(), 2);
        assert!(h.contains(">Mở thư mục</button>"));
        assert!(
            h.contains("Gom các bản vẽ của đơn"),
            "what the skill is for"
        );
        // Every control has a name for a screen reader.
        assert!(
            unnamed_controls(&h).is_empty(),
            "{:?}",
            unnamed_controls(&h)
        );
        // Nothing is fixed wide: the page stacks at 375 px.
        assert!(!h.contains("width:") && !h.contains("w-[") && !h.contains("min-w-["));
    }

    #[test]
    fn as29_a_tool_that_always_asks_is_locked_with_the_reason() {
        let d = data();
        let view = load(d.path(), &Context::new(), None);
        let locked: Vec<&str> = view
            .tools
            .iter()
            .filter(|r| r.locked)
            .map(|r| r.name.as_str())
            .collect();
        // Those of the old block canvas are not on the page any more (G22, spec 21).
        for tool in (ALWAYS_ASK.iter()).filter(|t| !RETIRED.contains(t)) {
            assert!(locked.contains(tool), "{tool}");
        }
        assert!(
            view.tools
                .iter()
                .filter(|r| r.locked)
                .all(|r| r.level == Level::Ask)
        );
        let h = render(view.clone());
        assert_eq!(h.matches("data-role=\"asp-locked\"").count(), locked.len());
        assert!(h.contains(">Luôn hỏi trước</span>"));
        // G29: a locked tool has words instead of a box.
        let selects = h.matches("data-role=\"asp-level\"").count();
        assert_eq!(selects, view.tools.len() - locked.len());
        // A tool that can change shows all four levels.
        for label in [
            "Chỉ đọc",
            "Làm thẳng",
            "Làm thẳng, hoàn tác được",
            "Hỏi trước",
        ] {
            assert!(h.contains(&format!(">{label}</option>")), "{label}");
        }
    }

    #[test]
    fn as29_each_change_is_saved_and_read_back_and_a_locked_tool_refuses() {
        let d = data();
        let p = d.path();
        apply(p, Change::Language("user".into())).unwrap();
        apply(p, Change::Steps(99)).unwrap();
        apply(p, Change::Skill("tong-hop".into(), true)).unwrap();
        apply(p, Change::Level("diagram_save".into(), Level::Direct)).unwrap();
        let v = load(p, &Context::new(), None);
        let s = &v.settings;
        assert_eq!(
            (s.language.as_str(), s.max_steps),
            ("user", MAX_STEPS),
            "steps are capped"
        );
        assert_eq!(s.skills, ["tong-hop"]);
        assert!(v.skills.iter().any(|k| k.name == "tong-hop" && k.on));
        assert_eq!(
            v.tools
                .iter()
                .find(|r| r.name == "diagram_save")
                .unwrap()
                .level,
            Level::Direct
        );
        // Off again, and a step count of 0 is raised to 1.
        apply(p, Change::Skill("tong-hop".into(), false)).unwrap();
        apply(p, Change::Steps(0)).unwrap();
        let s = load(p, &Context::new(), None).settings;
        assert!(s.skills.is_empty() && s.max_steps == 1);
        // An always-ask tool cannot be lowered, and the file is left as it was.
        let before = std::fs::read(p.join("assistant/settings.json")).unwrap();
        let err = apply(p, Change::Level("purge".into(), Level::Direct)).unwrap_err();
        assert!(err.contains("purge"), "{err}");
        assert_eq!(
            std::fs::read(p.join("assistant/settings.json")).unwrap(),
            before
        );
        // The error is shown on the page.
        assert!(render(load(p, &Context::new(), Some(err))).contains("data-role=\"asp-error\""));
    }

    /// A file from before G29 keeps what is off the page now, and saving a change loses none of it.
    #[test]
    fn g29_an_old_file_keeps_its_model_and_its_hidden_button() {
        let d = data();
        let file = d.path().join("assistant/settings.json");
        std::fs::write(&file, r#"{"model":"m2","bubble":false,"max_steps":9}"#).unwrap();
        apply(d.path(), Change::Steps(12)).unwrap();
        let s = AssistantSettings::load(d.path()).unwrap();
        assert_eq!(
            (s.model.as_deref(), s.bubble, s.max_steps),
            (Some("m2"), false, 12)
        );
    }

    #[test]
    fn g29_6_undo_puts_a_change_back_unless_the_file_changed_since() {
        let d = data();
        let p = d.path();
        let load = || AssistantSettings::load(p).unwrap();
        let before = load();
        apply(p, Change::Steps(12)).unwrap();
        back(p, before.clone()).unwrap()().unwrap();
        assert_eq!(load(), before);

        apply(p, Change::Steps(12)).unwrap();
        let undo = back(p, before).unwrap();
        apply(p, Change::Language("user".into())).unwrap();
        assert_eq!(undo().unwrap_err(), t("settings.changed_since"));
        assert_eq!((load().max_steps, load().language.as_str()), (12, "user"));
    }
}
