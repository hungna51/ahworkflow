//! The assistant's agent loop (plan.md H1): written apart from the loop of the `ai` block,
//! which has locked tests of its own. It shares the layers below it (`Provider`, `Request`,
//! `Limits`, `skill`). Every event goes to the chat log; the history sent to the model is
//! derived from that log.
// shortcut: a second small loop beside `ai/mod.rs`; merge the two when a reason comes (d2).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::ask::{self, ASK_USER};
use super::auto;
use super::compact::{self, Compactor};
use super::confirm::{Card, Confirmer, ORDER_WORK_WAIT, Outcome};
use super::hub::FlowAccess;
use super::inbox::Inbox;
use super::picture;
use super::prompt::{self, ScreenContext};
use super::rest::Rest;
use super::session::{SessionError, SessionEvent as E, SessionLog};
use super::textcall;
use super::tools::Tools;
use super::{AssistantSettings, Level, Redactor};
use crate::ai::limits::Limits;
use crate::ai::models::{ModelDef, ModelKind};
use crate::ai::provider::{ImagePart, Message, Provider, Request, Response, ToolCall, ToolSpec};
use crate::claude::guard::{self, Folder};
use crate::claude::{Engine, Mode, OrderSession};
use crate::context::Context;
use crate::donai::coordinator;
use crate::donai::settings::Settings;

mod claude_turn;

/// Largest share of the model's window the input may fill before the next call (G4 B10).
const WINDOW_PERCENT: u64 = 95;
const CALL_TIMEOUT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(100);

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("cuộc chat quá dài, mở chat mới")]
    TooLong,
    #[error("quá số bước (max_steps = {0})")]
    MaxSteps(u32),
    #[error("đã dừng")]
    Cancelled,
    #[error("{0}")]
    Model(String),
    #[error("{0}")]
    Prompt(String),
    #[error(transparent)]
    Log(#[from] SessionError),
}

/// What one turn ended with.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnOutcome {
    pub text: String,
    /// Calls to the model in this turn.
    pub steps: u32,
}

/// Why a turn ended (G5d2 J8). Only a `Normal` end merges the chat's drafts on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnEnd {
    Normal,
    /// The user pressed Stop.
    Stopped,
    /// An error: the model, the window, the step limit, the log.
    Failed,
    /// The user refused, or let time run out on, a confirmation card in this turn.
    Refused,
}

/// A turn's result, why it ended, and whether a draft of the chat is still unmerged.
pub struct TurnReport {
    pub result: Result<TurnOutcome, AgentError>,
    pub end: TurnEnd,
    pub draft_left: bool,
}

pub struct Agent {
    ctx: Context,
    data_dir: PathBuf,
    tools: Arc<Tools>,
    def: ModelDef,
    provider: Arc<dyn Provider>,
    settings: AssistantSettings,
    log: SessionLog,
    redactor: Arc<Redactor>,
    confirmer: Option<Arc<Confirmer>>,
    compact_timeout: Duration,
    flow: Option<Arc<dyn FlowAccess>>,
    /// Lines for the model's screen-context message of the next turn (what other chats did).
    notes: Vec<String>,
    /// Pictures sent with the next turn's message.
    images: Vec<ImagePart>,
    /// What the user sends while a turn on Claude Code runs.
    inbox: Option<Arc<Inbox>>,
    /// Where the chat keeps what runs behind its answers; without it a turn waits for the end.
    rest: Option<Arc<Rest>>,
    /// The `ask_user` tool is offered.
    questions: bool,
    /// A card was refused in the turn that runs now.
    refused: AtomicBool,
    /// The coordinator read the messages of an order in the turn that runs now.
    read_words: AtomicBool,
    /// Turns run on Claude Code instead of the model.
    claude: Option<Engine>,
    /// The turns on Claude Code are those of one order.
    order: Option<OrderSession>,
    /// Set by `with_coordinator`.
    coordinator: bool,
    /// The folders of an order session besides its own.
    folders: Vec<Folder>,
    /// Where the pictures of an order session may lie besides its own folder.
    pictures: Vec<PathBuf>,
    /// The Python looked for for an order session; `None` when nobody looked.
    python: Option<Option<PathBuf>>,
    /// How long a permission card of an order session waits.
    work_wait: Duration,
    /// The folder name of the workflow on screen in the turn that runs now.
    workflow: Mutex<String>,
}

