//! G16 A7 (items 16 to 20): what one order window knows. The commands are the plugin's
//! `tab cua-so-don <lenh>` (contract `docs/hop-dong-cua-so-don.md` of the plugin): `doc` and `luu`
//! here, `tep-*` for the attachments. No UI in this file; the app draws it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::format::{Display, day_start, fmt_date};
use crate::plugin_bang::is_orders_command;
use crate::plugin_tab::{Field, FieldKind, FieldValue, Form, Rgb, clip, form_of_groups};
use crate::settings::WindowState;

/// Most order windows open at once (item 16.4).
pub const MAX_WINDOWS: usize = 8;
/// How long a deleted attachment can be brought back (item 18.6).
pub const UNDO_MS: u64 = 5000;
/// Largest attachment (item 18.6).
pub const MAX_FILE: u64 = 25 << 20;

/// The plugin command `lenh` next to the tab's own (`tab don` becomes `tab cua-so-don <lenh>`).
pub fn command(tab: &[String], lenh: &str) -> Option<Vec<String>> {
    is_orders_command(tab).then(|| {
        let mut c = tab.to_vec();
        *c.last_mut().expect("checked above") = "cua-so-don".to_owned();
        c.push(lenh.to_owned());
        c
    })
}

/// What a command reads on stdin: one flat object. The source goes here, not on the command line.
pub fn stdin(source: &str, id: &str, extra: Value) -> Value {
    let mut o = Map::new();
    o.insert("nguon".into(), source.into());
    o.insert("don".into(), id.into());
    if let Value::Object(more) = extra {
        o.extend(more);
    }
    Value::Object(o)
}

/// The answer of `doc`.
#[derive(Debug, Clone, PartialEq)]
pub struct OrderDoc {
    pub id: String,
    pub code: String,
    pub form: Form,
    /// `quyen.sua`; false (also when the plugin could not tell) is the read-only window (item 18.7).
    pub can_edit: bool,
    /// Why something is locked, when the plugin said so.
    pub note: Option<String>,
    /// Names of the `person` columns that take several people.
    pub many: BTreeSet<String>,
    /// The extra tabs the plugin declared in `tab` (G17 item 24).
    pub tabs: Vec<DocTab>,
}

/// One entry of the doc's `tab`: a frame AHW fills itself, the plugin only says where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocTab {
    pub name: String,
    pub label: String,
    /// `job`: the order's job (the only frame AHW fills so far).
    pub frame: String,
    /// The key the frame finds its data by; the order's code when the plugin left it empty.
    pub ma_don: String,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

pub fn parse_doc(v: &Value, plugin_dir: &Path) -> Result<OrderDoc, String> {
    let groups = v
        .pointer("/form/groups")
        .ok_or("the answer has no `form.groups`")?;
    let can_edit = v.pointer("/quyen/sua").and_then(Value::as_bool) == Some(true);
    let form = form_of_groups(groups, plugin_dir, can_edit).map_err(|e| e.to_string())?;
    let many = (v.get("cot").and_then(Value::as_array).into_iter().flatten())
        .filter(|c| c.get("nhieu").and_then(Value::as_bool) == Some(true))
        .map(|c| text(c, "ten").to_owned())
        .collect();
    let note = [v.pointer("/quyen/loi"), v.get("thanh_vien_loi")]
        .into_iter()
        .flatten()
        .find_map(|n| n.as_str().filter(|s| !s.is_empty()).map(str::to_owned));
    let don = v.get("don").cloned().unwrap_or_default();
    let code = text(&don, "ma").to_owned();
    let tabs = (v.get("tab").and_then(Value::as_array).into_iter().flatten())
        .filter(|t| !text(t, "ten").is_empty() && !text(t, "khung").is_empty())
        .map(|t| DocTab {
            name: text(t, "ten").to_owned(),
            label: text(t, "nhan").to_owned(),
            frame: text(t, "khung").to_owned(),
            ma_don: Some(text(t, "ma_don"))
                .filter(|m| !m.is_empty())
                .map_or(code.clone(), str::to_owned),
        })
        .collect();
    Ok(OrderDoc {
        id: match &don["id"] {
            Value::Number(n) => n.to_string(),
            other => other.as_str().unwrap_or_default().to_owned(),
        },
        code,
        form,
        can_edit,
        note,
        many,
        tabs,
    })
}

