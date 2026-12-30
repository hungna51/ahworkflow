//! The [`Sender`] over the Teams plugin, and the reads an order session makes through it.
//! The plugin is run by the app with the AI account the app names; a model never does either.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use super::order::OrderRef;
use super::outbox::{Draft, SendError, Sender};
use super::{Permit, SendKind};
use crate::order_copy;
use crate::order_sync;
use crate::plugin_settings::ProcessEnv;
use crate::plugins::{self, PluginManager};
use crate::store::write_atomic;

/// A read of the plugin.
const READ: Duration = Duration::from_secs(150);
/// A send, with files going up.
const SEND: Duration = Duration::from_secs(330);
/// The plugin reads a thread of at most this many messages; a full one may have been cut.
const THREAD_MAX: usize = 1000;
const NAME_IT: &str = "Ghi tên trên Teams của tên này ở Cài đặt › Trợ lý AI rồi gửi lại.";
/// How the title of the column of the person in charge begins.
pub(super) const IN_CHARGE: &str = "担当者";
/// The role of the status column.
pub(super) const STATUS: &str = "trang_thai";
/// How far the clock of Teams may be behind this machine's.
const SKEW_MS: u64 = 10 * 60 * 1000;

/// The installed plugin with the Orders tab: its id, folder and the tab's command.
pub fn teams_tab(manager: &PluginManager) -> Option<(String, PathBuf, Vec<String>)> {
    (manager.list().into_iter())
        .filter(|r| r.status == plugins::Status::Enabled)
        .find_map(|r| {
            let info = manager.info(&r.id)?;
            let tab = (info.tabs.into_iter())
                .find(|tab| crate::plugin_bang::is_orders_command(&tab.command))?;
            Some((r.id.clone(), manager.plugin_dir(&r.id), tab.command))
        })
}

/// What a run of the plugin printed.
#[derive(Debug, Clone)]
pub struct Ran {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// Nothing ran.
    Start(String),
    /// It was killed; what it did is not known.
    Timeout,
}

/// Runs the plugin's program.
pub trait PluginRun: Send + Sync {
    fn run(&self, args: &[&str], stdin: &Value, timeout: Duration) -> Result<Ran, RunError>;
}

/// The installed plugin.
pub struct SystemPlugin {
    dir: PathBuf,
    program: String,
    env: ProcessEnv,
}

impl SystemPlugin {
    /// `program` as the plugin's manifest names it, run in `dir` with the settings' `env`.
    pub fn new(dir: PathBuf, program: String, env: ProcessEnv) -> Self {
        Self { dir, program, env }
    }
}

impl PluginRun for SystemPlugin {
    fn run(&self, args: &[&str], stdin: &Value, timeout: Duration) -> Result<Ran, RunError> {
        let local = self.dir.join(&self.program);
        let program = if Path::new(&self.program).is_relative() && local.exists() {
            local.to_string_lossy().into_owned()
        } else {
            self.program.clone()
        };
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (status, stdout, stderr) = crate::plugin::run_child(
            &program,
            &args,
            self.env.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())),
            &self.dir,
            stdin.to_string(),
            timeout,
        )
        .map_err(RunError::Start)?;
        let hide = |text: String| {
            (self.env.secrets.iter()).fold(text, |t, s| crate::ai::provider::redact(&t, s))
        };
        let status = match status {
            Ok(s) => s,
            Err(_) => return Err(RunError::Timeout),
        };
        Ok(Ran {
            code: status.code(),
            stdout: hide(stdout),
            stderr: hide(stderr),
        })
    }
}

/// Why a tool of the plugin gave no result.
#[derive(Debug)]
enum Failure {
    /// Nothing was done: it did not run, or it said it refused.
    Refused(String),
    /// It may have done it.
    Unsure(String),
}

impl Failure {
    fn why(self) -> String {
        match self {
            Failure::Refused(w) | Failure::Unsure(w) => w,
        }
    }
}

/// An error the plugin gives before, or instead of, doing anything. Every other one, also an
/// unknown one, may have come after the message went out.
fn refused(why: &str) -> bool {
    const BEFORE: [&str; 17] = [
        "Graph 400",
        "Graph 401",
        "Graph 403",
        "Graph 404",
        "Graph 405",
        "Graph 409",
        "Graph 413",
        "Graph 415",
        "Graph 422",
        "Tài khoản `",
        "Tên `",
        "Thiếu tham số",
        "Không có ",
        "Chưa ",
        "Không đọc được tệp",
        "Đường dẫn tệp không hợp lệ",
        "Công cụ ghi bắt buộc",
    ];
    BEFORE.iter().any(|p| why.starts_with(p))
}

