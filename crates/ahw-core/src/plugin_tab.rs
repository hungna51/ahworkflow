//! A plugin tab: run the tab's command, read the JSON it prints and check it is
//! one of the views the app can draw. See `g5b-plan.md` D6 and section 2. G8 adds what a
//! button may ask of the user ([`More`]), kept beside the [`TabView`] the older callers build.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::plugin::run_child;
use crate::plugin_settings::ProcessEnv;

/// Longest a tab command may run.
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// Rows (or list items) kept; the rest are cut and `truncated` says so.
pub const MAX_ROWS: usize = 500;
/// Rows kept by a rich table, and by the Orders tab as pages are loaded (G14 v2 item 12.4).
pub const MAX_RICH_ROWS: usize = 2000;
/// Bytes of text kept in a `text` view.
pub const MAX_TEXT: usize = 1 << 20;
// shortcut: the whole stdout is read into memory before the check; over this it is refused. Stream it if a plugin needs more.
// A map of the 150 000 records a store may send is about 19 MB (G21).
const MAX_STDOUT: usize = 32 << 20;
const MAX_STDERR: usize = 2000;
/// Characters kept of what the user types into one text box (G8 item 33).
pub const MAX_INPUT: usize = 100_000;
/// Inputs one button may declare (G8 item 29).
const MAX_INPUTS: usize = 20;
/// Longest a button may ask to run, in seconds (G8 item 9).
const MAX_TIMEOUT_S: u64 = 600;
/// Sections one screen may hold (G8 item 22).
const MAX_SECTIONS: usize = 12;
/// Largest image a `thread` may show, and the file types it may be (G8 item 16).
const MAX_IMAGE: u64 = 10 << 20;
const IMAGE_TYPES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];
/// What a `form` may hold; the rest is cut and `truncated` says so (G13 item 14).
pub const MAX_GROUPS: usize = 20;
pub const MAX_FIELDS: usize = 200;
pub const MAX_CHOICES: usize = 200;
/// Labels or people one cell of a table keeps (G14 item 14).
pub const MAX_PILLS: usize = 20;
/// What an empty field of a `form` shows when the plugin gave no `placeholder` (G13 item 2).
pub const DEFAULT_PLACEHOLDER: &str = "Nhập giá trị";

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TabError {
    #[error("{0}")]
    Start(String),
    #[error("timed out after {0} s")]
    Timeout(f64),
    #[error("exited with code {code}: {stderr}")]
    Exit { code: String, stderr: String },
    #[error("the result is not JSON: {0}")]
    NotJson(String),
    #[error("the result is not a valid view: {0}")]
    Shape(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    pub title: String,
    pub subtitle: String,
}

/// A button under the view; `command` is checked by [`run_tab`] to point only at the plugin or `PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub label: String,
    pub command: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabBody {
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    List(Vec<ListItem>),
    Text(String),
    /// Messages in the order the plugin gave them (G8 item 15).
    Thread(Vec<Message>),
    /// Several bodies from top to bottom; a section holds no sections (G8 items 20, 21).
    Sections(Vec<Section>),
    /// One record laid out field by field (G13 item 1).
    Form(Form),
    /// The Orders tab as data (G14 v2 A3): its rows are in the `More` of the screen.
    Orders(Box<crate::plugin_bang::Orders>),
    /// The knowledge store of a plugin (G18c).
    Kho(Box<crate::plugin_kho::Kho>),
    /// The saved views the plugin lists after Add, Rename or Delete.
    Views(Box<crate::plugin_bang::Views>),
    /// The answer of a search or tag command of the Orders tab (G14 v2 A5).
    Side(Box<crate::plugin_tim::Side>),
    /// The distinct values of one column, for Filters.
    Values(crate::plugin_bang::ColValues),
    /// The answer of `tab sua-nhieu` (G14 v2 A6).
    Edited(Box<crate::plugin_bang::Edited>),
}

/// A colour of a form, read from `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A coloured label or a person of a rich cell (G14 item 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pill {
    pub label: String,
    pub color: Option<Rgb>,
}

/// A cell of a rich table (G14 item 1). `hidden` counts the labels cut past [`MAX_PILLS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Pills { items: Vec<Pill>, hidden: usize },
    People { items: Vec<Pill>, hidden: usize },
}

/// A group row of a rich table (G14 item 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRow {
    pub label: String,
    pub count: usize,
    pub level: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FormHeader {
    pub title: String,
    pub subtitle: String,
    pub color: Option<Rgb>,
    /// An `https://` address the header offers to copy (G13 step 2 item 3).
    pub link: Option<String>,
}

/// A command of a form, checked like a button's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormCommand {
    pub label: String,
    pub command: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormGroup {
    pub title: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Multiline,
    Number,
    Date,
    DateTime,
    Choice,
    MultiChoice,
    Person,
    Link,
    Files,
}

/// The value of a field; which one it is follows its [`FieldKind`].
#[derive(Debug, Clone, PartialEq)]
pub enum FieldValue {
    Empty,
    /// `text`, `multiline`, `link`, and the one value of a `choice`.
    Text(String),
    Number(f64),
    Date(chrono::NaiveDate),
    /// Local time, to the minute.
    DateTime(chrono::NaiveDateTime),
    /// `multichoice` and `person`.
    Many(Vec<String>),
    Files(Vec<FileRef>),
}

