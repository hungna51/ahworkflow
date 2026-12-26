//! What a chat of the assistant does later (G25 articles 26 to 28): `assistant/schedules.json`.
//! AHW keeps the times itself, because the timers of Claude Code end with its process. They run
//! only while AHW is open; one that was missed runs once.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Datelike, Days, Local, NaiveDateTime, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::write_atomic;

/// More than anybody reads in a list.
const MOST: usize = 50;
const MINUTE_MS: u64 = 60_000;
/// A year: further away is a slip of the pen.
const FARTHEST_MIN: u64 = 366 * 24 * 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    /// Every so many minutes.
    Minutes(u64),
    /// At one time of day, on these days (Monday is 1); none are all.
    Daily { at: String, days: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    pub id: u64,
    /// The chat that gets `text` as a message.
    pub chat: String,
    pub text: String,
    pub next_ms: u64,
    #[serde(default)]
    pub repeat: Option<Repeat>,
}

/// One change of the file at a time.
static FILE: Mutex<()> = Mutex::new(());

fn held() -> MutexGuard<'static, ()> {
    FILE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("assistant").join("schedules.json")
}

fn load(data_dir: &Path) -> Result<Vec<Planned>, String> {
    match std::fs::read(file(data_dir)) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("schedules.json: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("schedules.json: {e}")),
    }
}

fn save(data_dir: &Path, all: &[Planned]) -> Result<(), String> {
    let path = file(data_dir);
    std::fs::create_dir_all(path.parent().unwrap_or(data_dir)).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?;
    write_atomic(&path, &bytes).map_err(|e| e.to_string())
}

fn local(ms: u64) -> Option<DateTime<Local>> {
    DateTime::from_timestamp_millis(i64::try_from(ms).ok()?).map(|t| t.with_timezone(&Local))
}

fn millis(at: DateTime<Local>) -> u64 {
    u64::try_from(at.timestamp_millis()).unwrap_or(0)
}

impl Repeat {
    /// The first time after `now`.
    fn next(&self, now: u64) -> Option<u64> {
        match self {
            Self::Minutes(n) => Some(now + n * MINUTE_MS),
            Self::Daily { at, days } => {
                let (at, today) = (time(at).ok()?, local(now)?.date_naive());
                (0..=7u64)
                    .filter_map(|d| today.checked_add_days(Days::new(d)))
                    .filter(|d| {
                        let day = u8::try_from(d.weekday().number_from_monday()).unwrap_or(0);
                        days.is_empty() || days.contains(&day)
                    })
                    // An hour the clock skips is not there that day.
                    .filter_map(|d| Local.from_local_datetime(&d.and_time(at)).earliest())
                    .map(millis)
                    .find(|t| *t > now)
            }
        }
    }
}

impl Planned {
    /// When it runs, for people.
    pub fn when(&self, now: u64) -> String {
        match &self.repeat {
            Some(Repeat::Minutes(n)) => format!("mỗi {n} phút"),
            Some(Repeat::Daily { at, days }) => {
                let names: Vec<_> = (days.iter())
                    .map(|d| match d {
                        7 => "Chủ nhật".to_owned(),
                        d => format!("thứ {}", d + 1),
                    })
                    .collect();
                if names.is_empty() {
                    format!("mỗi ngày {at}")
                } else {
                    format!("{at} {}", names.join(", "))
                }
            }
            None => {
                let (Some(at), Some(now)) = (local(self.next_ms), local(now)) else {
                    return "?".into();
                };
                if at.date_naive() == now.date_naive() {
                    at.format("%H:%M").to_string()
                } else {
                    at.format("%H:%M %d/%m").to_string()
                }
            }
        }
    }
}

fn time(text: &str) -> Result<NaiveTime, String> {
    NaiveTime::parse_from_str(text.trim(), "%H:%M")
        .map_err(|_| format!("`{text}` không phải giờ dạng HH:MM"))
}

fn clock(text: &str) -> Result<String, String> {
    Ok(time(text)?.format("%H:%M").to_string())
}