/// One tool of the plugin.
fn call(
    run: &dyn PluginRun,
    name: &str,
    args: &Value,
    timeout: Duration,
) -> Result<Value, Failure> {
    let ran = match run.run(&["tool", name], args, timeout) {
        Ok(r) => r,
        Err(RunError::Start(e)) => return Err(Failure::Refused(e)),
        Err(RunError::Timeout) => return Err(Failure::Unsure("plugin chạy quá giờ".into())),
    };
    let mut answer: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
    if let Some(why) = answer["error"].as_str() {
        return Err(if refused(why) {
            Failure::Refused(why.to_owned())
        } else {
            Failure::Unsure(why.to_owned())
        });
    }
    if ran.code == Some(0) && answer["result"].is_object() {
        return Ok(answer["result"].take());
    }
    Err(Failure::Unsure(format!(
        "plugin không trả kết quả đọc được: {}",
        ran.stderr.trim()
    )))
}

/// Every order of a source, with the columns whose title begins with one of `columns`.
pub(super) fn list_orders(
    run: &dyn PluginRun,
    source: &str,
    columns: &[&str],
) -> Result<Value, String> {
    // The caller counts and sorts, so nothing may be left out.
    let args = json!({"nguon": source, "toi_da": u32::MAX, "cot": columns});
    call(run, "liet-ke-don", &args, READ).map_err(Failure::why)
}

/// The name the AI account writes under in a thread. No network, no write.
pub fn ai_name(run: &dyn PluginRun) -> Result<String, String> {
    let ran = run
        .run(&["tab", "nhan-viec", "tai-khoan"], &json!({}), READ)
        .map_err(|_| "không chạy được plugin Teams".to_owned())?;
    let answer: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
    (answer["ai"]["ten"].as_str().map(str::trim))
        .filter(|n| ran.code == Some(0) && !n.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "plugin Teams chưa đặt tài khoản AI".into())
}

/// The time a message of a thread says, local.
fn written(m: &Value) -> Option<chrono::NaiveDateTime> {
    chrono::NaiveDateTime::parse_from_str(m["luc"].as_str()?, "%Y-%m-%dT%H:%M:%S").ok()
}

pub(super) fn local(ms: u64) -> Result<chrono::NaiveDateTime, String> {
    i64::try_from(ms)
        .ok()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map(|t| t.with_timezone(&chrono::Local).naive_local())
        .ok_or_else(|| "giờ không đúng".into())
}

/// Who other than the account `ai` wrote in `thread` after the message with the words
/// `check`, sent at `sent_ms`, and when.
pub(super) fn replies(
    thread: &[Value],
    ai: &str,
    check: &str,
    sent_ms: u64,
) -> Result<Vec<(String, chrono::NaiveDateTime)>, String> {
    let since = check_time(thread, ai, check, sent_ms)?;
    Ok((thread.iter())
        .filter(|m| !wrote(ai, m))
        .filter_map(|m| Some((m["nguoi"].as_str()?.trim().to_owned(), written(m)?)))
        .filter(|(who, at)| !who.is_empty() && *at > since)
        .collect())
}

/// Every message of `thread` from the check with the words `check` on, with its number.
pub fn since_check<'a>(
    thread: &'a [Value],
    ai: &str,
    check: &str,
    sent_ms: u64,
) -> Result<Vec<(usize, &'a Value)>, String> {
    let since = check_time(thread, ai, check, sent_ms)?;
    Ok((thread.iter().enumerate())
        .filter(|(_, m)| written(m).is_some_and(|at| at >= since))
        .collect())
}

fn wrote(name: &str, m: &Value) -> bool {
    let who = m["nguoi"].as_str().unwrap_or_default().trim();
    who.to_lowercase() == name.trim().to_lowercase()
}