// Sound: a number is checked to be finite when it is read, so it never is NaN.
impl Eq for FieldValue {}

/// One file of a `files` field: the name shown, and what `open` gets on stdin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    pub name: String,
    pub value: String,
}

/// An option of a `choice`, `multichoice` or `person` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormChoice {
    pub value: String,
    pub label: String,
    pub color: Option<Rgb>,
}

/// The icons the app has for a field; the plugin picks one by name, never sends an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormIcon {
    Text,
    Multiline,
    Number,
    Calendar,
    Clock,
    Choice,
    Tags,
    Person,
    Link,
    Files,
}

impl FormIcon {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "multiline" => Self::Multiline,
            "number" => Self::Number,
            "calendar" => Self::Calendar,
            "clock" => Self::Clock,
            "choice" => Self::Choice,
            "tags" => Self::Tags,
            "person" => Self::Person,
            "link" => Self::Link,
            "files" => Self::Files,
            _ => return None,
        })
    }
}

impl FieldKind {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "text" => Self::Text,
            "multiline" => Self::Multiline,
            "number" => Self::Number,
            "date" => Self::Date,
            "datetime" => Self::DateTime,
            "choice" => Self::Choice,
            "multichoice" => Self::MultiChoice,
            "person" => Self::Person,
            "link" => Self::Link,
            "files" => Self::Files,
            _ => return None,
        })
    }

    /// The icon a field of this kind has when the plugin names none.
    pub fn icon(self) -> FormIcon {
        match self {
            Self::Text => FormIcon::Text,
            Self::Multiline => FormIcon::Multiline,
            Self::Number => FormIcon::Number,
            Self::Date => FormIcon::Calendar,
            Self::DateTime => FormIcon::Clock,
            Self::Choice => FormIcon::Choice,
            Self::MultiChoice => FormIcon::Tags,
            Self::Person => FormIcon::Person,
            Self::Link => FormIcon::Link,
            Self::Files => FormIcon::Files,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub kind: FieldKind,
    pub value: FieldValue,
    pub choices: Vec<FormChoice>,
    /// Only a form with a `save` command has fields that can be edited (G13 item 31).
    pub editable: bool,
    pub required: bool,
    pub placeholder: String,
    pub icon: FormIcon,
    /// What a click on a file of a `files` field runs, with `{"file": value}` on stdin.
    pub open: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub header: Option<FormHeader>,
    pub groups: Vec<FormGroup>,
    pub save: Option<FormCommand>,
    /// Groups, fields or choices were cut to the limits above.
    pub truncated: bool,
}

/// A file attached to a message; with a `path` the app can open it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub path: Option<PathBuf>,
}

/// One message of a `thread`. Any field may be empty. `text` is plain text: markup in it is
/// shown as written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub author: String,
    pub time: String,
    pub text: String,
    /// Image files on this computer, checked when the screen was read.
    pub images: Vec<PathBuf>,
    pub files: Vec<Attachment>,
}

/// One part of a `sections` screen, with buttons of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub body: TabBody,
    pub actions: Vec<Action>,
    pub more: More,
}

/// One option of a `choice` input: what is sent and what is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputKind {
    Text,
    Multiline,
    Choice(Vec<Choice>),
    /// A day, sent as `YYYY-MM-DD`.
    Date,
    /// One file on this computer, sent as its full path.
    File,
}

/// Why a value does not fit its input; the app words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    Required,
    BadDate,
    NotAChoice,
}

/// A box a button shows; its value goes to the command on stdin under `name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDecl {
    pub name: String,
    pub label: String,
    pub kind: InputKind,
    /// What the box holds at first; empty for none.
    pub default: String,
    pub required: bool,
}

impl InputDecl {
    /// Whether `value`, as the user left it, may be sent (G8 items 6, 31).
    pub fn check(&self, value: &str) -> Result<(), InputError> {
        if value.trim().is_empty() {
            return if self.required {
                Err(InputError::Required)
            } else {
                Ok(())
            };
        }
        match &self.kind {
            InputKind::Date if !is_date(value) => Err(InputError::BadDate),
            InputKind::Choice(all) if !all.iter().any(|c| c.value == value) => {
                Err(InputError::NotAChoice)
            }
            _ => Ok(()),
        }
    }
}

fn is_date(text: &str) -> bool {
    text.len() == 10 && chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
}

/// `text` cut to [`MAX_INPUT`] characters.
pub fn clip(text: &str) -> &str {
    match text.char_indices().nth(MAX_INPUT) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// What G8 adds to a view or to a section, kept beside it: one entry per button, one per row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct More {
    /// The inputs of each button; empty for a button that asks nothing.
    pub inputs: Vec<Vec<InputDecl>>,
    /// The time limit each button declared; `None` leaves it to the caller.
    pub timeouts: Vec<Option<Duration>>,
    /// The id of each row of a table, empty for a row that has none (G8 item 12).
    pub row_ids: Vec<String>,
    /// The command a click on a row runs, with `{"row": id}` on stdin.
    pub row_action: Option<Vec<String>>,
    /// G14: the cells of each row, empty for a group row. The three lists are all empty when no
    /// row is rich, so a plain table reads as before (G14 item 5).
    pub cells: Vec<Vec<Cell>>,
    /// The colour of each row.
    pub row_color: Vec<Option<Rgb>>,
    /// The group each row stands for, `None` for a data row.
    pub group: Vec<Option<GroupRow>>,
}

