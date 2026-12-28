//! The "Trợ lý AI" page of Settings (G5d1 D8): the model (from the G4 list), the answer
//! language, the bubble switch, the step limit, the skills and the level of each tool. What it
//! saves goes to `assistant/settings.json`. See `g5d1-plan.md` section 4.

use std::path::{Path, PathBuf};

use ahw_core::ai::models::Models;
use ahw_core::ai::skill::MAX_BYTES;
use ahw_core::ai::tool::{self, ToolLevel};
use ahw_core::assistant::muc_tieu::MAX_TURNS;
use ahw_core::assistant::tools::{always_asks, panel_levels};
use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::assistant::{MAX_LEARN, MAX_STEPS, MAX_WARM_CHATS, MAX_WARM_HOURS};
use ahw_core::context::Context;
use dioxus::prelude::*;

use crate::assistant::{AssistantCtx, CLAUDE_MODELS, CLAUDE_PREFIX, ClaudeStatus};
use crate::strings::t;

/// One change the user made on the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Model(Option<String>),
    Language(String),
    Bubble(bool),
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
        Change::Model(m) => s.model = m.filter(|m| !m.is_empty()),
        Change::Language(l) => s.language = if l == "user" { l } else { "vi".to_owned() },
        Change::Bubble(on) => s.bubble = on,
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
    /// `(id, name)` of the models of the G4 list.
    pub models: Vec<(String, String)>,
    pub skills: Vec<SkillRow>,
    pub tools: Vec<ToolRow>,
    pub error: Option<String>,
    /// Whether Claude Code is on this machine, in words.
    pub claude: String,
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
            let size = std::fs::metadata(e.path().join("SKILL.md")).ok()?.len();
            let name = e.file_name().into_string().ok()?;
            Some(SkillRow {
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
    let models = Models::open(data_dir.join("models.json"))
        .list()
        .unwrap_or_default()
        .into_iter()
        .map(|m| (m.id, m.name))
        .collect();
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
        models,
        tools,
        error,
        claude: t("assistant.cc_checking").to_owned(),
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

const FIELD: &str = "rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5";

#[component]
pub fn AssistantForm(
    view: View,
    on_change: EventHandler<Change>,
    on_open_skills: EventHandler<()>,
    #[props(default)] on_lessons: EventHandler<()>,
) -> Element {
    let s = view.settings.clone();
    let chosen = s.model.clone().unwrap_or_default();
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-6", "data-role": "assistant-settings",
            if let Some(e) = view.error.clone() {
                p { class: "text-[var(--err)]", role: "alert", "data-role": "asp-error", {t("asp.error")} ": " {e} }
            }
            div { class: "flex flex-col gap-1",
                label { r#for: "asp-model", {t("asp.model")} }
                select {
                    id: "asp-model",
                    class: FIELD,
                    "data-role": "asp-model",
                    onchange: move |e| {
                        let v = e.value();
                        on_change.call(Change::Model((!v.is_empty()).then_some(v)));
                    },
                    option { value: "", selected: chosen.is_empty(), {t("asp.model_none")} }
                    // Chosen in the panel, from a list this page does not have.
                    if chosen.contains(':') && !CLAUDE_MODELS.iter().any(|(a, _)| chosen.strip_prefix(CLAUDE_PREFIX) == Some(a)) {
                        option { value: "{chosen}", selected: true, "{chosen}" }
                    }
                    optgroup { label: t("asp.cc_models"),
                        for (alias, name) in CLAUDE_MODELS {
                            option {
                                key: "{alias}",
                                value: "{CLAUDE_PREFIX}{alias}",
                                selected: chosen.strip_prefix(CLAUDE_PREFIX) == Some(alias),
                                "{t(\"asp.cc_models\")}: {t(name)}"
                            }
                        }
                    }
                    for (id, name) in view.models.clone() {
                        option { key: "{id}", value: "{id}", selected: id == chosen, "{name}" }
                    }
                }
                p { class: "text-xs text-[var(--text-muted)]", {t("asp.model_hint")} }
            }
            div { class: "flex flex-col gap-1",
                label { r#for: "asp-language", {t("asp.language")} }
                select {
                    id: "asp-language",
                    class: FIELD,
                    "data-role": "asp-language",
                    onchange: move |e| on_change.call(Change::Language(e.value())),
                    option { value: "vi", selected: s.language != "user", {t("asp.lang_vi")} }
                    option { value: "user", selected: s.language == "user", {t("asp.lang_user")} }
                }
            }
            label { class: "flex items-center gap-2",
                input {
                    r#type: "checkbox",
                    "data-role": "asp-bubble",
                    checked: s.bubble,
                    onchange: move |e| on_change.call(Change::Bubble(e.checked())),
                }
                {t("asp.bubble")}
            }
            div { class: "flex flex-col gap-1",
                label { r#for: "asp-steps", {t("asp.steps")} }
                input {
                    id: "asp-steps",
                    class: FIELD,
                    r#type: "number",
                    min: "1",
                    max: "{MAX_STEPS}",
                    value: "{s.max_steps}",
                    "data-role": "asp-steps",
                    onchange: move |e| {
                        if let Ok(n) = e.value().trim().parse::<u32>() {
                            on_change.call(Change::Steps(n));
                        }
                    },
                }
            }
            div { class: "flex flex-col gap-1",
                label { r#for: "asp-goal-turns", {t("asp.goal_turns")} }
                input {
                    id: "asp-goal-turns",
                    class: FIELD,
                    r#type: "number",
                    min: "1",
                    max: "{MAX_TURNS}",
                    value: "{s.goal_turns}",
                    "data-role": "asp-goal-turns",
                    onchange: move |e| {
                        if let Ok(n) = e.value().trim().parse::<u32>() {
                            on_change.call(Change::GoalTurns(n));
                        }
                    },
                }
                p { class: "text-xs text-[var(--text-muted)]", {t("asp.goal_turns_hint")} }
            }
            section { class: "flex flex-col gap-2", "aria-labelledby": "asp-learn-title", "data-role": "asp-learn",
                h2 { id: "asp-learn-title", class: "font-medium", {t("asp.learn")} }
                p { class: "text-xs text-[var(--text-muted)]", {t("asp.learn_about")} }
                label { class: "flex items-center gap-2",
                    input {
                        r#type: "checkbox",
                        "data-role": "asp-learn-on",
                        checked: s.learn,
                        onchange: move |e| on_change.call(Change::Learn(e.checked())),
                    }
                    {t("asp.learn_on")}
                }
                label { class: "flex flex-wrap items-center justify-between gap-2",
                    span {
                        {t("asp.learn_max")}
                        span { class: "block text-xs text-[var(--text-muted)]", {t("asp.learn_max_hint")} }
                    }
                    input {
                        class: FIELD,
                        r#type: "number",
                        min: "1",
                        max: "{MAX_LEARN}",
                        value: "{s.learn_max}",
                        "data-role": "asp-learn-max",
                        onchange: move |e| {
                            if let Ok(n) = e.value().trim().parse::<u32>() {
                                on_change.call(Change::LearnMax(n));
                            }
                        },
                    }
                }
                div { class: "flex flex-wrap items-center justify-between gap-2",
                    span {
                        {t("asp.learn_waiting")}
                        span { class: "block text-xs text-[var(--text-muted)]", "data-role": "asp-learn-count", {t("asp.learn_count").replace("{n}", &view.lessons.to_string())} }
                    }
                    button {
                        class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "asp-learn-see",
                        "aria-label": "{t(\"asp.learn_see\")} {t(\"asp.learn_waiting\")}",
                        onclick: move |_| on_lessons.call(()),
                        {t("asp.learn_see")}
                    }
                }
            }
            div { class: "flex flex-wrap items-center justify-between gap-2", "data-role": "asp-claude",
                div {
                    p { {t("asp.cc_here")} }
                    p { class: "text-xs text-[var(--text-muted)]", {t("asp.cc_here_hint")} }
                }
                span { {view.claude.clone()} }
            }
            section { class: "flex flex-col gap-2", "aria-labelledby": "asp-warm-title",
                h2 { id: "asp-warm-title", class: "font-medium", {t("asp.warm")} }
                p { class: "text-xs text-[var(--text-muted)]", {t("asp.warm_about")} }
                label { class: "flex flex-wrap items-center justify-between gap-2",
                    {t("asp.warm_hours")}
                    input {
                        class: FIELD,
                        r#type: "number",
                        min: "1",
                        max: "{MAX_WARM_HOURS}",
                        value: "{s.warm_hours}",
                        "data-role": "asp-warm-hours",
                        onchange: move |e| {
                            if let Ok(n) = e.value().trim().parse::<u32>() {
                                on_change.call(Change::WarmHours(n));
                            }
                        },
                    }
                }
                label { class: "flex flex-wrap items-center justify-between gap-2",
                    {t("asp.warm_max")}
                    input {
                        class: FIELD,
                        r#type: "number",
                        min: "0",
                        max: "{MAX_WARM_CHATS}",
                        value: "{s.warm_max}",
                        "data-role": "asp-warm-max",
                        onchange: move |e| {
                            if let Ok(n) = e.value().trim().parse::<u32>() {
                                on_change.call(Change::WarmMax(n));
                            }
                        },
                    }
                }
            }
            section { class: "flex flex-col gap-2", "aria-labelledby": "asp-skills-title", "data-role": "asp-skills",
                div { class: "flex items-center justify-between gap-2",
                    h2 { id: "asp-skills-title", class: "font-medium", {t("asp.skills")} }
                    button {
                        class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "asp-skills-open",
                        onclick: move |_| on_open_skills.call(()),
                        {t("asp.skills_open")}
                    }
                }
                p { class: "text-xs text-[var(--text-muted)]", {t("asp.skills_hint")} }
                if view.skills.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("asp.skills_none")} }
                }
                for k in view.skills.clone() {
                    label { key: "{k.name}", class: "flex flex-wrap items-center gap-2", "data-role": "asp-skill",
                        input {
                            r#type: "checkbox",
                            checked: k.on,
                            onchange: {
                                let name = k.name.clone();
                                move |e| on_change.call(Change::Skill(name.clone(), e.checked()))
                            },
                        }
                        "{k.name}"
                        if k.too_big {
                            span { class: "text-xs text-[var(--err)]", {t("asp.skill_big")} }
                        }
                    }
                }
            }
            section { class: "flex flex-col gap-2", "aria-labelledby": "asp-tools-title", "data-role": "asp-tools",
                h2 { id: "asp-tools-title", class: "font-medium", {t("asp.tools")} }
                ul { class: "flex flex-col divide-y divide-[var(--border-c)] rounded border border-[var(--border-c)]",
                    for r in view.tools.clone() {
                        li { key: "{r.name}", class: "flex flex-col gap-1 px-3 py-2 sm:flex-row sm:items-center sm:justify-between", "data-role": "asp-tool",
                            div { class: "min-w-0",
                                p { class: "break-words font-mono text-xs", "{r.name}" }
                                p { class: "text-xs text-[var(--text-muted)]", "{r.description}" }
                                if r.locked {
                                    p { class: "text-xs text-[var(--text-muted)]", "data-role": "asp-locked", {t("asp.locked")} }
                                }
                            }
                            select {
                                class: FIELD,
                                "aria-label": "{t(\"asp.level\")} {r.name}",
                                "data-role": "asp-level",
                                disabled: r.locked,
                                onchange: {
                                    let name = r.name.clone();
                                    move |e| {
                                        if let Some(l) = parse_level(&e.value()) {
                                            on_change.call(Change::Level(name.clone(), l));
                                        }
                                    }
                                },
                                for l in [Level::Read, Level::Direct, Level::Undoable, Level::Ask] {
                                    option { key: "{level_name(l)}", value: "{level_name(l)}", selected: l == r.level, {level_label(l)} }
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
pub fn AssistantPage() -> Element {
    let data_dir: PathBuf = crate::data_dir();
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
    let mut view = load(&data_dir, &ctx, error());
    // The check runs a program, so it happens off this thread; the page looks until it ends.
    let hub = try_use_context::<AssistantCtx>().map(|c| c.assistant.claude().clone());
    let mut found = use_signal(|| None::<ClaudeStatus>);
    use_future(move || {
        let hub = hub.clone();
        async move {
            let Some(hub) = hub else { return };
            hub.refresh();
            for _ in 0..100 {
                if let Some(status) = hub.status() {
                    found.set(Some(status));
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    });
    match found() {
        Some(ClaudeStatus::Ready { version, .. }) => {
            view.claude = t("assistant.cc_found").replace("{version}", &version);
        }
        Some(ClaudeStatus::Old { version }) => {
            view.claude = t("assistant.cc_old").replace("{version}", &version);
        }
        Some(ClaudeStatus::Missing) => view.claude = t("assistant.cc_not_found").to_owned(),
        None => {}
    }
    let save_dir = data_dir.clone();
    let skills_dir = data_dir.join("assistant").join("skills");
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-6",
            AssistantForm {
                view,
                on_change: move |c| {
                    error.set(apply(&save_dir, c).err());
                    *rev.write() += 1;
                },
                on_lessons: move |()| {
                    if let Some(crate::bai_hoc::LessonsOpen(mut open)) = lessons {
                        open.set(true);
                    }
                },
                on_open_skills: move |()| {
                    // The folder is made first, so there is always one to open and drop skills in.
                    let _ = std::fs::create_dir_all(&skills_dir);
                    crate::tabs::open_folder(&skills_dir);
                },
            }
            crate::donai_settings::DonaiSettings {}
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
            rsx! { AssistantForm { view, on_change: |_| {}, on_open_skills: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn data() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let models = serde_json::json!([
            {"id": "m1", "name": "Model một", "kind": "openai", "model_id": "x", "endpoint": "http://127.0.0.1:1/v1",
             "key_env": "", "price_in": 1.0, "price_out": 2.0, "context_tokens": 1000, "max_parallel": 1},
            {"id": "m2", "name": "Model hai", "kind": "openai", "model_id": "y", "endpoint": "http://127.0.0.1:1/v1",
             "key_env": "", "price_in": 1.0, "price_out": 2.0, "context_tokens": 1000, "max_parallel": 1}]);
        std::fs::write(dir.path().join("models.json"), models.to_string()).unwrap();
        let skills = dir.path().join("assistant").join("skills");
        for (name, size) in [("tong-hop", 100), ("qua-lon", MAX_BYTES + 1)] {
            std::fs::create_dir_all(skills.join(name)).unwrap();
            std::fs::write(skills.join(name).join("SKILL.md"), "a".repeat(size)).unwrap();
        }
        dir
    }

    #[test]
    fn as29_the_page_shows_every_control_and_the_models_of_the_g4_list() {
        let d = data();
        let h = render(load(d.path(), &Context::new(), None));
        for role in [
            "asp-model",
            "asp-language",
            "asp-bubble",
            "asp-steps",
            "asp-skills",
            "asp-skills-open",
            "asp-tools",
        ] {
            assert!(h.contains(&format!("data-role=\"{role}\"")), "{role}");
        }
        // The model box lists the G4 models and nothing of its own.
        assert!(
            h.contains(">Model một</option>") && h.contains(">Model hai</option>"),
            "{h}"
        );
        assert!(h.contains("(chưa chọn model)"));
        assert_eq!(h.matches("data-role=\"asp-model\"").count(), 1);
        // No switch that suggests things by itself.
        assert!(
            !h.to_lowercase().contains("gợi ý"),
            "no auto-suggest switch"
        );
        // Skills: a box each, the too-big one says so, and the folder button is there.
        assert!(h.contains("tong-hop") && h.contains("qua-lon") && h.contains("quá 20 KB"));
        assert_eq!(h.matches("data-role=\"asp-skill\"").count(), 2);
        assert!(h.contains(">Mở thư mục</button>"));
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
        assert!(h.contains("Luôn hỏi trước, không hạ mức được"));
        // The select of a locked tool is disabled; the others are not.
        let selects = h.matches("data-role=\"asp-level\"").count();
        assert_eq!(selects, view.tools.len());
        assert_eq!(h.matches("disabled").count(), locked.len(), "{h}");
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
        apply(p, Change::Model(Some("m2".into()))).unwrap();
        apply(p, Change::Language("user".into())).unwrap();
        apply(p, Change::Bubble(false)).unwrap();
        apply(p, Change::Steps(99)).unwrap();
        apply(p, Change::Skill("tong-hop".into(), true)).unwrap();
        apply(p, Change::Level("diagram_save".into(), Level::Direct)).unwrap();
        let v = load(p, &Context::new(), None);
        let s = &v.settings;
        assert_eq!(s.model.as_deref(), Some("m2"));
        assert_eq!(
            (s.language.as_str(), s.bubble, s.max_steps),
            ("user", false, MAX_STEPS),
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
        apply(p, Change::Model(None)).unwrap();
        let s = load(p, &Context::new(), None).settings;
        assert!(s.skills.is_empty() && s.max_steps == 1 && s.model.is_none());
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

    #[test]
    fn as29_the_page_sits_after_the_action_log_and_the_bubble_follows_the_switch() {
        // G6 adds the Update page after it, with PO approval (tests.md, 2026-12-15).
        assert_eq!(Page::ALL.last(), Some(&Page::Update));
        let at = Page::ALL
            .iter()
            .position(|p| *p == Page::Assistant)
            .unwrap();
        assert_eq!(Page::ALL[at - 1], Page::Actions);
        assert_eq!(Page::ALL[at + 1], Page::Update);
        // The switch is the same file the bubble reads (D7).
        let d = data();
        assert!(AssistantSettings::load(d.path()).unwrap().bubble);
        apply(d.path(), Change::Bubble(false)).unwrap();
        assert!(!AssistantSettings::load(d.path()).unwrap().bubble);
    }

    use crate::settings::Page;
}
