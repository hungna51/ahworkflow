//! The area of a plugin's `[[tab]]` (G5b P7): runs the tab's command, then draws the table, list or
//! text it printed, with the buttons it offered. Also the left-bar items for the plugins that are on.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5b-plan.md` D6.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ahw_core::plugin_bang::{self, ViewOp};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{
    self, Action, Field, Form as FormData, InputDecl, InputError, InputKind, Message, More, Screen,
    TabBody, TabView,
};
use ahw_core::plugins::{PluginManager, Status};
use ahw_core::registry::PathKind;
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::company::Health;
use crate::plugin_form::{Edit, FormEdit};
use crate::plugins_page::Rev;
use crate::shell::PluginNav;
use crate::strings::t;

/// The Orders tab: its plugin and name.
pub fn orders_tab(manager: &PluginManager) -> Option<(String, String)> {
    let (id, ..) = crate::order_ai::teams_tab(manager)?;
    let tabs = manager.info(&id)?.tabs;
    let tab = (tabs.into_iter()).find(|tab| plugin_bang::is_orders_command(&tab.command))?;
    Some((id, tab.name))
}

/// One left-bar item per `[[tab]]` of every plugin that is on, in plugin order. A tab placed
/// in the settings page is drawn there instead.
pub fn nav_items(manager: &PluginManager) -> Vec<PluginNav> {
    let mut items = Vec::new();
    for row in manager.list() {
        if row.status != Status::Enabled {
            continue;
        }
        let Some(info) = manager.info(&row.id) else {
            continue;
        };
        for tab in info.tabs {
            if tab.place == ahw_core::plugin::TabPlace::Settings {
                continue;
            }
            items.push(PluginNav {
                plugin: row.id.clone(),
                tab: tab.name,
                title: tab.title,
                icon: tab.icon,
            });
        }
    }
    items
}

/// The names of the two store tabs, whatever plugin has them.
const STORE_TABS: [(&str, &str); 2] = [
    ("kho-tri-thuc", "nav.knowledge"),
    ("kho-du-lieu", "nav.data"),
];

/// The title a tab has in every install.
pub fn title_of(plugin: &str, tab: &str) -> Option<&'static str> {
    if (plugin, tab) == ("teams", "don") {
        return Some(t("nav.orders"));
    }
    let at = STORE_TABS.iter().find(|a| a.0 == tab)?;
    Some(t(at.1))
}

/// `items` with the store tabs first, once, for the plugin `store` of the company on screen (G30
/// spec 25). `keep`: there is a company, so they stay when its plugin is off and say why.
pub fn with_stores(items: Vec<PluginNav>, store: Option<&str>, keep: bool) -> Vec<PluginNav> {
    let is_store = |n: &PluginNav| STORE_TABS.iter().any(|s| s.0 == n.tab);
    let (own, mut rest): (Vec<_>, Vec<_>) = items.into_iter().partition(is_store);
    let mut all: Vec<PluginNav> = (STORE_TABS.iter())
        .filter_map(|(tab, title)| {
            let of = |n: &&PluginNav| n.tab == *tab;
            let found = (own.iter().filter(of))
                .find(|n| Some(n.plugin.as_str()) == store)
                .or_else(|| own.iter().find(of).filter(|_| store.is_none()));
            let nav = match (found, store) {
                (Some(n), _) => n.clone(),
                (None, Some(plugin)) if keep => PluginNav {
                    plugin: plugin.to_owned(),
                    tab: (*tab).to_owned(),
                    title: String::new(),
                    icon: None,
                },
                _ => return None,
            };
            Some(PluginNav {
                title: t(title).to_owned(),
                ..nav
            })
        })
        .collect();
    for n in &mut rest {
        if let Some(title) = title_of(&n.plugin, &n.tab) {
            title.clone_into(&mut n.title);
        }
    }
    rest.sort_by_key(|n| title_of(&n.plugin, &n.tab).is_none());
    all.append(&mut rest);
    all
}

/// The plugin folder and command of one tab, when that plugin is on and declares it.
pub fn target(manager: &PluginManager, plugin: &str, tab: &str) -> Option<(PathBuf, Vec<String>)> {
    let on = manager
        .list()
        .iter()
        .any(|r| r.id == plugin && r.status == Status::Enabled);
    let decl = manager
        .info(plugin)
        .filter(|_| on)?
        .tabs
        .into_iter()
        .find(|d| d.name == tab)?;
    Some((manager.plugin_dir(plugin), decl.command))
}

/// What the area shows.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Loading,
    Ready(TabView),
    Failed(String),
}

#[cfg(test)]
use ahw_core::plugin_tab::TabError;
#[cfg(test)]
type Runner = dyn Fn(&Path, &[String]) -> Result<TabView, TabError>;

/// Runs `command` through `run` and turns the outcome into a [`State`].
#[cfg(test)]
fn exec(run: &Runner, dir: &Path, command: &[String]) -> State {
    match run(dir, command) {
        Ok(v) => State::Ready(v),
        Err(e) => State::Failed(e.to_string()),
    }
}

/// Longest `tab sua-nhieu` may run (it writes up to 500 orders).
const EDIT_MANY_TIMEOUT: Duration = Duration::from_secs(300);
/// The store waits up to 30 s for the sheet, then answers with all its lists.
const SHEET_TIMEOUT: Duration = Duration::from_secs(90);

/// What a click runs: a button, a row of a table, or what a form does (G13).
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Action(usize),
    Row(String),
    /// Lưu of a form, with the `inputs` it sends: only the fields that changed.
    Save(Value),
    /// A file of a `files` field of a form: the field, and the value the file has there.
    Open {
        field: String,
        file: String,
    },
    /// A query of the Orders tab (G14 v2 A3): the whole stdin of the tab's own command.
    Query(Value),
    /// Add, rename or delete a saved view: runs the plugin's view command.
    Views(ViewOp),
    /// The distinct values of a column of the source on the screen, for Filters.
    Values(String),
    /// The next page of the Orders tab: the query of the screen with the cursor it gave (G14 v2 A6).
    Page,
    /// Write the columns the user touched on several orders: the stdin of `tab sua-nhieu`.
    EditMany(Value),
}

/// The form of the screen itself, or of one of its sections.
fn form_in(state: &State, section: Option<usize>) -> Option<&FormData> {
    let State::Ready(view) = state else {
        return None;
    };
    let body = match (section, &view.body) {
        (None, body) => body,
        (Some(k), TabBody::Sections(all)) => &all.get(k)?.body,
        _ => return None,
    };
    match body {
        TabBody::Form(form) => Some(form),
        _ => None,
    }
}

/// The first attached file with a path in the screen: what a click on a file of a form opens (G13 item 12).
pub fn first_path(state: &State) -> Option<PathBuf> {
    fn of(body: &TabBody) -> Option<PathBuf> {
        match body {
            TabBody::Thread(all) => (all.iter())
                .flat_map(|m| m.files.iter())
                .find_map(|f| f.path.clone()),
            TabBody::Sections(all) => all.iter().find_map(|s| of(&s.body)),
            _ => None,
        }
    }
    match state {
        State::Ready(view) => of(&view.body),
        _ => None,
    }
}

/// One click: where it was (`section` is `None` for the screen's own buttons and rows) and what
/// the user typed in the inputs of that button, in the order they are declared.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub section: Option<usize>,
    pub target: Target,
    pub values: Vec<(String, String)>,
}

/// One command to run. `at` tells a run from the newer ones that began after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub dir: PathBuf,
    pub command: Vec<String>,
    pub stdin: Value,
    pub timeout: Duration,
    pub at: u32,
}

/// Runs `job` for real, with the settings of `plugin` as they are saved now (G8 item 1).
/// A store plugin runs for `company`, chosen when its screen was drawn.
pub fn run_job(
    manager: Option<&PluginManager>,
    plugin: &str,
    company: Option<&str>,
    job: &Job,
) -> Result<Screen, String> {
    let env = match manager {
        Some(m) if company.is_some() => m.process_env_for(plugin, company)?,
        Some(m) => m.process_env(plugin)?,
        None => ProcessEnv::default(),
    };
    let screen = plugin_tab::run_json(&job.dir, &job.command, &job.stdin, &env, job.timeout)
        .and_then(|v| Ok((plugin_tab::read_screen(&v, &job.dir)?, v)));
    let (screen, answer) = screen.map_err(|e| e.to_string())?;
    if plugin_bang::is_orders_command(&job.command) {
        crate::order_beat::keep_list(&crate::data_dir(), plugin, &job.stdin, &screen, &answer);
    }
    Ok(screen)
}

/// Shows the kept list of what `job` asks for while it runs.
async fn show_kept(
    manager: Option<Arc<PluginManager>>,
    plugin: String,
    job: Job,
    mut panel: Signal<Panel>,
) {
    let Some(which) = panel.peek().kept_for(&job.stdin) else {
        return;
    };
    let at = job.at;
    let kept = tokio::task::spawn_blocking(move || {
        let who = crate::order_beat::account(manager.as_deref(), &plugin, &job.dir, &job.command);
        crate::order_beat::kept_list(&crate::data_dir(), &plugin, &job.dir, &who, which)
    });
    if let Ok(Some((screen, kept_at))) = kept.await {
        panel.write().show_copy(at, screen, kept_at);
    }
}

/// Runs a command next to the tab's own (search hints, tags) off the UI thread, without touching the
/// screen or the busy state (G14 v2 A5).
#[derive(Clone)]
pub struct SideRun {
    plugin: String,
    dir: PathBuf,
    command: Vec<String>,
    manager: Option<Arc<PluginManager>>,
    company: Option<String>,
}

impl PartialEq for SideRun {
    fn eq(&self, o: &Self) -> bool {
        let same = match (&self.manager, &o.manager) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same && self.company == o.company
            && (&self.plugin, &self.dir, &self.command) == (&o.plugin, &o.dir, &o.command)
    }
}

impl SideRun {
    pub fn new(
        manager: Option<Arc<PluginManager>>,
        plugin: String,
        dir: PathBuf,
        command: Vec<String>,
    ) -> Self {
        Self {
            plugin,
            dir,
            command,
            manager,
            company: None,
        }
    }

    pub fn for_company(mut self, company: Option<String>) -> Self {
        self.company = company;
        self
    }

    /// `word` is the last word of the command: `tim-goi-y`, `tim-nguoi`, `tag`.
    pub async fn call(
        &self,
        word: &str,
        stdin: Value,
    ) -> Result<ahw_core::plugin_tim::Side, String> {
        self.call_within(word, stdin, plugin_tab::TIMEOUT).await
    }

    pub async fn call_within(
        &self,
        word: &str,
        stdin: Value,
        timeout: Duration,
    ) -> Result<ahw_core::plugin_tim::Side, String> {
        let command = ahw_core::plugin_tim::side_command(&self.command, word)
            .ok_or_else(|| t("orders.side_none").to_owned())?;
        let job = Job {
            dir: self.dir.clone(),
            command,
            stdin,
            timeout,
            at: 0,
        };
        let (manager, plugin) = (self.manager.clone(), self.plugin.clone());
        let company = self.company.clone();
        let screen = tokio::task::spawn_blocking(move || {
            run_job(manager.as_deref(), &plugin, company.as_deref(), &job)
        })
        .await
        .map_err(|e| e.to_string())??;
        match screen.view.body {
            TabBody::Side(s) => Ok(*s),
            _ => Err(t("orders.side_none").to_owned()),
        }
    }
}

/// One tab's area: which command it runs now (the tab's own at first, then a button's) and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    dir: PathBuf,
    now: Vec<String>,
    pub state: State,
    /// What G8 adds to the screen in `state`.
    pub more: More,
    /// The click whose command runs now; the screen stays while it does (G8 item 10).
    pub busy: Option<Run>,
    /// Why the last click failed; the screen stays then too (G8 item 11).
    pub notice: Option<String>,
    /// What is being edited in the forms of the screen, by section; gone when the screen is replaced
    /// or the tab is left (G13 item 13).
    pub edits: BTreeMap<Option<usize>, FormEdit>,
    /// Goes up with every new screen, so the inputs start again from its defaults.
    pub shown: u32,
    /// Goes up with every answer, also one that keeps the screen (the Orders tab), so its table is built again.
    pub rev: u32,
    /// A run to start when the one that ended asks for it: a view deleted while it was the one showing.
    pub follow: Option<Run>,
    /// The answer of the last "Sửa N đơn"; cleared when the next one starts.
    pub edited: Option<ahw_core::plugin_bang::Edited>,
    /// Goes up when orders were written, so the tag counts are asked again.
    pub recount: u32,
    /// A page failed: the table does not ask again by itself until "Thử lại" or a new query.
    pub page_failed: bool,
    /// When the list on screen was read, while it is a copy kept on this computer.
    pub copy: Option<u64>,
    /// The screen itself is being read, at first or by a query.
    pub renewing: bool,
    /// The stdin that made the screen: the next page repeats it with the cursor.
    last: Option<Value>,
    /// The stdin of the query that runs now; it becomes `last` when the screen comes.
    sent: Option<Value>,
    seq: u32,
}

impl Panel {
    pub fn new(dir: PathBuf, own: Vec<String>) -> Self {
        Self {
            dir,
            now: own,
            state: State::Loading,
            more: More::default(),
            busy: None,
            notice: None,
            edits: BTreeMap::new(),
            shown: 0,
            rev: 0,
            follow: None,
            edited: None,
            recount: 0,
            page_failed: false,
            copy: None,
            renewing: false,
            last: None,
            sent: None,
            seq: 0,
        }
    }

    fn job_of(&mut self, command: Vec<String>, stdin: Value, timeout: Duration) -> Job {
        self.seq += 1;
        Job {
            dir: self.dir.clone(),
            command,
            stdin,
            timeout,
            at: self.seq,
        }
    }

    /// The run of the tab's command (at first, and on "Thử lại").
    pub fn load(&mut self) -> Job {
        self.busy = None;
        // The Orders tab asks for its data form with a `truy_van`; any other tab sends nothing (G14 v2 A3).
        let stdin = if plugin_bang::is_orders_command(&self.now) {
            plugin_bang::first_stdin()
        } else {
            json!({})
        };
        self.sent = Some(stdin.clone());
        self.renewing = true;
        self.job_of(self.now.clone(), stdin, plugin_tab::TIMEOUT)
    }

    /// The buttons and extras of the screen itself, or of one of its sections.
    fn part(&self, section: Option<usize>) -> Option<(&[Action], &More)> {
        let State::Ready(view) = &self.state else {
            return None;
        };
        match (section, &view.body) {
            (None, _) => Some((&view.actions, &self.more)),
            (Some(k), TabBody::Sections(all)) => all.get(k).map(|s| (&s.actions[..], &s.more)),
            _ => None,
        }
    }

    /// A click: the job to run, unless a command already runs or there is no such button or row.
    /// What the user typed goes on stdin only (G8 N4).
    pub fn start(&mut self, run: Run) -> Option<Job> {
        if self.busy.is_some() {
            return None;
        }
        // Only a list that was just read is paged, edited or changed (`docs/specs/mo-don-nhanh.md` A7.2).
        let query = matches!(run.target, Target::Query(_));
        let orders = matches!(&self.state, State::Ready(v) if matches!(v.body, TabBody::Orders(_)));
        if orders && (self.copy.is_some() || self.renewing) && !query {
            return None;
        }
        let (command, stdin, timeout) = match &run.target {
            Target::Action(i) => {
                let (actions, more) = self.part(run.section)?;
                let stdin = if run.values.is_empty() {
                    json!({})
                } else {
                    let inputs: serde_json::Map<String, Value> =
                        (run.values.iter().cloned().map(|(k, v)| (k, v.into()))).collect();
                    json!({ "inputs": inputs })
                };
                let limit = more.timeouts.get(*i).copied().flatten();
                (actions.get(*i)?.command.clone(), stdin, limit)
            }
            // A row has the time limit of the tab's own command (G8 item 36).
            Target::Row(id) => {
                let (_, more) = self.part(run.section)?;
                (more.row_action.clone()?, json!({ "row": id }), None)
            }
            // A form's commands have the 30 seconds of a button that declares no limit (G13 items 11, 12).
            Target::Save(inputs) => {
                let form = form_in(&self.state, run.section)?;
                (
                    form.save.as_ref()?.command.clone(),
                    json!({ "inputs": inputs }),
                    None,
                )
            }
            Target::Query(stdin) => {
                self.page_failed = false;
                self.sent = Some(stdin.clone());
                let limit = ahw_core::plugin_kho::reads_sheet(stdin).then_some(SHEET_TIMEOUT);
                (self.now.clone(), stdin.clone(), limit)
            }
            Target::Page => {
                self.page_failed = false;
                let State::Ready(TabView {
                    body: TabBody::Orders(o),
                    ..
                }) = &self.state
                else {
                    return None;
                };
                let cursor = o.cursor.as_deref().filter(|_| o.has_more)?;
                let stdin =
                    plugin_bang::page_stdin(self.last.as_ref()?, cursor, o.search_ids.as_deref());
                (self.now.clone(), stdin, None)
            }
            Target::EditMany(stdin) => {
                self.edited = None;
                // 500 orders: permissions 8 at a time, batches of 20, and waits for throttling (contract).
                (
                    plugin_bang::many_command(&self.now)?,
                    stdin.clone(),
                    Some(EDIT_MANY_TIMEOUT),
                )
            }
            Target::Views(op) => {
                let State::Ready(TabView {
                    body: TabBody::Orders(o),
                    ..
                }) = &self.state
                else {
                    return None;
                };
                (
                    plugin_bang::views_command(&self.now)?,
                    op.stdin(&o.source),
                    None,
                )
            }
            Target::Values(col) => {
                let State::Ready(TabView {
                    body: TabBody::Orders(o),
                    ..
                }) = &self.state
                else {
                    return None;
                };
                (
                    self.now.clone(),
                    plugin_bang::values_stdin(&o.source, col),
                    None,
                )
            }
            Target::Open { field, file } => {
                let form = form_in(&self.state, run.section)?;
                let field = form
                    .groups
                    .iter()
                    .flat_map(|g| &g.fields)
                    .find(|f: &&Field| f.name == *field)?;
                (field.open.clone()?, json!({ "file": file }), None)
            }
        };
        let job = self.job_of(command, stdin, timeout.unwrap_or(plugin_tab::TIMEOUT));
        self.renewing = query;
        self.busy = Some(run);
        Some(job)
    }