/// A view with everything the plugin said about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub view: TabView,
    pub more: More,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    pub body: TabBody,
    pub actions: Vec<Action>,
    /// Rows, items or text were cut to the limits above.
    pub truncated: bool,
}

/// Runs `command` (a tab's, or an action's) in `plugin_dir` and returns the view it printed.
/// A relative program is looked up in the plugin folder first, then on `PATH`.
pub fn run_tab(
    plugin_dir: &Path,
    command: &[String],
    timeout: Duration,
) -> Result<TabView, TabError> {
    let empty = Value::Object(Default::default());
    run_screen(plugin_dir, command, &empty, &ProcessEnv::default(), timeout).map(|s| s.view)
}

/// [`run_tab`] with what G8 adds: `stdin` is what the command reads (`{}`, a button's
/// `{"inputs": ...}`), `env` the plugin's settings. Every secret of `env` reads `***` in the
/// screen and in the error, as in a block's output. What the user typed goes on stdin only,
/// never on the command line.
pub fn run_screen(
    plugin_dir: &Path,
    command: &[String],
    stdin: &Value,
    env: &ProcessEnv,
    timeout: Duration,
) -> Result<Screen, TabError> {
    let value = run_json(plugin_dir, command, stdin, env, timeout)?;
    read_screen(&value, plugin_dir)
}

/// [`run_screen`] up to the JSON: what a command that is not a screen prints (G16 `cua-so-don`).
pub fn run_json(
    plugin_dir: &Path,
    command: &[String],
    stdin: &Value,
    env: &ProcessEnv,
    timeout: Duration,
) -> Result<Value, TabError> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| TabError::Start("the tab has no command".into()))?;
    let program = resolve(plugin_dir, program);
    let (status, stdout, stderr) = run_child(
        &program,
        args,
        env.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        plugin_dir,
        stdin.to_string(),
        timeout,
    )
    .map_err(TabError::Start)?;
    // Hidden in the raw text, before it is read: no field of the screen can carry a secret.
    // A secret that is part of the JSON syntax breaks the screen instead of showing (G8 item 43).
    let hide =
        |text: String| (env.secrets.iter()).fold(text, |t, s| crate::ai::provider::redact(&t, s));
    let (stdout, stderr) = (hide(stdout), hide(stderr));
    match status {
        Err(m) if m.starts_with("timed out") => {
            return Err(TabError::Timeout(timeout.as_secs_f64()));
        }
        Err(m) => return Err(TabError::Start(m)),
        Ok(s) if !s.success() => {
            return Err(TabError::Exit {
                code: s.code().map_or_else(|| "?".into(), |c| c.to_string()),
                stderr: stderr.trim().chars().take(MAX_STDERR).collect(),
            });
        }
        Ok(_) => {}
    }
    if stdout.len() > MAX_STDOUT {
        return Err(TabError::Shape(format!(
            "more than {} MB of output",
            MAX_STDOUT >> 20
        )));
    }
    serde_json::from_str(&stdout).map_err(|e| TabError::NotJson(e.to_string()))
}

/// What [`run_json`] gave, as a screen.
pub fn read_screen(v: &Value, plugin_dir: &Path) -> Result<Screen, TabError> {
    let part = part(v, plugin_dir, "", true)?;
    Ok(Screen {
        view: TabView {
            body: part.body,
            actions: part.actions,
            truncated: part.truncated,
        },
        more: part.more,
    })
}

/// A body with its buttons: the whole screen, or one section of it.
pub(crate) struct Part {
    pub(crate) body: TabBody,
    pub(crate) actions: Vec<Action>,
    pub(crate) more: More,
    pub(crate) truncated: bool,
}