/// When the check went out, by the clock of the thread.
fn check_time(
    thread: &[Value],
    ai: &str,
    check: &str,
    sent_ms: u64,
) -> Result<chrono::NaiveDateTime, String> {
    let wanted = plain(check);
    let from = local(sent_ms.saturating_sub(SKEW_MS))?;
    let sent = local(sent_ms)?;
    // The server's own time of the check, when it is found: the clocks then agree. The same
    // words may have gone out more than once.
    let found = (thread.iter())
        .filter(|m| wrote(ai, m) && !wanted.is_empty())
        .filter(|m| plain(m["noi_dung"].as_str().unwrap_or_default()).contains(&wanted))
        .filter_map(written)
        .filter(|at| *at >= from)
        .min_by_key(|at| (*at - sent).abs());
    Ok(found.unwrap_or(sent))
}

/// What an order's row says.
#[derive(Debug, Clone, Default)]
pub struct OrderInfo {
    /// The order code; the id when the row has none.
    pub code: String,
    /// The text of the difficulty column; `None` when the row did not give it.
    pub level: Option<String>,
    pub checkers: Vec<String>,
    /// The column of the person in charge, as it stands; empty when there is none.
    pub in_charge: String,
}

/// The plugin, bound to one order.
pub struct Teams {
    run: Arc<dyn PluginRun>,
    order: OrderRef,
    /// What went wrong after a message was already out.
    warnings: Mutex<Vec<String>>,
}

impl Teams {
    pub fn new(run: Arc<dyn PluginRun>, order: OrderRef) -> Self {
        Self {
            run,
            order,
            warnings: Mutex::default(),
        }
    }

    fn warn(&self, text: String) {
        let mut all = self.warnings.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(text);
    }