    /// Something done in a form: the job to run when it is Lưu and there is something to send.
    /// Nothing changes while a command runs (G8 item 10).
    pub fn form(&mut self, section: Option<usize>, what: Edit) -> Option<Job> {
        if self.busy.is_some() {
            return None;
        }
        let form = form_in(&self.state, section)?;
        let edit = self.edits.entry(section).or_default();
        if what == Edit::Save {
            if !edit.dirty(form) {
                return None;
            }
            let inputs = edit.inputs(form)?;
            return self.start(Run {
                section,
                target: Target::Save(inputs),
                values: vec![],
            });
        }
        edit.apply(form, what);
        if !edit.any_open() {
            self.edits.remove(&section);
        }
        None
    }

    /// A click on an attached file: the path to open in the Files pane, or `None` with the
    /// reason said in place when the file is no longer there (G8 item 40).
    pub fn open(&mut self, path: &Path) -> Option<PathBuf> {
        self.notice =
            (!path.is_file()).then(|| format!("{} {}", t("plugintab.filegone"), file_name(path)));
        self.notice.is_none().then(|| path.to_owned())
    }

    /// Which kept list can stand in for the answer to `stdin`: not one that is on screen already, a
    /// refresh would bring older values back for a moment.
    pub fn kept_for(&self, stdin: &Value) -> Option<Option<(String, String)>> {
        let which = plugin_bang::kept_as(stdin)?;
        let now = match &self.state {
            State::Ready(v) => match &v.body {
                TabBody::Orders(o) => Some((o.source.clone(), o.view.clone())),
                _ => None,
            },
            _ => None,
        };
        (now.is_none() || which != now && which.is_some()).then_some(which)
    }

    /// The kept list of what the run `at` asks for, read at `kept_at`: it shows until the run ends.
    pub fn show_copy(&mut self, at: u32, screen: Screen, kept_at: u64) {
        if at != self.seq || !self.renewing {
            return;
        }
        let over = matches!(&self.state, State::Ready(v) if matches!(v.body, TabBody::Orders(_)));
        self.state = State::Ready(screen.view);
        self.more = screen.more;
        self.notice = None;
        self.copy = Some(kept_at);
        self.shown += u32::from(!over);
        self.rev += 1;
    }

    /// The run `at` ended. One that a newer run has overtaken changes nothing (G8 item 42).
    pub fn finish(&mut self, at: u32, done: Result<Screen, String>) {
        if at != self.seq {
            return;
        }
        self.renewing = false;
        match (done, self.busy.take()) {
            (Ok(screen), ran) if matches!(screen.view.body, TabBody::Views(_)) => {
                self.views_done(screen, ran);
            }
            // The column is the one that was asked for, not the `cot` of the answer: a wrong or empty `cot`
            // must still settle the question, or Filters would ask it again for ever.
            (Ok(screen), ran) if matches!(screen.view.body, TabBody::Values(_)) => {
                if let Some(Run {
                    target: Target::Values(col),
                    ..
                }) = ran
                {
                    let TabBody::Values(v) = screen.view.body else {
                        return;
                    };
                    let values = if v.col == col { v.values } else { vec![] };
                    self.values_done(col, values);
                }
            }
            (
                Ok(screen),
                Some(Run {
                    target: Target::Page,
                    ..
                }),
            ) => self.page_done(screen),
            (Ok(screen), _) if matches!(screen.view.body, TabBody::Edited(_)) => {
                if let TabBody::Edited(e) = screen.view.body {
                    self.edited = Some(*e);
                    self.recount += 1;
                    self.notice = None;
                }
            }
            (Ok(mut screen), _) => {
                // The values Filters asked for stay while the screen is of the same source.
                if let (
                    State::Ready(TabView {
                        body: TabBody::Orders(old),
                        ..
                    }),
                    TabBody::Orders(new),
                ) = (&mut self.state, &mut screen.view.body)
                    && old.source == new.source
                {
                    new.col_values = std::mem::take(&mut old.col_values);
                }
                // A light answer of the knowledge store holds no lists: keep the ones on the screen (G18h).
                if let (
                    State::Ready(TabView {
                        body: TabBody::Kho(old),
                        ..
                    }),
                    TabBody::Kho(new),
                ) = (&self.state, &mut screen.view.body)
                {
                    **new = std::mem::take(&mut **new).over((**old).clone());
                }
                self.copy = None;
                self.last = self.sent.take();
                // An Orders screen over an Orders screen keeps the toolbar and its open panels (G14 v2 A3);
                // the knowledge store keeps its panel and what is typed in it (G18c).
                let keep = matches!(
                    (&self.state, &screen.view.body),
                    (
                        State::Ready(TabView {
                            body: TabBody::Orders(_),
                            ..
                        }),
                        TabBody::Orders(_)
                    ) | (
                        State::Ready(TabView {
                            body: TabBody::Kho(_),
                            ..
                        }),
                        TabBody::Kho(_)
                    )
                );
                self.state = State::Ready(screen.view);
                self.more = screen.more;
                self.notice = None;
                self.edits.clear();
                self.shown += u32::from(!keep);
                self.rev += 1;
            }
            // A plugin without `gia_tri_cot` leaves the panel on the values of the loaded rows; the reason is
            // logged and said in a note.
            (
                Err(why),
                Some(Run {
                    target: Target::Values(col),
                    ..
                }),
            ) => {
                eprintln!("gia_tri_cot `{col}`: {why}");
                self.values_done(col.clone(), vec![]);
                self.notice = Some(format!("{} {col}", t("orders.values_failed")));
            }
            // The list stays readable (A8); the reload button and the next look try again.
            (
                Err(why),
                None
                | Some(Run {
                    target: Target::Query(_),
                    ..
                }),
            ) if self.copy.is_some() => {
                self.sent = None;
                self.notice = Some(format!(
                    "{}. {}",
                    not_fresh(self.copy.unwrap_or_default()),
                    refusal(&why)
                ));
            }
            (Err(why), Some(run)) => {
                match run.target {
                    Target::Page => self.page_failed = true,
                    Target::Query(_) => self.sent = None,
                    // Some orders may have been written before it stopped: the box says so and the table is read again.
                    Target::EditMany(_) => {
                        self.recount += 1;
                        self.edited = Some(ahw_core::plugin_bang::Edited {
                            done: vec![],
                            failed: vec![],
                            unsure: true,
                        });
                    }
                    _ => {}
                }
                self.notice = Some(match run.target {
                    // The plugin's own words (Vietnamese) say what is wrong with a query.
                    Target::Query(_) | Target::Views(_) | Target::Page | Target::EditMany(_) => {
                        refusal(&why)
                    }
                    _ => format!("{} {why}", t("plugintab.error")),
                });
            }
            (Err(why), None) => self.state = State::Failed(why),
        }
    }

    /// The values of a column came (empty when the plugin has none to give): kept for Filters.
    fn values_done(&mut self, col: String, values: Vec<String>) {
        if let State::Ready(TabView {
            body: TabBody::Orders(o),
            ..
        }) = &mut self.state
        {
            o.col_values.insert(col, values);
            self.rev += 1;
        }
    }

    /// The next page of the Orders screen: its rows go under the ones shown; the table is not built again.
    fn page_done(&mut self, screen: Screen) {
        let TabBody::Orders(page) = screen.view.body else {
            return;
        };
        let State::Ready(TabView {
            body: TabBody::Orders(o),
            ..
        }) = &mut self.state
        else {
            return;
        };
        o.append(&mut self.more, *page, screen.more);
        self.notice = None;
    }

    /// The saved views changed: the list of the Orders screen is replaced and the screen stays.
    fn views_done(&mut self, screen: Screen, ran: Option<Run>) {
        let TabBody::Views(list) = screen.view.body else {
            return;
        };
        let State::Ready(TabView {
            body: TabBody::Orders(o),
            ..
        }) = &mut self.state
        else {
            return;
        };
        o.views = list.views;
        match ran.map(|r| r.target) {
            Some(Target::Views(ViewOp::Save { name, .. })) => o.view = name,
            Some(Target::Views(ViewOp::Rename { name, new })) if o.view == name => o.view = new,
            Some(Target::Views(ViewOp::Delete { name })) if o.view == name => {
                // The view on the screen is gone: the list goes back to ALL.
                self.follow = Some(Run {
                    section: None,
                    target: Target::Query(plugin_bang::run_stdin(&o.source, "ALL", None)),
                    values: vec![],
                });
            }
            Some(Target::Views(ViewOp::SetRules { name, .. })) if o.view == name => {
                // Re-run query so the plugin computes row colours for the updated rules (spec 3.2 deviation).
                self.follow = Some(Run {
                    section: None,
                    target: Target::Query(plugin_bang::run_stdin(
                        &o.source,
                        &o.view,
                        Some(&o.applied),
                    )),
                    values: vec![],
                });
            }
            _ => {}
        }
        self.notice = None;
        self.rev += 1;
    }

    /// The folder and command the next run uses.
    #[cfg(test)]
    pub fn job(&self) -> (PathBuf, Vec<String>) {
        (self.dir.clone(), self.now.clone())
    }

    /// "Thử lại": runs the same command again.
    pub fn retry(&mut self) {
        self.state = State::Loading;
        self.edits.clear();
    }

    /// A button: its command replaces the view when it finishes.
    pub fn act(&mut self, index: usize) -> bool {
        let State::Ready(v) = &self.state else {
            return false;
        };
        let Some(Action { command, .. }) = v.actions.get(index) else {
            return false;
        };
        self.now = command.clone();
        self.state = State::Loading;
        self.edits.clear();
        true
    }
}

/// "Chưa cập nhật được, đang xem bản lưu lúc 14:05".
pub(crate) fn not_fresh(at: u64) -> String {
    t("order.not_fresh").replace("{at}", &crate::order_beat::clock(at))
}

/// What the plugin said when it refused a query: its message without the exit code in front.
pub(crate) fn refusal(why: &str) -> String {
    match why
        .strip_prefix("exited with code ")
        .and_then(|r| r.split_once(": "))
    {
        Some((_, said)) if !said.trim().is_empty() => said.trim().to_owned(),
        _ => format!("{} {why}", t("plugintab.error")),
    }
}

