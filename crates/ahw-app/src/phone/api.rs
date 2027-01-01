//! What a phone sees and does (G33): the same sessions, cards and buttons as the window, as JSON.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::actions::{self, Action, Actor};
use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::confirm::{Card, Decision};
use ahw_core::assistant::pool::ChatState;
use ahw_core::assistant::session::{Line, SessionEvent as E};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::outbox::Status as Sent;
use ahw_core::donai::{self, SendKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Board;
use super::kho::{Do, Store};
use crate::assistant::timeline::{short_args, tool_words};
use crate::order_ai::hub::Session;
use crate::order_ai::service::Intake;
use crate::order_ai::{PaneAct, PaneView, SendCard, Status};
use crate::order_beat::now_ms;
use crate::quy_trinh::chay::{Phase, Spot, Task};
use crate::quy_trinh::don::{self, Group, Mark};
use crate::quy_trinh::mo_hinh::Model;
use crate::quy_trinh::{Env, Installed, skills_dir};
use crate::strings::t;

/// Most characters of one line of a log, and of one result under it.
const WORDS_MAX: usize = 4_000;
const RESULT_MAX: usize = 2_000;
/// Most lines of a log sent at once.
pub const LINES_MAX: usize = 1_000;
const CHATS: usize = 30;
const DONE_SHOWN: usize = 20;

/// What the phone asks for. The key of an order or of a chat is the `id` [`sessions`] gave.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "viec", rename_all = "snake_case", deny_unknown_fields)]
pub enum Act {
    Nhan {
        id: String,
        chu: String,
    },
    Dung {
        id: String,
    },
    TraLoi {
        id: String,
        the: String,
        chon: Vec<Vec<String>>,
    },
    HoiPhuTrach {
        id: String,
        the: String,
    },
    ChoPhep {
        id: String,
        the: String,
    },
    TuChoi {
        id: String,
        the: String,
    },
    Gui {
        id: String,
        gui: String,
    },
    BoGui {
        id: String,
        gui: String,
    },
    LamDon {
        ma: String,
    },
    Chay {
        khop: String,
    },
    BoQua {
        khop: String,
    },
    KhoXacNhan {
        ma: String,
        dau: String,
    },
    KhoChon {
        ma: String,
        dau: String,
        cai: Value,
        giu: bool,
    },
    KhoDien {
        ma: String,
        dau: String,
        gia_tri: String,
        nguoi: String,
        ngay: String,
        khong_co: bool,
    },
    /// Many rows at once: (id, mark).
    KhoNhieu {
        dong: Vec<(String, String)>,
    },
    ChatMoi {},
    TuNhan {
        bat: bool,
    },
}

impl Act {
    /// Whether the phone must show that its user put a finger on it (spec 7).
    pub fn needs_finger(&self) -> bool {
        match self {
            Self::HoiPhuTrach { .. }
            | Self::ChoPhep { .. }
            | Self::Gui { .. }
            | Self::LamDon { .. }
            | Self::Chay { .. }
            | Self::KhoXacNhan { .. }
            | Self::KhoChon { .. }
            | Self::KhoDien { .. }
            | Self::KhoNhieu { .. }
            | Self::TuNhan { .. } => true,
            Self::Nhan { .. }
            | Self::Dung { .. }
            | Self::TraLoi { .. }
            | Self::TuChoi { .. }
            | Self::BoGui { .. }
            | Self::BoQua { .. }
            | Self::ChatMoi {} => false,
        }
    }

    /// One finger is good for the next rows of the store too, for a while (article 14f).
    pub fn shares_finger(&self) -> bool {
        matches!(
            self,
            Self::KhoXacNhan { .. } | Self::KhoChon { .. } | Self::KhoDien { .. }
        )
    }

    /// The command and the words for the action log; never what was typed.
    fn note(&self) -> (&'static str, &'static str) {
        match self {
            Self::Nhan { .. } => ("phone_say", "Nhắn phiên AI"),
            Self::Dung { .. } => ("phone_stop", "Dừng phiên AI"),
            Self::TraLoi { .. } => ("phone_answer", "Trả lời câu hỏi của AI"),
            Self::HoiPhuTrach { .. } => ("phone_ask_owner", "Chuyển câu hỏi cho người phụ trách"),
            Self::ChoPhep { .. } => ("phone_allow", "Cho phép AI làm một việc"),
            Self::TuChoi { .. } => ("phone_deny", "Từ chối một việc của AI"),
            Self::Gui { .. } => ("phone_send", "Duyệt gửi lên Teams"),
            Self::BoGui { .. } => ("phone_drop_send", "Bỏ một lần gửi"),
            Self::LamDon { .. } => ("phone_start_order", "Mở phiên AI làm đơn"),
            Self::Chay { .. } => ("phone_run", "Chạy quy trình"),
            Self::BoQua { .. } => ("phone_skip", "Bỏ qua lượt chờ chạy"),
            Self::KhoXacNhan { .. } => ("phone_store_confirm", "Xác nhận một dòng của kho"),
            Self::KhoChon { .. } => ("phone_store_choose", "Chọn bằng chứng cho một dòng của kho"),
            Self::KhoDien { .. } => ("phone_store_fill", "Duyệt giá trị cho một dòng của kho"),
            Self::KhoNhieu { .. } => ("phone_store_many", "Xác nhận nhiều dòng của kho"),
            Self::ChatMoi {} => ("phone_new_chat", "Mở chat mới với Trợ lý"),
            Self::TuNhan { bat: true } => ("phone_auto_on", "Bật Tự nhận và gửi đơn"),
            Self::TuNhan { bat: false } => ("phone_auto_off", "Tắt Tự nhận và gửi đơn"),
        }
    }
}

fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

/// The id a phone names a line of the list by.
fn id_of(spot: &Spot) -> Option<String> {
    match spot {
        Spot::Order(key) => Some(format!("don:{key}")),
        Spot::Chat(id) => Some(format!("chat:{id}")),
        Spot::None => None,
    }
}

/// The list of sessions in its groups, the same lines as "Đơn đang chạy và chờ", and after them
/// those whose turn is over.
pub fn sessions(tasks: &[Task], model: &Model) -> Value {
    let mut all: Vec<Value> = (don::rows(tasks, model, None).iter())
        .map(|r| {
            let group = match r.group {
                Group::Yours => "cho",
                Group::Runs => "chay",
                Group::Waits => "hang",
            };
            let steps = model.told_steps(&r.task.live.skill);
            line(&r.task, group, &r.process, &r.words, r.step, steps.len())
        })
        .collect();
    for task in tasks.iter().filter(|w| w.phase == Phase::Ended) {
        let steps = model.told_steps(&task.live.skill);
        let step = don::place(&task.live.at, steps);
        // That one is above: its step waits for the user.
        if step.is_some_and(|i| steps[i].kind == ahw_core::quy_trinh::so_do::Kind::Wait) {
            continue;
        }
        let process = model.process(&task.live.skill).map_or("", |p| &p.name);
        let words = step.map_or_else(
            || t("qt.task_unknown").to_owned(),
            |i| {
                t("qt.task_step")
                    .replace("{n}", &(i + 1).to_string())
                    .replace("{words}", &steps[i].title)
            },
        );
        all.push(line(task, "xong", process, &words, step, steps.len()));
    }
    Value::Array(all)
}

fn line(
    task: &Task,
    group: &str,
    process: &str,
    words: &str,
    step: Option<usize>,
    steps: usize,
) -> Value {
    json!({
        "id": id_of(&task.spot),
        "khop": task.fire(),
        "ten": task.live.name,
        "quy_trinh": process,
        "nhom": group,
        "chu": words,
        "buoc": step.map(|i| i + 1),
        "tong": steps,
        "tu_ms": step.and_then(|i| task.begun.get(&(i + 1))),
    })
}

/// The steps of a session, each with its mark.
pub fn steps(task: &Task, model: &Model) -> Value {
    let steps = model.told_steps(&task.live.skill);
    let Some(now) = don::place(&task.live.at, steps) else {
        return json!([]);
    };
    let marks = don::marks_at(Some(now), &task.begun, steps.len());
    (steps.iter().zip(marks).enumerate())
        .map(|(i, (s, mark))| {
            let mark = match mark {
                Mark::Done => "xong",
                Mark::Now => "dang",
                Mark::Silent => "im",
                Mark::Ahead => "sau",
            };
            json!({ "ten": s.title, "dau": mark, "luc_ms": task.begun.get(&(i + 1)) })
        })
        .collect()
}

/// The log of a chat as the phone draws it: the last `most` lines, each call with its result.
pub fn log(lines: &[Line], most: usize) -> Value {
    let results: HashMap<&str, (bool, &str)> = (lines.iter())
        .filter_map(|l| match &l.event {
            E::ToolResult { id, ok, summary } => Some((id.as_str(), (*ok, summary.as_str()))),
            _ => None,
        })
        .collect();
    let all: Vec<Value> = (lines.iter())
        .filter_map(|l| {
            let (kind, words) = match &l.event {
                E::User { text } => ("ban", text),
                E::Assistant { text, .. } if !text.trim().is_empty() => ("ai", text),
                E::SystemNote { text } => ("ghi", text),
                E::Error { text } => ("loi", text),
                E::ToolCall { id, tool, args, .. } => {
                    let result = results.get(id.as_str());
                    return Some(json!({
                        "loai": "lenh",
                        "chu": tool_words(tool),
                        "them": short_args(args),
                        "ket_qua": result.map(|r| cut(r.1, RESULT_MAX)),
                        "dat": result.map(|r| r.0),
                        "luc_ms": l.time_ms,
                    }));
                }
                _ => return None,
            };
            Some(json!({ "loai": kind, "chu": cut(words, WORDS_MAX), "luc_ms": l.time_ms }))
        })
        .collect();
    let from = all.len().saturating_sub(most.min(LINES_MAX));
    json!({ "truoc": from, "dong": &all[from..] })
}

/// The pictures a question card shows: the names of their files in the chat, and what they show.
fn asked_pictures(id: &str, lines: &[Line]) -> Value {
    let kept = lines.iter().rev().find_map(|l| match &l.event {
        E::AskPictures { id: of, questions } if of == id => Some(questions.clone()),
        _ => None,
    });
    let Some(questions) = kept.and_then(|q| ask::parse(&json!({ "questions": q })).ok()) else {
        return json!([]);
    };
    (questions.iter())
        .flat_map(|q| (q.image.iter()).chain(q.options.iter().filter_map(|o| o.image.as_ref())))
        .filter_map(|p| Some(json!({ "ten": p.file.as_ref()?, "chu": p.alt })))
        .collect()
}

/// A card that waits for an answer; `lines` is the log of its chat.
pub fn card(card: &Card, lines: &[Line]) -> Value {
    if card.tool == ASK_USER
        && let Ok(questions) = ask::parse(&card.args)
    {
        let questions: Vec<Value> = (questions.iter())
            .map(|q| {
                let options: Vec<Value> = (q.options.iter())
                    .map(|o| json!({ "ten": o.label, "mo_ta": o.description }))
                    .collect();
                json!({
                    "ten": q.title, "hoi": q.question, "nhieu": q.multi, "chon": options,
                })
            })
            .collect();
        let pictures = asked_pictures(&card.id, lines);
        return json!({ "id": card.id, "loai": "hoi", "cau": questions, "hinh": pictures });
    }
    json!({
        "id": card.id,
        "loai": if card.wants_secret { "khoa" } else { "phep" },
        "ten": tool_words(&card.tool),
        "chu": cut(&card.summary, WORDS_MAX),
    })
}

/// A send that waits for approval, in the words of its card in the window.
pub fn send(card: &SendCard) -> Value {
    let title = match card.kind {
        SendKind::Check => "order.ai.send_check",
        SendKind::Submit => "order.ai.send_submit",
        SendKind::Question => "order.ai.send_question",
        SendKind::Unable => "order.ai.send_unable",
    };
    let warn = match card.status {
        Sent::Unknown => Some("order.ai.warn_unknown"),
        Sent::Failed => Some("order.ai.warn_failed"),
        _ if card.warn => Some("order.ai.warn_unknown"),
        _ => None,
    };
    let pictures: Vec<&str> = card.pictures.iter().map(|p| p.0.as_str()).collect();
    json!({
        "id": card.id,
        "ten": t(title),
        "toi": card.to,
        "tin": card.text,
        "tep": card.files,
        "hinh": pictures,
        "cot": crate::order_ai::send_columns(card),
        "canh_bao": warn.map(t),
    })
}

/// One order's session.
pub fn session(view: &PaneView, most: usize) -> Value {
    let status = match view.status {
        Status::None => "order.ai.none_status",
        Status::ForYou => "order.ai.for_you",
        Status::Queued => "order.ai.queued",
        Status::Running => "order.ai.running",
        Status::Idle => "order.ai.idle",
    };
    json!({
        "trang_thai": t(status),
        "chay": view.running,
        "nhat_ky": log(&view.lines, most),
        "the": view.cards.iter().map(|c| card(c, &view.lines)).collect::<Vec<_>>(),
        "gui": view.sends.iter().map(send).collect::<Vec<_>>(),
        "canh": view.watch.iter().map(|f| json!({ "chu": f.words, "trich": f.quote })).collect::<Vec<_>>(),
        "hang": view.queued,
        "bao": view.notice,
    })
}

/// A line for the notification bar of the phone. The same thing keeps the same `khoa`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
    pub khoa: String,
    pub loai: &'static str,
    pub chu: String,
    /// What a press opens.
    pub mo: String,
}