fn fields(form: &Form) -> impl Iterator<Item = &Field> {
    form.groups.iter().flat_map(|g| g.fields.iter())
}

/// Blank text and no choice are empty, and the same choices in another order are the same.
fn norm(v: &FieldValue) -> FieldValue {
    match v {
        FieldValue::Text(s) if s.trim().is_empty() => FieldValue::Empty,
        FieldValue::Many(m) if m.is_empty() => FieldValue::Empty,
        FieldValue::Many(m) => {
            let mut m = m.clone();
            m.sort();
            FieldValue::Many(m)
        }
        other => other.clone(),
    }
}

/// What `luu` gets for a value; an empty one is `null`, which clears the cell.
fn json_of(v: &FieldValue) -> Value {
    match norm(v) {
        FieldValue::Empty | FieldValue::Files(_) => Value::Null,
        FieldValue::Text(s) => s.into(),
        FieldValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => (n as i64).into(),
        FieldValue::Number(n) => n.into(),
        FieldValue::Date(d) => d.format("%Y-%m-%d").to_string().into(),
        FieldValue::DateTime(d) => d.format("%Y-%m-%dT%H:%M").to_string().into(),
        FieldValue::Many(m) => m.into(),
    }
}

/// What the user changed in the form: only the cells they touched (item 18.5).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OrderEdit {
    touched: BTreeMap<String, FieldValue>,
    /// Required cells found empty at the last Save.
    pub missing: BTreeSet<String>,
    /// What the last `payload` gave out: the values that are being saved.
    sent: BTreeMap<String, FieldValue>,
}

impl OrderEdit {
    pub fn value<'a>(&'a self, f: &'a Field) -> &'a FieldValue {
        self.touched.get(&f.name).unwrap_or(&f.value)
    }

    pub fn set(&mut self, name: &str, v: FieldValue) {
        self.missing.remove(name);
        self.touched.insert(name.to_owned(), v);
    }

    /// The cell differs from what was loaded or last saved (it has the accent dot).
    pub fn changed(&self, f: &Field) -> bool {
        self.touched
            .get(&f.name)
            .is_some_and(|v| norm(v) != norm(&f.value))
    }

    pub fn count(&self, form: &Form) -> usize {
        fields(form).filter(|f| self.changed(f)).count()
    }

    /// Save is lit (item 19.1).
    pub fn dirty(&self, form: &Form) -> bool {
        self.count(form) > 0
    }

    /// The `cot` of `luu`, or `None` when a required cell is empty (that cell is put in `missing`).
    pub fn payload(&mut self, form: &Form) -> Option<Value> {
        self.missing = fields(form)
            // Only a cell the user touched can block Save: an old empty required cell is not theirs to fix.
            .filter(|f| {
                f.required
                    && f.editable
                    && self.touched.contains_key(&f.name)
                    && norm(self.value(f)) == FieldValue::Empty
            })
            .map(|f| f.name.clone())
            .collect();
        if !self.missing.is_empty() {
            return None;
        }
        self.sent = (fields(form).filter(|f| self.changed(f)))
            .map(|f| (f.name.clone(), self.value(f).clone()))
            .collect();
        let cells = self.sent.iter().map(|(n, v)| (n.clone(), json_of(v)));
        Some(Value::Object(cells.collect()))
    }

