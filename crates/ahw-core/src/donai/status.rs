//! The status table (spec 35): each order, what it waits for and what was sent.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::SendKind;
use super::board::{self, State};
use super::inbox::{Inbox, Known};
use super::order::OrderRef;
use super::outbox::{Outbox, Record, Status};
use super::tools::outbox_dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// A send waits for the PO.
    Approval,
    /// A send may or may not have arrived.
    Check,
    /// The usage limit opens again at this time.
    Limit(u64),
    Queued,
    Running,
    /// A card of the session waits for the PO.
    Question,
    /// A check went out and nothing came back yet.
    Reply,
    Submitted,
    Stopped,
    Nothing,
}

impl Waiting {
    pub fn words(self) -> String {
        match self {
            Waiting::Approval => "Chờ bạn duyệt gửi".into(),
            Waiting::Check => "Chờ kiểm tin trên Teams".into(),
            Waiting::Limit(at) => {
                let time = i64::try_from(at)
                    .ok()
                    .and_then(chrono::DateTime::from_timestamp_millis)
                    .map(|t| {
                        t.with_timezone(&chrono::Local)
                            .format("%H:%M %d/%m")
                            .to_string()
                    })
                    .unwrap_or_default();
                format!("Chờ hết hạn mức, chạy tiếp lúc {time}")
            }
            Waiting::Queued => "Xếp hàng".into(),
            Waiting::Running => "Đang làm".into(),
            Waiting::Question => "Chờ bạn trả lời".into(),
            Waiting::Reply => "Đã gửi check, chờ phản hồi".into(),
            Waiting::Submitted => "Đã nộp".into(),
            Waiting::Stopped => "Đã dừng".into(),
            Waiting::Nothing => "Phiên đang nghỉ".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendLine {
    pub kind: SendKind,
    pub status: Status,
    /// Went without a person.
    pub auto: bool,
    pub at_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrderRow {
    pub key: String,
    pub order: OrderRef,
    pub code: String,
    pub level: String,
    pub state: Option<State>,
    pub waiting: Waiting,
    pub sends: Vec<SendLine>,
}

struct Books {
    records: Vec<Record>,
    states: BTreeMap<String, State>,
    known: BTreeMap<String, Known>,
}

fn books(data_dir: &Path) -> Result<Books, String> {
    let dir = outbox_dir(data_dir);
    Ok(Books {
        records: Outbox::open(&dir)?.records(),
        states: board::states(&dir.join("board.json"))?,
        known: Inbox::new(data_dir).book(),
    })
}

impl Books {
    fn waits_for_reply(&self, key: &str) -> bool {
        let sent = |kind| {
            (self.records.iter())
                .filter(|r| r.order == key && r.kind == kind && r.status == Status::Sent)
                .map(|r| r.at_ms)
                .max()
        };
        let Some(check) = sent(SendKind::Check) else {
            return false;
        };
        self.states.get(key) != Some(&State::Stopped)
            && check > self.known.get(key).map_or(0, |k| k.replied_ms)
            && sent(SendKind::Submit).is_none_or(|at| at < check)
    }
}

/// The orders that sent a check and wait for the answer (item 65).
pub fn waiting_reply(data_dir: &Path) -> Result<BTreeSet<String>, String> {
    let books = books(data_dir)?;
    Ok((books.records.iter())
        .map(|r| r.order.clone())
        .filter(|key| books.waits_for_reply(key))
        .collect())
}

/// The last check sent of each order that waits for the answer: order, words and time.
pub fn waiting_checks(data_dir: &Path) -> Result<Vec<(OrderRef, String, u64)>, String> {
    let books = books(data_dir)?;
    let mut last: BTreeMap<&str, &Record> = BTreeMap::new();
    for r in &books.records {
        if r.kind == SendKind::Check
            && r.status == Status::Sent
            && books.waits_for_reply(&r.order)
            && last.get(r.order.as_str()).is_none_or(|o| o.at_ms < r.at_ms)
        {
            last.insert(&r.order, r);
        }
    }
    Ok((last.into_iter())
        .filter_map(|(key, r)| Some((OrderRef::from_key(key)?, r.text.clone(), r.at_ms)))
        .collect())
}

pub fn rows(data_dir: &Path, now_ms: u64) -> Result<Vec<OrderRow>, String> {
    let books = books(data_dir)?;
    let pending = Inbox::new(data_dir).pending();
    let keys: BTreeSet<String> = (books.records.iter().map(|r| r.order.clone()))
        .chain(books.states.keys().cloned())
        .chain(pending.iter().filter_map(|d| Some(d.order.as_ref()?.key())))
        .collect();
    let row = |key: String| {
        let order = OrderRef::from_key(&key)?;
        let known = books.known.get(&key).cloned().unwrap_or_default();
        let mine: Vec<&Record> = books.records.iter().filter(|r| r.order == key).collect();
        let state = books.states.get(&key).copied();
        let limit = (pending.iter())
            .filter(|d| d.order.as_ref() == Some(&order) && d.not_before_ms > now_ms)
            .map(|d| d.not_before_ms)
            .min();
        let has = |s: Status| mine.iter().any(|r| r.status == s);
        let waiting = if has(Status::Waiting) {
            Waiting::Approval
        } else if has(Status::Unknown) {
            Waiting::Check
        } else if let Some(at) = limit {
            Waiting::Limit(at)
        } else if state == Some(State::Queued) {
            Waiting::Queued
        } else if state == Some(State::Running) {
            Waiting::Running
        } else if state == Some(State::Waiting) {
            Waiting::Question
        } else if books.waits_for_reply(&key) {
            Waiting::Reply
        } else if (mine.iter()).any(|r| r.kind == SendKind::Submit && r.status == Status::Sent) {
            Waiting::Submitted
        } else if state == Some(State::Stopped) {
            Waiting::Stopped
        } else {
            Waiting::Nothing
        };
        let level = if known.level.is_empty() {
            mine.last()
                .map_or_else(String::new, |r| r.level.to_string())
        } else {
            known.level
        };
        Some(OrderRow {
            code: if known.code.is_empty() {
                order.id.clone()
            } else {
                known.code
            },
            level,
            state,
            waiting,
            sends: (mine.iter())
                .map(|r| SendLine {
                    kind: r.kind,
                    status: r.status.clone(),
                    auto: r.auto,
                    at_ms: r.at_ms,
                    text: r.text.clone(),
                })
                .collect(),
            order,
            key,
        })
    };
    Ok(keys.into_iter().filter_map(row).collect())
}