/// Reads one body. `at` says where it is for an error (`sections[2].`, empty for the
/// screen itself); only the screen itself (`top`) may be `sections`.
pub(crate) fn part(v: &Value, plugin_dir: &Path, at: &str, top: bool) -> Result<Part, TabError> {
    let shape = |m: String| TabError::Shape(format!("{at}{m}"));
    let obj = v.as_object().ok_or_else(|| shape("not an object".into()))?;
    let view = obj
        .get("view")
        .and_then(Value::as_str)
        .ok_or_else(|| shape("no `view`".into()))?;
    let mut truncated = false;
    let mut more = More::default();
    let cell = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let strings = |v: Option<&Value>, what: &str| -> Result<Vec<String>, TabError> {
        v.and_then(Value::as_array)
            .ok_or_else(|| shape(format!("`{what}` is not a list")))
            .map(|a| a.iter().map(cell).collect())
    };
    let body = match view {
        "table" => {
            let columns = strings(obj.get("columns"), "columns")?;
            let rows = obj
                .get("rows")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`rows` is not a list".into()))?;
            let mut out = Vec::new();
            for (i, r) in rows.iter().enumerate() {
                let at_row = |m: String| shape(format!("row {}: {m}", i + 1));
                // A row is its cells, `{ id, cells, color }`, or `{ group }` (G14 item 3).
                if let Some(g) = r.get("group") {
                    if r.get("cells").is_some() || r.get("id").is_some() {
                        return Err(at_row("a group row has no `cells` or `id`".into()));
                    }
                    let g = group_of(g).map_err(at_row)?;
                    let mut text = vec![String::new(); columns.len()];
                    if let Some(first) = text.first_mut() {
                        *first = format!("{} ({})", g.label, g.count);
                    }
                    out.push(text);
                    more.row_ids.push(String::new());
                    more.cells.push(Vec::new());
                    more.row_color.push(None);
                    more.group.push(Some(g));
                    continue;
                }
                let (id, cells, color) = match r {
                    Value::Object(o) => (
                        o.get("id").map(cell).unwrap_or_default(),
                        o.get("cells"),
                        strict_rgb(o.get("color"))
                            .map_err(|t| at_row(format!("`color` {t} is not #rrggbb")))?,
                    ),
                    bare => (String::new(), Some(bare), None),
                };
                let list = cells
                    .and_then(Value::as_array)
                    .ok_or_else(|| shape("`a row` is not a list".into()))?;
                if list.len() != columns.len() {
                    return Err(shape(format!(
                        "row {} has {} cells but there are {} columns",
                        i + 1,
                        list.len(),
                        columns.len()
                    )));
                }
                let mut text = Vec::new();
                let mut rich = Vec::new();
                for (c, v) in list.iter().enumerate() {
                    let one = rich_cell(v, &cell)
                        .map_err(|m| shape(format!("row {}, column {}: {m}", i + 1, c + 1)))?;
                    text.push(match &one {
                        Cell::Text(t) => t.clone(),
                        Cell::Pills { items, .. } | Cell::People { items, .. } => items
                            .iter()
                            .map(|p| p.label.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                    });
                    rich.push(one);
                }
                out.push(text);
                more.row_ids.push(id);
                more.cells.push(rich);
                more.row_color.push(color);
                more.group.push(None);
            }
            // A table with nothing rich reads as a G8 table (item 5).
            let rich = obj.get("rich") == Some(&Value::Bool(true));
            let plain = !rich
                && more.row_color.iter().all(Option::is_none)
                && more.group.iter().all(Option::is_none)
                && (more.cells.iter().flatten()).all(|c| matches!(c, Cell::Text(_)));
            if plain {
                more.cells.clear();
                more.row_color.clear();
                more.group.clear();
            }
            // A plain table keeps 500 rows; a rich one 2000 (G14 v2 item 12.4).
            let cap = if plain { MAX_ROWS } else { MAX_RICH_ROWS };
            if out.len() > cap {
                out.truncate(cap);
                more.row_ids.truncate(cap);
                more.cells.truncate(cap);
                more.row_color.truncate(cap);
                more.group.truncate(cap);
                truncated = true;
            }
            // A command that is not the plugin's is left out, as a button's is.
            more.row_action = (obj.get("row_action")).and_then(|a| command_of(a, plugin_dir));
            TabBody::Table { columns, rows: out }
        }
        "list" => {
            let items = obj
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`items` is not a list".into()))?;
            let mut out: Vec<ListItem> = items
                .iter()
                .map(|i| ListItem {
                    title: i.get("title").map(cell).unwrap_or_default(),
                    subtitle: i.get("subtitle").map(cell).unwrap_or_default(),
                })
                .collect();
            if out.len() > MAX_ROWS {
                out.truncate(MAX_ROWS);
                truncated = true;
            }
            TabBody::List(out)
        }
        "text" => {
            let mut text = obj
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| shape("`text` is not a string".into()))?
                .to_owned();
            if text.len() > MAX_TEXT {
                let mut end = MAX_TEXT;
                while !text.is_char_boundary(end) {
                    end -= 1;
                }
                text.truncate(end);
                truncated = true;
            }
            TabBody::Text(text)
        }
        "thread" => {
            let list = obj
                .get("messages")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`messages` is not a list".into()))?;
            let mut out = Vec::new();
            let mut size = 0;
            for (i, m) in list.iter().enumerate() {
                let message = message(m, &format!("{at}messages[{i}]"))?;
                size += message.text.len();
                // The messages past 500, or past 1 MB of text in all, are cut (G8 items 19, 38).
                if out.len() == MAX_ROWS || size > MAX_TEXT {
                    truncated = true;
                    break;
                }
                out.push(message);
            }
            TabBody::Thread(out)
        }
        "sections" if top => {
            let list = obj
                .get("sections")
                .and_then(Value::as_array)
                .ok_or_else(|| shape("`sections` is not a list".into()))?;
            if list.len() > MAX_SECTIONS {
                return Err(shape(format!("more than {MAX_SECTIONS} sections")));
            }
            let mut out = Vec::new();
            for (i, section) in list.iter().enumerate() {
                let p = part(section, plugin_dir, &format!("sections[{i}]: "), false)?;
                truncated |= p.truncated;
                out.push(Section {
                    title: section.get("title").map(cell).unwrap_or_default(),
                    body: p.body,
                    actions: p.actions,
                    more: p.more,
                });
            }
            TabBody::Sections(out)
        }
        "sections" => return Err(shape("a section cannot hold sections".into())),
        "form" => {
            let f = form(obj, plugin_dir, at)?;
            truncated |= f.truncated;
            TabBody::Form(f)
        }
        "bang_don" if top => {
            let (o, m, cut) = crate::plugin_bang::orders(obj, plugin_dir, at)?;
            more = m;
            truncated |= cut;
            TabBody::Orders(Box::new(o))
        }
        // The data store answers in the same envelope: `hoi`, `loi`, `loi_o`, `xong`.
        "kho_tri_thuc" | "kho_du_lieu" if top => {
            TabBody::Kho(Box::new(crate::plugin_kho::kho(obj, at)?))
        }
        "sua_nhieu" if top => TabBody::Edited(Box::new(crate::plugin_bang::edited(obj))),
        "che_do_xem_ds" if top => TabBody::Views(Box::new(crate::plugin_bang::views(obj, at)?)),
        "tag_ds" | "tim_goi_y" | "tim_nguoi" | "auto_ds" | "thong_bao" if top => {
            TabBody::Side(Box::new(crate::plugin_tim::side(view, obj, at)?))
        }
        "gia_tri_cot" if top => TabBody::Values(crate::plugin_bang::col_values(obj)),
        other => return Err(shape(format!("unknown view `{other}`"))),
    };
    let mut actions = Vec::new();
    // `sections[2]: ` reads `sections[2].actions[0]` in front of a button.
    let place = at
        .strip_suffix(": ")
        .map(|s| format!("{s}."))
        .unwrap_or_default();
    let declared = obj.get("actions").and_then(Value::as_array);
    for (i, a) in declared.into_iter().flatten().enumerate() {
        // A button without a label, or whose program is not the plugin's, is left out, as before.
        let Some(action) = action(a, plugin_dir) else {
            continue;
        };
        let at = format!("{place}actions[{i}]");
        more.inputs.push(inputs(a.get("inputs"), &at)?);
        more.timeouts.push(timeout_of(a.get("timeout_s"), &at)?);
        actions.push(action);
    }
    Ok(Part {
        body,
        actions,
        more,
        truncated,
    })
}