    pub fn take_warnings(&self) -> Vec<String> {
        std::mem::take(&mut *self.warnings.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// One tool of the plugin, always on this order.
    fn tool(&self, name: &str, mut args: Value, timeout: Duration) -> Result<Value, Failure> {
        args["nguon"] = json!(self.order.source);
        args["don"] = json!(self.order.id);
        call(&*self.run, name, &args, timeout)
    }

    /// The plugin's AI account. An error means nothing may be sent.
    pub fn account(&self) -> Result<String, String> {
        let ran = (self.run)
            .run(&["tab", "tai-khoan", "ai"], &json!({}), READ)
            .map_err(|_| "không chạy được plugin Teams".to_owned())?;
        let answer: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
        if ran.code != Some(0) || answer["mot_lan"] != true {
            return Err("plugin Teams bản cũ có thể gửi một tin hai lần: cập nhật plugin".into());
        }
        (answer["tai_khoan"].as_str().map(str::trim))
            .filter(|a| !a.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                "plugin Teams chưa đặt tài khoản AI (Cài đặt › Plugin › Teams › Tài khoản)".into()
            })
    }

    /// The row of the order, as the plugin gives it.
    pub fn order_row(&self) -> Result<Value, String> {
        self.tool("doc-don", json!({}), READ).map_err(Failure::why)
    }

    /// What the rules of the processes look at.
    pub fn facts(&self) -> Result<crate::quy_trinh::dieu_kien::Order, String> {
        Ok(crate::quy_trinh::dieu_kien::Order::from_row(
            &self.order_row()?,
        ))
    }

    pub fn order_info(&self) -> Result<OrderInfo, String> {
        let row = self.order_row()?;
        let text = |k: &str| match &row[k] {
            Value::String(s) => Some(s.trim().to_owned()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        };
        Ok(OrderInfo {
            code: text("ma")
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| self.order.id.clone()),
            level: text("do_kho").map(|l| l.trim_end_matches(".0").to_owned()),
            checkers: text("nguoi_check")
                .unwrap_or_default()
                .split([',', ';'])
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .collect(),
            in_charge: (row["cot"].as_object().into_iter().flatten())
                .find(|(title, _)| title.trim_start().starts_with(IN_CHARGE))
                .and_then(|(_, v)| v.as_str())
                .unwrap_or_default()
                .trim()
                .to_owned(),
        })
    }

    /// The full name of the one member of the channel that `name` means: the whole name, else
    /// its last part. The plugin leaves accents out when it looks, so what it found is
    /// compared again: a name that is only near is another person.
    pub fn member(&self, name: &str) -> Result<String, String> {
        let args = json!({"nguon": self.order.source, "loc": name});
        let ran = (self.run)
            .run(&["tab", "cua-so-don", "chat-thanh-vien"], &args, READ)
            .map_err(|_| "không chạy được plugin Teams".to_owned())?;
        let got: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
        let found: Vec<&str> = (got["thanh_vien"].as_array())
            .filter(|_| ran.code == Some(0))
            .ok_or_else(|| {
                let why = ran.stderr.trim();
                format!("không đọc được thành viên của kênh: {why}")
            })?
            .iter()
            .filter_map(|m| m["ten"].as_str())
            .collect();
        let wanted = name.trim().to_lowercase();
        let pick = |same: &dyn Fn(&str) -> bool| -> Vec<&str> {
            (found.iter().copied())
                .filter(|m| same(&m.trim().to_lowercase()))
                .collect()
        };
        let whole = pick(&|m| m == wanted);
        let last = pick(&|m| m.rsplit([' ', '・', '\u{3000}']).next() == Some(wanted.as_str()));
        let best = if whole.is_empty() { last } else { whole };
        match best[..] {
            [one] => Ok(one.to_owned()),
            [] => Err(format!("không có ai tên `{name}` trong kênh. {NAME_IT}")),
            _ => Err(format!(
                "`{name}` khớp nhiều người: {}. {NAME_IT}",
                best.join(", ")
            )),
        }
    }

    /// The statuses of the order on Lists now.
    pub fn statuses(&self) -> Result<Vec<String>, String> {
        let row = self.order_row()?;
        let now = (row["trang_thai"].as_str()).ok_or("không đọc được trạng thái đang có")?;
        Ok(now
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// Marks the order complete on Lists, signed by the account the user reads orders with.
    /// `shown` is what the user agreed to replace: another status now writes nothing.
    pub fn complete(&self, shown: &[String]) -> Result<(), String> {
        let now = self.statuses()?;
        let new = order_sync::completed(&now);
        if new == now {
            return Ok(());
        }
        if now != shown {
            return Err(format!(
                "trạng thái vừa đổi thành \"{}\", chưa ghi gì. Xem lại rồi làm lại",
                now.join(", ")
            ));
        }
        let ask = json!({ "nguon": self.order.source });
        let ran = (self.run)
            .run(&["tab", "cua-so-don", "dang-dung"], &ask, READ)
            .map_err(|_| "không chạy được plugin Teams".to_owned())?;
        let who: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
        let account = (who["tai_khoan"].as_str().filter(|a| !a.is_empty()))
            .ok_or("chưa đăng nhập tài khoản Teams nào")?;
        let change = json!({ "tai_khoan": account, "sua": { STATUS: new } });
        (self.tool("sua-don", change, READ).map(|_| ())).map_err(Failure::why)
    }

    /// The statuses of the order with `new` added; `None` when it is there. The column takes
    /// several, and a write replaces them all, so they are read just before it.
    /// shortcut: a status someone adds between this read and the write is lost; an "add" of
    /// the plugin closes that, when it happens.
    fn with_status(&self, new: &str) -> Result<Option<Value>, String> {
        let mut all = self.statuses()?;
        if all.iter().any(|s| s == new) {
            return Ok(None);
        }
        all.push(new.to_owned());
        Ok(Some(json!(all)))
    }

    /// The heart of the AI account on the message `id` of one of the order's threads.
    pub fn heart(&self, id: &str) -> Result<(), String> {
        let account = self.account()?;
        let window = |command: &str, mut args: Value| -> Result<Value, String> {
            args["nguon"] = json!(self.order.source);
            args["don"] = json!(self.order.id);
            let line = ["tab", "cua-so-don", command, &self.order.source, &account];
            let ran = (self.run)
                .run(&line, &args, READ)
                .map_err(|_| "không chạy được plugin Teams".to_owned())?;
            if ran.code != Some(0) {
                return Err(ran.stderr.trim().to_owned());
            }
            serde_json::from_str(&ran.stdout).map_err(|e| e.to_string())
        };
        // The feed does not say which thread of the order a message is in.
        let got = window("chat-doc", json!({ "anh": false }))?;
        let has = |t: &&Value| {
            let all = t["tin"].as_array();
            all.is_some_and(|all| all.iter().any(|m| m["id"] == id))
        };
        let thread = (got["chuoi"].as_array().into_iter().flatten())
            .find(has)
            .ok_or("tin không có trong chuỗi của đơn")?;
        let heart = json!({ "chuoi": thread["id"], "tin": id, "loai": "heart", "bat": true });
        window("chat-cam-xuc", heart).map(|_| ())
    }

    /// Every message of the order's thread, or why it cannot be had whole.
    pub fn thread(&self) -> Result<Vec<Value>, String> {
        let mut got = self
            .tool("doc-chuoi", json!({}), READ)
            .map_err(Failure::why)?;
        if let Some(why) = got["canh_bao"].as_str() {
            return Err(why.to_owned());
        }
        let Value::Array(all) = got["tin"].take() else {
            return Err("plugin không trả danh sách tin".into());
        };
        if all.len() >= THREAD_MAX {
            return Err(format!("chuỗi có hơn {THREAD_MAX} tin, không đọc được hết"));
        }
        Ok(all)
    }

    /// Whether somebody other than the account `ai` wrote in the thread after the message
    /// with the words `check`, sent at `sent_ms`. A tag is not needed (spec 65).
    pub fn replied_since(&self, ai: &str, check: &str, sent_ms: u64) -> Result<bool, String> {
        Ok(!replies(&self.thread()?, ai, check, sent_ms)?.is_empty())
    }

    /// Downloads a file of a message (a read) and copies it into `into`; returns its name
    /// there, or `None` when the folder already had it.
    pub fn fetch_message_file(
        &self,
        into: &Path,
        name: &str,
        url: &str,
    ) -> Result<Option<String>, String> {
        let args = json!({"nguon": self.order.source, "url": url, "ten": name});
        let ran = (self.run)
            .run(&["tab", "cua-so-don", "chat-tep-mo"], &args, SEND)
            .map_err(|_| "không chạy được plugin Teams".to_owned())?;
        let got: Value = serde_json::from_str(&ran.stdout).unwrap_or_default();
        let from = (got["duong_dan_may"].as_str())
            .filter(|_| ran.code == Some(0))
            .map(Path::new)
            .ok_or_else(|| format!("không tải được: {}", ran.stderr.trim()))?;
        fs::create_dir_all(into).map_err(|e| e.to_string())?;
        copy_new(from, into)
    }

    /// Copies the order's attachments into `into`; returns the names of the new ones. A file the
    /// 60 second look fetched before is replaced when Teams has a newer version (`docs/specs/mo-don-nhanh.md` A5); any other
    /// file there is never written over.
    pub fn fetch_files(&self, into: &Path) -> Result<Vec<String>, String> {
        let got = self
            .tool("tai-tep", json!({}), SEND)
            .map_err(Failure::why)?;
        fs::create_dir_all(into).map_err(|e| e.to_string())?;
        let mut names = Vec::new();
        for path in got["tep"].as_array().into_iter().flatten() {
            let from = Path::new(path.as_str().unwrap_or_default());
            let Some(name) = from.file_name().map(|n| n.to_string_lossy()) else {
                continue;
            };
            if !order_copy::is_fetched(into, &name) {
                names.extend(copy_new(from, into)?);
                continue;
            }
            let bytes = fs::read(from).map_err(|e| format!("{name}: {e}"))?;
            let size = bytes.len() as u64;
            let Some(want) = order_copy::newer(into, &name, size) else {
                continue;
            };
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            let to = order_copy::target(into, &want);
            let same = fs::read(&to).is_ok_and(|b| b == bytes);
            let done = if same {
                Ok(())
            } else {
                write_atomic(&to, &bytes)
            }
            .and_then(|()| order_copy::fetched(into, &want, &want.mark, size, now, false));
            match done {
                Ok(()) if same => {}
                Ok(()) => names.push(name.into_owned()),
                // Open in CAD, most likely: the 60 second look tries it again (A5.4).
                Err(e) => self.warn(format!("{name}: {e}")),
            }
        }
        Ok(names)
    }
}

/// Copies `from` into `into` under its own name, or with a number when another file has
/// it. `None`: a file there already has these bytes.
fn copy_new(from: &Path, into: &Path) -> Result<Option<String>, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", from.display());
    let bytes = fs::read(from).map_err(failed)?;
    let part = |p: Option<&std::ffi::OsStr>| p.map(|p| p.to_string_lossy().into_owned());
    let stem = part(from.file_stem()).ok_or("tên tệp không đúng")?;
    let ext = part(from.extension()).map_or_else(String::new, |e| format!(".{e}"));
    for n in 1..100 {
        let name = if n == 1 {
            format!("{stem}{ext}")
        } else {
            format!("{stem} ({n}){ext}")
        };
        match fs::read(into.join(&name)) {
            Ok(old) if old == bytes => return Ok(None),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::write(into.join(&name), &bytes).map_err(failed)?;
                return Ok(Some(name));
            }
            Err(e) => return Err(failed(e)),
        }
    }
    Err(format!("quá nhiều tệp tên {stem}{ext}"))
}

/// Without spaces and `@`, which Teams does not keep the way they were typed.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '@')
        .collect()
}

