//! Finding what was said in an old chat (G31 part 1): the chats of the assistant and those of the
//! orders on this computer. The files are read anew each time; a line that cannot be read is left
//! out, not the whole chat.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};

use super::session::{Line, SessionEvent as E};
use crate::donai::board;
use crate::donai::inbox::Inbox;
use crate::donai::order::OrderRef;
use crate::donai::tools::outbox_dir;
use crate::plugin_kho::loose;

/// The most places an answer has.
pub const MAX_HITS: usize = 20;
/// The most places of one chat, so that a long one does not take them all.
const PER_CHAT: usize = 3;
/// Letters shown before the words that were found, and in all.
const BEFORE: usize = 50;
const AROUND: usize = 160;
/// Letters of the answer that goes with a question that was found.
const REPLY: usize = 400;
const LINK: &str = "ahw:chat/";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// Every word must be in the chat; best in one line of it.
    pub words: String,
    /// Only sessions of the order with this code, and chats that name it.
    pub order: String,
    pub from: Option<NaiveDate>,
    /// This day too.
    pub to: Option<NaiveDate>,
    /// The time zone the days are of.
    pub offset_min: i32,
    /// The chat that asks: its last question and what follows are not old.
    pub asking: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    User,
    Assistant,
    Summary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub chat: String,
    pub name: String,
    /// The order whose session it is, with its code.
    pub order: Option<(OrderRef, String)>,
    pub time_ms: u64,
    /// The line of the chat, from 0.
    pub line: usize,
    pub by: By,
    /// What was said around the words.
    pub words: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub more: bool,
}

/// Where a chat is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    Assistant,
    /// The AI tab of this order, with its code.
    Order(OrderRef, String),
}

/// The address of a line of a chat, as the assistant writes it in an answer.
pub fn link(chat: &str, line: usize) -> String {
    format!("{LINK}{chat}/{line}")
}