impl Notice {
    pub fn new(of: &str, kind: &'static str, words: String, open: String) -> Self {
        Self {
            khoa: format!("{kind}:{of}"),
            loai: kind,
            chu: words,
            mo: open,
        }
    }
}

#[derive(Clone)]
pub struct Api {
    pub intake: Intake,
    pub board: Arc<Board>,
    pub data_dir: PathBuf,
}

/// What came of an act, for the phone.
enum Made {
    Nothing,
    /// The id of a new chat.
    Chat(String),
    /// What the store says it did.
    Row(String),
}

enum Target {
    Order(Arc<Session>),
    Chat(String),
}

impl Api {
    fn model(&self) -> Model {
        Model::load(&Env {
            data_dir: self.data_dir.clone(),
            skills_dir: skills_dir(),
            ask: Arc::new(Installed(self.data_dir.join("quy-trinh"))),
        })
    }

    fn target(&self, id: &str) -> Result<Target, String> {
        let gone = || t("phone.gone").to_owned();
        if let Some(key) = id.strip_prefix("don:") {
            let order = OrderRef::from_key(key).ok_or_else(gone)?;
            return Ok(Target::Order(self.intake.session(order)?));
        }
        let chat = id.strip_prefix("chat:").ok_or_else(gone)?;
        let known = self.intake.assistant().chats();
        let known = known.iter().any(|c| c.id == chat);
        known
            .then(|| Target::Chat(chat.to_owned()))
            .ok_or_else(gone)
    }