type Obj = serde_json::Map<String, Value>;

/// A `form`, checked: each field has a name of its own, a known kind and a value that fits it
/// (G13 items 1, 2, 14, 15, 25, 27, 31). A wrong field refuses the screen and is named.
fn form(obj: &Obj, plugin_dir: &Path, at: &str) -> Result<Form, TabError> {
    form_with(obj, plugin_dir, at, false)
}

/// The `groups` of an answer that is not a screen, read like a form's; `can_edit` lets a field that
/// says `editable` be edited without a `save` command (G16: the order window saves with `luu`).
pub fn form_of_groups(groups: &Value, plugin_dir: &Path, can_edit: bool) -> Result<Form, TabError> {
    let mut obj = Obj::new();
    obj.insert("groups".into(), groups.clone());
    form_with(&obj, plugin_dir, "", can_edit)
}

fn form_with(obj: &Obj, plugin_dir: &Path, at: &str, can_edit: bool) -> Result<Form, TabError> {
    let shape = |m: String| TabError::Shape(format!("{at}{m}"));
    let text = |o: &Obj, key: &str| {
        o.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let header = match obj.get("header") {
        None | Some(Value::Null) => None,
        Some(h) => {
            let h = h
                .as_object()
                .ok_or_else(|| shape("`header` is not an object".into()))?;
            let link = match h.get("link").and_then(Value::as_str) {
                None | Some("") => None,
                Some(l) if l.len() > "https://".len() && l.starts_with("https://") => {
                    Some(l.to_owned())
                }
                Some(l) => {
                    return Err(shape(format!(
                        "header.link `{l}` does not start with https://"
                    )));
                }
            };
            let color = rgb_of(h.get("color"))
                .map_err(|c| shape(format!("header.color `{c}` is not #rrggbb")))?;
            Some(FormHeader {
                title: text(h, "title"),
                subtitle: text(h, "subtitle"),
                color,
                link,
            })
        }
    };
    let list = obj
        .get("groups")
        .and_then(Value::as_array)
        .ok_or_else(|| shape("`groups` is not a list".into()))?;
    // A command that is not the plugin's is left out, as a button's is; with none, nothing is editable.
    let save = obj.get("save").and_then(|s| {
        Some(FormCommand {
            label: text(s.as_object()?, "label"),
            command: command_of(s, plugin_dir)?,
        })
    });
    let mut truncated = false;
    let mut names = BTreeSet::new();
    let mut groups = Vec::new();
    let mut count = 0;
    'groups: for (g, group) in list.iter().enumerate() {
        if g == MAX_GROUPS {
            truncated = true;
            break;
        }
        let group = group
            .as_object()
            .ok_or_else(|| shape(format!("groups[{g}] is not an object")))?;
        let declared = match group.get("fields") {
            None | Some(Value::Null) => &[][..],
            Some(v) => v
                .as_array()
                .ok_or_else(|| shape(format!("groups[{g}].fields is not a list")))?,
        };
        let mut fields = Vec::new();
        for (i, f) in declared.iter().enumerate() {
            if count == MAX_FIELDS {
                truncated = true;
                groups.push(FormGroup {
                    title: text(group, "title"),
                    fields,
                });
                break 'groups;
            }
            let at = format!("{at}groups[{g}].fields[{i}]");
            let can_save = can_edit || save.is_some();
            let field = field(f, &at, plugin_dir, can_save, &mut truncated)?;
            if !names.insert(field.name.clone()) {
                return Err(TabError::Shape(format!(
                    "{at}: the name `{}` is used twice",
                    field.name
                )));
            }
            fields.push(field);
            count += 1;
        }
        groups.push(FormGroup {
            title: text(group, "title"),
            fields,
        });
    }
    Ok(Form {
        header,
        groups,
        save,
        truncated,
    })
}

