//! How much AHW's own tools ask in Auto (G25 item 5 and 6): a delete that cannot be had back, a
//! key, or a send on Teams or Lists that no skill opened in the chat lets through. The other
//! modes keep the level of the table ([`Tools::level`]).

use std::collections::HashMap;

use serde_json::Value;

use super::app::processes::edits_of;
use super::app::shell;
use super::session::SessionEvent;
use super::tools::Tools;
use super::{AssistantSettings, Level};
use crate::ai::tool::{self, ToolLevel};
use crate::claude::guard::{Send, grants_differ, skill_sends, trash_asks};
use crate::quy_trinh::skill::{self, Skill};

/// What a call that asks elsewhere does in Auto.
#[derive(Debug, PartialEq)]
enum Asks {
    Never,
    Always,
    /// Unless a skill lets it.
    Send(Send),
}

/// Parts of the name of a plugin's setting that holds a key, or decides what leaves for Gemini
/// or Teams: the user asked to be asked about those.
const CLOSED_SETTINGS: &[&str] = &["khoa", "key", "token", "secret", "gemini", "teams"];

fn closed_setting(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    let last = name.rsplit('/').next().unwrap_or_default();
    name.starts_with("plugin/") && CLOSED_SETTINGS.iter().any(|w| last.contains(w))
}

/// The skills the chat has opened, by its log: the tool `Skill` that did not fail, or `/name` of
/// the user.
pub(crate) fn opened(events: &[SessionEvent]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut asked = HashMap::new();
    for e in events {
        let name = match e {
            SessionEvent::ToolCall { id, tool, args, .. } if tool == "Skill" => {
                asked.insert(id, args["skill"].as_str().unwrap_or_default());
                None
            }
            SessionEvent::ToolResult { id, ok: true, .. } => asked.remove(id),
            SessionEvent::User { text } => (text.trim_start().strip_prefix('/'))
                .and_then(|rest| rest.split_whitespace().next()),
            _ => None,
        };
        if let Some(name) = name.filter(|n| !all.iter().any(|a| a == n)) {
            all.push(name.to_owned());
        }
    }
    all
}

impl Tools {
    /// What the skills `opened` in a chat let it send, each with the skill that says so.
    pub fn may_send(&self, opened: &[String]) -> Vec<(Send, String)> {
        let Some(app) = &self.app else {
            return Vec::new();
        };
        (opened.iter())
            .filter_map(|name| Some((name, Skill::open(&app.skills_dir, name).ok()?)))
            .flat_map(|(name, s)| (skill_sends(&s.text).into_iter()).map(|k| (k, name.clone())))
            .collect()
    }

    /// [`Tools::level`] of the assistant in Auto, and the skill that lets a send through.
    pub fn auto_level(
        &self,
        name: &str,
        args: &Value,
        may: impl FnOnce() -> Vec<(Send, String)>,
    ) -> Result<(Level, Option<String>), String> {
        let level = self.level(name, args)?;
        let settings = AssistantSettings::load(&self.data_dir).map_err(|e| e.to_string())?;
        // What the user set to ask still asks.
        if level != Level::Ask || settings.levels.get(name) == Some(&Level::Ask) {
            return Ok((level, None));
        }
        Ok(match self.auto_asks(name, args) {
            Asks::Never => (Level::Direct, None),
            Asks::Always => (Level::Ask, None),
            Asks::Send(kind) => match may().into_iter().find(|(k, _)| *k == kind) {
                Some((_, skill)) => (Level::Direct, Some(skill)),
                None => (Level::Ask, None),
            },
        })
    }

    fn auto_asks(&self, name: &str, args: &Value) -> Asks {
        let when = |asks: bool| if asks { Asks::Always } else { Asks::Never };
        match name {
            "order_edit" => Asks::Send(Send::Order),
            "order_message" | "order_react" => Asks::Send(Send::Message),
            "order_send" => match args["kind"].as_str() {
                Some("check") => Asks::Send(Send::Check),
                Some("done") => Asks::Send(Send::Done),
                _ => Asks::Always,
            },
            "settings_set" => when(closed_setting(args["name"].as_str().unwrap_or_default())),
            "skill_create" => when(grants_differ("", args["text"].as_str().unwrap_or_default())),
            "skill_edit" | "skill_restore" => when(self.changes_sends(name, args)),
            // The key of a model goes with it, or to its old address.
            "undo_change" => when(self.to_undo(args).is_ok_and(|e| {
                e.changes_sends()
                    || (e.setting.as_ref())
                        .is_some_and(|w| w.name.starts_with("model/") || closed_setting(&w.name))
            })),
            // It moves the orders there and then.
            "auto_rules" if args["op"].as_str().map(str::trim) == Some("run") => {
                Asks::Send(Send::Message)
            }
            "file_trash" => when(
                shell::to_trash(self, args)
                    .is_ok_and(|all| (all.iter()).any(|p| trash_asks(p, &self.data_dir).is_some())),
            ),
            "install_plugin" | "model_test" | "process_rules" | "process_remove"
            | "process_run" | "order_ai" | "order_views" | "order_tags" | "auto_rules"
            | "diagram_delete" | "files_dock" | "app_update" => Asks::Never,
            _ => match tool::get(&self.ctx, name) {
                Some(def) if def.level == ToolLevel::Irreversible => {
                    if let Some(kind) = &def.send {
                        return Send::parse(kind).map_or(Asks::Always, Asks::Send);
                    }
                    let does = args["hanh_dong"].as_str().unwrap_or_default().trim();
                    when(
                        def.ask_on
                            .as_ref()
                            .is_none_or(|on| on.iter().any(|a| a == does)),
                    )
                }
                _ => Asks::Always,
            },
        }
    }

    /// Whether a change of a skill changes what it may send. What cannot be read asks.
    fn changes_sends(&self, name: &str, args: &Value) -> bool {
        let (Some(app), Some(skill)) = (&self.app, args["skill"].as_str()) else {
            return true;
        };
        let Ok(now) = Skill::open(&app.skills_dir, skill.trim()) else {
            // It fails before it writes.
            return false;
        };
        let new = if name == "skill_restore" {
            now.kept_text(args["version"].as_str().unwrap_or_default())
        } else {
            match edits_of(args) {
                Ok(edits) => skill::apply(&now.text, &edits),
                Err(_) => return false,
            }
        };
        new.is_ok_and(|new| grants_differ(&now.text, &new))
    }
}