/// The area of tab `tab` of plugin `plugin`. Give it a `key` of both so another tab starts afresh.
#[component]
pub fn PluginTab(plugin: String, tab: String) -> Element {
    let manager = try_use_context::<Arc<PluginManager>>();
    let rev = try_use_context::<Rev>();
    // Another page switched or removed plugins: draw again.
    let _ = rev.map(|r| (r.0)());
    let found = manager.as_ref().and_then(|m| target(m, &plugin, &tab));
    let title = manager
        .as_ref()
        .and_then(|m| m.info(&plugin))
        .and_then(|i| i.tabs.into_iter().find(|d| d.name == tab))
        .map_or_else(|| tab.clone(), |d| d.title);
    let always = title_of(&plugin, &tab);
    let title = always.map_or(title, str::to_owned);
    let gone = match always {
        Some(_) => t("plugintab.off").replace("{plugin}", &plugin),
        None => t("plugintab.gone").to_owned(),
    };
    let mut asked = use_signal(|| 0u32);
    let store = STORE_TABS.iter().any(|s| s.0 == tab);
    let (book, broken) = match store.then(|| crate::company::book(&crate::data_dir())) {
        Some(Ok(book)) => (book, None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let shown = book.as_ref().and_then(|b| b.shown().cloned());
    // A store plugin that is off cannot be asked how its store is.
    let health = crate::company::use_health(shown.clone().filter(|_| found.is_some()), asked());
    let failed = |title: String, why: String| {
        rsx! {
            TabArea {
                title,
                state: State::Failed(why),
                on_retry: move |()| {
                    *asked.write() += 1;
                    if let Some(Rev(mut rev)) = rev {
                        *rev.write() += 1;
                    }
                },
                on_action: |_| {},
            }
        }
    };
    let none = book.is_some() && shown.is_none();
    let all: Vec<_> = (book.iter().flat_map(|b| &b.ds))
        .map(|c| (c.ma.clone(), c.ten.clone()))
        .collect();
    let body = match (found, broken, &health) {
        (_, Some(why), _) => failed(title, why),
        _ if none => rsx! { crate::company::NoCompany { title } },
        (None, ..) => failed(title, gone),
        (_, _, Health::Bad(why)) => failed(title, why.clone()),
        (_, _, Health::Asking) => rsx! {
            TabArea { title, state: State::Loading, on_retry: |()| {}, on_action: |_| {} }
        },
        (Some((dir, command)), ..) => {
            let company = shown.as_ref().map(|c| c.ma.clone());
            let whose = company.clone().unwrap_or_default();
            rsx! { Loaded { key: "{plugin}/{tab}/{whose}", title, plugin, dir, command, company } }
        }
    };
    rsx! {
        if let Some(shown) = shown {
            crate::company::CompanyBar { shown, all, health }
        }
        {body}
    }
}

/// Runs `job` off the UI thread and hands the outcome to the panel.
async fn execute(
    manager: Option<Arc<PluginManager>>,
    (plugin, company): (String, Option<String>),
    job: Job,
    mut panel: Signal<Panel>,
) {
    let at = job.at;
    let done = tokio::task::spawn_blocking(move || {
        run_job(manager.as_deref(), &plugin, company.as_deref(), &job)
    })
    .await;
    panel
        .write()
        .finish(at, done.unwrap_or_else(|e| Err(e.to_string())));
}

/// The source and the code (first cell) of the Orders row `id`.
fn order_row(panel: &Panel, id: &str) -> Option<(String, String, Vec<String>)> {
    let State::Ready(TabView {
        body: TabBody::Orders(o),
        ..
    }) = &panel.state
    else {
        return None;
    };
    let at = panel.more.row_ids.iter().position(|r| r == id)?;
    let code = o
        .rows
        .get(at)
        .and_then(|r| r.first())
        .cloned()
        .unwrap_or_default();
    let labels = o.cols.iter().map(|c| c.label.clone()).collect();
    Some((o.source.clone(), code, labels))
}

/// The last screen of each tab, by "plugin/tab", so coming back to a tab shows it at once while
/// its command runs again (the screen is replaced when the run ends).
static SHOWN: std::sync::Mutex<Vec<(String, TabView, More)>> = std::sync::Mutex::new(Vec::new());

fn remembered(key: &str) -> Option<(TabView, More)> {
    let all = SHOWN.lock().ok()?;
    all.iter()
        .find(|(k, ..)| k == key)
        .map(|(_, v, m)| (v.clone(), m.clone()))
}

fn remember(key: &str, view: &TabView, more: &More) {
    if let Ok(mut all) = SHOWN.lock() {
        all.retain(|(k, ..)| k != key);
        all.push((key.to_owned(), view.clone(), more.clone()));
    }
}

/// A tab whose plugin is on: runs its command and keeps the state.
#[component]
fn Loaded(
    title: String,
    plugin: String,
    dir: PathBuf,
    command: Vec<String>,
    /// Whose store a store tab shows. Give the component a `key` with it: an answer of the last
    /// company goes with the component that asked for it.
    #[props(default)]
    company: Option<String>,
) -> Element {
    let manager = try_use_context::<Arc<PluginManager>>();
    let files = try_use_context::<crate::files_dock::FilesOpen>();
    let key = match &company {
        Some(ma) => format!("{plugin}/{}/{ma}", command.join(" ")),
        None => format!("{plugin}/{}", command.join(" ")),
    };
    let who = (plugin.clone(), company.clone());
    // What a click on a row of the Orders tab needs to open that order's window (G16 item 16).
    let (tab_dir, tab_cmd) = (dir.clone(), command.clone());
    let settings = try_use_context::<Arc<ahw_core::settings::SettingsStore>>();
    let ai = try_use_context::<ahw_core::context::Context>().map(|ctx| crate::order_ai::AiEnv {
        ctx,
        data_dir: crate::data_dir(),
    });
    let (dir_side, command_side) = (dir.clone(), command.clone());
    let mut panel = use_signal(|| {
        let mut p = Panel::new(dir, command);
        if let Some((view, more)) = remembered(&key) {
            p.state = State::Ready(view);
            p.more = more;
        }
        p
    });
    let mut run = use_signal(|| 0u32);
    // Every `run` bump runs the panel's current command off the UI thread.
    let (m, p, w) = (manager.clone(), plugin.clone(), who.clone());
    let _load = use_resource(move || {
        let (m, p, w) = (m.clone(), p.clone(), w.clone());
        async move {
            run();
            let mut job = panel.write().load();
            // The first run also lets the plugin refresh its store in the background (G15).
            if plugin_bang::is_orders_command(&job.command) {
                job.stdin = ahw_core::plugin_tim::open_stdin();
            }
            // Coming back to the tab shows its last screen; only the first time asks the disk.
            if plugin_bang::is_orders_command(&job.command)
                && matches!(panel.peek().state, State::Loading)
            {
                spawn(show_kept(m.clone(), p.clone(), job.clone(), panel));
            }
            execute(m, w, job, panel).await;
        }
    });
    let now = panel.read().clone();
    // Register a template OrderOpen so clicking a Teams bell notification opens that order window.
    if let (true, Some(settings), Some(mut order_tpl)) = (
        plugin_bang::is_orders_command(&tab_cmd),
        settings.clone(),
        try_use_context::<crate::bell::OrderTemplate>(),
    ) {
        let next = crate::order_window::OrderOpen {
            plugin: plugin.clone(),
            dir: tab_dir.clone(),
            tab: tab_cmd.clone(),
            source: String::new(),
            id: String::new(),
            code: String::new(),
            labels: Vec::new(),
            manager: manager.clone(),
            ai: ai.clone(),
            settings,
            ai_first: false,
            ai_line: None,
        };
        if order_tpl.0.peek().as_ref() != Some(&next) {
            order_tpl.0.set(Some(next));
        }
    }
    // Each new screen is kept for the next visit.
    if let (State::Ready(view), None) = (&now.state, now.copy) {
        remember(&key, view, &now.more);
    }
    rsx! {
        // A new screen is a new key, so its inputs are built again from its defaults (G8 Q5).
        for shown in [now.shown] {
            TabArea {
                key: "{shown}",
                title: title.clone(),
                state: now.state.clone(),
                more: now.more.clone(),
                busy: now.busy.clone(),
                notice: now.notice.clone(),
                edited: now.edited.clone(),
                recount: now.recount,
                page_failed: now.page_failed,
                copy: now.copy,
                renewing: now.renewing,
                edits: now.edits.clone(),
                rev: now.rev,
                kho: ahw_core::plugin_kho::is_kho_command(&command_side),
                data: ahw_core::plugin_kho_dl::is_data_command(&command_side),
                side: SideRun::new(manager.clone(), plugin.clone(), dir_side.clone(), command_side.clone()).for_company(company.clone()),
                on_retry: move |()| {
                    panel.write().retry();
                    *run.write() += 1;
                },
                on_action: move |i: usize| {
                    if panel.write().act(i) {
                        *run.write() += 1;
                    }
                },
                on_open: move |path: PathBuf| {
                    let found = panel.write().open(&path);
                    if let (Some(path), Some(mut files)) = (found, files) {
                        files.0.set(Some(path));
                    }
                },
                on_run: {
                    let (m, p, w) = (manager.clone(), plugin.clone(), who.clone());
                    let (tab_cmd, tab_dir, settings) = (tab_cmd.clone(), tab_dir.clone(), settings.clone());
                    let ai = ai.clone();
                    move |click: Run| {
                        // A row of the Orders tab opens its own window; the table stays usable (G16 item 16.1).
                        if let (Target::Row(id), true, Some(settings)) =
                            (&click.target, plugin_bang::is_orders_command(&tab_cmd), settings.clone())
                        {
                            let found = order_row(&panel.read(), id);
                            let Some((source, code, labels)) = found else { return };
                            let open = crate::order_window::OrderOpen {
                                plugin: p.clone(),
                                dir: tab_dir.clone(),
                                tab: tab_cmd.clone(),
                                source,
                                id: id.clone(),
                                code,
                                labels,
                                manager: m.clone(),
                                ai: ai.clone(),
                                settings,
                                ai_first: false,
                                ai_line: None,
                            };
                            if let Err(e) = crate::order_window::open(open) {
                                panel.write().notice = Some(e);
                            }
                            return;
                        }
                        let opens = matches!(click.target, Target::Open { .. });
                        let job = panel.write().start(click);
                        if let Some(job) = job {
                            let (m, p, w) = (m.clone(), p.clone(), w.clone());
                            if plugin_bang::is_orders_command(&job.command) {
                                spawn(show_kept(m.clone(), p.clone(), job.clone(), panel));
                            }
                            spawn(async move {
                                execute(m.clone(), w.clone(), job, panel).await;
                                // The screen it returned names a file: open it like an attached one (G13 item 12).
                                // A view deleted while it showed: the list goes on at ALL.
                                let next = panel.write().follow.take();
                                if let Some(job) = next.and_then(|run| panel.write().start(run)) {
                                    execute(m.clone(), w.clone(), job, panel).await;
                                }
                                let found = {
                                    let now = panel.read();
                                    if now.notice.is_none() { first_path(&now.state) } else { None }
                                };
                                if let (true, Some(path), Some(mut files)) = (opens, found, files)
                                    && let Some(path) = panel.write().open(&path)
                                {
                                    files.0.set(Some(path));
                                }
                            });
                        }
                    }
                },
                on_form: {
                    let (m, w) = (manager.clone(), who.clone());
                    move |(section, what): (Option<usize>, Edit)| {
                        let job = panel.write().form(section, what);
                        if let Some(job) = job {
                            spawn(execute(m.clone(), w.clone(), job, panel));
                        }
                    }
                },
            }
        }
    }
}

pub(crate) const INPUT: &str =
    "rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5 disabled:opacity-50";

/// What the user has typed in the inputs of one button, and what is wrong with each.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fields {
    pub values: Vec<String>,
    pub errors: Vec<Option<InputError>>,
}

impl Fields {
    pub fn new(decls: &[InputDecl]) -> Self {
        Self {
            values: decls.iter().map(|d| d.default.clone()).collect(),
            errors: vec![None; decls.len()],
        }
    }

    /// The user changed input `i`. Text past the limit is cut (G8 item 33).
    pub fn set(&mut self, i: usize, value: &str) {
        if let Some(v) = self.values.get_mut(i) {
            *v = plugin_tab::clip(value).to_owned();
            self.errors[i] = None;
        }
    }

    /// The button was pressed: the values to send, or `None` with each bad input marked.
    pub fn submit(&mut self, decls: &[InputDecl]) -> Option<Vec<(String, String)>> {
        let pairs = || decls.iter().zip(&self.values);
        self.errors = pairs().map(|(d, v)| d.check(v).err()).collect();
        (self.errors.iter().all(Option::is_none))
            .then(|| pairs().map(|(d, v)| (d.name.clone(), v.clone())).collect())
    }
}

fn error_text(e: InputError) -> &'static str {
    t(match e {
        InputError::Required => "plugintab.err.required",
        InputError::BadDate => "plugintab.err.date",
        InputError::NotAChoice => "plugintab.err.choice",
    })
}

/// The inputs of one button with the button itself, drawn from `fields`. A `<form>`, so Enter
/// in a one-line box or a date sends it and Enter in a text area is a new line (G8 item 34).
#[component]
fn FormView(
    id: String,
    label: String,
    decls: Vec<InputDecl>,
    fields: Fields,
    disabled: bool,
    running: bool,
    on_edit: EventHandler<(usize, String)>,
    on_pick: EventHandler<usize>,
    on_submit: EventHandler<()>,
) -> Element {
    rsx! {
        form {
            class: "flex flex-col items-start gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3",
            "aria-label": label.clone(),
            "data-role": "plugin-tab-form",
            onsubmit: move |e| {
                e.prevent_default();
                on_submit.call(());
            },
            for (i, d) in decls.iter().enumerate() {
                {
                    let value = fields.values.get(i).cloned().unwrap_or_default();
                    let error = fields.errors.get(i).copied().flatten();
                    let bad = error.map(|_| "true");
                    let box_id = format!("{id}-{i}");
                    let name = if d.required { format!("{} *", d.label) } else { d.label.clone() };
                    rsx! {
                        div { key: "{i}", class: "flex w-full max-w-xl flex-col gap-1",
                            label { class: "text-sm", r#for: box_id.clone(), {name} }
                            match &d.kind {
                                InputKind::Text => rsx! {
                                    input { id: box_id.clone(), name: d.name.clone(), class: INPUT, r#type: "text", value, disabled,
                                        "aria-invalid": bad,
                                        oninput: move |e| on_edit.call((i, e.value())) }
                                },
                                InputKind::Date => rsx! {
                                    input { id: box_id.clone(), name: d.name.clone(), class: INPUT, r#type: "date", value, disabled,
                                        "aria-invalid": bad,
                                        oninput: move |e| on_edit.call((i, e.value())) }
                                },
                                InputKind::Multiline => rsx! {
                                    textarea { id: box_id.clone(), name: d.name.clone(), class: INPUT, rows: "3", value, disabled,
                                        "aria-invalid": bad,
                                        oninput: move |e| on_edit.call((i, e.value())) }
                                },
                                InputKind::Choice(all) => rsx! {
                                    select { id: box_id.clone(), name: d.name.clone(), class: INPUT, disabled, "aria-invalid": bad,
                                        onchange: move |e| on_edit.call((i, e.value())),
                                        if all.is_empty() {
                                            option { value: "", {t("plugintab.nochoice")} }
                                        } else if d.default.is_empty() {
                                            option { value: "", selected: value.is_empty(), {t("plugintab.none")} }
                                        }
                                        for c in all.iter() {
                                            option { value: c.value.clone(), selected: c.value == value, {c.label.as_str()} }
                                        }
                                    }
                                },
                                InputKind::File => rsx! {
                                    div { class: "flex flex-wrap items-center gap-2",
                                        button { id: box_id.clone(), name: d.name.clone(), class: BTN, r#type: "button", disabled,
                                            "aria-label": format!("{}: {}", t("plugintab.pick"), d.label),
                                            "aria-invalid": bad,
                                            "data-role": "plugin-tab-pick",
                                            onclick: move |_| on_pick.call(i),
                                            {t("plugintab.pick")}
                                        }
                                        span { class: "break-all text-sm text-[var(--text-muted)]", "data-role": "plugin-tab-file",
                                            if value.is_empty() {
                                                {t("plugintab.nofile")}
                                            } else {
                                                {Path::new(&value).file_name().map_or(value.clone(), |n| n.to_string_lossy().into_owned())}
                                            }
                                        }
                                        if !value.is_empty() {
                                            button { class: BTN, r#type: "button", disabled,
                                                "aria-label": format!("{}: {}", t("plugintab.clear"), d.label),
                                                "data-role": "plugin-tab-clear",
                                                onclick: move |_| on_edit.call((i, String::new())),
                                                {t("plugintab.clear")}
                                            }
                                        }
                                    }
                                },
                            }
                            if let Some(e) = error {
                                p { class: "text-xs text-[var(--err)]", role: "alert", "data-role": "plugin-tab-input-error",
                                    {error_text(e)}
                                }
                            }
                        }
                    }
                }
            }
            button { class: BTN, r#type: "submit", disabled, "aria-busy": running.then_some("true"), "data-role": "plugin-tab-action",
                {label.as_str()}
                if running {
                    " (" {t("plugintab.running")} ")"
                }
            }
        }
    }
}

/// One button with inputs: keeps what is typed until a new screen replaces this one.
#[component]
fn Form(
    section: Option<usize>,
    index: usize,
    label: String,
    decls: Vec<InputDecl>,
    disabled: bool,
    running: bool,
    on_run: EventHandler<Run>,
) -> Element {
    let mut fields = use_signal(|| Fields::new(&decls));
    let id = format!(
        "pt{}-{index}",
        section.map_or(String::new(), |s| format!("-{s}"))
    );
    let sent = decls.clone();
    rsx! {
        FormView {
            id,
            label,
            decls,
            fields: fields(),
            disabled,
            running,
            on_edit: move |(i, v): (usize, String)| fields.write().set(i, &v),
            on_pick: move |i: usize| {
                if let Some(path) = crate::dialogs::pick_path(PathKind::File) {
                    fields.write().set(i, &path.to_string_lossy());
                }
            },
            on_submit: move |()| {
                let values = fields.write().submit(&sent);
                if let Some(values) = values {
                    on_run.call(Run { section, target: Target::Action(index), values });
                }
            },
        }
    }
}

/// Images one screen may show, in bytes of their files (G8 item 16); the ones past it are names.
const MAX_IMAGES: u64 = 30 << 20;

/// For each message, for each of its images: the `data:` URL, or `None`.
type Shots = Vec<Vec<Option<String>>>;

fn file_name(path: &Path) -> String {
    (path.file_name()).map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into(),
    )
}