    /// The values that were sent become the new starting point (item 19.2). A cell the user typed in
    /// again while the save ran stays changed, against the saved value.
    pub fn commit(&mut self, form: &mut Form) {
        for f in form.groups.iter_mut().flat_map(|g| g.fields.iter_mut()) {
            let Some(sent) = self.sent.remove(&f.name) else {
                continue;
            };
            if self.touched.get(&f.name) == Some(&sent) {
                self.touched.remove(&f.name);
            }
            f.value = norm(&sent);
        }
        self.sent.clear();
    }
}

/// One attachment of the order (`tep-ds`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachFile {
    pub name: String,
    pub size: u64,
    /// UTC time of the last change.
    pub time: Option<NaiveDateTime>,
    /// What `tep-mo` gets.
    pub key: String,
    /// Added in this window: shows "Vừa xong".
    pub fresh: bool,
}

pub fn parse_files(v: &Value) -> Vec<AttachFile> {
    (v.get("tep").and_then(Value::as_array).into_iter().flatten())
        .map(|f| AttachFile {
            name: text(f, "ten").to_owned(),
            size: f.get("kich_thuoc").and_then(Value::as_u64).unwrap_or(0),
            time: NaiveDateTime::parse_from_str(
                text(f, "thoi_gian").trim_end_matches('Z'),
                "%Y-%m-%dT%H:%M:%S",
            )
            .ok(),
            key: text(f, "duong_dan").to_owned(),
            fresh: false,
        })
        .filter(|f| !f.name.is_empty())
        .collect()
}

/// "209 KB", "1,5 MB".
pub fn size_text(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < KB * KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{:.1} MB", b / KB / KB).replace('.', ",")
    }
}

/// "Vừa xong", "Hôm nay", "Hôm qua", else the date in the app's order.
pub fn when_text(f: &AttachFile, now_ms: u64, d: &Display) -> String {
    const DAY: u64 = 86_400_000;
    let Some(t) = f.time.map(|t| t.and_utc().timestamp_millis().max(0) as u64) else {
        return String::new();
    };
    let today = day_start(now_ms, d);
    if f.fresh || now_ms.saturating_sub(t) < 60_000 {
        "Vừa xong".into()
    } else if t >= today {
        "Hôm nay".into()
    } else if t >= today.saturating_sub(DAY) {
        "Hôm qua".into()
    } else {
        fmt_date(t, d)
    }
}

/// The upper-case extension and the colour of its square: PDF red, DXF blue, XLS green.
pub fn ext_tone(name: &str) -> (String, &'static str) {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
    let color = match ext.as_str() {
        "pdf" => "#d64545",
        "dxf" | "dwg" => "#2f7fd6",
        "xls" | "xlsx" | "csv" => "#2e9d5b",
        "doc" | "docx" => "#3b6fc4",
        "png" | "jpg" | "jpeg" => "#8a5cd6",
        _ => "#6b7280",
    };
    (
        ext.chars().take(4).collect::<String>().to_uppercase(),
        color,
    )
}

/// Kinds of file that are safe to hand to the default program: documents, drawings, pictures, text.
/// Everything else (programs, scripts, installers, shortcuts, unknown) is shown in its folder only
/// (contract of `tep-mo`). The name is normalised first: the last part after `/` or `\\`, cut at `:`
/// (alternate data stream), trailing dots and blanks dropped, lower case.
pub fn safe_to_open(path: &str) -> bool {
    const SAFE: [&str; 14] = [
        "pdf", "dxf", "dwg", "xls", "xlsx", "csv", "doc", "docx", "png", "jpg", "jpeg", "txt",
        "zip", "gif",
    ];
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.split(':').next().unwrap_or_default();
    let name = name.trim_end_matches(['.', ' ']).to_lowercase();
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && SAFE.contains(&ext))
}

/// Why a file is not attached, or `None` when it may be (item 18.6).
pub fn too_big(name: &str, size: u64) -> Option<String> {
    (size > MAX_FILE).then(|| format!("{name} lớn hơn 25 MB nên không đính kèm được"))
}