    /// The first look: the sessions, and what waits for the user.
    pub fn look(&self) -> Value {
        let tasks = self.board.tasks();
        let model = self.model();
        let mut work = Vec::new();
        for task in &tasks {
            if let Some(id) = task.fire() {
                let words = don::rows(std::slice::from_ref(task), &model, None);
                work.push(json!({
                    "loai": "khop", "id": id, "ten": task.live.name,
                    "chu": words.first().map(|r| r.words.clone()),
                }));
            }
        }
        for (key, code) in self.intake.to_look_at(&tasks) {
            let Ok(Target::Order(s)) = self.target(&format!("don:{key}")) else {
                continue;
            };
            let view = self.intake.hub().view(&s);
            if view.cards.is_empty() && view.sends.is_empty() && view.watch.is_empty() {
                continue;
            }
            let mut one = session(&view, 0);
            one["loai"] = "don".into();
            one["id"] = format!("don:{key}").into();
            one["ten"] = code.into();
            work.push(one);
        }
        for c in self.intake.assistant().pending_cards() {
            work.push(json!({
                "loai": "chat", "id": format!("chat:{}", c.chat), "ten": c.chat_name,
                "the": [card(&c.card, &self.intake.assistant().lines(&c.chat))],
            }));
        }
        json!({ "phien": sessions(&tasks, &model), "viec": work, "chat": self.chats() })
    }