/// Reads the images of `messages` while `left` bytes allow. One that is gone is `None`, not an
/// error (G8 item 39).
fn pictures(messages: &[Message], left: &mut u64) -> Shots {
    let mut read = |path: &PathBuf| {
        let size = std::fs::metadata(path).ok()?.len();
        if size > *left {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        *left -= size;
        let kind = path.extension()?.to_str()?.to_lowercase();
        let kind = if kind == "jpg" { "jpeg" } else { kind.as_str() };
        Some(format!(
            "data:image/{kind};base64,{}",
            ahw_core::files::base64(&bytes)
        ))
    };
    (messages.iter())
        .map(|m| m.images.iter().map(&mut read).collect())
        .collect()
}

pub(crate) const BTN: &str = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50";

/// The area, drawn from a state.
#[component]
pub fn TabArea(
    title: String,
    state: State,
    on_retry: EventHandler<()>,
    on_action: EventHandler<usize>,
    /// What G8 adds to the screen in `state`.
    #[props(default)]
    more: More,
    #[props(default)] busy: Option<Run>,
    #[props(default)] notice: Option<String>,
    /// The answer of the last "Sửa N đơn" (G14 v2 A6).
    #[props(default)]
    edited: Option<ahw_core::plugin_bang::Edited>,
    #[props(default)] recount: u32,
    #[props(default)] page_failed: bool,
    #[props(default)] copy: Option<u64>,
    #[props(default)] renewing: bool,
    /// With it, a button sends its inputs here; without it, a button calls `on_action`.
    on_run: Option<EventHandler<Run>>,
    /// A click on an attached file that has a path.
    on_open: Option<EventHandler<PathBuf>>,
    /// What is being edited in the forms of the screen, by section.
    #[props(default)]
    edits: BTreeMap<Option<usize>, FormEdit>,
    /// Something done in a form: the section it is in, and what.
    on_form: Option<EventHandler<(Option<usize>, Edit)>>,
    #[props(default)] rev: u32,
    /// Where the Orders tab asks for search hints and tags.
    side: Option<SideRun>,
    /// The knowledge store tab: it draws its own loading and lost states (G18c).
    #[props(default)]
    kho: bool,
    /// The data store tab (G21), which does the same.
    #[props(default)]
    data: bool,
) -> Element {
    let orders = matches!(&state, State::Ready(v) if matches!(v.body, TabBody::Orders(_)));
    let noop = use_callback(|_: Run| {});
    let store = match &state {
        State::Loading if kho || data => Some((None, None)),
        State::Failed(why) if kho || data => Some((None, Some(refusal(why)))),
        State::Ready(TabView {
            body: TabBody::Kho(k),
            ..
        }) => Some(((Some((**k).clone())), None)),
        _ => None,
    };
    if let Some((kho, lost)) = store {
        let frame = "flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-hidden p-4";
        if data {
            // Old lists would look as if they were new: a run that failed is a lost store.
            let lost = lost.or(notice);
            return rsx! {
                section { class: frame, "aria-label": title.clone(), "data-role": "plugin-tab",
                    crate::plugin_dl::DataScreen {
                        title: title.clone(),
                        kho,
                        lost,
                        run: on_run.unwrap_or(noop),
                        on_retry,
                        disabled: busy.is_some(),
                        rev,
                    }
                }
            };
        }
        return rsx! {
            section {
                class: frame,
                "aria-label": title.clone(),
                "data-role": "plugin-tab",
                if let Some(why) = notice {
                    p {
                        class: "shrink-0 break-words rounded-lg border border-[var(--err)] bg-[var(--surface)] p-3",
                        role: "alert",
                        "data-role": "plugin-tab-notice",
                        {why}
                    }
                }
                crate::plugin_kho::KhoScreen {
                    title: title.clone(),
                    kho,
                    lost,
                    run: on_run.unwrap_or(noop),
                    on_retry,
                    disabled: busy.is_some(),
                    rev,
                }
            }
        };
    }
    rsx! {
        section {
            class: if orders {
                "flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-hidden p-4"
            } else {
                "flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-4"
            },
            "aria-label": title.clone(),
            "data-role": "plugin-tab",
            // `shrink-0`: in a column that scrolls, a child that hides its overflow would be squeezed to
            // nothing by a long screen.
            h2 { class: "shrink-0 truncate text-base font-semibold", {title.as_str()} }
            match state {
                State::Loading => rsx! {
                    p { class: "text-[var(--text-muted)]", role: "status", "data-role": "plugin-tab-loading",
                        {t("plugintab.loading")}
                    }
                },
                State::Failed(message) => rsx! {
                    div {
                        class: "flex flex-col items-start gap-2 rounded-lg border border-[var(--err)] bg-[var(--surface)] p-3",
                        role: "alert",
                        "data-role": "plugin-tab-error",
                        p { class: "break-words", {t("plugintab.error")} " " {message} }
                        button {
                            class: BTN,
                            r#type: "button",
                            "data-role": "plugin-tab-retry",
                            onclick: move |_| on_retry.call(()),
                            {t("plugintab.retry")}
                        }
                    }
                },
                State::Ready(view) => rsx! {
                    if let Some(why) = notice.clone() {
                        p {
                            class: "shrink-0 break-words rounded-lg border border-[var(--err)] bg-[var(--surface)] p-3",
                            role: "alert",
                            "data-role": "plugin-tab-notice",
                            {why}
                        }
                    }
                    Body { view, on_action, more, busy, on_run, on_open, edits, on_form, rev, side, edited, recount, page_failed, copy, renewing, notice: notice.clone() }
                },
            }
        }
    }
}

#[component]
fn Body(
    view: TabView,
    on_action: EventHandler<usize>,
    more: More,
    busy: Option<Run>,
    on_run: Option<EventHandler<Run>>,
    on_open: Option<EventHandler<PathBuf>>,
    #[props(default)] edits: BTreeMap<Option<usize>, FormEdit>,
    on_form: Option<EventHandler<(Option<usize>, Edit)>>,
    #[props(default)] rev: u32,
    side: Option<SideRun>,
    #[props(default)] edited: Option<ahw_core::plugin_bang::Edited>,
    #[props(default)] recount: u32,
    #[props(default)] page_failed: bool,
    #[props(default)] copy: Option<u64>,
    #[props(default)] renewing: bool,
    #[props(default)] notice: Option<String>,
    /// Which section of the screen this is; `None` is the screen itself.
    #[props(default)]
    section: Option<usize>,
    /// The images of a section's thread, read by the screen so that its limit is one for all.
    #[props(default)]
    shots: Option<Shots>,
) -> Element {
    // shortcut: the images are read again whenever this is drawn again (a click starts or ends);
    // keep them in a memo if a screen full of images turns out slow.
    let mut left = MAX_IMAGES;
    let shots = match (shots, &view.body) {
        (Some(s), _) => s,
        (None, TabBody::Thread(all)) => pictures(all, &mut left),
        _ => Vec::new(),
    };
    let parts: Vec<Shots> = match &view.body {
        TabBody::Sections(all) => (all.iter())
            .map(|s| match &s.body {
                TabBody::Thread(m) => pictures(m, &mut left),
                _ => Vec::new(),
            })
            .collect(),
        _ => Vec::new(),
    };
    let noop = use_callback(|_: Run| {});
    let rows_run = on_run.filter(|_| more.row_action.is_some());
    let inputs = |i: usize| more.inputs.get(i).map_or(&[][..], Vec::as_slice);
    // The buttons without inputs share one row; each button with inputs is a group of its own.
    let plain = (0..view.actions.len()).filter(|i| on_run.is_none() || inputs(*i).is_empty());
    let plain: Vec<usize> = plain.collect();
    let disabled = busy.is_some();
    let bar = match (&view.body, on_run, section) {
        (TabBody::Sections(all), Some(run), None) => {
            crate::plugin_orders::find(all).map(|f| (f, run))
        }
        _ => None,
    };
    let running = |i: usize| {
        (busy.as_ref()).is_some_and(|b| b.section == section && b.target == Target::Action(i))
    };
    rsx! {
        match &view.body {
            // Rich parts (G14): coloured labels, row colours, group rows.
            TabBody::Table { columns, rows } if !more.cells.is_empty() => rsx! {
                crate::plugin_table::RichTable {
                    columns: columns.clone(),
                    rows: rows.clone(),
                    more: more.clone(),
                    rows_run,
                    section,
                    disabled,
                }
            },
            TabBody::Table { columns, rows } => rsx! {
                // The card scrolls sideways, so a wide table never widens the page.
                div {
                    class: "max-w-full shrink-0 overflow-x-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                    "data-role": "plugin-tab-scroll",
                    tabindex: "0",
                    table { class: "w-full border-collapse text-left text-sm", "data-role": "plugin-tab-table",
                        thead {
                            tr {
                                for c in columns.iter() {
                                    th { class: "whitespace-nowrap border-b border-[var(--border-c)] px-3 py-2 font-semibold", scope: "col", {c.as_str()} }
                                }
                            }
                        }
                        tbody {
                            for (r, row) in rows.iter().enumerate() {
                                // A row with an id, in a table that has `row_action`, can be pressed:
                                // anywhere with the mouse, and on the button of its first cell with
                                // the keyboard (its click comes up to the row).
                                match (rows_run, more.row_ids.get(r).filter(|id| !id.is_empty()).cloned()) {
                                    (Some(run), Some(id)) => rsx! {
                                        tr {
                                            class: "cursor-pointer hover:bg-[var(--hover-bg)]",
                                            "data-row": id.clone(),
                                            onclick: {
                                                let id = id.clone();
                                                move |_| run.call(Run { section, target: Target::Row(id.clone()), values: vec![] })
                                            },
                                            for (c, cell) in row.iter().enumerate() {
                                                td { class: "border-b border-[var(--border-c)] px-3 py-2",
                                                    if c == 0 {
                                                        button { class: "text-left underline disabled:opacity-50", r#type: "button", disabled,
                                                            {if cell.is_empty() { id.as_str() } else { cell.as_str() }}
                                                        }
                                                    } else {
                                                        {cell.as_str()}
                                                    }
                                                }
                                            }
                                        }
                                    },
                                    _ => rsx! {
                                        tr {
                                            for cell in row.iter() {
                                                td { class: "border-b border-[var(--border-c)] px-3 py-2", {cell.as_str()} }
                                            }
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
                if rows.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("plugintab.empty")} }
                }
            },
            // G14 v2 A3: the Orders tab as data, with its own toolbar and Filters panel.
            TabBody::Orders(o) => rsx! {
                crate::plugin_bang::OrdersScreen {
                    orders: (**o).clone(),
                    more: more.clone(),
                    run: on_run.unwrap_or(noop),
                    disabled,
                    rev,
                    side,
                    loading: busy.as_ref().is_some_and(|b| b.target == Target::Page),
                    editing: busy.as_ref().is_some_and(|b| matches!(b.target, Target::EditMany(_))),
                    edited,
                    recount,
                    page_failed,
                    copy,
                    renewing,
                    notice,
                }
            },
            // `TabArea` draws the knowledge store itself.
            TabBody::Kho(_)
            | TabBody::Views(_)
            | TabBody::Values(_)
            | TabBody::Side(_)
            | TabBody::Edited(_) => rsx! {},
            TabBody::List(items) => rsx! {
                ul { class: "flex flex-col gap-1", "data-role": "plugin-tab-list",
                    for item in items.iter() {
                        li { class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
                            div { class: "break-words font-medium", {item.title.as_str()} }
                            if !item.subtitle.is_empty() {
                                div { class: "break-words text-xs text-[var(--text-muted)]", {item.subtitle.as_str()} }
                            }
                        }
                    }
                }
                if items.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("plugintab.empty")} }
                }
            },
            TabBody::Thread(messages) => rsx! {
                ul { class: "flex flex-col gap-2", "data-role": "plugin-tab-thread",
                    for (k, m) in messages.iter().enumerate() {
                        li {
                            key: "{k}",
                            class: "flex flex-col gap-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
                            "data-role": "plugin-tab-message",
                            if !m.author.is_empty() || !m.time.is_empty() {
                                div { class: "flex flex-wrap items-baseline gap-2",
                                    span { class: "break-words font-medium", {m.author.as_str()} }
                                    span { class: "text-xs text-[var(--text-muted)]", {m.time.as_str()} }
                                }
                            }
                            // Plain text: markup in it is shown as written (G8 item 18).
                            if !m.text.is_empty() {
                                p { class: "whitespace-pre-wrap break-words", {m.text.as_str()} }
                            }
                            if !m.images.is_empty() {
                                div { class: "flex flex-wrap items-end gap-2",
                                    for (j, path) in m.images.iter().enumerate() {
                                        match shots.get(k).and_then(|s| s.get(j)).cloned().flatten() {
                                            Some(src) => rsx! {
                                                img { class: "max-h-48 max-w-full rounded border border-[var(--border-c)]", src, alt: file_name(path) }
                                            },
                                            // Gone since the screen was read, or past the limit of the screen.
                                            None => rsx! {
                                                span { class: "break-all text-sm text-[var(--text-muted)]", {file_name(path)} }
                                            },
                                        }
                                    }
                                }
                            }
                            if !m.files.is_empty() {
                                ul { class: "flex flex-wrap gap-x-3 gap-y-1 text-sm",
                                    for f in m.files.iter() {
                                        li {
                                            match f.path.clone() {
                                                Some(path) => rsx! {
                                                    button {
                                                        class: "break-all text-left underline",
                                                        r#type: "button",
                                                        "data-role": "plugin-tab-file-open",
                                                        onclick: {
                                                            let path = path.clone();
                                                            move |_| if let Some(open) = on_open { open.call(path.clone()) }
                                                        },
                                                        {if f.name.is_empty() { file_name(&path) } else { f.name.clone() }}
                                                    }
                                                },
                                                None => rsx! { span { class: "break-all", {f.name.as_str()} } },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if messages.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("plugintab.empty")} }
                }
            },
            TabBody::Sections(all) => rsx! {
                // G14 v2 item 1: the Orders tab has source tabs and a toolbar, not its filter section.
                if let Some((found, run)) = bar.clone() {
                    crate::plugin_orders::OrdersBar { found, run, disabled }
                }
                for (k, (s, shots)) in all.iter().zip(parts).enumerate().filter(|(k, _)| bar.as_ref().is_none_or(|(f, _)| f.filter != *k)) {
                    section { key: "{k}", class: "flex min-w-0 flex-col gap-2", "data-role": "plugin-tab-section",
                        if !s.title.is_empty() {
                            h3 { class: "break-words text-sm font-semibold", {s.title.as_str()} }
                        }
                        Body {
                            view: TabView {
                                body: s.body.clone(),
                                // Without `on_run` nothing could say which section a button is of.
                                actions: if on_run.is_some() { s.actions.clone() } else { Vec::new() },
                                truncated: false,
                            },
                            on_action,
                            more: s.more.clone(),
                            busy: busy.clone(),
                            on_run,
                            on_open,
                            edits: edits.clone(),
                            on_form,
                            section: Some(k),
                            shots: Some(shots),
                        }
                    }
                }
            },
            TabBody::Form(form) => rsx! {
                crate::plugin_form::FormView {
                    form: form.clone(),
                    section,
                    busy: busy.clone(),
                    edit: edits.get(&section).cloned().unwrap_or_default(),
                    on_edit: on_form.map(|h| EventHandler::new(move |what| h.call((section, what)))),
                    on_run,
                }
            },
            TabBody::Text(text) => rsx! {
                pre { class: "whitespace-pre-wrap break-words rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3 text-sm", "data-role": "plugin-tab-text",
                    {text.as_str()}
                }
            },
        }
        // A form says its own cut (G13 item 14), so a form screen does not say it twice.
        if view.truncated && !matches!(view.body, TabBody::Form(_)) {
            p { class: "text-xs text-[var(--text-muted)]", role: "note", "data-role": "plugin-tab-truncated",
                {t("plugintab.truncated")}
            }
        }
        if let Some(on_run) = on_run {
            for (i, a) in view.actions.iter().enumerate().filter(|(i, _)| !plain.contains(i)) {
                Form {
                    key: "{i}",
                    section,
                    index: i,
                    label: a.label.clone(),
                    decls: inputs(i).to_vec(),
                    disabled,
                    running: running(i),
                    on_run,
                }
            }
        }
        if !plain.is_empty() {
            div {
                class: "flex flex-wrap gap-2",
                role: "group",
                "aria-label": t("plugintab.actions"),
                "data-role": "plugin-tab-actions",
                for i in plain.iter().copied() {
                    button {
                        key: "{i}",
                        class: BTN,
                        r#type: "button",
                        disabled,
                        "aria-busy": running(i).then_some("true"),
                        "data-role": "plugin-tab-action",
                        onclick: move |_| match on_run {
                            Some(run) => run.call(Run { section, target: Target::Action(i), values: vec![] }),
                            None => on_action.call(i),
                        },
                        {view.actions[i].label.as_str()}
                        if running(i) {
                            " (" {t("plugintab.running")} ")"
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::context::Context;
    use ahw_core::plugin_tab::ListItem;

    fn ssr(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn view(body: TabBody, actions: Vec<Action>, truncated: bool) -> TabView {
        TabView {
            body,
            actions,
            truncated,
        }
    }

    fn cmd(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| (*s).to_owned()).collect()
    }

    /// G18c: an answer of the knowledge store over the one on the screen keeps its panel; a run that
    /// fails says so above it and keeps the data.
    #[test]
    fn a_new_answer_of_the_knowledge_store_keeps_the_screen() {
        let screen = |ban: i64| Screen {
            view: view(
                TabBody::Kho(Box::new(ahw_core::plugin_kho::Kho {
                    ban,
                    ..Default::default()
                })),
                vec![],
                false,
            ),
            more: More::default(),
        };
        let change = || Run {
            section: None,
            target: Target::Query(json!({ "lenh": {} })),
            values: vec![],
        };
        let own = cmd(&["x.exe", "tab", "kho-tri-thuc"]);
        let mut p = Panel::new(PathBuf::from("."), own.clone());
        let first = p.load();
        assert_eq!(first.stdin, json!({}));
        p.finish(first.at, Ok(screen(1)));
        let shown = p.shown;
        let job = p.start(change()).unwrap();
        assert_eq!((&job.command, &job.stdin), (&own, &json!({ "lenh": {} })));
        p.finish(job.at, Ok(screen(2)));
        assert_eq!((p.shown, p.rev), (shown, 2));
        let job = p.start(change()).unwrap();
        p.finish(
            job.at,
            Err("exited with code 1: Không tới được máy chủ".into()),
        );
        assert_eq!(p.notice.as_deref(), Some("Không tới được máy chủ"));
        assert!(
            matches!(&p.state, State::Ready(v) if matches!(&v.body, TabBody::Kho(k) if k.ban == 2))
        );
        assert_eq!(p.rev, 2);
    }

    /// Coming back to a tab shows its last screen at once, not "Đang tải…"; a tab never shown
    /// still loads first. Its command runs again in both cases.
    #[test]
    fn a_tab_seen_before_shows_its_last_screen_at_once() {
        fn draw(cmd_name: &'static str) -> String {
            #[component]
            fn Root(c: String) -> Element {
                rsx! { Loaded { title: "Đơn", plugin: "zz-nho", dir: PathBuf::from("."), command: vec![c] } }
            }
            let mut dom = VirtualDom::new_with_props(
                Root,
                RootProps {
                    c: cmd_name.to_owned(),
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        }
        let first = draw("chua-xem");
        assert!(first.contains(t("plugintab.loading")), "{first}");
        remember(
            "zz-nho/da-xem",
            &view(TabBody::Text("Đơn cũ".into()), vec![], false),
            &More::default(),
        );
        let back = draw("da-xem");
        assert!(
            back.contains("Đơn cũ") && !back.contains(t("plugintab.loading")),
            "{back}"
        );
    }

    fn html_of(state: State) -> String {
        #[component]
        fn Root(state: State) -> Element {
            rsx! { TabArea { title: "Đơn hàng", state, on_retry: |()| {}, on_action: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Root, RootProps { state });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn pl23_open_shows_loading_first() {
        let h = html_of(State::Loading);
        assert!(h.contains("data-role=\"plugin-tab-loading\""), "{h}");
        assert!(h.contains("Đang tải"), "{h}");
        assert!(!h.contains("<table"), "{h}");
    }

    #[test]
    fn pl23_a_table_is_drawn_inside_a_scrolling_card() {
        let h = html_of(State::Ready(view(
            TabBody::Table {
                columns: vec!["Mã".into(), "Trạng thái".into()],
                rows: vec![vec!["A1".into(), "Mới".into()]],
            },
            vec![],
            false,
        )));
        assert!(
            h.contains("<th") && h.contains("Mã") && h.contains("Trạng thái"),
            "{h}"
        );
        assert!(
            h.contains("<td") && h.contains("A1") && h.contains("Mới"),
            "{h}"
        );
        // The table sits in a card that scrolls sideways, so 375 px does not widen the page.
        let card = h.find("plugin-tab-scroll").expect("scroll card");
        assert!(h[..card].rfind("overflow-x-auto").is_some(), "{h}");
        assert!(h.find("<table").unwrap() > card, "{h}");
    }

    #[test]
    fn pl23_a_list_and_a_text_are_drawn() {
        let h = html_of(State::Ready(view(
            TabBody::List(vec![
                ListItem {
                    title: "Đơn 1".into(),
                    subtitle: "Mới".into(),
                },
                ListItem {
                    title: "Đơn 2".into(),
                    subtitle: String::new(),
                },
            ]),
            vec![],
            false,
        )));
        assert_eq!(h.matches("<li").count(), 2, "{h}");
        assert!(
            h.contains("Đơn 1") && h.contains("Mới") && h.contains("Đơn 2"),
            "{h}"
        );
        let h = html_of(State::Ready(view(
            TabBody::Text("xin chào\ndòng hai".into()),
            vec![],
            false,
        )));
        assert!(h.contains("<pre") && h.contains("xin chào"), "{h}");
    }

    #[test]
    fn pl23_a_failed_command_shows_a_card_with_retry() {
        let h = html_of(State::Failed("exited with code 3: lỗi".into()));
        assert!(h.contains("role=\"alert\""), "{h}");
        assert!(h.contains("exited with code 3: lỗi"), "{h}");
        let retry = &h[h
            .find("data-role=\"plugin-tab-retry\"")
            .expect("retry button")..];
        assert!(retry.contains("Thử lại"), "{h}");
    }

    #[test]
    fn pl23_actions_are_buttons_with_their_labels_and_a_cut_is_said() {
        let h = html_of(State::Ready(view(
            TabBody::Text("x".into()),
            vec![
                Action {
                    label: "Làm mới".into(),
                    command: cmd(&["p", "--lam-moi"]),
                },
                Action {
                    label: "Xuất".into(),
                    command: cmd(&["p", "--xuat"]),
                },
            ],
            true,
        )));
        assert_eq!(
            h.matches("data-role=\"plugin-tab-action\"").count(),
            2,
            "{h}"
        );
        assert!(h.contains("Làm mới") && h.contains("Xuất"), "{h}");
        assert!(h.contains("plugin-tab-truncated"), "{h}");
    }

    #[test]
    fn pl23_an_action_runs_its_command_and_its_result_replaces_the_view() {
        let first = view(
            TabBody::Text("một".into()),
            vec![Action {
                label: "Làm mới".into(),
                command: cmd(&["p", "--lam-moi"]),
            }],
            false,
        );
        let mut panel = Panel::new(PathBuf::from("dir"), cmd(&["p"]));
        assert_eq!(panel.state, State::Loading);
        assert_eq!(panel.job().1, cmd(&["p"]));
        // The tab's own command ran; no action exists yet to press.
        assert!(!panel.act(0));
        panel.state = State::Ready(first);
        assert!(!panel.act(5), "no such button");
        assert!(panel.act(0));
        assert_eq!(panel.state, State::Loading);
        assert_eq!(panel.job().1, cmd(&["p", "--lam-moi"]));
        // The fake runner stands in for the process: the new view replaces the old one.
        let run = |_: &Path, c: &[String]| Ok(view(TabBody::Text(c.join(" ")), vec![], false));
        panel.state = exec(&run, &panel.job().0, &panel.job().1);
        assert!(
            matches!(&panel.state, State::Ready(v) if v.body == TabBody::Text("p --lam-moi".into()))
        );
        // Retry after a failure runs the same command again.
        panel.retry();
        assert_eq!(panel.state, State::Loading);
        assert_eq!(panel.job().1, cmd(&["p", "--lam-moi"]));
    }

    #[test]
    fn pl23_a_runner_error_becomes_a_failed_state() {
        let run = |_: &Path, _: &[String]| Err(TabError::Timeout(30.0));
        let s = exec(&run, Path::new("d"), &cmd(&["p"]));
        assert!(matches!(s, State::Failed(m) if m.contains("timed out")));
    }

    #[test]
    fn pl23_a_tab_of_a_missing_plugin_says_so() {
        fn app() -> Element {
            rsx! { PluginTab { plugin: "nope", tab: "x" } }
        }
        let h = ssr(app);
        assert!(h.contains("Tab này không còn"), "{h}");
        assert!(h.contains("plugin-tab-retry"), "{h}");
    }

    /// A plugin folder in a data folder, loaded by a manager.
    fn manager(data: &Path, plugins: &[(&str, &str)]) -> PluginManager {
        for (name, toml) in plugins {
            let dir = data.join("plugins").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("plugin.toml"), toml).unwrap();
        }
        PluginManager::new(Context::new(), data)
    }

    const WITH_TABS: &str = "[[tab]]\nname = \"don\"\ntitle = \"Đơn hàng\"\ncommand = [\"p\"]\n\n[[tab]]\nname = \"kho\"\ntitle = \"Kho\"\ncommand = [\"p\", \"kho\"]\n";

    #[test]
    fn pl22_nav_items_follow_the_plugins_that_are_on() {
        let data = tempfile::tempdir().unwrap();
        let m = manager(
            data.path(),
            &[
                ("b-plugin", WITH_TABS),
                (
                    "a-plugin",
                    "[[tab]]\nname = \"a\"\ntitle = \"Mục A\"\ncommand = [\"p\"]\n",
                ),
                ("none", "[plugin]\ntitle = \"Không tab\"\n"),
            ],
        );
        let items = nav_items(&m);
        let seen: Vec<_> = items
            .iter()
            .map(|n| (n.plugin.as_str(), n.tab.as_str(), n.title.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("a-plugin", "a", "Mục A"),
                ("b-plugin", "don", "Đơn hàng"),
                ("b-plugin", "kho", "Kho"),
            ]
        );
        m.set_enabled("b-plugin", false).unwrap();
        assert_eq!(nav_items(&m).len(), 1);
        assert!(target(&m, "b-plugin", "don").is_none());
        assert_eq!(target(&m, "a-plugin", "a").unwrap().1, cmd(&["p"]));
    }

    /// G30 spec 25 takes the place of G20 spec 1: a tab is there with its plugin or its company.
    #[test]
    fn g30_42_a_store_tab_needs_a_plugin_or_a_company() {
        let nav = |plugin: &str, tab: &str| PluginNav {
            plugin: plugin.into(),
            tab: tab.into(),
            title: "Tên của plugin".into(),
            icon: Some("list".into()),
        };
        let seen = |all: Vec<PluginNav>| {
            (all.into_iter()
                .map(|n| format!("{}/{}/{}", n.plugin, n.tab, n.title)))
            .collect::<Vec<_>>()
        };
        assert!(
            with_stores(vec![], None, false).is_empty(),
            "no plugin, no tab"
        );
        let off = [
            "kho/kho-tri-thuc/Kho tri thức",
            "kho/kho-du-lieu/Kho dữ liệu",
        ];
        assert_eq!(seen(with_stores(vec![], Some("kho"), true)), off);
        assert!(with_stores(vec![], Some("kho"), false).is_empty());
        let all = vec![
            nav("khac", "a"),
            nav("kho", "kho-du-lieu"),
            nav("kho", "kho-tri-thuc"),
            nav("kho-2", "kho-tri-thuc"),
            nav("teams", "don"),
        ];
        assert_eq!(
            seen(with_stores(all, Some("kho"), true)),
            [off[0], off[1], "teams/don/Đơn", "khac/a/Tên của plugin"],
            "one pair of store tabs, of the company on screen"
        );
    }

    /// A tab placed in the settings page has no left-bar item, but its command still runs;
    /// `place` defaults to the left bar.
    #[test]
    fn a_tab_placed_in_settings_is_not_in_the_left_bar() {
        let data = tempfile::tempdir().unwrap();
        let toml = "[[tab]]\nname = \"don\"\ntitle = \"Đơn\"\ncommand = [\"p\"]\n\n[[tab]]\nname = \"tk\"\ntitle = \"Tài khoản\"\ncommand = [\"p\", \"tk\"]\nplace = \"settings\"\n";
        let m = manager(data.path(), &[("teams", toml)]);
        let tabs: Vec<_> = nav_items(&m).into_iter().map(|n| n.tab).collect();
        assert_eq!(tabs, ["don"]);
        assert_eq!(target(&m, "teams", "tk").unwrap().1, cmd(&["p", "tk"]));
        let places: Vec<_> = (m.info("teams").unwrap().tabs.into_iter())
            .map(|d| d.place)
            .collect();
        assert_eq!(
            places,
            [
                ahw_core::plugin::TabPlace::Sidebar,
                ahw_core::plugin::TabPlace::Settings
            ]
        );
    }

    #[test]
    fn nav_items_carries_optional_tab_icon() {
        let data = tempfile::tempdir().unwrap();
        let toml = "[[tab]]\nname = \"guide\"\ntitle = \"Sổ tay\"\nicon = \"book\"\ncommand = [\"p\"]\n\n[[tab]]\nname = \"other\"\ntitle = \"Khác\"\ncommand = [\"p\", \"o\"]\n";
        let m = manager(data.path(), &[("docs", toml)]);
        let icons: Vec<_> = nav_items(&m).into_iter().map(|n| (n.tab, n.icon)).collect();
        assert_eq!(
            icons,
            [
                ("guide".to_owned(), Some("book".to_owned())),
                ("other".to_owned(), None),
            ]
        );
    }
}

/// G8 B3, TB-23 to TB-29 and TB-31 (docs/specs/G8-tab-plugin-nhap-va-hien-thi/tests.md).
#[cfg(test)]
mod g8_tests {
    use super::*;
    use ahw_core::plugin_tab::{Cell, Choice, InputDecl, InputError, InputKind, More, Screen};
    use serde_json::json;
    use std::time::Duration;

    fn cmd(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| (*s).to_owned()).collect()
    }

    fn decl(name: &str, kind: InputKind, default: &str, required: bool) -> InputDecl {
        InputDecl {
            name: name.into(),
            label: format!("Ô {name}"),
            kind,
            default: default.into(),
            required,
        }
    }

    fn choice(values: &[&str]) -> InputKind {
        InputKind::Choice(
            values
                .iter()
                .map(|v| Choice {
                    value: (*v).into(),
                    label: format!("Chọn {v}"),
                })
                .collect(),
        )
    }

    fn action(label: &str, arg: &str) -> Action {
        Action {
            label: label.into(),
            command: cmd(&["p", arg]),
        }
    }

    /// Two buttons with two inputs each, and one button with none.
    fn screen(text: &str, default: &str) -> Screen {
        Screen {
            view: TabView {
                body: TabBody::Text(text.into()),
                actions: vec![
                    action("Gửi", "gui"),
                    action("Tìm", "tim"),
                    action("Làm mới", "moi"),
                ],
                truncated: false,
            },
            more: More {
                inputs: vec![
                    vec![
                        decl("noi_dung", InputKind::Multiline, default, true),
                        decl("tag", choice(&["u1", "u2"]), "", false),
                    ],
                    vec![
                        decl("tu", InputKind::Text, "", false),
                        decl("ngay", InputKind::Date, "", false),
                    ],
                    vec![],
                ],
                timeouts: vec![Some(Duration::from_secs(120)), None, None],
                ..More::default()
            },
        }
    }

    #[derive(Props, Clone, PartialEq)]
    struct RootProps {
        state: State,
        more: More,
        busy: Option<Run>,
        notice: Option<String>,
    }

    #[allow(non_snake_case)]
    fn Root(p: RootProps) -> Element {
        rsx! {
            TabArea {
                title: "Đơn hàng",
                state: p.state,
                more: p.more,
                busy: p.busy,
                notice: p.notice,
                on_retry: |()| {},
                on_action: |_| {},
                on_run: |_| {},
            }
        }
    }

    fn html_of(panel: &Panel) -> String {
        let mut dom = VirtualDom::new_with_props(
            Root,
            RootProps {
                state: panel.state.clone(),
                more: panel.more.clone(),
                busy: panel.busy.clone(),
                notice: panel.notice.clone(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// A panel whose own command has printed `screen`.
    fn ready(screen: Screen) -> Panel {
        let mut panel = Panel::new(PathBuf::from("dir"), cmd(&["p"]));
        let job = panel.load();
        panel.finish(job.at, Ok(screen));
        panel
    }

    fn forms(html: &str) -> Vec<&str> {
        html.split("<form")
            .skip(1)
            .map(|s| &s[..s.find("</form>").expect("a form is closed")])
            .collect()
    }

    #[derive(Props, Clone, PartialEq)]
    struct FormProps {
        decls: Vec<InputDecl>,
        fields: Fields,
    }

    #[allow(non_snake_case)]
    fn FormRoot(p: FormProps) -> Element {
        rsx! {
            FormView {
                id: "f",
                label: "Gửi",
                decls: p.decls,
                fields: p.fields,
                disabled: false,
                running: false,
                on_edit: |_| {},
                on_pick: |_| {},
                on_submit: |()| {},
            }
        }
    }

    fn form_html(decls: &[InputDecl], fields: &Fields) -> String {
        let props = FormProps {
            decls: decls.to_vec(),
            fields: fields.clone(),
        };
        let mut dom = VirtualDom::new_with_props(FormRoot, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The opening tags of every `<button` of `html`.
    fn buttons(html: &str) -> Vec<&str> {
        html.split("<button")
            .skip(1)
            .map(|s| &s[..s.find('>').unwrap()])
            .collect()
    }

    fn run(index: usize, values: &[(&str, &str)]) -> Run {
        Run {
            section: None,
            target: Target::Action(index),
            values: values
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn tb_23_each_button_with_inputs_is_a_group_of_its_own_shown_at_once() {
        let h = html_of(&ready(screen("một", "")));
        let forms = forms(&h);
        assert_eq!(forms.len(), 2, "{h}");
        assert!(forms[0].contains("name=\"noi_dung\"") && forms[0].contains("name=\"tag\""));
        assert!(forms[0].contains("Gửi") && !forms[0].contains("name=\"tu\""));
        assert!(forms[1].contains("name=\"tu\"") && forms[1].contains("name=\"ngay\""));
        assert!(forms[1].contains("Tìm") && !forms[1].contains("name=\"tag\""));
        assert!(!h.contains("role=\"dialog\""), "{h}");
        // The button without inputs stays in the row of buttons.
        let row = &h[h
            .find("data-role=\"plugin-tab-actions\"")
            .expect("a row of buttons")..];
        let row = &row[..row.find("</div>").unwrap()];
        assert!(row.contains("Làm mới") && !row.contains("Gửi"), "{row}");
    }

    #[test]
    fn tb_24_the_five_kinds_of_input_and_their_defaults() {
        let decls = vec![
            decl("chu", InputKind::Text, "abc", false),
            decl("dai", InputKind::Multiline, "dòng một", false),
            decl("chon", choice(&["u1"]), "", false),
            decl("san", choice(&["u1", "u2"]), "u2", false),
            decl("rong", choice(&[]), "", false),
            decl("ngay", InputKind::Date, "2026-12-16", false),
            decl("tep", InputKind::File, "", false),
        ];
        let mut fields = Fields::new(&decls);
        let h = form_html(&decls, &fields);
        let part = |name: &str| {
            let at = h.find(&format!("name=\"{name}\"")).expect(name);
            let start = h[..at].rfind('<').unwrap();
            let end = at + h[at..].find("<label").unwrap_or(h.len() - at);
            &h[start..end]
        };
        assert!(part("chu").starts_with("<input") && part("chu").contains("type=\"text\""));
        assert!(part("chu").contains("value=\"abc\""), "{h}");
        assert!(part("dai").starts_with("<textarea") && part("dai").contains("dòng một"));
        assert!(part("chon").starts_with("<select") && part("chon").contains("Chưa chọn"));
        assert!(part("chon").contains("Chọn u1"));
        assert!(!part("san").contains("Chưa chọn"), "{h}");
        assert!(part("rong").contains("Chưa có lựa chọn"), "{h}");
        assert!(part("ngay").contains("type=\"date\"") && part("ngay").contains("2026-12-16"));
        // A file: a button to pick, the name picked, and a button to clear it.
        assert!(h.contains("data-role=\"plugin-tab-pick\"") && h.contains("Chưa chọn tệp"));
        assert!(!h.contains("data-role=\"plugin-tab-clear\""), "{h}");
        fields.set(6, "C:/don/ban-ve.dxf");
        let h = form_html(&decls, &fields);
        assert!(h.contains("ban-ve.dxf") && h.contains("data-role=\"plugin-tab-clear\""));
    }

    #[test]
    fn tb_25_a_button_sends_the_inputs_of_its_own_group_only() {
        let screen = screen("một", "");
        let mut panel = ready(screen.clone());
        let mut first = Fields::new(&screen.more.inputs[0]);
        let mut second = Fields::new(&screen.more.inputs[1]);
        first.set(0, "xin chào");
        second.set(0, "AB-7");
        let values = first.submit(&screen.more.inputs[0]).expect("valid");
        assert_eq!(
            values,
            vec![
                ("noi_dung".to_owned(), "xin chào".to_owned()),
                ("tag".to_owned(), String::new())
            ]
        );
        let job = panel
            .start(Run {
                section: None,
                target: Target::Action(0),
                values,
            })
            .expect("it runs");
        assert_eq!(job.command, cmd(&["p", "gui"]));
        assert_eq!(
            job.stdin,
            json!({"inputs": {"noi_dung": "xin chào", "tag": ""}})
        );
        // Enter sends a group through its form: a one-line box and a date are inputs of the
        // form, whose button submits it; a text area takes Enter as a new line.
        let h = html_of(&panel);
        let forms = forms(&h);
        assert!(forms[1].contains("<input") && forms[1].contains("type=\"submit\""));
        assert!(forms[1].matches("<input").count() == 2 && !forms[1].contains("<textarea"));
        assert!(forms[0].contains("<textarea"), "{h}");
    }

    #[test]
    fn tb_26_a_bad_value_is_marked_at_its_input_and_nothing_runs() {
        let decls = vec![
            decl("noi_dung", InputKind::Multiline, "", true),
            decl("ngay", InputKind::Date, "", false),
        ];
        let mut fields = Fields::new(&decls);
        fields.set(1, "2026-13-40");
        assert_eq!(fields.submit(&decls), None);
        assert_eq!(
            fields.errors,
            vec![Some(InputError::Required), Some(InputError::BadDate)]
        );
        let h = form_html(&decls, &fields);
        assert_eq!(h.matches("aria-invalid=\"true\"").count(), 2, "{h}");
        assert_eq!(h.matches("role=\"alert\"").count(), 2, "{h}");
        fields.set(0, "đã nhận");
        fields.set(1, "2026-12-16");
        assert!(fields.submit(&decls).is_some());
        let h = form_html(&decls, &fields);
        assert!(
            !h.contains("aria-invalid") && !h.contains("role=\"alert\""),
            "{h}"
        );
    }

    #[test]
    fn tb_27_while_a_button_runs_every_button_is_off_and_the_screen_stays() {
        let mut panel = ready(screen("một", "nháp"));
        let job = panel.start(run(0, &[("noi_dung", "nháp")])).expect("runs");
        assert!(matches!(panel.state, State::Ready(_)));
        assert!(panel.start(run(2, &[])).is_none(), "one command at a time");
        let h = html_of(&panel);
        assert!(h.contains("một") && h.contains("nháp"), "{h}");
        assert_eq!(h.matches("đang chạy").count(), 1, "{h}");
        let all = buttons(&h);
        assert_eq!(all.len(), 3, "{h}");
        assert!(all.iter().all(|b| b.contains(" disabled=")), "{all:?}");
        panel.finish(job.at, Ok(screen("hai", "")));
        let h = html_of(&panel);
        assert!(buttons(&h).iter().all(|b| !b.contains(" disabled=")), "{h}");
        assert!(!h.contains("đang chạy"), "{h}");
    }

    #[test]
    fn tb_28_a_failed_button_keeps_the_screen_and_says_why() {
        let mut panel = ready(screen("một", ""));
        let before = panel.state.clone();
        let job = panel.start(run(2, &[])).expect("runs");
        panel.finish(job.at, Err("exited with code 3: hỏng".into()));
        assert_eq!(panel.state, before);
        assert!(
            panel
                .notice
                .as_deref()
                .is_some_and(|n| n.contains("code 3"))
        );
        let h = html_of(&panel);
        let notice = h.find("data-role=\"plugin-tab-notice\"").expect("a notice");
        assert!(
            h[..notice].rfind("role=\"alert\"").is_some() || h[notice..].contains("role=\"alert\"")
        );
        assert!(
            notice < h.find("một").unwrap(),
            "the notice is above the screen"
        );
        assert!(h.contains("hỏng") && !h.contains("plugin-tab-retry"), "{h}");
        // The next command that works clears it.
        let job = panel.start(run(2, &[])).expect("runs");
        panel.finish(job.at, Ok(screen("hai", "")));
        assert_eq!(panel.notice, None);
        // The tab's own command failing is the whole-area error, as before.
        let mut panel = Panel::new(PathBuf::from("dir"), cmd(&["p"]));
        let job = panel.load();
        panel.finish(job.at, Err("exited with code 3".into()));
        assert!(matches!(&panel.state, State::Failed(m) if m.contains("code 3")));
        assert!(html_of(&panel).contains("plugin-tab-retry"));
    }

    #[test]
    fn tb_29_the_time_limit_the_stdin_and_the_new_screen() {
        let mut panel = Panel::new(PathBuf::from("dir"), cmd(&["p"]));
        let own = panel.load();
        assert_eq!((own.timeout, &own.stdin), (plugin_tab::TIMEOUT, &json!({})));
        assert_eq!(own.command, cmd(&["p"]));
        panel.finish(own.at, Ok(screen("một", "")));
        let job = panel.start(run(0, &[("noi_dung", "a")])).expect("runs");
        assert_eq!(job.timeout, Duration::from_secs(120));
        assert_eq!(job.dir, PathBuf::from("dir"));
        panel.finish(job.at, Err("x".into()));
        let job = panel
            .start(run(1, &[("tu", "b"), ("ngay", "")]))
            .expect("runs");
        assert_eq!(job.timeout, plugin_tab::TIMEOUT);
        assert_eq!(job.stdin, json!({"inputs": {"tu": "b", "ngay": ""}}));
        panel.finish(job.at, Err("x".into()));
        // A button without inputs sends an empty object.
        let job = panel.start(run(2, &[])).expect("runs");
        assert_eq!(
            (job.command.clone(), &job.stdin),
            (cmd(&["p", "moi"]), &json!({}))
        );
        // The new screen replaces the old one, and its inputs start from its own defaults.
        let shown = panel.shown;
        let new = screen("hai", "mẫu mới");
        panel.finish(job.at, Ok(new.clone()));
        assert_eq!(panel.state, State::Ready(new.view));
        assert_eq!(panel.more, new.more);
        assert_ne!(panel.shown, shown, "the inputs are built again");
        assert_eq!(Fields::new(&panel.more.inputs[0]).values[0], "mẫu mới");
        assert!(panel.start(run(9, &[])).is_none(), "no such button");
    }

    #[test]
    fn tb_31_a_run_that_ends_after_a_newer_one_began_is_dropped() {
        let mut panel = Panel::new(PathBuf::from("dir"), cmd(&["p"]));
        let old = panel.load();
        panel.retry();
        let new = panel.load();
        let before = panel.clone();
        panel.finish(old.at, Ok(screen("cũ", "")));
        assert_eq!(panel, before);
        panel.finish(old.at, Err("cũ".into()));
        assert_eq!(panel, before);
        panel.finish(new.at, Ok(screen("mới", "")));
        assert!(matches!(&panel.state, State::Ready(v) if v.body == TabBody::Text("mới".into())));
    }

    // G8 B4, TB-32 to TB-36, TB-38, TB-39 and TB-41.

    use ahw_core::plugin_tab::{Attachment, Message, Section};

    fn table(row_action: bool) -> Screen {
        Screen {
            view: TabView {
                body: TabBody::Table {
                    columns: vec!["Mã".into(), "Trạng thái".into()],
                    rows: vec![cmd(&["AB-7", "Đang làm"]), cmd(&["AB-8", "Xong"])],
                },
                actions: vec![],
                truncated: false,
            },
            more: More {
                row_ids: vec!["7".into(), String::new()],
                row_action: row_action.then(|| cmd(&["p", "chi-tiet"])),
                ..More::default()
            },
        }
    }

    fn thread(messages: Vec<Message>) -> Screen {
        Screen {
            view: TabView {
                body: TabBody::Thread(messages),
                actions: vec![],
                truncated: false,
            },
            more: More::default(),
        }
    }

    fn row(section: Option<usize>, id: &str) -> Run {
        Run {
            section,
            target: Target::Row(id.into()),
            values: vec![],
        }
    }

    fn table_of(html: &str) -> &str {
        &html[html.find("<table").unwrap()..html.find("</table>").unwrap()]
    }

    #[test]
    fn tb_32_a_row_with_an_id_is_a_button_in_its_first_cell() {
        let h = html_of(&ready(table(true)));
        let t = table_of(&h);
        assert_eq!(buttons(t).len(), 1, "{t}");
        assert!(
            t.contains(">AB-7</button>") && t.contains("data-row=\"7\""),
            "{t}"
        );
        assert!(!t.contains("AB-8</button>"), "{t}");
        // No `row_action`: the table is drawn as it always was.
        let none = html_of(&ready(table(false)));
        assert!(!table_of(&none).contains("<button"), "{none}");
        let mut old = table(false);
        old.more = More::default();
        assert_eq!(table_of(&none), table_of(&html_of(&ready(old))));
    }

    /// G14 BG-38: a table with nothing rich is drawn the old way, a rich one by `RichTable`.
    #[test]
    fn bg_38_only_a_table_with_rich_parts_takes_the_rich_way() {
        let old = html_of(&ready(table(true)));
        assert!(!old.contains("data-rich"), "{old}");
        let mut rich = table(true);
        rich.more.cells = vec![
            vec![Cell::Text("AB-7".into()), Cell::Text("Đang làm".into())],
            vec![Cell::Text("AB-8".into()), Cell::Text("Xong".into())],
        ];
        rich.more.row_color = vec![None; 2];
        rich.more.group = vec![None; 2];
        let new = html_of(&ready(rich));
        assert!(
            new.contains("data-rich") && new.contains("data-row=\"7\""),
            "{new}"
        );
    }

    /// G14 BG-39 (N4): 500 rich rows draw within half a second of 500 plain ones. The first
    /// draw of each only warms up.
    #[test]
    fn bg_39_five_hundred_rich_rows_cost_little_more_than_plain_ones() {
        use ahw_core::plugin_tab::{Pill, Rgb};
        use std::time::Instant;
        let rows: Vec<Vec<String>> = (0..500)
            .map(|i| vec![format!("AB-{i}"), "a, b, c".into(), "Người".into()])
            .collect();
        let screen = |rich: bool| {
            let mut s = Screen {
                view: TabView {
                    body: TabBody::Table {
                        columns: vec!["Mã".into(), "Nhãn".into(), "Người".into()],
                        rows: rows.clone(),
                    },
                    actions: vec![],
                    truncated: false,
                },
                more: More {
                    row_ids: (0..500).map(|i| i.to_string()).collect(),
                    row_action: Some(cmd(&["p", "chi-tiet"])),
                    ..More::default()
                },
            };
            if rich {
                let pill = |n: &str| Pill {
                    label: n.into(),
                    color: Some(Rgb {
                        r: 0xf2,
                        g: 0xc9,
                        b: 0x4c,
                    }),
                };
                s.more.cells = (0..500)
                    .map(|i| {
                        vec![
                            Cell::Text(format!("AB-{i}")),
                            Cell::Pills {
                                items: vec![pill("a"), pill("b"), pill("c")],
                                hidden: 0,
                            },
                            Cell::People {
                                items: vec![pill("Người")],
                                hidden: 0,
                            },
                        ]
                    })
                    .collect();
                s.more.row_color = vec![
                    Some(Rgb {
                        r: 0xff,
                        g: 0xee,
                        b: 0xdd
                    });
                    500
                ];
                s.more.group = vec![None; 500];
            }
            ready(s)
        };
        let time = |rich: bool| {
            let panel = screen(rich);
            html_of(&panel);
            let at = Instant::now();
            html_of(&panel);
            at.elapsed()
        };
        let (plain, rich) = (time(false), time(true));
        assert!(
            rich <= plain + std::time::Duration::from_millis(500),
            "plain {plain:?}, rich {rich:?}"
        );
    }

    #[test]
    fn tb_41_a_row_runs_its_command_with_the_id_on_stdin_for_30_seconds() {
        let mut panel = ready(table(true));
        let job = panel.start(row(None, "7")).expect("runs");
        assert_eq!(job.command, cmd(&["p", "chi-tiet"]));
        assert_eq!(job.stdin, json!({"row": "7"}));
        assert_eq!(job.timeout, plugin_tab::TIMEOUT);
        assert!(ready(table(false)).start(row(None, "7")).is_none());
    }

    #[test]
    fn tb_33_a_thread_shows_its_messages_as_plain_text() {
        let h = html_of(&ready(thread(vec![
            Message {
                author: "Nguyễn Văn A".into(),
                time: "2026-12-15 09:30".into(),
                text: "<b>x</b>\ndòng hai".into(),
                ..Message::default()
            },
            Message::default(),
        ])));
        assert!(
            h.contains("Nguyễn Văn A") && h.contains("2026-12-15 09:30"),
            "{h}"
        );
        // Escaped, whichever way the renderer writes `<` (the test renderer writes `&#60;`).
        assert!(
            h.contains("&lt;b&gt;x") || h.contains("&#60;b&#62;x"),
            "{h}"
        );
        assert!(!h.contains("<b>x"), "{h}");
        assert!(
            h.contains("dòng hai") && h.contains("whitespace-pre-wrap"),
            "{h}"
        );
        assert_eq!(h.matches("data-role=\"plugin-tab-message\"").count(), 2);
        let empty = html_of(&ready(thread(vec![])));
        assert!(empty.contains(t("plugintab.empty")), "{empty}");
    }

    #[test]
    fn tb_34_an_image_is_an_img_and_one_that_went_away_is_its_name() {
        let d = tempfile::tempdir().unwrap();
        let (here, gone) = (d.path().join("a.png"), d.path().join("b.png"));
        std::fs::write(&here, [1u8, 2, 3]).unwrap();
        let h = html_of(&ready(thread(vec![Message {
            images: vec![here, gone],
            ..Message::default()
        }])));
        assert_eq!(h.matches("<img").count(), 1, "{h}");
        assert!(h.contains("src=\"data:image/png;base64,") && h.contains("alt=\"a.png\""));
        assert!(h.contains("b.png") && !h.contains("role=\"alert\""), "{h}");
    }

    #[test]
    fn tb_35_images_past_30_mb_in_one_screen_are_names() {
        let d = tempfile::tempdir().unwrap();
        let images: Vec<PathBuf> = (1..=4)
            .map(|i| {
                let p = d.path().join(format!("{i}.jpg"));
                std::fs::write(&p, vec![0u8; 9 << 20]).unwrap();
                p
            })
            .collect();
        // Two messages: the limit is of the screen, not of one message.
        let h = html_of(&ready(thread(vec![
            Message {
                images: images[..2].to_vec(),
                ..Message::default()
            },
            Message {
                images: images[2..].to_vec(),
                ..Message::default()
            },
        ])));
        assert_eq!(h.matches("<img").count(), 3);
        assert!(h.contains("src=\"data:image/jpeg;base64,"));
        assert!(h.contains("alt=\"3.jpg\"") && !h.contains("alt=\"4.jpg\""));
        assert!(h.contains(">4.jpg<"));
    }

    fn sections(truncated: bool) -> Screen {
        let table = table(true);
        Screen {
            view: TabView {
                body: TabBody::Sections(vec![
                    Section {
                        title: "Đơn".into(),
                        body: table.view.body,
                        actions: vec![action("Xem", "xem")],
                        more: More {
                            inputs: vec![vec![]],
                            timeouts: vec![None],
                            ..table.more
                        },
                    },
                    Section {
                        title: "Trao đổi".into(),
                        body: TabBody::Thread(vec![Message {
                            text: "đã nhận".into(),
                            ..Message::default()
                        }]),
                        actions: vec![action("Gửi", "gui")],
                        more: More {
                            inputs: vec![vec![decl("noi_dung", InputKind::Multiline, "", true)]],
                            timeouts: vec![Some(Duration::from_secs(120))],
                            ..More::default()
                        },
                    },
                ]),
                actions: vec![action("Làm mới", "moi")],
                truncated,
            },
            more: More {
                inputs: vec![vec![]],
                timeouts: vec![None],
                ..More::default()
            },
        }
    }

    #[test]
    fn tb_36_sections_come_in_order_each_with_its_title_and_buttons() {
        let mut panel = ready(sections(false));
        let h = html_of(&panel);
        let parts: Vec<&str> = h.split("data-role=\"plugin-tab-section\"").collect();
        assert_eq!(parts.len(), 3, "{h}");
        assert_eq!(h.matches("<h3").count(), 2, "{h}");
        assert!(
            parts[1].contains(">Đơn</h3>") && parts[1].contains("Xem"),
            "{h}"
        );
        assert!(
            !parts[1].contains("Gửi") && !parts[1].contains("Làm mới"),
            "{h}"
        );
        assert!(parts[2].contains(">Trao đổi</h3>") && parts[2].contains("name=\"noi_dung\""));
        // The screen's own buttons come after the last section.
        let end = parts[2].rfind("</section>").unwrap();
        let end = parts[2][..end].rfind("</section>").unwrap();
        assert!(
            parts[2][..end].contains("Gửi") && parts[2][end..].contains("Làm mới"),
            "{h}"
        );
        // A button of section 2 runs the command of section 2.
        let job = panel
            .start(Run {
                section: Some(1),
                target: Target::Action(0),
                values: vec![("noi_dung".into(), "a".into())],
            })
            .expect("runs");
        assert_eq!(job.command, cmd(&["p", "gui"]));
        assert_eq!(job.timeout, Duration::from_secs(120));
        assert_eq!(job.stdin, json!({"inputs": {"noi_dung": "a"}}));
        let h = html_of(&panel);
        assert_eq!(h.matches("đang chạy").count(), 1, "{h}");
        panel.finish(job.at, Err("x".into()));
        // A row of section 1.
        let job = panel.start(row(Some(0), "7")).expect("runs");
        assert_eq!(job.stdin, json!({"row": "7"}));
        assert!(html_of(&panel).contains("data-row=\"7\""));
    }

    #[test]
    fn tb_38_an_attached_file_with_a_path_opens_in_the_files_pane() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("bv.dxf");
        std::fs::write(&path, "x").unwrap();
        let mut panel = ready(thread(vec![Message {
            files: vec![
                Attachment {
                    name: "bv.dxf".into(),
                    path: Some(path.clone()),
                },
                Attachment {
                    name: "ghi-chu.txt".into(),
                    path: None,
                },
            ],
            ..Message::default()
        }]));
        let h = html_of(&panel);
        let all = buttons(&h);
        assert_eq!(all.len(), 1, "{h}");
        assert!(all[0].contains("data-role=\"plugin-tab-file-open\""), "{h}");
        assert!(
            h.contains(">bv.dxf</button>") && h.contains("ghi-chu.txt"),
            "{h}"
        );
        assert_eq!(panel.open(&path), Some(path.clone()));
        assert_eq!(panel.notice, None);
        // The file went away before the click: said in place, the screen stays.
        std::fs::remove_file(&path).unwrap();
        let before = panel.state.clone();
        assert_eq!(panel.open(&path), None);
        assert!(
            panel
                .notice
                .as_deref()
                .is_some_and(|n| n.contains("bv.dxf"))
        );
        assert_eq!(panel.state, before);
        assert!(html_of(&panel).contains("data-role=\"plugin-tab-notice\""));
    }

    /// Found at step 9: the title and the table card vanished under a screen longer than the area.
    #[test]
    fn g8_the_title_and_the_table_card_are_not_squeezed_by_a_long_screen() {
        let h = html_of(&ready(table(true)));
        let tag = |what: &str| {
            let at = h.find(what).unwrap_or_else(|| panic!("no {what}"));
            let end = at + h[at..].find('>').unwrap();
            h[h[..at].rfind('<').unwrap()..end].to_owned()
        };
        assert!(tag("<h2").contains("shrink-0"), "{h}");
        assert!(
            tag("data-role=\"plugin-tab-scroll\"").contains("shrink-0"),
            "{h}"
        );
    }

    #[test]
    fn tb_39_one_line_says_a_section_was_cut() {
        let h = html_of(&ready(sections(true)));
        assert_eq!(
            h.matches("data-role=\"plugin-tab-truncated\"").count(),
            1,
            "{h}"
        );
    }

    // G13 A3: BM-44 to BM-49, BM-52 and BM-53, the panel side. The form side is in `plugin_form.rs`.

    use crate::plugin_form::{Edit, FormEdit};
    use ahw_core::plugin_tab::{
        Field, FieldKind, FieldValue, FileRef, Form as FormData, FormChoice, FormCommand, FormGroup,
    };
    use std::collections::BTreeMap;

    fn fld(name: &str, kind: FieldKind, value: FieldValue) -> Field {
        Field {
            name: name.into(),
            label: format!("Nhãn {name}"),
            kind,
            value,
            choices: vec![],
            editable: true,
            required: false,
            placeholder: "Nhập giá trị".into(),
            icon: kind.icon(),
            open: None,
        }
    }

    fn pick(value: &str) -> FormChoice {
        FormChoice {
            value: value.into(),
            label: format!("Chọn {value}"),
            color: None,
        }
    }

    /// Five editable fields, a required one and a file with an `open` command.
    fn the_form() -> FormData {
        let mut m = fld(
            "m",
            FieldKind::MultiChoice,
            FieldValue::Many(vec!["a".into()]),
        );
        m.choices = vec![pick("a"), pick("b")];
        let mut p = fld("p", FieldKind::Person, FieldValue::Many(vec!["u1".into()]));
        p.choices = vec![pick("u1"), pick("u2")];
        let mut c = fld("c", FieldKind::Choice, FieldValue::Text("a".into()));
        c.choices = m.choices.clone();
        let mut r = fld("r", FieldKind::Text, FieldValue::Text("giữ".into()));
        r.required = true;
        let mut f = fld(
            "f",
            FieldKind::Files,
            FieldValue::Files(vec![FileRef {
                name: "bản vẽ.pdf".into(),
                value: "7".into(),
            }]),
        );
        f.open = Some(cmd(&["p", "mo-tep"]));
        FormData {
            header: None,
            groups: vec![FormGroup {
                title: "Mục".into(),
                fields: vec![
                    fld("t", FieldKind::Text, FieldValue::Text("x".into())),
                    fld("n", FieldKind::Number, FieldValue::Number(5.0)),
                    c,
                    m,
                    p,
                    r,
                    f,
                ],
            }],
            save: Some(FormCommand {
                label: "Lưu".into(),
                command: cmd(&["p", "luu"]),
            }),
            truncated: false,
        }
    }

    fn form_screen() -> Screen {
        Screen {
            view: TabView {
                body: TabBody::Form(the_form()),
                actions: vec![],
                truncated: false,
            },
            more: More::default(),
        }
    }

    #[derive(Props, Clone, PartialEq)]
    struct EditRootProps {
        state: State,
        busy: Option<Run>,
        notice: Option<String>,
        edits: BTreeMap<Option<usize>, FormEdit>,
    }

    #[allow(non_snake_case)]
    fn EditRoot(p: EditRootProps) -> Element {
        rsx! {
            TabArea {
                title: "Đơn",
                state: p.state,
                busy: p.busy,
                notice: p.notice,
                edits: p.edits,
                on_retry: |()| {},
                on_action: |_| {},
                on_run: |_| {},
                on_form: |_| {},
            }
        }
    }

    fn edit_html(panel: &Panel) -> String {
        let props = EditRootProps {
            state: panel.state.clone(),
            busy: panel.busy.clone(),
            notice: panel.notice.clone(),
            edits: panel.edits.clone(),
        };
        let mut dom = VirtualDom::new_with_props(EditRoot, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn edit(panel: &mut Panel, e: Edit) -> Option<Job> {
        panel.form(None, e)
    }

    fn text(name: &str, value: &str) -> Edit {
        Edit::Text(name.into(), value.into())
    }

    fn tick(name: &str, value: &str) -> Edit {
        Edit::Toggle(name.into(), value.into())
    }

    /// Opens every field, changes `t` and ticks one more person: two of the five.
    fn edited() -> Panel {
        let mut panel = ready(form_screen());
        assert!(edit(&mut panel, Edit::OpenAll).is_none());
        edit(&mut panel, text("t", "y"));
        edit(&mut panel, tick("p", "u2"));
        panel
    }

    #[test]
    fn bm_44_save_sends_only_the_changed_fields_and_lists_as_arrays() {
        let mut panel = edited();
        let job = edit(&mut panel, Edit::Save).expect("runs");
        assert_eq!(job.command, cmd(&["p", "luu"]));
        assert_eq!(job.dir, PathBuf::from("dir"));
        assert_eq!(
            job.stdin,
            json!({"inputs": {"t": "y", "p": ["u1", "u2"]}}),
            "five fields were open, two changed"
        );
        // A choice and a multichoice, a number, all in their own shapes.
        let mut panel = ready(form_screen());
        edit(&mut panel, Edit::OpenAll);
        edit(&mut panel, text("c", "b"));
        edit(&mut panel, text("n", "6.5"));
        edit(&mut panel, tick("m", "b"));
        let job = edit(&mut panel, Edit::Save).expect("runs");
        assert_eq!(
            job.stdin,
            json!({"inputs": {"c": "b", "n": 6.5, "m": ["a", "b"]}})
        );
        let mut panel = ready(form_screen());
        edit(&mut panel, Edit::OpenAll);
        edit(&mut panel, text("n", "6"));
        let job = edit(&mut panel, Edit::Save).expect("runs");
        assert_eq!(
            job.stdin,
            json!({"inputs": {"n": 6}}),
            "a whole number has no .0"
        );
        // With nothing changed there is nothing to send.
        let mut panel = ready(form_screen());
        edit(&mut panel, Edit::OpenAll);
        assert!(edit(&mut panel, Edit::Save).is_none() && panel.busy.is_none());
    }

    #[test]
    fn bm_44_a_form_in_a_section_saves_with_its_own_command() {
        let sections = Screen {
            view: TabView {
                body: TabBody::Sections(vec![
                    Section {
                        title: "Tin".into(),
                        body: TabBody::Text("x".into()),
                        actions: vec![],
                        more: More::default(),
                    },
                    Section {
                        title: "Biểu mẫu".into(),
                        body: TabBody::Form(the_form()),
                        actions: vec![],
                        more: More::default(),
                    },
                ]),
                actions: vec![],
                truncated: false,
            },
            more: More::default(),
        };
        let mut panel = ready(sections);
        assert!(panel.form(Some(0), Edit::OpenAll).is_none());
        assert!(panel.edits.is_empty(), "a text section has no form");
        panel.form(Some(1), Edit::Open("t".into()));
        panel.form(Some(1), text("t", "y"));
        let job = panel.form(Some(1), Edit::Save).expect("runs");
        assert_eq!(job.stdin, json!({"inputs": {"t": "y"}}));
        let h = edit_html(&panel);
        assert!(h.contains("data-role=\"plugin-form\""), "{h}");
    }

    #[test]
    fn bm_45_a_cleared_field_is_sent_as_null() {
        let mut panel = ready(form_screen());
        edit(&mut panel, Edit::OpenAll);
        edit(&mut panel, text("t", ""));
        edit(&mut panel, text("n", ""));
        edit(&mut panel, tick("m", "a"));
        edit(&mut panel, tick("p", "u1"));
        let job = edit(&mut panel, Edit::Save).expect("runs");
        assert_eq!(
            job.stdin,
            json!({"inputs": {"t": null, "n": null, "m": null, "p": null}})
        );
    }

    #[test]
    fn bm_46_a_required_field_that_is_empty_runs_nothing_and_says_so_at_the_field() {
        let mut panel = ready(form_screen());
        edit(&mut panel, Edit::OpenAll);
        edit(&mut panel, text("t", "y"));
        edit(&mut panel, text("r", "  "));
        assert!(edit(&mut panel, Edit::Save).is_none());
        assert!(panel.busy.is_none(), "no command ran");
        let h = edit_html(&panel);
        let at = h.find("data-field=\"r\"").expect("cell");
        let end = h[at..].find("data-field=\"f\"").map_or(h.len(), |i| at + i);
        assert!(h[at..end].contains("form-field-error"), "{h}");
        assert!(h[at..end].contains("Nhãn r *"), "{h}");
        edit(&mut panel, text("r", "đủ"));
        assert!(edit(&mut panel, Edit::Save).is_some());
    }

    #[test]
    fn bm_47_while_the_save_runs_the_form_stays_and_nothing_else_starts() {
        let mut panel = edited();
        let job = edit(&mut panel, Edit::Save).expect("runs");
        assert!(matches!(
            panel.busy,
            Some(Run {
                target: Target::Save(_),
                ..
            })
        ));
        assert!(
            edit(&mut panel, Edit::Save).is_none(),
            "one command at a time"
        );
        assert!(edit(&mut panel, Edit::Cancel).is_none());
        assert!(panel.edits.contains_key(&None), "Hủy waits too");
        let h = edit_html(&panel);
        assert!(
            h.contains("data-role=\"plugin-form\"") && h.contains("value=\"y\""),
            "{h}"
        );
        assert!(buttons(&h).iter().all(|b| b.contains(" disabled=")), "{h}");
        panel.finish(job.at, Ok(screen("xong", "")));
        assert!(panel.busy.is_none());
    }

    #[test]
    fn bm_48_a_saved_form_is_replaced_by_the_screen_the_command_returned() {
        let mut panel = edited();
        let job = edit(&mut panel, Edit::Save).expect("runs");
        let shown = panel.shown;
        let new = form_screen();
        panel.finish(job.at, Ok(new.clone()));
        assert_eq!(panel.state, State::Ready(new.view));
        assert!(panel.edits.is_empty(), "no field stays open");
        assert_ne!(panel.shown, shown);
        assert!(!edit_html(&panel).contains("<input"));
    }

    #[test]
    fn bm_49_a_failed_save_keeps_every_edit_and_pressing_save_again_sends_the_same() {
        let mut panel = edited();
        let before = panel.state.clone();
        let job = edit(&mut panel, Edit::Save).expect("runs");
        let first = job.stdin.clone();
        panel.finish(job.at, Err("exited with code 2: SharePoint từ chối".into()));
        assert_eq!(panel.state, before);
        assert!(panel.busy.is_none());
        let h = edit_html(&panel);
        assert!(h.contains("SharePoint từ chối"), "{h}");
        assert!(
            h.contains("value=\"y\""),
            "the typed text is still there: {h}"
        );
        let again = edit(&mut panel, Edit::Save).expect("runs again");
        assert_eq!(again.stdin, first);
        assert_ne!(again.at, job.at);
    }

    #[test]
    fn bm_52_a_file_runs_its_open_command_and_a_returned_path_opens_in_the_files_pane() {
        let mut panel = ready(form_screen());
        let click = |file: &str| Run {
            section: None,
            target: Target::Open {
                field: "f".into(),
                file: file.into(),
            },
            values: vec![],
        };
        let job = panel.start(click("7")).expect("runs");
        assert_eq!(job.command, cmd(&["p", "mo-tep"]));
        assert_eq!(job.stdin, json!({"file": "7"}));
        assert!(matches!(panel.state, State::Ready(_)), "the screen stays");
        assert!(panel.start(click("7")).is_none(), "one command at a time");
        // The screen it returns has the file in a message: the app opens that path.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bản vẽ.pdf");
        std::fs::write(&path, b"%PDF").unwrap();
        let back = thread(vec![Message {
            text: "Tệp vừa mở".into(),
            files: vec![Attachment {
                name: "bản vẽ.pdf".into(),
                path: Some(path.clone()),
            }],
            ..Message::default()
        }]);
        panel.finish(job.at, Ok(back.clone()));
        assert_eq!(panel.state, State::Ready(back.view));
        assert_eq!(first_path(&panel.state), Some(path.clone()));
        assert_eq!(panel.open(&path), Some(path));
        // A field with no such command, or no such field, runs nothing.
        let mut panel = ready(form_screen());
        let none = Run {
            section: None,
            target: Target::Open {
                field: "t".into(),
                file: "7".into(),
            },
            values: vec![],
        };
        assert!(panel.start(none).is_none() && panel.busy.is_none());
        assert_eq!(first_path(&panel.state), None);
    }

    #[test]
    fn bm_53_leaving_the_tab_drops_the_edits_and_a_visit_shows_the_last_screen_closed() {
        let mut panel = edited();
        assert!(panel.edits.contains_key(&None));
        // What the tab keeps for the next visit is the screen and its extras, nothing of the edits.
        let State::Ready(view) = panel.state.clone() else {
            panic!("ready")
        };
        remember("zz-g13/g13-form", &view, &panel.more);
        #[component]
        fn Root() -> Element {
            rsx! { Loaded { title: "Đơn", plugin: "zz-g13", dir: PathBuf::from("."), command: vec!["g13-form".to_owned()] } }
        }
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("data-role=\"plugin-form\""), "{h}");
        assert!(
            h.contains("data-role=\"form-field-open\"") && !h.contains("<input"),
            "{h}"
        );
        assert!(!h.contains("form-save"), "{h}");
        assert!(
            Panel::new(PathBuf::from("dir"), cmd(&["p"]))
                .edits
                .is_empty()
        );
        // A new screen of the same tab (the run ended) starts with every field closed too.
        let job = panel.load();
        panel.finish(job.at, Ok(form_screen()));
        assert!(panel.edits.is_empty());
    }

    fn view(body: TabBody, actions: Vec<Action>, truncated: bool) -> TabView {
        TabView {
            body,
            actions,
            truncated,
        }
    }

    fn orders_panel() -> Panel {
        let (o, more) = crate::orders_sample::sample(Default::default());
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        p.state = State::Ready(view(TabBody::Orders(Box::new(o)), vec![], false));
        p.more = more;
        p
    }

    fn orders_screen(f: impl FnOnce(&mut ahw_core::plugin_bang::Orders)) -> Screen {
        let (mut o, more) = crate::orders_sample::sample(Default::default());
        f(&mut o);
        Screen {
            view: view(TabBody::Orders(Box::new(o)), vec![], false),
            more,
        }
    }

    fn query_run(stdin: Value) -> Run {
        Run {
            section: None,
            target: Target::Query(stdin),
            values: vec![],
        }
    }

    fn views_screen(names: &[&str]) -> Screen {
        let views = names
            .iter()
            .map(|n| ahw_core::plugin_bang::ViewDef {
                name: (*n).into(),
                built_in: *n == "ALL",
                default: false,
                query: Default::default(),
                rules: vec![],
            })
            .collect();
        Screen {
            view: view(
                TabBody::Views(Box::new(ahw_core::plugin_bang::Views {
                    source: "Đơn hàng".into(),
                    views,
                    message: String::new(),
                })),
                vec![],
                false,
            ),
            more: More::default(),
        }
    }

    /// BG-114: only the Orders tab asks for the data form; a query runs the tab's own command with the stdin it
    /// is given; a view command runs the plugin's `che-do-xem-luu` and only on a screen of orders.
    #[test]
    fn bg_114_the_orders_tab_sends_a_query() {
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        assert_eq!(p.load().stdin, json!({ "truy_van": {} }));
        let mut other = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "kho"]));
        assert_eq!(other.load().stdin, json!({}));
        let mut p = orders_panel();
        let stdin =
            json!({ "inputs": { "nguon": "Báo giá" }, "truy_van": { "che_do_xem": "ALL" } });
        let job = p.start(query_run(stdin.clone())).unwrap();
        assert_eq!(job.command, cmd(&["teams-plugin.exe", "tab", "don"]));
        assert_eq!(job.stdin, stdin);
        // One command at a time.
        assert!(p.start(query_run(stdin)).is_none());
        let mut p = orders_panel();
        let save = ViewOp::Save {
            name: "Việc gấp".into(),
            query: Default::default(),
            rules: vec![],
        };
        let job = p
            .start(Run {
                section: None,
                target: Target::Views(save),
                values: vec![],
            })
            .unwrap();
        assert_eq!(
            job.command,
            cmd(&["teams-plugin.exe", "tab", "che-do-xem-luu"])
        );
        assert_eq!(
            (&job.stdin["inputs"]["nguon"], &job.stdin["thao_tac"]),
            (&json!("Đơn hàng"), &json!("luu"))
        );
        let mut none = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let del = ViewOp::Delete { name: "x".into() };
        assert!(
            none.start(Run {
                section: None,
                target: Target::Views(del),
                values: vec![]
            })
            .is_none()
        );
    }

    /// BG-115: an answer over an answer of the same tab keeps the screen (its open panels) and builds the table
    /// again; the first answer is a new screen.
    #[test]
    fn bg_115_an_orders_answer_keeps_the_screen() {
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let job = p.load();
        p.finish(job.at, Ok(orders_screen(|_| {})));
        let (shown, rev) = (p.shown, p.rev);
        assert!(shown >= 1 && rev >= 1);
        let job = p.start(query_run(json!({}))).unwrap();
        p.finish(job.at, Ok(orders_screen(|o| o.view = "Tiến độ".into())));
        assert_eq!(p.shown, shown, "the same screen");
        assert_eq!(p.rev, rev + 1, "a new table");
        let State::Ready(TabView {
            body: TabBody::Orders(o),
            ..
        }) = &p.state
        else {
            panic!()
        };
        assert_eq!(o.view, "Tiến độ");
        // Any other answer is a new screen.
        let job = p.start(query_run(json!({}))).unwrap();
        let text = Screen {
            view: view(TabBody::Text("x".into()), vec![], false),
            more: More::default(),
        };
        p.finish(job.at, Ok(text));
        assert_eq!(p.shown, shown + 1);
    }

    /// BG-150: a page asks with the query that made the screen and the cursor, only while there is more; its rows
    /// go under the ones shown and the table is not built again; "Sửa N đơn" runs `sua-nhieu` and keeps the answer.
    #[test]
    fn bg_150_pages_and_edit_many() {
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let job = p.load();
        p.finish(job.at, Ok(orders_screen(|o| o.has_more = false)));
        let page = |p: &mut Panel| {
            p.start(Run {
                section: None,
                target: Target::Page,
                values: vec![],
            })
        };
        assert!(page(&mut p).is_none(), "nothing more to load");
        let stdin =
            json!({ "inputs": { "nguon": "Đơn hàng" }, "truy_van": { "che_do_xem": "ALL" } });
        let job = p.start(query_run(stdin)).unwrap();
        p.finish(
            job.at,
            Ok(orders_screen(|o| {
                (o.has_more, o.cursor) = (true, Some("c1".into()))
            })),
        );
        let n = p.more.row_ids.len();
        let rev = p.rev;
        let job = page(&mut p).unwrap();
        assert_eq!(job.stdin["truy_van"]["con_tro"], json!("c1"));
        assert_eq!(job.stdin["truy_van"]["che_do_xem"], json!("ALL"));
        let mut next = orders_screen(|o| (o.has_more, o.cursor) = (false, None));
        // The orders of the next page are others; a repeated one would be left out.
        next.more.row_ids.iter_mut().for_each(|i| i.push_str("-p2"));
        p.finish(job.at, Ok(next));
        assert_eq!(p.more.row_ids.len(), 2 * n);
        assert_eq!(p.rev, rev, "the table stays");
        assert!(page(&mut p).is_none());
        let edit = Run {
            section: None,
            target: Target::EditMany(json!({ "ids": ["1"], "o": { "TT": ["A"] } })),
            values: vec![],
        };
        let job = p.start(edit).unwrap();
        assert_eq!(job.command, cmd(&["teams-plugin.exe", "tab", "sua-nhieu"]));
        let done = Screen {
            view: view(
                TabBody::Edited(Box::new(ahw_core::plugin_bang::Edited {
                    done: vec!["1".into()],
                    failed: vec![],
                    unsure: false,
                })),
                vec![],
                false,
            ),
            more: More::default(),
        };
        p.finish(job.at, Ok(done));
        assert_eq!(
            p.edited.as_ref().map(|e| e.done.clone()),
            Some(vec!["1".to_owned()])
        );
        assert_eq!(p.more.row_ids.len(), 2 * n, "the screen stays");
    }

    /// BG-152: a page that fails is not asked again by itself until a new query or a retry; an order write has a
    /// long time limit, and when it does not answer the box is told that some orders may be written.
    #[test]
    fn bg_152_page_failure_and_edit_many_timeout() {
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let job = p.load();
        p.finish(
            job.at,
            Ok(orders_screen(|o| {
                (o.has_more, o.cursor) = (true, Some("c1".into()))
            })),
        );
        let page = Run {
            section: None,
            target: Target::Page,
            values: vec![],
        };
        let job = p.start(page.clone()).unwrap();
        p.finish(job.at, Err("boom".into()));
        assert!(p.page_failed);
        let job = p.start(page).unwrap();
        assert!(!p.page_failed, "a retry clears it");
        p.finish(job.at, Err("boom".into()));
        let job = p.start(query_run(json!({ "truy_van": {} }))).unwrap();
        assert!(!p.page_failed, "a new query clears it");
        p.finish(job.at, Err("x".into()));
        let edit = Run {
            section: None,
            target: Target::EditMany(json!({})),
            values: vec![],
        };
        let job = p.start(edit).unwrap();
        assert_eq!(job.timeout, EDIT_MANY_TIMEOUT);
        let before = p.recount;
        p.finish(job.at, Err("timeout".into()));
        assert!(p.edited.as_ref().is_some_and(|e| e.unsure));
        assert_eq!(p.recount, before + 1);
    }

    /// BG-116: the saved views of the answer replace the list; the screen stays; Save selects the new view;
    /// Rename follows the view on show; Delete of the one on show goes on at ALL.
    #[test]
    fn bg_116_saved_views_update_the_list() {
        let run = |op| Run {
            section: None,
            target: Target::Views(op),
            values: vec![],
        };
        let mut p = orders_panel();
        let job = p
            .start(run(ViewOp::Save {
                name: "Mới".into(),
                query: Default::default(),
                rules: vec![],
            }))
            .unwrap();
        p.finish(
            job.at,
            Ok(views_screen(&["ALL", "Tiến độ", "Việc gấp", "Mới"])),
        );
        let (shown, names, now) = {
            let State::Ready(TabView {
                body: TabBody::Orders(o),
                ..
            }) = &p.state
            else {
                panic!("{:?}", p.state)
            };
            (
                p.shown,
                o.views.iter().map(|v| v.name.clone()).collect::<Vec<_>>(),
                o.view.clone(),
            )
        };
        assert_eq!(names, ["ALL", "Tiến độ", "Việc gấp", "Mới"]);
        assert_eq!(now, "Mới");
        assert_eq!(shown, 0);
        assert!(p.notice.is_none() && p.follow.is_none());
        let job = p
            .start(run(ViewOp::Rename {
                name: "Mới".into(),
                new: "Cũ".into(),
            }))
            .unwrap();
        p.finish(
            job.at,
            Ok(views_screen(&["ALL", "Tiến độ", "Việc gấp", "Cũ"])),
        );
        let State::Ready(TabView {
            body: TabBody::Orders(o),
            ..
        }) = &p.state
        else {
            panic!()
        };
        assert_eq!(o.view, "Cũ");
        let job = p
            .start(run(ViewOp::Delete {
                name: "Việc gấp".into(),
            }))
            .unwrap();
        p.finish(job.at, Ok(views_screen(&["ALL", "Tiến độ", "Cũ"])));
        assert!(p.follow.is_none(), "another view was deleted");
        let job = p.start(run(ViewOp::Delete { name: "Cũ".into() })).unwrap();
        p.finish(job.at, Ok(views_screen(&["ALL", "Tiến độ"])));
        let next = p.follow.take().unwrap();
        let Target::Query(stdin) = next.target else {
            panic!()
        };
        assert_eq!(stdin["truy_van"]["che_do_xem"], "ALL");
        assert_eq!(stdin["inputs"]["nguon"], "Đơn hàng");
    }

    /// BG-117: the plugin refuses a query: the notice is its own Vietnamese words, the screen stays.
    #[test]
    fn bg_117_a_refused_query_is_a_notice() {
        let mut p = orders_panel();
        let job = p.start(query_run(json!({}))).unwrap();
        p.finish(
            job.at,
            Err("exited with code 1: Không nhóm được cột \"CY\".".into()),
        );
        assert_eq!(p.notice.as_deref(), Some("Không nhóm được cột \"CY\"."));
        assert!(matches!(p.state, State::Ready(_)));
        assert_eq!(
            refusal("timed out after 30 s"),
            "Không chạy được tab: timed out after 30 s"
        );
        assert_eq!(
            refusal("exited with code 2: "),
            "Không chạy được tab: exited with code 2: "
        );
    }

    /// BG-118: the screen of orders is drawn by the tab area, with a note of the plugin as a notice.
    #[test]
    fn bg_118_the_area_draws_orders() {
        let (o, more) = crate::orders_sample::sample(Default::default());
        #[derive(Props, Clone, PartialEq)]
        struct P {
            state: State,
            more: More,
        }
        #[allow(non_snake_case)]
        fn Root(p: P) -> Element {
            let run = use_callback(|_: Run| {});
            rsx! { TabArea { title: "Đơn", state: p.state, more: p.more, on_run: run, on_retry: |()| {}, on_action: |_| {}, notice: "Tên cột sai".to_owned() } }
        }
        let state = State::Ready(view(TabBody::Orders(Box::new(o)), vec![], false));
        let mut dom = VirtualDom::new_with_props(Root, P { state, more });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(
            h.contains("data-role=\"orders-toolbar\"")
                && h.contains("data-role=\"plugin-tab-notice\""),
            "{h}"
        );
        assert!(h.contains("Tên cột sai") && h.contains("AB-1"));
    }

    /// BG-144: the Orders tab draws the search box (working, not off) and no row of tags until the plugin
    /// has given some; a tab that is not the Orders tab has no side commands.
    #[test]
    fn bg_144_orders_tab_has_search_and_tags() {
        let (o, more) = crate::orders_sample::sample(Default::default());
        #[derive(Props, Clone, PartialEq)]
        struct P {
            state: State,
            more: More,
        }
        #[allow(non_snake_case)]
        fn Root(p: P) -> Element {
            let run = use_callback(|_: Run| {});
            rsx! { TabArea { title: "Đơn", state: p.state, more: p.more, on_run: run, on_retry: |()| {}, on_action: |_| {} } }
        }
        let state = State::Ready(view(TabBody::Orders(Box::new(o)), vec![], false));
        let mut dom = VirtualDom::new_with_props(Root, P { state, more });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("role=\"combobox\"") && h.contains("placeholder=\"Tìm kiếm\""));
        assert!(!h.contains("data-role=\"orders-search\" disabled"));
        assert!(!h.contains("orders-tags"));
        let side = SideRun::new(
            None,
            "p".into(),
            PathBuf::from("."),
            cmd(&["x", "tab", "kho"]),
        );
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let err = rt.block_on(side.call("tag", json!({}))).unwrap_err();
        assert_eq!(err, t("orders.side_none"));
        // A plugin that gives `tab don` but is not there: the run fails and says so; nothing panics.
        let side = SideRun::new(
            None,
            "p".into(),
            PathBuf::from("."),
            cmd(&["no-such-plugin-exe", "tab", "don"]),
        );
        assert!(rt.block_on(side.call("tim-nguoi", json!({}))).is_err());
        // The first run of the tab also asks the plugin to refresh its store.
        assert_eq!(
            ahw_core::plugin_tim::open_stdin(),
            json!({ "truy_van": { "mo_tab": true } })
        );
    }

    /// A4: the answer settles the column that was asked for, whatever its `cot` says; an error settles it too
    /// (with a note), so Filters never asks again.
    #[test]
    fn a4_03_a_values_answer_settles_the_column_asked() {
        let ask = |p: &mut Panel, col: &str| {
            p.start(Run {
                section: None,
                target: Target::Values(col.into()),
                values: vec![],
            })
            .unwrap()
        };
        let answer = |col: &str| Screen {
            view: view(
                TabBody::Values(ahw_core::plugin_bang::ColValues {
                    col: col.into(),
                    values: vec!["x".into()],
                }),
                vec![],
                false,
            ),
            more: More::default(),
        };
        let pending = |p: &Panel| {
            let State::Ready(TabView {
                body: TabBody::Orders(o),
                ..
            }) = &p.state
            else {
                panic!("{:?}", p.state)
            };
            crate::plugin_bang_filters::pending_values(o)
        };
        let mut p = orders_panel();
        let first = pending(&p).expect("a shown column has no values yet");
        // A wrong `cot`, then an empty one: the asked column is settled with no values.
        for wrong in ["otro", ""] {
            let job = ask(&mut p, &first);
            p.finish(job.at, Ok(answer(wrong)));
            assert_ne!(pending(&p).as_deref(), Some(first.as_str()));
            let State::Ready(TabView {
                body: TabBody::Orders(o),
                ..
            }) = &p.state
            else {
                panic!()
            };
            assert!(o.col_values[&first].is_empty() && !o.col_values.contains_key(wrong));
        }
        // An error settles the next one and leaves a note.
        if let Some(next) = pending(&p) {
            let job = ask(&mut p, &next);
            p.finish(job.at, Err("lỗi".into()));
            assert_ne!(pending(&p).as_deref(), Some(next.as_str()));
            assert!(p.notice.is_some());
        }
    }

    fn row_ids(p: &Panel) -> usize {
        p.more.row_ids.len()
    }

    /// MN-05 (`docs/specs/mo-don-nhanh.md` A7): the kept list shows while the tab reads, and the answer
    /// takes its place without a new screen.
    #[test]
    fn mn_05_a_kept_list_shows_until_the_answer_comes() {
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let job = p.load();
        assert!(p.renewing);
        p.show_copy(job.at, orders_screen(|o| o.has_more = true), 7);
        assert!(matches!(p.state, State::Ready(_)) && row_ids(&p) > 0);
        assert_eq!((p.copy, p.renewing), (Some(7), true));
        // Nothing but another query runs from it.
        for target in [
            Target::Page,
            Target::EditMany(json!({})),
            Target::Values("TT".into()),
            Target::Views(ViewOp::ClearDefault),
        ] {
            let run = Run {
                section: None,
                target,
                values: vec![],
            };
            assert!(p.start(run.clone()).is_none(), "{run:?}");
        }
        let screens = p.shown;
        p.finish(job.at, Ok(orders_screen(|_| {})));
        assert_eq!((p.copy, p.renewing, p.shown), (None, false, screens));
        // A copy that comes after the answer changes nothing.
        p.show_copy(job.at, orders_screen(|o| o.view = "cũ".into()), 7);
        assert_eq!(p.copy, None);
    }

    #[test]
    fn mn_06_without_an_answer_the_kept_list_stays_and_says_from_when_it_is() {
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let job = p.load();
        p.show_copy(job.at, orders_screen(|_| {}), 0);
        p.finish(job.at, Err("exited with code 1: mất mạng".into()));
        assert!(matches!(p.state, State::Ready(_)) && p.copy == Some(0));
        let said = p.notice.clone().unwrap();
        assert!(
            said.starts_with("Chưa cập nhật được, đang xem bản lưu lúc ")
                && said.ends_with("mất mạng"),
            "{said}"
        );
        // The screen of the last visit is not edited either before it is read again.
        let mut back = orders_panel();
        back.load();
        let edit = Run {
            section: None,
            target: Target::EditMany(json!({})),
            values: vec![],
        };
        assert!(back.start(edit).is_none());
        // Asked again, it comes.
        let job = p.start(query_run(json!({}))).unwrap();
        assert!(p.renewing);
        p.finish(job.at, Ok(orders_screen(|_| {})));
        assert_eq!((p.copy, &p.notice), (None, &None));
        // Without a copy the reason is all there is, as before.
        let mut p = Panel::new(PathBuf::from("."), cmd(&["teams-plugin.exe", "tab", "don"]));
        let job = p.load();
        p.finish(job.at, Err("x".into()));
        assert!(matches!(p.state, State::Failed(_)));
    }

    #[test]
    fn mn_07_another_view_shows_its_own_copy() {
        let mut p = orders_panel();
        let job = p.start(query_run(json!({}))).unwrap();
        p.show_copy(job.at, orders_screen(|o| o.view = "Gấp".into()), 7);
        let State::Ready(TabView {
            body: TabBody::Orders(o),
            ..
        }) = &p.state
        else {
            panic!()
        };
        assert_eq!((o.view.as_str(), p.copy, p.shown), ("Gấp", Some(7), 0));
        // The one on screen is only read again: an older copy would bring old values back.
        let (now, other) = (
            plugin_bang::run_stdin("Đơn hàng", "Gấp", None),
            plugin_bang::run_stdin("Đơn hàng", "ALL", None),
        );
        assert_eq!(p.kept_for(&now), None);
        assert_eq!(
            p.kept_for(&other),
            Some(Some(("Đơn hàng".into(), "ALL".into())))
        );
    }
}

#[cfg(all(test, windows))]
mod g19_fake_teams {
    use super::*;

    /// The fake plugin of `tools/`: its row is found and drawn as a button, so it can be
    /// pressed open (needs node, as the CSS test does).
    #[test]
    fn g19_112_a_row_of_the_fake_teams_plugin_can_be_pressed() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/fake-teams");
        let cmd: Vec<String> = ["fake-teams.cmd", "tab", "don"].map(String::from).to_vec();
        let mut panel = Panel::new(dir, cmd);
        let job = panel.load();
        let screen = plugin_tab::run_screen(
            &job.dir,
            &job.command,
            &job.stdin,
            &Default::default(),
            std::time::Duration::from_secs(60),
        );
        panel.finish(job.at, screen.map_err(|e| e.to_string()));
        let (_, code, _) = order_row(&panel, "7").expect("the row");
        assert_eq!(code, "AB-7");
    }
}
