//! What the user does on the screens of the app, as tools of the assistant (G22). They are
//! there only for the assistant panel (`Tools::with_app`), never for an order session.

mod calendar;
pub(super) mod companies;
pub mod config;
mod diagrams;
mod goals;
pub mod lessons;
pub mod orders;
pub(super) mod processes;
pub mod shell;
pub mod undo;
pub mod viec;
pub mod views;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::Level;
use super::tools::Tools;
use crate::actions::{self, Action, Actor};
use crate::quy_trinh::dieu_kien::Rule;
use crate::settings::SettingsStore;
pub use shell::ShellAct;

/// Where the tools find what is not in the data folder.
#[derive(Debug, Clone)]
pub struct AppEnv {
    /// `~/.claude/skills`.
    pub skills_dir: PathBuf,
    /// Where an exported file goes when the user names no place.
    pub downloads: PathBuf,
    /// The settings the window shows.
    pub settings: Arc<SettingsStore>,
}

/// A thing on screen the user may be changing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A description diagram, by its id.
    Doc(String),
    /// A process, by its skill.
    Process(String),
    /// Orders in their windows, by their source and row ids.
    Orders { source: String, ids: Vec<String> },
    /// The list of models.
    Models,
    /// A task, meeting or person of the calendar, by its id; empty for the calendar as a whole.
    Calendar(String),
}

/// What only the window can do or knows.
#[derive(Debug, Clone, PartialEq)]
pub enum UiAsk {
    /// Shows it.
    Open(Item),
    /// Whether the user has changes of it that are not saved; answers a bool.
    Editing(Item),
    /// It changed on disk: read it again.
    Changed(Item),
    /// The picture as PNG bytes; answers a list of numbers.
    Png(String),
    /// Opens the session of a process, for the order with this code; answers what is said.
    Run {
        skill: String,
        order: Option<String>,
    },
    /// Which orders the rules match now; answers `{seen, codes}`.
    Try(Vec<Rule>),
    /// The orders that run and wait, and the step each is at; answers a list.
    Tasks,
    /// Takes a match of a rule off that list, as [`UiAsk::Tasks`] names it.
    DropMatch {
        skill: String,
        order: String,
    },
    /// Shows the Orders tab with this query, the stdin of `tab don`.
    Table(Value),
    /// Opens the window of an order, at its AI tab when `ai`.
    Order {
        source: String,
        id: String,
        code: String,
        ai: bool,
    },
    /// Opens a file for the user to see.
    File(PathBuf),
    /// Orders, or with no `ids` the views, tags or rules, of a source changed: read them again.
    OrdersChanged {
        source: String,
        ids: Vec<String>,
    },
    /// The AI session of an order.
    OrderAi {
        source: String,
        id: String,
        code: String,
        act: AiAct,
    },
    /// Settings, models or plugins changed: read them again.
    Refresh,
    Shell(ShellAct),
}

/// What is done to the AI session of an order. Answering its cards is not here: that is the
/// user's own (G22 item 37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiAct {
    /// Answers how it stands.
    Look,
    Start,
    Send(String),
    Stop,
    Keep(bool),
}

/// One tool: what the model is told of it, and its level when its arguments do not raise it.
pub(super) struct Row {
    pub name: &'static str,
    pub description: &'static str,
    pub level: Level,
    pub schema: Value,
}

fn row(
    name: &'static str,
    description: &'static str,
    level: Level,
    required: &[&str],
    properties: Value,
) -> Row {
    Row {
        name,
        description,
        level,
        schema: json!({ "type": "object", "properties": properties, "required": required }),
    }
}

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let mut all = diagrams::rows();
    all.extend(processes::rows());
    all.extend(orders::rows());
    all.extend(views::rows());
    all.extend(config::rows());
    all.extend(companies::rows());
    all.extend(shell::rows());
    all.extend(calendar::rows());
    all.extend(lessons::rows());
    all.extend(goals::rows());
    all.push(row(
        "undo_change",
        "Hoàn tác một việc bạn vừa làm trong app: trả nội dung về như trước. Không truyền `id` thì \
         hoàn tác việc gần nhất chưa hoàn tác. Chỗ đó đã bị sửa tiếp thì không ghi đè và báo lại.",
        Level::Undoable,
        &[],
        json!({ "id": { "type": "integer", "description": "Mã trong `undo_id` của kết quả" } }),
    ));
    all
});

