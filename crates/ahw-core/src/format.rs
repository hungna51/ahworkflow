//! Time zone and date formatting for what the user sees. Stored times stay
//! UTC milliseconds; only display moves them by a fixed offset.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5a-plan.md` section 5.

use chrono::{DateTime, Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

const MIN_MS: i64 = 60_000;
const DAY_MS: i64 = 86_400_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateFormat {
    /// `DD/MM/YYYY`
    #[default]
    Dmy,
    /// `YYYY/MM/DD`
    Ymd,
}

/// How times are shown: a fixed UTC offset in minutes and a date order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub offset_min: i32,
    pub date: DateFormat,
}

impl Display {
    /// `settings.utc_offset_min` if set, else `machine()` (the machine's
    /// current offset, read now so daylight saving counts).
    pub fn from_settings(s: &Settings, machine: impl FnOnce() -> i32) -> Self {
        Self {
            offset_min: s.utc_offset_min.unwrap_or_else(machine),
            date: s.date_format,
        }
    }

    /// [`Self::from_settings`] with the machine's real offset.
    pub fn now(s: &Settings) -> Self {
        Self::from_settings(s, machine_offset_min)
    }

    fn local_ms(&self, time_ms: u64) -> i64 {
        time_ms as i64 + i64::from(self.offset_min) * MIN_MS
    }

    fn local(&self, time_ms: u64) -> DateTime<chrono::Utc> {
        DateTime::from_timestamp_millis(self.local_ms(time_ms)).unwrap_or_default()
    }
}

/// The machine's current offset from UTC, in minutes.
pub fn machine_offset_min() -> i32 {
    Local::now().offset().local_minus_utc() / 60
}

/// `HH:MM:SS`.
pub fn fmt_clock(time_ms: u64, d: &Display) -> String {
    let t = d.local(time_ms);
    format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
}

pub fn fmt_date(time_ms: u64, d: &Display) -> String {
    let t = d.local(time_ms);
    match d.date {
        DateFormat::Dmy => format!("{:02}/{:02}/{}", t.day(), t.month(), t.year()),
        DateFormat::Ymd => format!("{}/{:02}/{:02}", t.year(), t.month(), t.day()),
    }
}

pub fn fmt_datetime(time_ms: u64, d: &Display) -> String {
    format!("{} {}", fmt_date(time_ms, d), fmt_clock(time_ms, d))
}

/// 00:00 of the display day that holds `time_ms`, as UTC milliseconds
/// (0 if that would be before 1970).
pub fn day_start(time_ms: u64, d: &Display) -> u64 {
    let local = d.local_ms(time_ms);
    let start = local - local.rem_euclid(DAY_MS) - i64::from(d.offset_min) * MIN_MS;
    start.max(0) as u64
}