/// The attachments with the one deletion that can still be undone (item 18.6).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Files {
    pub list: Vec<AttachFile>,
    pub pending: Option<Pending>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub file: AttachFile,
    pub at: usize,
    pub left_ms: u64,
    pub paused: bool,
}

impl Files {
    /// Takes `name` out of the list. Returns the file whose deletion became final because of it
    /// (a second delete makes the first one final at once).
    pub fn remove(&mut self, name: &str) -> Option<AttachFile> {
        self.list.iter().any(|f| f.name == name).then_some(())?;
        let done = self.finish();
        let at = self.list.iter().position(|f| f.name == name)?;
        let file = self.list.remove(at);
        self.pending = Some(Pending {
            file,
            at,
            left_ms: UNDO_MS,
            paused: false,
        });
        done
    }

    pub fn undo(&mut self) -> Option<String> {
        let p = self.pending.take()?;
        let name = p.file.name.clone();
        self.list.insert(p.at.min(self.list.len()), p.file);
        Some(name)
    }

    /// The pending deletion is final now (time is up, or the window closes).
    pub fn finish(&mut self) -> Option<AttachFile> {
        self.pending.take().map(|p| p.file)
    }

    pub fn pause(&mut self, on: bool) {
        if let Some(p) = &mut self.pending {
            p.paused = on;
        }
    }

    /// `ms` went by; returns the file whose time ran out.
    pub fn tick(&mut self, ms: u64) -> Option<AttachFile> {
        let p = self.pending.as_mut().filter(|p| !p.paused)?;
        p.left_ms = p.left_ms.saturating_sub(ms);
        if p.left_ms == 0 { self.finish() } else { None }
    }
}

/// The key of a window: (plugin, source, order id).
pub type Key = (String, String, String);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    key: Key,
    title: String,
    dirty: bool,
}

/// What opening an order does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// Already open: bring it to the front.
    Focus,
    /// Open a new one; `evict` is the oldest window without unsaved changes, closed to make room.
    New { evict: Option<Key> },
    /// Eight windows and every one has unsaved changes.
    Full,
}

/// The open order windows, oldest first.
#[derive(Debug, Clone, Default)]
pub struct Windows {
    list: Vec<Entry>,
}

impl Windows {
    pub fn request(&self, key: &Key) -> Open {
        if self.list.iter().any(|e| &e.key == key) {
            return Open::Focus;
        }
        if self.list.len() < MAX_WINDOWS {
            return Open::New { evict: None };
        }
        match self.list.iter().find(|e| !e.dirty) {
            Some(e) => Open::New {
                evict: Some(e.key.clone()),
            },
            None => Open::Full,
        }
    }

    pub fn add(&mut self, key: Key, title: &str) {
        self.remove(&key);
        self.list.push(Entry {
            key,
            title: title.to_owned(),
            dirty: false,
        });
    }

    pub fn remove(&mut self, key: &Key) {
        self.list.retain(|e| &e.key != key);
    }

    pub fn set_dirty(&mut self, key: &Key, dirty: bool) {
        if let Some(e) = self.list.iter_mut().find(|e| &e.key == key) {
            e.dirty = dirty;
        }
    }

    pub fn set_title(&mut self, key: &Key, title: &str) {
        if let Some(e) = self.list.iter_mut().find(|e| &e.key == key) {
            title.clone_into(&mut e.title);
        }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether the window of this order has unsaved changes.
    pub fn is_dirty(&self, source: &str, id: &str) -> bool {
        (self.list.iter()).any(|e| e.dirty && e.key.1 == source && e.key.2 == id)
    }

    /// Titles of the windows with unsaved changes, for the question when the app closes (item 16.4).
    pub fn unsaved(&self) -> Vec<String> {
        (self.list.iter())
            .filter(|e| e.dirty)
            .map(|e| e.title.clone())
            .collect()
    }

    pub fn keys(&self) -> Vec<Key> {
        self.list.iter().map(|e| e.key.clone()).collect()
    }
}

/// Where each order window was, kept in a file next to the settings (item 16.4).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Places {
    last: Option<WindowState>,
    by_order: BTreeMap<String, WindowState>,
}