pub(super) fn rows() -> &'static [Row] {
    &ROWS
}

/// The tools of the old block canvas, which has no page any more.
pub const RETIRED: &[&str] = &[
    "list_workflows",
    "get_workflow",
    "get_status",
    "get_cost",
    "open_workflow",
    "run",
    "pause_block",
    "resume_block",
    "step",
    "create_job",
    "add_block",
    "remove_block",
    "move_block",
    "rename_block",
    "connect",
    "disconnect",
    "set_block_config",
    "assign_model",
    "undo",
    "redo",
    "delete_workflow",
    "delete_workspace",
];

/// Whether `name` is a tool of the app's screens.
pub(super) fn has(name: &str) -> bool {
    rows().iter().any(|r| r.name == name)
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    (args[key].as_str().map(str::trim))
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("thiếu đối số `{key}` (chuỗi)"))
}

/// The `op` of a call, as `text` reads it: the level and the card must see the one that runs.
fn op(args: &Value) -> &str {
    args["op"].as_str().map_or("", str::trim)
}

/// An argument of a richer shape; what does not fit is said in the words of the reader.
fn read<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args[key].clone()).map_err(|e| format!("đối số `{key}` không đúng: {e}"))
}

impl Tools {
    /// How much a call may do unasked, before the user's own settings.
    pub(super) fn app_level(&self, row: &Row, args: &Value) -> Level {
        let own = orders::level(row.name, args)
            .or_else(|| views::level(self, row.name, args))
            .or_else(|| config::level(self, row.name, args))
            .or_else(|| shell::level(row.name, args))
            .or_else(|| calendar::level(row.name, args));
        if let Some(level) = own {
            return level;
        }
        let asks = match row.name {
            "process_rules" => self.rules_ask(args),
            // Without an id it is refused, so no card.
            "undo_change" => !args["id"].is_null() && self.to_undo(args).is_ok_and(|e| e.asked),
            _ => false,
        };
        if asks { Level::Ask } else { row.level }
    }

    /// What the card says; `None` when the tool has no words of its own.
    pub(super) fn app_describe(&self, name: &str, args: &Value) -> Option<String> {
        if name == "undo_change" {
            let e = self.to_undo(args).ok()?;
            let steps = e.plugin.as_ref().map_or(String::new(), views::back_words);
            // Its key was typed after it was added.
            let added = |w: &config::Was| w.name.starts_with("model/") && w.before.is_null();
            let key = if e.setting.as_ref().is_some_and(added) {
                "\nXóa cả khóa đã lưu của model này. Khóa không lấy lại được"
            } else {
                ""
            };
            return Some(format!("Hoàn tác: {}{steps}{key}", e.words));
        }
        // What cannot be shown is said: the user must not agree to something unseen.
        let or_why = |said: Result<String, String>| {
            said.unwrap_or_else(|e| format!("(không làm được: {e})"))
        };
        diagrams::describe(self, name, args)
            .or_else(|| processes::describe(self, name, args))
            .or_else(|| orders::describe(self, name, args).map(or_why))
            .or_else(|| views::describe(self, name, args).map(or_why))
            .or_else(|| config::describe(self, name, args).map(or_why))
            .or_else(|| companies::describe(self, name, args).map(or_why))
            .or_else(|| shell::describe(self, name, args))
    }

    pub(super) fn app_call(&self, name: &str, args: &Value) -> Result<Value, String> {
        let done = match name {
            "undo_change" => self.undo_change(args),
            _ if name.starts_with("calendar_") => calendar::call(self, name, args),
            "goal_set" | "goal_stop" => goals::call(self, name, args),
            _ if name.starts_with("lesson_") => lessons::call(self, name, args),
            _ if name.starts_with("diagram_") => diagrams::call(self, name, args),
            "order_views" | "order_tags" | "auto_rules" => views::call(self, name, args),
            _ if name.starts_with("order") => orders::call(self, name, args),
            _ if name.starts_with("settings_") || name.starts_with("model_") => {
                config::call(self, name, args)
            }
            _ if name.starts_with("company_") => companies::call(self, name, args),
            "open_page" | "files_dock" | "file_trash" | "rules" | "schedule" | "bell"
            | "app_update" | "chats" | "chat_search" => shell::call(self, name, args),
            _ => processes::call(self, name, args),
        };
        done.map_err(|e| format!("công cụ `{name}`: {e}"))
    }