impl Sender for Teams {
    fn difficulty(&self, order: &str) -> Result<String, String> {
        if order != self.order.key() {
            return Err("không phải đơn của phiên này".into());
        }
        self.order_info()?
            .level
            .ok_or_else(|| "đơn không có cột độ khó".into())
    }

    fn send(&self, _permit: &Permit, draft: &Draft) -> Result<(), SendError> {
        if draft.order != self.order.key() {
            return Err(SendError::Refused("không phải đơn của phiên này".into()));
        }
        let account = self.account().map_err(SendError::Refused)?;
        let files: Vec<String> = (draft.files.iter())
            .map(|f| f.to_string_lossy().into_owned())
            .collect();
        let message = json!({
            "tai_khoan": account,
            "noi_dung": draft.text,
            "tag": draft.tags,
            "tep": files,
            // The plugin must not post a second time on its own.
            "mot_lan": true,
        });
        let out = self.tool("gui-tin", message, SEND).map_err(|f| match f {
            Failure::Refused(why) => SendError::Refused(why),
            Failure::Unsure(why) => {
                if !draft.columns.is_empty() {
                    self.warn("Cột của đơn chưa đổi: kiểm tin trên Teams rồi sửa tay.".into());
                }
                SendError::Unknown(why)
            }
        })?;
        if let Some(why) = out["canh_bao"].as_str() {
            self.warn(why.to_owned());
        }
        // The message is out: what fails from here is told, never sent again.
        if draft.kind == SendKind::Submit && !files.is_empty() {
            let attach = json!({"tai_khoan": account, "tep": files});
            if let Err(f) = self.tool("dinh-tep", attach, SEND) {
                let why = f.why();
                self.warn(format!("Đã gửi tin nhưng chưa đính tệp vào đơn: {why}"));
            }
        }
        let mut columns: Map<String, Value> = (draft.columns.iter())
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        // A question does not end what the order is in: its status goes beside the others.
        if draft.kind == SendKind::Question
            && let Some(new) = draft.columns.get(STATUS)
        {
            columns.remove(STATUS);
            match self.with_status(new) {
                Ok(Some(all)) => {
                    columns.insert(STATUS.to_owned(), all);
                }
                Ok(None) => {}
                Err(why) => self.warn(format!(
                    "Đã gửi tin nhưng chưa thêm trạng thái \"{new}\" vào đơn: {why}"
                )),
            }
        }
        if !columns.is_empty() {
            let change = json!({"tai_khoan": account, "sua": columns});
            if let Err(f) = self.tool("sua-don", change, READ) {
                let why = f.why();
                self.warn(format!("Đã gửi tin nhưng chưa đổi cột của đơn: {why}"));
            }
        }
        Ok(())
    }

    fn was_sent(&self, draft: &Draft, since_ms: u64) -> Result<bool, String> {
        let wanted = plain(&draft.text);
        if wanted.is_empty() {
            return Err("tin không có chữ để tìm".into());
        }
        let since = i64::try_from(since_ms.saturating_sub(SKEW_MS))
            .ok()
            .and_then(chrono::DateTime::from_timestamp_millis)
            .ok_or("giờ không đúng")?
            .with_timezone(&chrono::Local)
            .naive_local();
        Ok(self.thread()?.iter().any(|m| {
            let text = plain(m["noi_dung"].as_str().unwrap_or_default());
            // A message with no time counts: better not to send again.
            let old = (m["luc"].as_str())
                .and_then(|t| chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%dT%H:%M:%S").ok())
                .is_some_and(|at| at < since);
            !old && text.contains(&wanted)
        }))
    }
}