fn plain(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn read_link(url: &str) -> Option<(String, usize)> {
    let (chat, line) = url.strip_prefix(LINK)?.split_once('/')?;
    plain(chat).then_some((chat.to_owned(), line.parse().ok()?))
}

struct Chat {
    id: String,
    dir: PathBuf,
    order: Option<(OrderRef, String)>,
}

fn folders(dir: &Path) -> Vec<(String, PathBuf)> {
    (fs::read_dir(dir).into_iter().flatten().flatten())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
        .collect()
}

fn below(root: &Path) -> Vec<(String, PathBuf)> {
    folders(&root.join("assistant").join("sessions"))
}

fn chats(data_dir: &Path) -> Vec<Chat> {
    let mut all: Vec<Chat> = (below(data_dir).into_iter())
        .map(|(id, dir)| Chat {
            id,
            dir,
            order: None,
        })
        .collect();
    let root = data_dir.join("donai").join("chats");
    if !root.is_dir() {
        return all;
    }
    // A folder name may have been changed to be one, so the order is looked up by its folder.
    let book = Inbox::new(data_dir).book();
    let seen = board::states(&outbox_dir(data_dir).join("board.json")).unwrap_or_default();
    let known: HashMap<PathBuf, OrderRef> = (book.keys().chain(seen.keys()))
        .filter_map(|k| OrderRef::from_key(k))
        .map(|o| (o.chat_root(data_dir), o))
        .collect();
    for (plugin, dir) in folders(&root) {
        for (source, dir) in folders(&dir) {
            for (id, dir) in folders(&dir) {
                let order = known.get(&dir).cloned().unwrap_or_else(|| OrderRef {
                    plugin: plugin.clone(),
                    source: source.clone(),
                    id,
                });
                let code = (book.get(&order.key())).map_or_else(String::new, |k| k.code.clone());
                all.extend(below(&dir).into_iter().map(|(id, dir)| {
                    let order = Some((order.clone(), code.clone()));
                    Chat { id, dir, order }
                }));
            }
        }
    }
    all
}

struct Said {
    line: usize,
    time_ms: u64,
    by: By,
    text: String,
}

/// What people and the assistant said in the chat of `dir`.
fn said_in(dir: &Path) -> Vec<Said> {
    let bytes = fs::read(dir.join("events.jsonl")).unwrap_or_default();
    (bytes.split(|b| *b == b'\n').enumerate())
        .filter_map(|(line, raw)| {
            let raw = std::str::from_utf8(raw).ok()?;
            // Results of tools are long, and most of what a chat holds.
            let kinds = ["user", "assistant", "summary"];
            if !(kinds.iter()).any(|k| raw.contains(&format!("\"kind\":\"{k}\""))) {
                return None;
            }
            let Line { time_ms, event } = serde_json::from_str(raw).ok()?;
            let (by, text) = match event {
                E::User { text } => (By::User, text),
                E::Assistant { text, .. } => (By::Assistant, text),
                E::Summary { text, .. } => (By::Summary, text),
                _ => return None,
            };
            (!text.trim().is_empty()).then_some(Said {
                line,
                time_ms,
                by,
                text,
            })
        })
        .collect()
}

/// The code an order session was opened with: `/skill <code>`.
fn code_in(said: &[Said]) -> String {
    let first = said.iter().find(|s| s.by == By::User);
    (first.filter(|s| s.text.starts_with('/')))
        .and_then(|s| s.text.split_whitespace().nth(1))
        .unwrap_or_default()
        .to_owned()
}

/// The time in the zone the user reads times in.
pub fn local(time_ms: u64, offset_min: i32) -> Option<DateTime<FixedOffset>> {
    let zone = FixedOffset::east_opt(offset_min.checked_mul(60)?)?;
    let at = DateTime::<Utc>::from_timestamp_millis(i64::try_from(time_ms).ok()?)?;
    Some(at.with_timezone(&zone))
}

/// A place found, with the whole text, and whether one line had all the words.
struct Place {
    hit: Hit,
    whole: bool,
}

fn look(chat: &Chat, q: &Query, words: &[String], names: &BTreeMap<String, String>) -> Vec<Place> {
    let mut said = said_in(&chat.dir);
    if q.asking.as_ref() == Some(&chat.id)
        && let Some(asked) = said.iter().rposition(|s| s.by == By::User)
    {
        said.truncate(asked);
    }
    let order = chat.order.clone().map(|(order, code)| {
        let code = if code.is_empty() {
            code_in(&said)
        } else {
            code
        };
        (order, code)
    });
    let given = names.get(&chat.id).cloned();
    let name = match &order {
        Some((_, code)) => format!("Phiên đơn {code}").trim_end().to_owned(),
        None => given.clone().unwrap_or_else(|| {
            let first = said.iter().find(|s| s.by == By::User);
            let first = first.map_or("Chat", |s| s.text.as_str());
            let line: Vec<&str> = first.split_whitespace().collect();
            line.join(" ").chars().take(60).collect()
        }),
    };
    let low: Vec<String> = said.iter().map(|s| loose(&s.text)).collect();
    let code = loose(&q.order);
    let own = (order.as_ref()).is_some_and(|(_, c)| !code.is_empty() && loose(c).contains(&code));
    let of_it = |at: &usize| code.is_empty() || own || low[*at].contains(&code);
    if !(0..said.len()).any(|at| of_it(&at)) {
        return Vec::new();
    }
    let in_range = |s: &Said| {
        (q.from.is_none() && q.to.is_none())
            || local(s.time_ms, q.offset_min).is_some_and(|at| {
                let day = at.date_naive();
                q.from.is_none_or(|f| f <= day) && q.to.is_none_or(|t| day <= t)
            })
    };
    let lines: Vec<usize> = (0..said.len()).filter(|at| in_range(&said[*at])).collect();
    // The name the user gave and the code of the order count as said in every line.
    let head = loose(&match &order {
        Some((_, code)) => code.clone(),
        None => given.unwrap_or_default(),
    });
    let rest: Vec<&String> = words.iter().filter(|w| !head.contains(*w)).collect();
    if !(rest.iter()).all(|w| lines.iter().any(|at| low[*at].contains(*w))) {
        return Vec::new();
    }
    let count = |at: usize| words.iter().filter(|w| low[at].contains(*w)).count();
    let best = lines.iter().map(|at| count(*at)).max().unwrap_or(0);
    let mut best_lines: Vec<usize> = if best > 0 {
        let of_best = |at: &usize| count(*at) == best;
        lines.into_iter().rev().filter(of_best).collect()
    } else {
        // Found by its name, its code or its day alone: where it starts.
        let named = lines.iter().copied().find(|at| of_it(at));
        named.or(lines.first().copied()).into_iter().collect()
    };
    best_lines.truncate(PER_CHAT);
    (best_lines.into_iter())
        .map(|at| Place {
            whole: rest.iter().all(|w| low[at].contains(*w)),
            hit: Hit {
                chat: chat.id.clone(),
                name: name.clone(),
                order: order.clone(),
                time_ms: said[at].time_ms,
                line: said[at].line,
                by: said[at].by,
                words: std::mem::take(&mut said[at].text),
            },
        })
        .collect()
}

/// `text` on one line, cut around the first of `words`.
fn around(text: &str, words: &[String]) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (mut low, mut at) = (String::new(), Vec::new());
    for (n, c) in text.chars().enumerate() {
        low.push_str(&loose(c.encode_utf8(&mut [0; 4])));
        at.resize(low.len(), n);
    }
    let first = words.iter().filter_map(|w| low.find(w.as_str())).min();
    let from = first.map_or(0, |b| at[b]).saturating_sub(BEFORE);
    let cut: String = text.chars().skip(from).take(AROUND).collect();
    let more = text.chars().count() > from + AROUND;
    format!(
        "{}{cut}{}",
        if from > 0 { "…" } else { "" },
        if more { "…" } else { "" }
    )
}