    fn env(&self) -> Result<&AppEnv, String> {
        self.app.as_deref().ok_or_else(|| "không có ở đây".into())
    }

    /// Does nothing over what the user is still changing.
    fn not_editing(&self, item: Item) -> Result<(), String> {
        if self.host.ui(UiAsk::Editing(item))? == Value::Bool(true) {
            return Err(
                "người dùng đang sửa dở chỗ này và chưa lưu, nên chưa ghi gì. Nhờ họ lưu hoặc bỏ \
                 phần đang sửa rồi làm lại"
                    .into(),
            );
        }
        Ok(())
    }

    /// Runs `work`, which writes `files`; what they were is kept for `undo_change`.
    fn write(
        &self,
        tool: &str,
        target: &str,
        words: &str,
        asked: bool,
        files: &[PathBuf],
        work: impl FnOnce() -> Result<(), String>,
    ) -> Result<u64, String> {
        undo::ready(&self.data_dir)?;
        let before = undo::states(files)?;
        let result = work();
        let mut action = Action::now(Actor::Assistant, tool, target, words);
        if let Err(e) = &result {
            (action.ok, action.summary) = (false, e.clone());
            // Written whole or not at all.
            undo::put_back(&before);
        }
        actions::note(&self.ctx, &action);
        result?;
        undo::keep(&self.data_dir, words, target, asked, before)
    }

    /// Tells the screen; what was written stays written when nobody listens.
    fn show(&self, item: &Item, open: bool) -> bool {
        let told = self.host.ui(UiAsk::Changed(item.clone())).is_ok();
        told && (!open || self.host.ui(UiAsk::Open(item.clone())).is_ok())
    }

    /// The change `undo_change` was told to take back.
    pub(super) fn to_undo(&self, args: &Value) -> Result<undo::Entry, String> {
        let id = &args["id"];
        if !id.is_null() && !id.is_u64() {
            return Err("đối số `id` phải là số trong `undo_id`".into());
        }
        undo::find(&self.data_dir, id.as_u64())
    }

    fn undo_change(&self, args: &Value) -> Result<Value, String> {
        let entry = self.to_undo(args)?;
        // Another chat may add a change while the card waits, and "the last one" would move.
        if entry.asked && args["id"].is_null() {
            return Err(format!(
                "việc gần nhất là \"{}\", hoàn tác nó phải hỏi trước. Gọi lại kèm `id` {}",
                entry.words, entry.id
            ));
        }
        let item = match entry.target.split_once('/') {
            Some(("diagram", id)) => Some(Item::Doc(id.to_owned())),
            Some(("process", skill)) => Some(Item::Process(skill.to_owned())),
            Some(("calendar", id)) => Some(Item::Calendar(id.to_owned())),
            _ => None,
        };
        if let Some(item) = &item {
            self.not_editing(item.clone())?;
        }
        let redo = match (&entry.plugin, &entry.setting) {
            (None, None) => undo::back(&self.data_dir, &entry)?,
            (plugin, setting) => {
                if let Some(back) = plugin {
                    views::take_back(self, back)?;
                }
                if let Some(was) = setting {
                    config::take_back(self, was)?;
                }
                undo::done(&self.data_dir, entry.id)?;
                None
            }
        };
        let words = format!("Hoàn tác: {}", entry.words);
        let action = Action::now(Actor::Assistant, "undo_change", &entry.target, &words);
        actions::note(&self.ctx, &action);
        if let Some(item) = &item {
            self.show(item, false);
        }
        Ok(json!({ "undone": entry.words, "undo_id": redo }))
    }
}