/// `#rrggbb`, or none; the text of a colour that is not one comes back as the error.
pub(crate) fn rgb_of(v: Option<&Value>) -> Result<Option<Rgb>, String> {
    let Some(text) = v.and_then(Value::as_str) else {
        return Ok(None);
    };
    let hex = text
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.is_ascii());
    let part = |i: usize| hex.and_then(|h| u8::from_str_radix(&h[i..i + 2], 16).ok());
    match (part(0), part(2), part(4)) {
        (Some(r), Some(g), Some(b)) => Ok(Some(Rgb { r, g, b })),
        _ => Err(text.to_owned()),
    }
}

/// Like [`rgb_of`], but a colour that is not text is wrong too (G14 item 16).
fn strict_rgb(v: Option<&Value>) -> Result<Option<Rgb>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(_)) => rgb_of(v),
        Some(other) => Err(other.to_string()),
    }
}

/// One cell of a rich table: text, `{text}`, `{pills}` or `{people}`.
fn rich_cell(v: &Value, text_of: &dyn Fn(&Value) -> String) -> Result<Cell, String> {
    let Value::Object(o) = v else {
        return Ok(Cell::Text(text_of(v)));
    };
    let (key, value) = match o.iter().next() {
        Some((k, v)) if o.len() == 1 && matches!(k.as_str(), "text" | "pills" | "people") => {
            (k.as_str(), v)
        }
        _ => return Err("a cell is text, or one of `text`, `pills`, `people`".into()),
    };
    if key == "text" {
        return (value.as_str())
            .map(|t| Cell::Text(t.to_owned()))
            .ok_or_else(|| "`text` is not text".into());
    }
    let name = if key == "pills" { "label" } else { "name" };
    let list = (value.as_array()).ok_or_else(|| format!("`{key}` is not a list"))?;
    let mut items = Vec::new();
    for p in list.iter().take(MAX_PILLS) {
        let label = (p.get(name).and_then(Value::as_str))
            .ok_or_else(|| format!("an entry of `{key}` has no text `{name}`"))?;
        let color = strict_rgb(p.get("color")).map_err(|t| format!("colour {t} is not #rrggbb"))?;
        items.push(Pill {
            label: label.to_owned(),
            color,
        });
    }
    let hidden = list.len().saturating_sub(MAX_PILLS);
    Ok(if key == "pills" {
        Cell::Pills { items, hidden }
    } else {
        Cell::People { items, hidden }
    })
}

/// A group row's `label`, `count` and `level` (G14 item 3).
fn group_of(g: &Value) -> Result<GroupRow, String> {
    let label = (g.get("label").and_then(Value::as_str)).ok_or("a group needs a text `label`")?;
    let count = (g.get("count").and_then(Value::as_u64))
        .ok_or("a group needs a whole `count` of 0 or more")?;
    let level = match g.get("level").and_then(Value::as_u64) {
        Some(l @ (1 | 2)) => l as u8,
        _ => return Err("a group `level` is 1 or 2".into()),
    };
    Ok(GroupRow {
        label: label.to_owned(),
        count: count as usize,
        level,
    })
}

fn field(
    f: &Value,
    at: &str,
    plugin_dir: &Path,
    can_save: bool,
    truncated: &mut bool,
) -> Result<Field, TabError> {
    let o = f
        .as_object()
        .ok_or_else(|| TabError::Shape(format!("{at} is not an object")))?;
    let text = |key: &str| o.get(key).and_then(Value::as_str).unwrap_or_default();
    let name = text("name").to_owned();
    if name.is_empty() {
        return Err(TabError::Shape(format!("{at} has no `name`")));
    }
    let bad = |m: String| TabError::Shape(format!("{at} `{name}`: {m}"));
    let kind = FieldKind::named(text("kind"))
        .ok_or_else(|| bad(format!("unknown kind `{}`", text("kind"))))?;
    let value = field_value(kind, o.get("value")).map_err(bad)?;
    let mut choices = Vec::new();
    let declared = o.get("choices").and_then(Value::as_array);
    for (j, c) in declared.into_iter().flatten().enumerate() {
        if j == MAX_CHOICES {
            *truncated = true;
            break;
        }
        let (value, label, color) = match c {
            Value::String(s) => (s.as_str(), s.as_str(), None),
            Value::Object(c) => {
                let value = c
                    .get("value")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad(format!("choices[{j}] has no `value`")))?;
                let label = c.get("label").and_then(Value::as_str).unwrap_or(value);
                let color = rgb_of(c.get("color"))
                    .map_err(|x| bad(format!("choices[{j}].color `{x}` is not #rrggbb")))?;
                (value, label, color)
            }
            _ => return Err(bad(format!("choices[{j}] is not a string or an object"))),
        };
        choices.push(FormChoice {
            value: value.to_owned(),
            label: label.to_owned(),
            color,
        });
    }
    let flag = |key: &str| o.get(key).and_then(Value::as_bool).unwrap_or(false);
    Ok(Field {
        label: text("label").to_owned(),
        kind,
        value,
        choices,
        editable: can_save && flag("editable"),
        required: flag("required"),
        placeholder: Some(text("placeholder"))
            .filter(|p| !p.is_empty())
            .unwrap_or(DEFAULT_PLACEHOLDER)
            .to_owned(),
        // A name outside the set falls back to the icon of the kind.
        icon: FormIcon::named(text("icon")).unwrap_or_else(|| kind.icon()),
        open: o.get("open").and_then(|c| command_of(c, plugin_dir)),
        name,
    })
}