/// The time the arguments of the tool name: exactly one of `in_minutes`, `at`, `daily`,
/// `every_minutes`.
fn read_time(args: &Value, now: u64) -> Result<(u64, Option<Repeat>), String> {
    let kinds = ["in_minutes", "at", "daily", "every_minutes"];
    let given: Vec<_> = (kinds.iter()).filter(|k| !args[**k].is_null()).collect();
    let [kind] = given[..] else {
        return Err(format!("cần đúng một trong {}", kinds.join(", ")));
    };
    let minutes = || {
        (args[*kind].as_u64())
            .filter(|n| (1..=FARTHEST_MIN).contains(n))
            .ok_or_else(|| format!("`{kind}` là số phút từ 1 tới {FARTHEST_MIN}"))
    };
    let text = || args[*kind].as_str().ok_or(format!("`{kind}` là chữ"));
    let repeat = match *kind {
        "in_minutes" => return Ok((now + minutes()? * MINUTE_MS, None)),
        "at" => {
            let text = text()?.trim();
            if let Ok(at) = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M") {
                let at = Local.from_local_datetime(&at).earliest().map(millis);
                return match at.filter(|t| *t > now && *t <= now + FARTHEST_MIN * MINUTE_MS) {
                    Some(at) => Ok((at, None)),
                    None => Err("`at` phải ở phía trước, trong vòng một năm".into()),
                };
            }
            // The next time the clock shows it.
            let (at, days) = (clock(text)?, Vec::new());
            let next = Repeat::Daily { at, days }.next(now);
            return Ok((next.ok_or("không tính được giờ")?, None));
        }
        "daily" => {
            let days: Vec<u8> = match &args["days"] {
                Value::Null => Vec::new(),
                d => serde_json::from_value(d.clone()).map_err(|e| format!("`days`: {e}"))?,
            };
            if !days.iter().all(|d| (2..=8).contains(d)) {
                return Err("`days` gồm số 2 (thứ hai) tới 8 (Chủ nhật)".into());
            }
            Repeat::Daily {
                at: clock(text()?)?,
                days: days.into_iter().map(|d| d - 1).collect(),
            }
        }
        _ => Repeat::Minutes(minutes()?),
    };
    let next = repeat.next(now).ok_or("không tính được giờ")?;
    Ok((next, Some(repeat)))
}

/// What chat `chat` has planned, the next first.
pub fn list(data_dir: &Path, chat: &str) -> Result<Vec<Planned>, String> {
    let mut all = load(data_dir)?;
    all.retain(|p| p.chat == chat);
    all.sort_by_key(|p| p.next_ms);
    Ok(all)
}

/// Plans `text` for chat `chat` at the time `args` name.
pub fn add(
    data_dir: &Path,
    chat: &str,
    text: &str,
    args: &Value,
    now: u64,
) -> Result<Planned, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("`text` trống".into());
    }
    let (next_ms, repeat) = read_time(args, now)?;
    let _one = held();
    let mut all = load(data_dir)?;
    if all.len() >= MOST {
        return Err(format!("đã có {MOST} lịch. Hủy bớt rồi đặt lại"));
    }
    let new = Planned {
        id: all.iter().map(|p| p.id).max().unwrap_or(0) + 1,
        chat: chat.to_owned(),
        text: text.to_owned(),
        next_ms,
        repeat,
    };
    all.push(new.clone());
    save(data_dir, &all)?;
    Ok(new)
}

/// Takes plan `id` of chat `chat` away.
pub fn cancel(data_dir: &Path, chat: &str, id: u64) -> Result<Planned, String> {
    let _one = held();
    let mut all = load(data_dir)?;
    let at = (all.iter()).position(|p| p.id == id && p.chat == chat);
    let gone = all.remove(at.ok_or_else(|| format!("chat này không có lịch {id}"))?);
    save(data_dir, &all)?;
    Ok(gone)
}

/// What is to run now, where `ready` says that its chat can take it: the rest stays and is asked
/// for again. It is taken off or moved on in the file first, so nothing runs twice; what
/// was missed several times runs once.
pub fn due(
    data_dir: &Path,
    now: u64,
    ready: impl Fn(&Planned) -> bool,
) -> Result<Vec<Planned>, String> {
    let _one = held();
    let all = load(data_dir)?;
    let (run, mut keep): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|p| p.next_ms <= now && ready(p));
    if run.is_empty() {
        return Ok(run);
    }
    for p in &run {
        if let Some(next_ms) = p.repeat.as_ref().and_then(|r| r.next(now)) {
            keep.push(Planned {
                next_ms,
                ..p.clone()
            });
        }
    }
    save(data_dir, &keep)?;
    Ok(run)
}