/// The places of `q`: first those with all the words in one line, each kind newest first.
pub fn search(data_dir: &Path, q: &Query) -> Result<Found, String> {
    let mut words: Vec<String> = (q.words.split_whitespace())
        .map(loose)
        .filter(|w| !w.is_empty())
        .collect();
    words.dedup();
    if words.is_empty() && loose(&q.order).is_empty() && q.from.is_none() && q.to.is_none() {
        return Err("cần chữ để tìm, mã đơn hoặc ngày".into());
    }
    let all = chats(data_dir);
    let names: BTreeMap<String, String> =
        (fs::read(data_dir.join("assistant").join("chat-names.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    let hands = std::thread::available_parallelism().map_or(1, usize::from);
    let mut places: Vec<Place> = std::thread::scope(|scope| {
        let (words, names) = (&words, &names);
        let parts: Vec<_> = (all.chunks(all.len().div_ceil(hands).max(1)))
            .map(|part| {
                scope.spawn(move || {
                    let found = part.iter().flat_map(|c| look(c, q, words, names));
                    found.collect::<Vec<_>>()
                })
            })
            .collect();
        (parts.into_iter())
            .flat_map(|p| p.join().unwrap_or_default())
            .collect()
    });
    places.sort_by(|a, b| {
        let key = |p: &Place| (p.whole, p.hit.time_ms, p.hit.chat.clone(), p.hit.line);
        key(b).cmp(&key(a))
    });
    let more = places.len() > MAX_HITS;
    places.truncate(MAX_HITS);
    let mut looked = words;
    looked.extend(Some(loose(&q.order)).filter(|c| !c.is_empty()));
    let hits = (places.into_iter())
        .map(|p| Hit {
            words: around(&p.hit.words, &looked),
            ..p.hit
        })
        .collect();
    Ok(Found { hits, more })
}

/// What the assistant answered in the end to the message of the user that was found.
pub fn reply(data_dir: &Path, hit: &Hit) -> Option<String> {
    if hit.by != By::User {
        return None;
    }
    let root = match &hit.order {
        None => data_dir.to_owned(),
        Some((order, _)) => order.chat_root(data_dir),
    };
    let said = said_in(&root.join("assistant").join("sessions").join(&hit.chat));
    let answer = (said.iter())
        .skip_while(|s| s.line <= hit.line)
        .take_while(|s| s.by != By::User)
        .filter(|s| s.by == By::Assistant)
        .last()?;
    let text = answer.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = text.chars().take(REPLY).collect();
    let more = if cut.len() < text.len() { "…" } else { "" };
    Some(format!("{cut}{more}"))
}

/// Where the chat `id` is shown; `None` when there is none.
pub fn place_of(data_dir: &Path, id: &str) -> Option<Where> {
    if !plain(id) {
        return None;
    }
    let chat = chats(data_dir).into_iter().find(|c| c.id == id)?;
    Some(match chat.order {
        None => Where::Assistant,
        Some((order, code)) if code.is_empty() => {
            let code = code_in(&said_in(&chat.dir));
            Where::Order(order, code)
        }
        Some((order, code)) => Where::Order(order, code),
    })
}