/// A field's `value` as its kind wants it; a missing, `null` or empty one is [`FieldValue::Empty`].
fn field_value(kind: FieldKind, v: Option<&Value>) -> Result<FieldValue, String> {
    use FieldKind as K;
    let strings = |a: &[Value]| -> Result<Vec<String>, String> {
        (a.iter())
            .map(|x| {
                x.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "`value` has an item that is not a string".to_owned())
            })
            .collect()
    };
    let value = match (kind, v) {
        (_, None | Some(Value::Null)) => FieldValue::Empty,
        (K::Text | K::Multiline | K::Link | K::Choice, Some(Value::String(s))) => {
            FieldValue::Text(s.clone())
        }
        (K::Number, Some(Value::Number(n))) => match n.as_f64().filter(|n| n.is_finite()) {
            Some(n) => FieldValue::Number(n),
            None => return Err("`value` is not a finite number".into()),
        },
        (K::Date, Some(Value::String(s))) if s.is_empty() => FieldValue::Empty,
        (K::Date, Some(Value::String(s))) if is_date(s) => FieldValue::Date(
            chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| e.to_string())?,
        ),
        (K::Date, Some(_)) => return Err("`value` is not a date as YYYY-MM-DD".into()),
        (K::DateTime, Some(Value::String(s))) if s.is_empty() => FieldValue::Empty,
        (K::DateTime, Some(Value::String(s))) if s.len() == 16 => {
            let t = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
                .map_err(|_| "`value` is not a time as YYYY-MM-DDTHH:MM".to_owned())?;
            FieldValue::DateTime(t)
        }
        (K::DateTime, Some(_)) => return Err("`value` is not a time as YYYY-MM-DDTHH:MM".into()),
        (K::MultiChoice | K::Person, Some(Value::Array(a))) => FieldValue::Many(strings(a)?),
        (K::Person, Some(Value::String(s))) => FieldValue::Many(vec![s.clone()]),
        (K::Files, Some(Value::Array(a))) => FieldValue::Files(
            a.iter()
                .map(|f| {
                    let name =
                        (f.get("name").and_then(Value::as_str)).ok_or("a file has no `name`")?;
                    let value = f.get("value").and_then(Value::as_str).unwrap_or(name);
                    Ok(FileRef {
                        name: name.to_owned(),
                        value: value.to_owned(),
                    })
                })
                .collect::<Result<_, String>>()?,
        ),
        _ => return Err(format!("`value` does not fit the kind {kind:?}")),
    };
    Ok(match value {
        FieldValue::Text(s) if s.is_empty() => FieldValue::Empty,
        FieldValue::Many(a) if a.is_empty() => FieldValue::Empty,
        FieldValue::Files(a) if a.is_empty() => FieldValue::Empty,
        other => other,
    })
}