/// What the chat says of a send that a skill let through.
fn unasked(skill: &str, what: &str) -> String {
    format!("Skill {skill} cho làm không cần hỏi. {what}")
}

impl Agent {
    pub fn new(
        ctx: Context,
        data_dir: &Path,
        tools: Arc<Tools>,
        def: ModelDef,
        provider: Arc<dyn Provider>,
        settings: AssistantSettings,
        log: SessionLog,
    ) -> Self {
        Self {
            ctx,
            data_dir: data_dir.to_owned(),
            tools,
            def,
            provider,
            settings,
            log,
            redactor: Arc::default(),
            confirmer: None,
            compact_timeout: CALL_TIMEOUT,
            flow: None,
            notes: Vec::new(),
            images: Vec::new(),
            inbox: None,
            rest: None,
            questions: false,
            refused: AtomicBool::new(false),
            read_words: AtomicBool::new(false),
            claude: None,
            order: None,
            coordinator: false,
            folders: Vec::new(),
            pictures: Vec::new(),
            python: None,
            work_wait: ORDER_WORK_WAIT,
            workflow: Mutex::default(),
        }
    }

    /// The chat's drafts: a turn that ends normally merges them (give the `Tools` the same).
    pub fn with_flow(mut self, flow: Arc<dyn FlowAccess>) -> Self {
        self.flow = Some(flow);
        self
    }

    /// Lines added to the screen-context message of this agent's turn; not kept in the log.
    pub fn with_notes(mut self, notes: Vec<String>) -> Self {
        self.notes = notes;
        self
    }

    /// Offers the model the `ask_user` question card; its answers come from the confirmer.
    pub fn with_questions(mut self) -> Self {
        self.questions = true;
        self
    }

    /// Pictures attached to the message of this agent's turn.
    pub fn with_images(mut self, images: Vec<ImagePart>) -> Self {
        self.images = images;
        self
    }

    /// Where the user's messages come in while a turn runs.
    pub fn with_rest(mut self, rest: Arc<Rest>) -> Self {
        self.rest = Some(rest);
        self
    }

    pub fn with_inbox(mut self, inbox: Arc<Inbox>) -> Self {
        self.inbox = Some(inbox);
        self
    }

    /// Runs the turns on Claude Code (G19); the model and provider are then not called.
    pub fn with_claude(mut self, engine: Engine) -> Self {
        self.claude = Some(engine);
        self
    }

    /// Makes this the session of one order: its own tools and executor, the stricter guard
    /// and the given environment. It runs only on Claude Code ([`Agent::with_claude`]).
    pub fn with_order(mut self, order: OrderSession) -> Self {
        self.order = Some(order);
        self
    }

    /// The folders of Settings an order session may use besides the order's own.
    pub fn with_folders(mut self, folders: Vec<Folder>) -> Self {
        self.folders = folders;
        self
    }

    /// Folders the pictures of an order session may come from besides the order's own.
    pub fn with_pictures(mut self, folders: Vec<PathBuf>) -> Self {
        self.pictures = folders;
        self
    }

    /// What the search for a Python gave: an order session gets its folder first on `PATH`,
    /// or is told there is none.
    pub fn with_python(mut self, python: Option<PathBuf>) -> Self {
        self.python = Some(python);
        self
    }

    /// Another wait for the permission cards of an order session than [`ORDER_WORK_WAIT`].
    pub fn with_work_wait(mut self, wait: Duration) -> Self {
        self.work_wait = wait;
        self
    }

    /// The coordinator chat: restricted as an order session, and every tool of Claude
    /// Code's own is refused.
    pub fn with_coordinator(mut self, tools: OrderSession) -> Self {
        self.order = Some(tools);
        self.coordinator = true;
        self
    }

    /// Whether the chat has a draft not merged yet.
    pub fn has_draft(&self) -> bool {
        self.flow.as_ref().is_some_and(|f| !f.drafts().is_empty())
    }