/// Each new window is moved down and right by this much from the one before.
const CASCADE: i32 = 32;

impl Places {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Ok(s) = serde_json::to_string(self) {
            let _ = std::fs::write(path, s);
        }
    }

    fn id(key: &Key) -> String {
        format!("{}\u{1f}{}\u{1f}{}", key.0, key.1, key.2)
    }

    pub fn put(&mut self, key: &Key, at: WindowState) {
        self.by_order.insert(Self::id(key), at);
        self.last = Some(at);
    }

    /// This order's own place, else the last one moved a little so windows do not stack exactly.
    pub fn pick(&self, key: &Key, open_now: usize) -> Option<WindowState> {
        self.by_order.get(&Self::id(key)).copied().or_else(|| {
            self.last.map(|l| {
                let d = CASCADE * (open_now as i32 % 6 + 1);
                WindowState {
                    x: l.x + d,
                    y: l.y + d,
                    ..l
                }
            })
        })
    }
}

/// `at` inside `screen`: a window larger than the screen shrinks to it, and one off its edge moves back.
pub fn fit(at: WindowState, screen: WindowState) -> WindowState {
    let (width, height) = (at.width.min(screen.width), at.height.min(screen.height));
    let clamp = |v: i32, lo: i32, size: u32, room: u32| v.clamp(lo, lo + (room - size) as i32);
    WindowState {
        x: clamp(at.x, screen.x, width, screen.width),
        y: clamp(at.y, screen.y, height, screen.height),
        width,
        height,
    }
}

/// A pale colour for a label the sheet gave none, the same one for the same name everywhere
/// (item 18.4).
pub fn name_color(name: &str) -> Rgb {
    const PALE: [(u8, u8, u8); 8] = [
        (0xf8, 0xc8, 0xc8),
        (0xfb, 0xdb, 0xb5),
        (0xf6, 0xea, 0xa6),
        (0xc9, 0xec, 0xc0),
        (0xb8, 0xec, 0xe0),
        (0xb9, 0xdd, 0xf7),
        (0xcf, 0xcc, 0xf8),
        (0xec, 0xc9, 0xf1),
    ];
    let h = name
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let (r, g, b) = PALE[h as usize % PALE.len()];
    Rgb { r, g, b }
}

/// A one-line, many-line or number box, or a choice, as the value of `kind`; `None` for text that is
/// not that kind of value (it changes nothing).
pub fn from_text(kind: FieldKind, raw: &str) -> Option<FieldValue> {
    match kind {
        FieldKind::Text | FieldKind::Multiline | FieldKind::Choice | FieldKind::Link => {
            Some(if raw.is_empty() {
                FieldValue::Empty
            } else {
                FieldValue::Text(clip(raw).to_owned())
            })
        }
        FieldKind::Number if raw.trim().is_empty() => Some(FieldValue::Empty),
        FieldKind::Number => raw
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(FieldValue::Number),
        _ => None,
    }
}

/// The six weeks (Monday first) a calendar shows for the month of `day`.
pub fn month_grid(day: NaiveDate) -> [[NaiveDate; 7]; 6] {
    let first = day.with_day(1).unwrap_or(day);
    let start = first - chrono::Days::new(u64::from(first.weekday().num_days_from_monday()));
    std::array::from_fn(|w| std::array::from_fn(|d| start + chrono::Days::new((w * 7 + d) as u64)))
}

/// `day` moved by `months`, kept inside the month it lands in (31 Jan + 1 month is 28 or 29 Feb).
pub fn add_months(day: NaiveDate, months: i32) -> NaiveDate {
    let total = day.year() * 12 + day.month0() as i32 + months;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) as u32 + 1);
    (1..=day.day().min(31))
        .rev()
        .find_map(|d| NaiveDate::from_ymd_opt(y, m, d))
        .unwrap_or(day)
}