/// One message of a `thread`; its images and the paths of its files are checked here, so the
/// app only ever draws what passed (G8 items 16, 40).
fn message(m: &Value, at: &str) -> Result<Message, TabError> {
    let text = |key: &str| {
        m.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let list = |key: &str| {
        m.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
    };
    let mut images = Vec::new();
    for (j, image) in list("images") {
        let bad = |why: &str| TabError::Shape(format!("{at}.images[{j}]: {why}"));
        let path = PathBuf::from(image.as_str().ok_or_else(|| bad("not a path"))?);
        if !path.is_absolute() {
            return Err(bad(
                "an image must be a full path to a file on this computer",
            ));
        }
        let kind = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if !IMAGE_TYPES.contains(&kind.as_str()) {
            return Err(bad("not a png, jpg, jpeg, gif or webp file"));
        }
        match std::fs::metadata(&path) {
            Ok(meta) if meta.is_file() && meta.len() <= MAX_IMAGE => images.push(path),
            Ok(meta) if meta.is_file() => return Err(bad("larger than 10 MB")),
            _ => return Err(bad("the file does not exist")),
        }
    }
    let mut files = Vec::new();
    for (j, file) in list("files") {
        let path = match file.get("path").and_then(Value::as_str) {
            Some(p) if !Path::new(p).is_absolute() => {
                return Err(TabError::Shape(format!(
                    "{at}.files[{j}]: `path` must be a full path"
                )));
            }
            p => p.map(PathBuf::from),
        };
        let name = file
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        files.push(Attachment { name, path });
    }
    Ok(Message {
        author: text("author"),
        time: text("time"),
        text: text("text"),
        images,
        files,
    })
}

/// The `command` of a button or of `row_action`, if its program is the plugin's or on `PATH`.
fn command_of(a: &Value, plugin_dir: &Path) -> Option<Vec<String>> {
    let command: Vec<String> = a
        .get("command")?
        .as_array()?
        .iter()
        .map(|c| c.as_str().map(str::to_owned))
        .collect::<Option<_>>()?;
    program_ok(plugin_dir, command.first()?).then_some(command)
}

fn action(a: &Value, plugin_dir: &Path) -> Option<Action> {
    let label = a.get("label")?.as_str()?.to_owned();
    let command = command_of(a, plugin_dir)?;
    Some(Action { label, command })
}

/// A button's `timeout_s`: a whole number of seconds from 1 to [`MAX_TIMEOUT_S`].
fn timeout_of(v: Option<&Value>, at: &str) -> Result<Option<Duration>, TabError> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_u64().filter(|s| (1..=MAX_TIMEOUT_S).contains(s)) {
            Some(s) => Ok(Some(Duration::from_secs(s))),
            None => Err(TabError::Shape(format!(
                "{at}.timeout_s must be a whole number from 1 to {MAX_TIMEOUT_S}"
            ))),
        },
    }
}

/// A button's `inputs`, checked: each has a name of its own and a known kind (G8 items 3, 4, 29 to 31).
fn inputs(v: Option<&Value>, at: &str) -> Result<Vec<InputDecl>, TabError> {
    let shape = |m: String| TabError::Shape(m);
    let list = match v {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or_else(|| shape(format!("{at}.inputs is not a list")))?,
    };
    if list.len() > MAX_INPUTS {
        return Err(shape(format!(
            "{at}.inputs has more than {MAX_INPUTS} inputs"
        )));
    }
    let mut out: Vec<InputDecl> = Vec::new();
    for (j, input) in list.iter().enumerate() {
        let at = format!("{at}.inputs[{j}]");
        let text = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or_default();
        let name = text("name");
        if name.is_empty() {
            return Err(shape(format!("{at} has no `name`")));
        }
        if out.iter().any(|o| o.name == name) {
            return Err(shape(format!("{at}: the name `{name}` is used twice")));
        }
        let default = text("default").to_owned();
        let kind = match text("kind") {
            "text" => InputKind::Text,
            "multiline" => InputKind::Multiline,
            "file" => InputKind::File,
            "date" => {
                if !default.is_empty() && !is_date(&default) {
                    return Err(shape(format!("{at}: `default` is not a YYYY-MM-DD date")));
                }
                InputKind::Date
            }
            "choice" => {
                let all = choices(input.get("choices"));
                if !default.is_empty() && !all.iter().any(|c| c.value == default) {
                    return Err(shape(format!("{at}: `default` is not one of the choices")));
                }
                InputKind::Choice(all)
            }
            other => return Err(shape(format!("{at}: unknown kind `{other}`"))),
        };
        out.push(InputDecl {
            name: name.to_owned(),
            label: text("label").to_owned(),
            kind,
            default,
            required: input
                .get("required")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    Ok(out)
}

/// `choices`: each a bare string (sent and shown) or `{ value, label }`; none is allowed.
fn choices(v: Option<&Value>) -> Vec<Choice> {
    let one = |c: &Value| match c {
        Value::String(s) => Some(Choice {
            value: s.clone(),
            label: s.clone(),
        }),
        Value::Object(o) => {
            let value = o.get("value")?.as_str()?.to_owned();
            let label = o
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or(&value)
                .to_owned();
            Some(Choice { value, label })
        }
        _ => None,
    };
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(one)
        .collect()
}

/// A relative program that exists in the plugin folder resolves to it; anything else stays as written.
fn resolve(plugin_dir: &Path, program: &str) -> String {
    let local = plugin_dir.join(program);
    if Path::new(program).is_relative() && local.exists() {
        local.to_string_lossy().into_owned()
    } else {
        program.to_owned()
    }
}

/// Whether an action may start `program`: a file inside the plugin folder, or a name found on `PATH`.
fn program_ok(plugin_dir: &Path, program: &str) -> bool {
    let p = Path::new(program);
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    if p.is_absolute() {
        let inside = |a: &Path, b: &Path| a.canonicalize().ok().zip(b.canonicalize().ok());
        return inside(p, plugin_dir).is_some_and(|(a, root)| a.starts_with(root) && a.is_file());
    }
    if plugin_dir.join(p).is_file() {
        return true;
    }
    // A bare name only: `sub\x` that is not in the plugin folder is not looked up on PATH.
    p.components().count() == 1 && on_path(program)
}

fn on_path(name: &str) -> bool {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    };
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| {
            let at = |n: String| -> PathBuf { dir.join(n) };
            at(name.to_owned()).is_file() || exts.iter().any(|e| at(format!("{name}{e}")).is_file())
        })
    })
}