    /// The newest chats of the assistant; the coordinator's keeps its name.
    fn chats(&self) -> Value {
        (self.intake.assistant().chats().iter().take(CHATS))
            .map(|c| {
                json!({
                    "id": format!("chat:{}", c.id), "ten": c.name,
                    "chay": c.state == ChatState::Running,
                    "cho": c.state == ChatState::WaitingConfirm,
                })
            })
            .collect()
    }

    /// What to tell on a locked screen: codes and kinds only, never what was written (spec 9).
    pub fn notices(&self) -> Vec<Notice> {
        let tasks = self.board.tasks();
        let mut out = self.intake.phone_notices();
        for task in &tasks {
            let name = cut(&task.live.name, 40);
            if let Some(id) = task.fire() {
                let words = t("phone.tell_match").replace("{name}", &name);
                out.push(Notice::new(id, "duyet", words, format!("{id}/khop")));
            }
            let Spot::Order(key) = &task.spot else {
                continue;
            };
            let open = format!("don:{key}");
            if !self.intake.hub().watched(key).is_empty() {
                let words = t("phone.tell_watch").replace("{code}", &name);
                out.push(Notice::new(key, "canh", words, open.clone()));
            }
            if task.phase == Phase::Ended {
                let words = t("phone.tell_done").replace("{code}", &name);
                out.push(Notice::new(key, "xong", words, open));
            }
        }
        for c in self.intake.assistant().pending_cards() {
            let words = t("assistant.wait_title").to_owned();
            let open = format!("chat:{}", c.chat);
            out.push(Notice::new(&c.card.id, "duyet", words, open));
        }
        out
    }