    /// Results of tools and the model's messages pass through `redactor` before they are
    /// logged or sent (plan.md H8). Give the log the same one.
    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        self.redactor = redactor;
        self
    }

    /// Who answers the cards of tools that ask first. Without one they are refused.
    pub fn with_confirmer(mut self, confirmer: Arc<Confirmer>) -> Self {
        self.confirmer = Some(confirmer);
        self
    }

    /// How long the call that summarises a long chat may take.
    pub fn with_compact_timeout(mut self, timeout: Duration) -> Self {
        self.compact_timeout = timeout;
        self
    }

    /// One user message: calls the model and the tools it asks for until it answers.
    /// `cancel` is checked between steps and while a call is in flight.
    pub fn run_turn(
        &self,
        text: &str,
        screen: Option<&ScreenContext>,
        cancel: &AtomicBool,
    ) -> Result<TurnOutcome, AgentError> {
        self.run_turn_report(text, screen, cancel).result
    }

    /// Like [`Agent::run_turn`], and says why the turn ended. At a normal end the drafts of
    /// the chat are merged; after a stop, an error or a refused card they are kept (J8).
    pub fn run_turn_report(
        &self,
        text: &str,
        screen: Option<&ScreenContext>,
        cancel: &AtomicBool,
    ) -> TurnReport {
        self.refused.store(false, Ordering::SeqCst);
        self.read_words.store(false, Ordering::SeqCst);
        *self.workflow.lock().unwrap_or_else(PoisonError::into_inner) =
            screen.map_or_else(String::new, |s| s.workflow.clone());
        let mut result = self.turn(text, screen, cancel);
        let logged = match &result {
            Ok(_) => Ok(()),
            Err(AgentError::Cancelled) => self.log.append(&E::Cancelled),
            Err(e) => self.log.append(&E::Error {
                text: self.redactor.redact(&e.to_string()),
            }),
        };
        let end = match &result {
            Ok(_) if self.refused.load(Ordering::SeqCst) => TurnEnd::Refused,
            Ok(_) => TurnEnd::Normal,
            Err(AgentError::Cancelled) => TurnEnd::Stopped,
            Err(_) => TurnEnd::Failed,
        };
        if let Err(e) = logged {
            result = result.and(Err(e.into()));
        }
        if end == TurnEnd::Normal
            && let Err(e) = self.merge_drafts()
        {
            result = Err(e);
        }
        TurnReport {
            result,
            end,
            draft_left: self.has_draft(),
        }
    }

    /// Merges every draft of the chat; one that is blocked stays, and the chat says why.
    fn merge_drafts(&self) -> Result<(), AgentError> {
        let Some(flow) = &self.flow else {
            return Ok(());
        };
        for dir in flow.drafts() {
            let name = dir.file_name().unwrap_or_default().to_string_lossy();
            let text = match flow.merge_now(&dir) {
                Ok(Some(m)) => {
                    let renamed: Vec<_> = (m.renamed.iter())
                        .map(|(old, new)| format!("khối `{old}` của cuộc này thành `{new}`"))
                        .collect();
                    let tail = if renamed.is_empty() {
                        String::new()
                    } else {
                        format!("; {}", renamed.join(", "))
                    };
                    format!(
                        "Đã gộp bản nháp của `{name}`: {} thay đổi{tail}",
                        m.n_changes
                    )
                }
                Ok(None) => continue,
                Err(b) => format!("Chưa gộp được bản nháp của `{name}`: {}", b.reason),
            };
            self.log.append(&E::SystemNote {
                text: self.redactor.redact(&text),
            })?;
        }
        Ok(())
    }

    fn turn(
        &self,
        text: &str,
        screen: Option<&ScreenContext>,
        cancel: &AtomicBool,
    ) -> Result<TurnOutcome, AgentError> {
        // With no folder the whole data folder would count as inside.
        let no_folder =
            |c: &Engine| c.dirs.is_empty() || c.dirs.iter().any(|d| d.as_os_str().is_empty());
        if self.order.is_some() && self.claude.as_ref().is_some_and(no_folder) {
            return Err(AgentError::Prompt(
                "phiên đơn chưa có thư mục làm việc".into(),
            ));
        }
        if let Some(engine) = &self.claude {
            return self.claude_turn(engine, text, screen, cancel);
        }
        if self.order.is_some() {
            return Err(AgentError::Prompt(
                "phiên đơn chỉ chạy bằng Claude Code".into(),
            ));
        }
        // A long chat is summarised first; if that cannot be done it goes on in full.
        Compactor {
            log: &self.log,
            def: &self.def,
            provider: &self.provider,
            limits: self.ctx.service::<Limits>("ai.limits"),
            redactor: &self.redactor,
            timeout: self.compact_timeout,
        }
        .run()?;
        let (summary, before) = {
            let (summary, messages) = self.log.compacted()?;
            (summary, messages.len())
        };
        let system = prompt::system_with(&self.data_dir, &self.settings, summary.as_deref())
            .map_err(AgentError::Prompt)?;
        if !self.images.is_empty() {
            let files = self.log.save_images(&self.images)?;
            self.log.append(&E::Images { files })?;
        }
        self.log.append(&E::User {
            text: self.redactor.redact(text),
        })?;
        let context = if screen.is_none() && self.notes.is_empty() {
            None
        } else {
            let mut text = match screen {
                Some(s) => {
                    self.log.append(&E::Context {
                        workflow: s.workflow.clone(),
                        selected: s.selected.clone(),
                        failing: s.failing_shown().to_vec(),
                    })?;
                    s.message()
                }
                None => "[Ngữ cảnh màn hình]".to_owned(),
            };
            for n in &self.notes {
                text.push('\n');
                text.push_str(n);
            }
            Some(Message::User(self.redactor.redact(&text)))
        };

        let mut specs: Vec<_> = self.tools.specs().into_iter().map(|t| t.spec).collect();
        if self.questions {
            specs.push(ask::spec());
        }
        let mut last_in = self.last_input_tokens()?;
        let (mut tokens_out, mut cost) = (0u64, 0.0f64);
        for step in 1..=self.settings.max_steps {
            if cancel.load(Ordering::SeqCst) {
                return Err(AgentError::Cancelled);
            }
            self.check_window(last_in)?;
            let mut messages = self.log.compacted()?.1;
            if let Some(c) = &context {
                // Its own message, just before this turn's user message; never in the log's history.
                messages.insert(before, c.clone());
            }
            let mut request = Request {
                system: system.clone(),
                messages,
                tools: specs.clone(),
                timeout: CALL_TIMEOUT,
            };
            // A command line model takes no tools: they are told and called in words.
            let in_words = self.def.kind == ModelKind::Cli && !request.tools.is_empty();
            if in_words {
                request = textcall::wrap(request);
            }
            let mut reply = self.complete(request, cancel)?;
            if in_words {
                reply = textcall::parse(reply);
            }
            last_in = reply.tokens_in;
            tokens_out += reply.tokens_out;
            cost += self.cost(&reply);
            let calls = reply.tool_calls.clone();
            if calls.is_empty() || !reply.text.is_empty() {
                self.log.append(&E::Assistant {
                    text: self.redactor.redact(&reply.text),
                    tokens_in: last_in,
                    tokens_out,
                    cost,
                })?;
                (tokens_out, cost) = (0, 0.0);
            }
            if calls.is_empty() {
                return Ok(TurnOutcome {
                    text: reply.text,
                    steps: step,
                });
            }
            for call in &calls {
                self.run_tool(call, cancel)?;
            }
        }
        Err(AgentError::MaxSteps(self.settings.max_steps))
    }

    /// The input tokens of the last answer since the last summary, from the log.
    fn last_input_tokens(&self) -> Result<u64, AgentError> {
        let events: Vec<_> = self.log.events()?.into_iter().map(|l| l.event).collect();
        Ok(compact::last_input_tokens(&events))
    }

    fn check_window(&self, last_in: u64) -> Result<(), AgentError> {
        let window = self.def.context_tokens;
        if window > 0 && last_in.saturating_mul(100) > window * WINDOW_PERCENT {
            return Err(AgentError::TooLong);
        }
        Ok(())
    }

    fn cost(&self, r: &Response) -> f64 {
        (r.tokens_in as f64 * self.def.price_in + r.tokens_out as f64 * self.def.price_out) / 1e6
    }

    /// Whether this is the assistant with Claude Code in Auto (G25 item 1).
    fn in_auto(&self) -> bool {
        self.order.is_none() && self.claude.as_ref().is_some_and(|c| c.mode == Mode::Auto)
    }

    /// What the skills opened in this chat let it send.
    fn may_send(&self) -> Vec<(guard::Send, String)> {
        // A log that cannot be read lets nothing through.
        let events: Vec<E> = (self.log.events().into_iter().flatten())
            .map(|l| l.event)
            .collect();
        self.tools.may_send(&auto::opened(&events))
    }

    /// How much `call` asks first; an order session knows only its own tools.
    /// The second answer is the skill that lets a send through.
    fn level_of(&self, call: &ToolCall) -> Result<(Level, Option<String>), String> {
        match &self.order {
            Some(o) => (o.tools.iter())
                .find(|t| t.spec.name == call.name)
                .map(|t| {
                    // What others wrote may ask for a session; only the user opens one then.
                    let told = self.coordinator
                        && t.spec.name == coordinator::OPENS
                        && self.read_words.load(Ordering::SeqCst);
                    (if told { Level::Ask } else { t.level }, None)
                })
                .ok_or_else(|| format!("công cụ `{}` không có trong phiên đơn", call.name)),
            None if self.in_auto() => {
                (self.tools).auto_level(&call.name, &call.input, || self.may_send())
            }
            None => (self.tools.level(&call.name, &call.input)).map(|level| (level, None)),
        }
    }

    /// Runs a tool that may run: the order's executor, or AHW's own.
    fn execute(&self, call: &ToolCall, secret: Option<&str>) -> Result<Value, String> {
        match &self.order {
            // `level_of` has said the name is one of the session's.
            Some(o) => {
                if self.coordinator && call.name == coordinator::READS_WORDS {
                    self.read_words.store(true, Ordering::SeqCst);
                }
                (o.call)(&call.name, &call.input)
            }
            None => (self.tools).call_with_secret(&call.name, &call.input, secret),
        }
    }

    /// Logs the call, runs it, logs the result. A failing tool is an answer for the model:
    /// whether it worked and what was logged come back.
    fn run_tool(&self, call: &ToolCall, cancel: &AtomicBool) -> Result<(bool, String), AgentError> {
        // The model never saw a key, so a key in its arguments is not one it may use: it is
        // masked before the log, the card, a draft or a workflow file can take it.
        let call = &ToolCall {
            input: self.redactor.redact_value(&call.input),
            ..call.clone()
        };
        let question = self.questions && call.name == ASK_USER;
        let (level, by_skill) = if question {
            (Ok(Level::Read), None)
        } else {
            match self.level_of(call) {
                Ok((level, skill)) => (Ok(level), skill),
                Err(e) => (Err(e), None),
            }
        };
        // Said as it stands before the call changes it.
        let sent =
            by_skill.map(|skill| unasked(&skill, &self.tools.describe(&call.name, &call.input)));
        self.log.append(&E::ToolCall {
            id: call.id.clone(),
            tool: call.name.clone(),
            args: call.input.clone(),
            level: format!("{:?}", level.as_ref().unwrap_or(&Level::Ask)).to_lowercase(),
        })?;
        let planning = self.claude.as_ref().is_some_and(|c| c.mode == Mode::Plan);
        let result = match level {
            _ if call.name == textcall::BAD => Err(textcall::bad_words(&call.input)),
            Err(e) => Err(e),
            Ok(l) if planning && l != Level::Read => {
                Err("đang ở chế độ Lập kế hoạch: chỉ dùng được công cụ đọc".into())
            }
            Ok(_) if question => self.ask_user(call, cancel)?,
            Ok(Level::Ask) => self.asked(call, cancel)?,
            Ok(_) => self.checked(call).and_then(|()| self.execute(call, None)),
        };
        let (ok, summary) = match result {
            Ok(Value::String(s)) => (true, s),
            Ok(v) => (true, v.to_string()),
            Err(e) => (false, e),
        };
        let summary = self.redactor.redact(&summary);
        self.log.append(&E::ToolResult {
            id: call.id.clone(),
            ok,
            summary: summary.clone(),
        })?;
        if let Some(text) = sent.filter(|_| ok) {
            let text = self.redactor.redact(&text);
            self.log.append(&E::SystemNote { text })?;
        }
        Ok((ok, summary))
    }

    /// A tool that asks first: shows the card, waits, and runs the tool with the very
    /// arguments the card showed only when the user allows it (plan.md H5).
    fn asked(
        &self,
        call: &ToolCall,
        cancel: &AtomicBool,
    ) -> Result<Result<Value, String>, AgentError> {
        if let Err(e) = self.checked(call) {
            return Ok(Err(e));
        }
        let wants_secret = self.order.is_none() && call.name == "set_key";
        let summary = match self.order {
            Some(_) => format!("{}: {}", call.name, call.input),
            None => self.tools.describe(&call.name, &call.input),
        };
        let shown = summary.clone();
        let summary = self.redactor.redact(&summary);
        self.log.append(&E::Confirm {
            id: call.id.clone(),
            tool: Some(call.name.clone()),
            summary: Some(summary.clone()),
            state: "asked".into(),
        })?;
        let outcome = match &self.confirmer {
            Some(c) => c.ask(
                Card {
                    id: call.id.clone(),
                    tool: call.name.clone(),
                    summary,
                    args: call.input.clone(),
                    wants_secret,
                },
                cancel,
            ),
            None => Outcome::Denied,
        };
        let state = match &outcome {
            Outcome::Allowed { .. } => "approved",
            // Answers are not a yes: a card of a tool takes only Allow.
            Outcome::Denied | Outcome::Answered(_) => "denied",
            Outcome::TimedOut => "timeout",
            Outcome::Cancelled => return Err(AgentError::Cancelled),
        };
        self.log.append(&E::Confirm {
            id: call.id.clone(),
            tool: None,
            summary: None,
            state: state.into(),
        })?;
        if !matches!(outcome, Outcome::Allowed { .. }) {
            self.refused.store(true, Ordering::SeqCst);
        }
        Ok(match outcome {
            // The user agreed to what the card said, and others change orders meanwhile.
            Outcome::Allowed { .. }
                if self.order.is_none()
                    && super::app::has(&call.name)
                    && self.tools.describe(&call.name, &call.input) != shown =>
            {
                Err(
                    "dữ liệu đã đổi từ lúc hiện thẻ nên chưa làm gì. Gọi lại để người dùng xem \
                     thẻ mới"
                        .into(),
                )
            }
            Outcome::Allowed { secret } => self.execute(call, secret.as_deref()),
            Outcome::TimedOut => Err(format!(
                "không được phép: hết giờ chờ xác nhận `{}`",
                call.name
            )),
            _ => Err(format!(
                "không được phép: người dùng không cho `{}`",
                call.name
            )),
        })
    }

    /// Shows a question card and waits for the answers. A card closed, left to time out or
    /// not answered in full counts as refused.
    fn ask_user(
        &self,
        call: &ToolCall,
        cancel: &AtomicBool,
    ) -> Result<Result<Value, String>, AgentError> {
        let checked = ask::parse(&call.input).and_then(|mut q| {
            ask::check_pictures(&mut q)?;
            Ok(q)
        });
        let mut questions = match checked {
            Ok(q) => q,
            Err(e) => return Ok(Err(e)),
        };
        let Some(confirmer) = &self.confirmer else {
            return Ok(Err("không hỏi được người dùng lúc này".into()));
        };
        let mut args = call.input.clone();
        let mut failed = Vec::new();
        if ask::pictures_mut(&mut questions).next().is_some() {
            failed = picture::resolve(&mut questions, &self.picture_roots(), &self.log);
            let kept = self
                .redactor
                .redact_value(&serde_json::to_value(&questions).expect("questions serialize"));
            self.log.append(&E::AskPictures {
                id: call.id.clone(),
                questions: kept.clone(),
            })?;
            args = serde_json::json!({ "questions": kept });
        }
        // An order session says who is asked: `Null` shows the card to the PO.
        if let Some(order) = &self.order {
            let mut asked = self
                .redactor
                .redact_value(&serde_json::json!({ "questions": questions }));
            asked["files_dir"] = serde_json::json!(self.log.files_dir());
            match (order.call)(ASK_USER, &asked) {
                Ok(Value::Null) => {}
                answered => return Ok(answered),
            }
        }
        let card = Card {
            id: call.id.clone(),
            tool: call.name.clone(),
            summary: questions[0].question.clone(),
            args,
            wants_secret: false,
        };
        let why = match confirmer.ask(card, cancel) {
            Outcome::Cancelled => return Err(AgentError::Cancelled),
            Outcome::Answered(a) if a.len() == questions.len() => {
                let mut text = vec![ask::answers_text(&questions, &a)];
                text.append(&mut failed);
                return Ok(Ok(Value::String(text.join("\n"))));
            }
            Outcome::TimedOut => "hết giờ chờ người dùng trả lời",
            _ => "người dùng không trả lời câu hỏi",
        };
        self.refused.store(true, Ordering::SeqCst);
        Ok(Err(why.into()))
    }

    /// The folders a picture may come from; a relative path is looked for in them in order.
    fn picture_roots(&self) -> Vec<PathBuf> {
        let workflow = self.workflow.lock().unwrap_or_else(PoisonError::into_inner);
        let name = Path::new(workflow.as_str());
        let open = (!workflow.is_empty() && name.file_name() == Some(name.as_os_str()))
            .then(|| self.data_dir.join("workflows").join(name));
        let claude = self.claude.iter().flat_map(|c| c.dirs.iter().cloned());
        // A picture of an order session may be sent to Teams: the folders of the order only.
        if self.order.is_some() {
            return claude.chain(self.pictures.iter().cloned()).collect();
        }
        let granted = Settings::load(&self.data_dir).folders;
        open.into_iter()
            .chain(claude)
            .chain(self.settings.claude_dirs.iter().map(PathBuf::from))
            // Orders are done in this chat too, with their pictures there.
            .chain(granted.into_iter().map(|f| f.path))
            .chain([self.data_dir.clone()])
            .collect()
    }

    /// The arguments have every required name, of the type the schema says.
    fn checked(&self, call: &ToolCall) -> Result<(), String> {
        let specs: Vec<ToolSpec> = match &self.order {
            Some(o) => o.tools.iter().map(|t| t.spec.clone()).collect(),
            None => self.tools.specs().into_iter().map(|t| t.spec).collect(),
        };
        let Some(spec) = specs.iter().find(|t| t.name == call.name) else {
            return Ok(());
        };
        let schema = &spec.input_schema;
        let Value::Object(args) = &call.input else {
            return Err(format!(
                "công cụ `{}`: đối số phải là một đối tượng json",
                call.name
            ));
        };
        for name in schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !args.contains_key(name) {
                return Err(format!("công cụ `{}`: thiếu đối số `{name}`", call.name));
            }
        }
        for (name, value) in args {
            let want = schema["properties"][name]["type"].as_str().unwrap_or("");
            let fits = match want {
                "string" => value.is_string(),
                "integer" => value.is_u64() || value.is_i64(),
                "number" => value.is_number(),
                "boolean" => value.is_boolean(),
                "object" => value.is_object(),
                _ => true,
            };
            if !fits {
                return Err(format!(
                    "công cụ `{}`: đối số `{name}` phải là {want}",
                    call.name
                ));
            }
        }
        Ok(())
    }

    /// One call on its own thread (a call in flight cannot be aborted): waits for a free
    /// slot of the model, then for the answer, and gives up at once on a cancel.
    fn complete(&self, request: Request, cancel: &AtomicBool) -> Result<Response, AgentError> {
        let stopped = || cancel.load(Ordering::SeqCst);
        let limits = self.ctx.service::<Limits>("ai.limits");
        let _slot = match &limits {
            Some(l) => Some(
                l.acquire(&self.def.id, self.def.max_parallel, stopped)
                    .ok_or(AgentError::Cancelled)?,
            ),
            None => None,
        };
        let (tx, rx) = mpsc::channel();
        let provider = Arc::clone(&self.provider);
        std::thread::spawn(move || drop(tx.send(provider.complete(&request))));
        let started = Instant::now();
        loop {
            match rx.recv_timeout(POLL) {
                Ok(answer) => {
                    return answer
                        .map_err(|e| AgentError::Model(self.redactor.redact(&e.to_string())));
                }
                Err(RecvTimeoutError::Timeout) if stopped() => return Err(AgentError::Cancelled),
                Err(RecvTimeoutError::Timeout) if started.elapsed() > CALL_TIMEOUT => {
                    return Err(AgentError::Model(
                        "model không trả lời kịp (hết giờ)".into(),
                    ));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(AgentError::Model("cuộc gọi model bị lỗi".into()));
                }
            }
        }
    }
}