    fn store(&self) -> Store<'_> {
        Store {
            manager: self.intake.manager(),
            data_dir: &self.data_dir,
            ctx: self.intake.assistant().context(),
        }
    }

    pub fn pending(&self) -> Result<Value, String> {
        self.store().list()
    }

    pub fn message(&self, order: &str, at: i64) -> Result<Value, String> {
        self.store().message(order, at)
    }

    /// The page about the computer.
    pub fn machine(&self) -> Result<Value, String> {
        let auto = donai::settings::Settings::read(&self.data_dir)?.auto;
        let log = actions::log(&self.intake.assistant().context());
        let user = actions::Filter {
            by: Some(Actor::User),
            ..actions::Filter::default()
        };
        let done: Vec<Value> = (log.iter().flat_map(|l| l.read(&user)))
            .filter(|a| a.command.starts_with("phone_"))
            .take(DONE_SHOWN)
            .map(|a| json!({ "luc_ms": a.time_ms, "chu": a.summary, "dat": a.ok }))
            .collect();
        Ok(json!({ "tu_nhan": auto, "phien_ban": env!("CARGO_PKG_VERSION"), "viec": done }))
    }

    pub fn session(&self, id: &str, most: usize) -> Result<Value, String> {
        let tasks = self.board.tasks();
        let task = tasks.iter().find(|w| id_of(&w.spot).as_deref() == Some(id));
        let steps = task.map_or_else(|| json!([]), |w| steps(w, &self.model()));
        let mut one = match self.target(id)? {
            Target::Order(s) => {
                let mut one = session(&self.intake.hub().view(&s), most);
                one["ten"] = self.intake.code(s.order()).into();
                one
            }
            Target::Chat(chat) => {
                let a = self.intake.assistant();
                let lines = a.lines(&chat);
                let cards: Vec<Value> = (a.pending_cards().iter())
                    .filter(|c| c.chat == chat)
                    .map(|c| card(&c.card, &lines))
                    .collect();
                let name = a.chats().into_iter().find(|c| c.id == chat);
                let runs = a.active().iter().any(|(c, _)| *c == chat);
                let status = match (cards.is_empty(), runs) {
                    (false, _) => "order.ai.for_you",
                    (_, true) => "order.ai.running",
                    _ => "order.ai.idle",
                };
                json!({
                    "ten": name.map(|c| c.name), "trang_thai": t(status), "chay": runs,
                    "nhat_ky": log(&lines, most), "the": cards,
                    "gui": [], "canh": [], "hang": [], "bao": null,
                })
            }
        };
        one["id"] = id.into();
        one["buoc"] = steps;
        Ok(one)
    }

    /// A picture of a send, or of a question, by its name: a `data:` address.
    pub fn picture(&self, id: &str, name: &str) -> Option<Arc<str>> {
        let s = match self.target(id).ok()? {
            Target::Order(s) => s,
            Target::Chat(chat) => return self.intake.assistant().picture(&chat, name),
        };
        let view = self.intake.hub().view(&s);
        let sent = view.sends.iter().flat_map(|c| &c.pictures);
        (sent.clone().find(|p| p.0 == name).map(|p| p.1.clone()))
            .or_else(|| view.pictures.get(name).cloned())
    }

    /// Does what the phone asked. `phone` is its name, for the action log.
    pub fn act(&self, act: &Act, phone: &str) -> Result<Value, String> {
        let done = self.run(act);
        let (command, words) = act.note();
        let target = match act {
            Act::LamDon { ma } => format!("order/{}", cut(ma, 40)),
            _ => format!("phone/{phone}"),
        };
        let words = format!("{words} ({} {phone})", t("phone.from"));
        let mut action = Action::now(Actor::User, command, &target, &words);
        if let Err(e) = &done {
            (action.ok, action.summary) = (false, format!("{words}: {e}"));
        }
        actions::note(&self.intake.assistant().context(), &action);
        done.map(|made| {
            let mut said = json!({ "xong": true });
            match made {
                Made::Nothing => {}
                Made::Chat(id) => said["id"] = id.into(),
                Made::Row(words) => said["noi"] = words.into(),
            }
            said
        })
    }

    fn run(&self, act: &Act) -> Result<Made, String> {
        match act {
            Act::ChatMoi {} => {
                let id = self.intake.assistant().new_chat()?;
                Ok(Made::Chat(format!("chat:{id}")))
            }
            Act::KhoXacNhan { .. }
            | Act::KhoChon { .. }
            | Act::KhoDien { .. }
            | Act::KhoNhieu { .. } => self.settle(act).map(Made::Row),
            _ => self.press(act).map(|()| Made::Nothing),
        }
    }

    fn settle(&self, act: &Act) -> Result<String, String> {
        match act {
            Act::KhoXacNhan { ma, dau } => self.store().settle(ma, dau, &Do::Confirm),
            Act::KhoChon { ma, dau, cai, giu } => {
                let choose = Do::Choose {
                    id: cai,
                    keep: *giu,
                };
                self.store().settle(ma, dau, &choose)
            }
            Act::KhoDien {
                ma,
                dau,
                gia_tri,
                nguoi,
                ngay,
                khong_co,
            } => {
                let fill = Do::Fill {
                    value: gia_tri,
                    who: nguoi,
                    day: ngay,
                    none: *khong_co,
                };
                self.store().settle(ma, dau, &fill)
            }
            Act::KhoNhieu { dong } => self.store().settle_all(dong),
            _ => Err(t("phone.bad_ask").to_owned()),
        }
    }

    fn press(&self, act: &Act) -> Result<(), String> {
        let hub = self.intake.hub();
        let stale = || t("order.ai.stale").to_owned();
        let on = |id: &str, act: PaneAct| match self.target(id)? {
            Target::Order(s) => hub.act(&s, act),
            Target::Chat(_) => Err(t("phone.gone").to_owned()),
        };
        let decide = |id: &str, card: &str, decision: Decision| match self.target(id)? {
            Target::Order(s) => hub.act(&s, PaneAct::Decide(card.to_owned(), decision)),
            Target::Chat(chat) => {
                let a = self.intake.assistant();
                (a.decide_in(&chat, card, decision))
                    .then_some(())
                    .ok_or_else(stale)
            }
        };
        match act {
            Act::Nhan { chu, .. } if chu.trim().is_empty() => Err(t("phone.empty").to_owned()),
            Act::Nhan { id, chu } => match self.target(id)? {
                // A message would open the session of an order that has none, and that needs a finger.
                Target::Order(s) if !hub.view(&s).started => {
                    Err(t("order.ai.no_session").to_owned())
                }
                Target::Order(s) => hub.act(&s, PaneAct::Send(chu.clone())),
                Target::Chat(chat) => {
                    (self.intake.assistant().post(&chat, chu, &[], "")).map(|_| ())
                }
            },
            Act::Dung { id } => match self.target(id)? {
                Target::Order(s) => hub.act(&s, PaneAct::Stop),
                Target::Chat(chat) => {
                    self.intake.assistant().stop(&chat);
                    Ok(())
                }
            },
            Act::TraLoi { id, the, chon } => decide(id, the, Decision::Answer(chon.clone())),
            Act::HoiPhuTrach { id, the } => on(id, PaneAct::AskOwner(the.clone())),
            Act::ChoPhep { id, the } => {
                // The value of a key is typed on the computer only.
                let card = self.card(id, the).ok_or_else(stale)?;
                if card.wants_secret {
                    return Err(t("phone.secret").to_owned());
                }
                decide(id, the, Decision::Allow { secret: None })
            }
            Act::TuChoi { id, the } => decide(id, the, Decision::Deny),
            Act::Gui { id, gui } => match self.target(id)? {
                // Gone from the card: sent, dropped or on its way from the computer.
                Target::Order(s) if !hub.view(&s).sends.iter().any(|c| c.id == *gui) => {
                    Err(stale())
                }
                _ => on(id, PaneAct::Approve(gui.clone())),
            },
            Act::BoGui { id, gui } => on(id, PaneAct::Reject(gui.clone())),
            Act::LamDon { ma } => self.intake.start_order(ma.trim()),
            Act::Chay { khop } => self.board.ask(khop, true),
            Act::BoQua { khop } => self.board.ask(khop, false),
            Act::TuNhan { bat: true } => {
                donai::settings::Settings::turn_on(&self.data_dir, now_ms()).map(|_| ())
            }
            Act::TuNhan { bat: false } => {
                donai::settings::Settings::turn_off(&self.data_dir).map(|_| ())
            }
            // `run` sends these elsewhere.
            _ => Err(t("phone.bad_ask").to_owned()),
        }
    }

    fn card(&self, id: &str, card: &str) -> Option<Card> {
        match self.target(id).ok()? {
            Target::Order(s) => {
                let view = self.intake.hub().view(&s);
                view.cards.into_iter().find(|c| c.id == card)
            }
            Target::Chat(chat) => (self.intake.assistant().pending_cards().into_iter())
                .find(|c| c.chat == chat && c.card.id == card)
                .map(|c| c.card),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quy_trinh::chay::Track;

    fn said(event: E) -> Line {
        Line { time_ms: 7, event }
    }

    #[test]
    fn a_log_keeps_the_last_lines_and_puts_a_result_under_its_call() {
        let call = E::ToolCall {
            id: "1".into(),
            tool: "Bash".into(),
            args: json!({ "command": "ve T1" }),
            level: String::new(),
        };
        let result = E::ToolResult {
            id: "1".into(),
            ok: false,
            summary: "x".repeat(RESULT_MAX + 5),
        };
        let lines = [
            said(E::User {
                text: "làm".into()
            }),
            said(call),
            said(result),
            said(E::SystemNote { text: "ghi".into() }),
        ];
        let all = log(&lines, 10);
        assert_eq!(all["truoc"], 0);
        let kinds: Vec<&str> = (all["dong"].as_array().unwrap().iter())
            .map(|l| l["loai"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["ban", "lenh", "ghi"]);
        assert_eq!(all["dong"][1]["them"], "ve T1");
        assert_eq!(all["dong"][1]["dat"], false);
        let result = all["dong"][1]["ket_qua"].as_str().unwrap();
        assert_eq!(result.chars().count(), RESULT_MAX + 1);

        let last = log(&lines, 1);
        assert_eq!(last["truoc"], 2);
        assert_eq!(last["dong"].as_array().unwrap().len(), 1);
        assert_eq!(log(&[], 5)["dong"], json!([]));
    }

    #[test]
    fn what_reaches_others_or_costs_a_turn_needs_a_finger() {
        let act = |v: Value| serde_json::from_value::<Act>(v).unwrap();
        let (id, the) = ("don:x", "1");
        for v in [
            json!({ "viec": "gui", "id": id, "gui": the }),
            json!({ "viec": "cho_phep", "id": id, "the": the }),
            json!({ "viec": "hoi_phu_trach", "id": id, "the": the }),
            json!({ "viec": "lam_don", "ma": "132307" }),
            json!({ "viec": "chay", "khop": the }),
            json!({ "viec": "kho_xac_nhan", "ma": "a", "dau": "b" }),
            json!({ "viec": "kho_chon", "ma": "a", "dau": "b", "cai": 3, "giu": true }),
            json!({ "viec": "kho_nhieu", "dong": [["a", "b"]] }),
            json!({ "viec": "tu_nhan", "bat": false }),
        ] {
            assert!(act(v.clone()).needs_finger(), "{v}");
        }
        for v in [
            json!({ "viec": "dung", "id": id }),
            json!({ "viec": "nhan", "id": id, "chu": "a" }),
            json!({ "viec": "tra_loi", "id": id, "the": the, "chon": [["a"]] }),
            json!({ "viec": "tu_choi", "id": id, "the": the }),
            json!({ "viec": "bo_gui", "id": id, "gui": the }),
            json!({ "viec": "bo_qua", "khop": the }),
        ] {
            assert!(!act(v.clone()).needs_finger(), "{v}");
        }
        let many = act(json!({ "viec": "kho_nhieu", "dong": [] }));
        assert!(!many.shares_finger(), "many rows always ask");
        assert!(!act(json!({ "viec": "gui", "id": id, "gui": the })).shares_finger());
        let odd = json!({ "viec": "dung", "id": id, "them": 1 });
        assert!(serde_json::from_value::<Act>(odd).is_err());
    }

    #[test]
    fn a_card_for_a_key_is_told_apart() {
        let one = |tool: &str, args: Value, wants_secret: bool| Card {
            id: "c".into(),
            tool: tool.into(),
            summary: "tóm tắt".into(),
            args,
            wants_secret,
        };
        assert_eq!(card(&one("set_key", json!({}), true), &[])["loai"], "khoa");
        assert_eq!(card(&one("Bash", json!({}), false), &[])["loai"], "phep");
        let questions = json!({ "questions": [{
            "title": "T2", "question": "Lấy số nào?",
            "options": [{ "label": "90°" }, { "label": "95°" }],
        }] });
        let asked = card(&one(ASK_USER, questions, false), &[]);
        assert_eq!(asked["loai"], "hoi");
        assert_eq!(asked["cau"][0]["chon"][1]["ten"], "95°");
    }

    #[test]
    fn a_session_whose_turn_is_over_is_listed_last() {
        let dir = tempfile::tempdir().unwrap();
        let model = Model::load(&Env {
            data_dir: dir.path().into(),
            skills_dir: dir.path().into(),
            ask: Arc::new(Installed(dir.path().into())),
        });
        let track = Track {
            skill: "ohta-lamdon".into(),
            ..Track::default()
        };
        let task = Task::new("AB-7".into(), track, Spot::Order("k".into()), Phase::Ended);
        let all = sessions(&[task], &model);
        assert_eq!(all[0]["nhom"], "xong");
        assert_eq!(all[0]["id"], "don:k");
        assert_eq!(all[0]["buoc"], Value::Null);
    }
}
