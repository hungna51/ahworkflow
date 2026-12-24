//! What is kept of an order on this computer (`docs/specs/mo-don-nhanh.md`): the text the window
//! shows, the pictures of the chat, and which files of the folder came from Teams. It lives in
//! the order's own folder, next to what the AI and the user put there.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::donai::order::safe_part;
use crate::plugin_tab::TabBody;
use crate::store::write_atomic;

/// The form of the files below; a copy of another form counts as none.
const VERSION: u64 = 1;
/// A bigger file is only named until it is clicked.
pub const MAX_KEPT: u64 = 100 * 1024 * 1024;

/// The folder of the text and pictures, inside the order's.
pub const COPY_DIR: &str = "ban-luu";
/// The folder of the files sent in the chat, inside the order's.
pub const CHAT_DIR: &str = "tep-chat";
const LEDGER: &str = "so-tep.json";
/// There when the order was deleted or this account may no longer see it.
const GONE: &str = "khong-con";

/// One writer at a time: the window and the background keep the same files.
static WRITE: Mutex<()> = Mutex::new(());

fn writing() -> MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Doc,
    Files,
    Chat,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Doc, Self::Files, Self::Chat];

    fn file(self, folder: &Path) -> PathBuf {
        folder.join(COPY_DIR).join(match self {
            Self::Doc => "doc.json",
            Self::Files => "tep.json",
            Self::Chat => "chat.json",
        })
    }
}

/// An answer of the plugin as it was kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    /// When it was read, in ms.
    pub at: u64,
    pub data: Value,
}

/// The account an answer of the plugin was read with.
pub fn account_of(answer: &Value) -> &str {
    answer["tai_khoan_id"].as_str().unwrap_or_default()
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap_or(path))?;
    write_atomic(path, bytes)
}

fn write_copy(path: &Path, answer: &Value, at: u64) -> io::Result<()> {
    // Nobody could be shown an answer that names no account.
    if account_of(answer).is_empty() {
        return Ok(());
    }
    write(
        path,
        json!({ "v": VERSION, "at": at, "data": answer })
            .to_string()
            .as_bytes(),
    )
}

fn read_copy(path: &Path) -> Option<Copy> {
    let mut v: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (v["v"] == VERSION).then_some(())?;
    Some(Copy {
        at: v["at"].as_u64()?,
        data: v["data"].take(),
    })
}

/// Keeps an answer of the plugin at `path`.
pub fn save_copy(path: &Path, answer: &Value, at: u64) -> io::Result<()> {
    let _one = writing();
    write_copy(path, answer, at)
}

/// The answer kept at `path`, for the account it was read with only.
pub fn load_copy(path: &Path, account: &str) -> Option<Copy> {
    read_copy(path).filter(|c| !account.is_empty() && account_of(&c.data) == account)
}

/// Keeps one part of the order of `folder`. Its cells coming in again also means it is there again.
pub fn save_part(folder: &Path, part: Part, answer: &Value, at: u64) -> io::Result<()> {
    let _one = writing();
    write_copy(&part.file(folder), answer, at)?;
    if part == Part::Doc {
        match fs::remove_file(folder.join(COPY_DIR).join(GONE)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// One kept part of the order of `folder`, pictures that came since included.
pub fn load_part(folder: &Path, part: Part, account: &str) -> Option<Copy> {
    if folder.join(COPY_DIR).join(GONE).exists() {
        return None;
    }
    let mut copy = load_copy(&part.file(folder), account)?;
    if part == Part::Chat {
        fill_pictures(folder, &mut copy.data);
    }
    Some(copy)
}

/// Whether something is kept of `part`, for whichever account.
pub fn has_copy(folder: &Path, part: Part) -> bool {
    part.file(folder).is_file() && !folder.join(COPY_DIR).join(GONE).exists()
}

/// Whether `answer` says nothing that is not kept already.
pub fn is_kept(folder: &Path, part: Part, answer: &Value) -> bool {
    load_copy(&part.file(folder), account_of(answer)).is_some_and(|c| c.data == *answer)
}

/// From now on the kept text of the order is not shown.
pub fn mark_gone(folder: &Path) -> io::Result<()> {
    let _one = writing();
    write(&folder.join(COPY_DIR).join(GONE), b"")
}

/// Puts what a save just wrote into the kept cells, until they are read again.
pub fn patch_doc(folder: &Path, account: &str, values: &Map<String, Value>) {
    let _one = writing();
    let path = Part::Doc.file(folder);
    let Some(mut copy) = load_copy(&path, account) else {
        return;
    };
    let groups = copy.data.pointer_mut("/form/groups");
    for field in (groups.and_then(Value::as_array_mut).into_iter().flatten())
        .filter_map(|g| g["fields"].as_array_mut())
        .flatten()
    {
        if let Some(v) = field["name"].as_str().and_then(|n| values.get(n)) {
            field["value"] = v.clone();
        }
    }
    // The next read of the order writes it whole; a copy is only for looking.
    let _ = write_copy(&path, &copy.data, copy.at);
}

// Pictures.

pub fn pictures_dir(folder: &Path) -> PathBuf {
    folder.join(COPY_DIR).join("anh")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub url: String,
    /// Where the plugin wants it; it may give it another extension.
    pub to: String,
}

fn messages(chat: &mut Value) -> impl Iterator<Item = &mut Value> {
    (chat["chuoi"].as_array_mut().into_iter().flatten())
        .filter_map(|t| t["tin"].as_array_mut())
        .flatten()
}

/// The pictures an answer of `chat-doc` names that are not on this computer.
pub fn missing_pictures(chat: &Value) -> Vec<Picture> {
    let threads = chat["chuoi"].as_array().into_iter().flatten();
    (threads.filter_map(|t| t["tin"].as_array()).flatten())
        .filter_map(|m| m["anh_thieu"].as_array())
        .flatten()
        .filter_map(|p| {
            Some(Picture {
                url: p["url"].as_str()?.to_owned(),
                to: p["dich"].as_str()?.to_owned(),
            })
        })
        .collect()
}

/// `m1_0` of `…/m1_0.png`.
fn stem(path: &str) -> Option<&str> {
    Path::new(path).file_stem()?.to_str()
}

/// Moves the pictures that came since the chat was read from `anh_thieu` to `anh`.
fn fill_pictures(folder: &Path, chat: &mut Value) {
    let dir = pictures_dir(folder);
    let have: BTreeMap<String, PathBuf> = (fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_none_or(|x| x != "dang-tai"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), p)))
        .collect();
    if have.is_empty() {
        return;
    }
    for m in messages(chat) {
        let Some(lacking) = m["anh_thieu"].as_array_mut() else {
            continue;
        };
        let mut came = Vec::new();
        lacking.retain(|p| {
            let at = p["dich"].as_str().and_then(stem).and_then(|s| have.get(s));
            came.extend(at.map(|p| p.to_string_lossy().into_owned()));
            at.is_none()
        });
        if came.is_empty() {
            continue;
        }
        let old = m["anh"].as_array().into_iter().flatten();
        came.extend(old.filter_map(Value::as_str).map(str::to_owned));
        // `<message>_<number>`: the order they have in the message.
        came.sort_by_key(|p| {
            let n = stem(p).and_then(|s| s.rsplit('_').next()?.parse::<u32>().ok());
            n.unwrap_or(u32::MAX)
        });
        m["anh"] = came.into();
    }
}

// Files.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// On the order.
    Order,
    /// Sent in the chat.
    Chat,
}

/// A file this app fetched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub kind: Kind,
    /// What names it on Teams: the path on the server, or the address.
    pub key: String,
    /// From the order's folder: `a.pdf`, `tep-chat/a.pdf`.
    pub name: String,
    /// The version it is.
    pub mark: String,
    pub size: u64,
    pub at: u64,
    /// Whether the AI knows it came.
    pub told: bool,
}

/// A file to fetch. One of the chat is asked for each time: the chat does not say when a file
/// changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub kind: Kind,
    pub key: String,
    /// As Teams names it.
    pub name: String,
    /// Of the order: the version Teams has. Of the chat: the version that is here, if any.
    pub mark: String,
    at: String,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub fetch: Vec<Want>,
    /// No longer on Teams.
    pub drop: Vec<Kept>,
}

/// Whether `name` can only be a file of the order's folder or of its chat folder.
fn inside(name: &str) -> bool {
    let file = name.strip_prefix("tep-chat/").unwrap_or(name);
    file == file_name(file)
}

fn ledger(folder: &Path) -> Vec<Kept> {
    // The AI can write in this folder: a name it changed leads nowhere else.
    fs::read(folder.join(COPY_DIR).join(LEDGER))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<Kept>>(&b).ok())
        .map(|l| l.into_iter().filter(|k| inside(&k.name)).collect())
        .unwrap_or_default()
}

fn write_ledger(folder: &Path, all: &[Kept]) -> io::Result<()> {
    write(
        &folder.join(COPY_DIR).join(LEDGER),
        &serde_json::to_vec(all)?,
    )
}

/// `text` as the name of one file on Windows.
fn file_name(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = kept.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "tep".into();
    }
    let lower = name.to_lowercase();
    let stem = lower.split('.').next().unwrap_or_default().trim_end();
    let device = matches!(stem, "con" | "prn" | "aux" | "nul")
        || (stem.strip_prefix("com").or(stem.strip_prefix("lpt")))
            .is_some_and(|n| n.chars().count() == 1 && n != "0");
    if device || lower == COPY_DIR || lower == CHAT_DIR {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

/// `name`, with a number when another file has it already.
fn free(name: &str, taken: &BTreeSet<String>) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    std::iter::once(name.to_owned())
        .chain((2..).map(|n| format!("{stem} ({n}){ext}")))
        .find(|n| !taken.contains(&n.to_lowercase()))
        .unwrap_or_default()
}

/// The version of a file of the order as `tep-ds` tells it, the same as the plugin's `dau`.
pub fn order_mark(size: u64, time: &str) -> String {
    format!("{size}|{time}")
}

/// What to fetch and what to drop so the folder is as Teams is. A part that was not read
/// (`None`) changes nothing.
pub fn plan(folder: &Path, files: Option<&Value>, chat: Option<&Value>) -> Plan {
    let kept = ledger(folder);
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    // (kind, key, name, mark on Teams when it is known, too big)
    let mut listed: Vec<(Kind, String, String, Option<String>, bool)> = Vec::new();
    for f in files
        .and_then(|v| v["tep"].as_array())
        .into_iter()
        .flatten()
    {
        let size = f["kich_thuoc"].as_u64().unwrap_or_default();
        let mark = order_mark(size, f["thoi_gian"].as_str().unwrap_or_default());
        listed.push((
            Kind::Order,
            text(f, "duong_dan"),
            text(f, "ten"),
            Some(mark),
            size > MAX_KEPT,
        ));
    }
    let threads = chat.and_then(|v| v["chuoi"].as_array());
    let sent = (threads.into_iter().flatten())
        .filter_map(|t| t["tin"].as_array())
        .flatten()
        .filter_map(|m| m["tep"].as_array())
        .flatten();
    for f in sent {
        listed.push((Kind::Chat, text(f, "url"), text(f, "ten"), None, false));
    }
    let mut seen = BTreeSet::new();
    listed.retain(|l| !l.1.is_empty() && seen.insert((l.0, l.1.clone())));

    let mut taken: BTreeSet<String> = kept.iter().map(|k| k.name.to_lowercase()).collect();
    let mut out = Plan::default();
    for (kind, key, name, now, big) in listed {
        let here = kept.iter().find(|k| k.kind == kind && k.key == key);
        let have = here
            .filter(|k| folder.join(&k.name).is_file())
            .map(|k| k.mark.clone());
        if big || now.is_some() && now == have {
            continue;
        }
        let at = here.map_or_else(
            || {
                let file = file_name(&name);
                let at = match kind {
                    Kind::Order => file,
                    Kind::Chat => format!("{CHAT_DIR}/{file}"),
                };
                free(&at, &taken)
            },
            |k| k.name.clone(),
        );
        taken.insert(at.to_lowercase());
        out.fetch.push(Want {
            kind,
            key,
            name,
            mark: now.or(have).unwrap_or_default(),
            at,
        });
    }
    let whole = |kind| match kind {
        Kind::Order => files.is_some_and(|v| v["tep"].is_array()),
        // A thread that could not be read says nothing of its files.
        Kind::Chat => threads.is_some_and(|t| t.iter().all(|t| t["loi"].is_null())),
    };
    out.drop = kept
        .into_iter()
        .filter(|k| whole(k.kind) && !seen.contains(&(k.kind, k.key.clone())))
        .collect();
    out
}

/// Where a wanted file goes.
pub fn target(folder: &Path, want: &Want) -> PathBuf {
    want.at.split('/').fold(folder.to_owned(), |p, n| p.join(n))
}

/// A wanted file is here, as version `mark`. `new`: its bytes are not the ones that were here.
pub fn fetched(
    folder: &Path,
    want: &Want,
    mark: &str,
    size: u64,
    at: u64,
    new: bool,
) -> io::Result<()> {
    let _one = writing();
    let mut all = ledger(folder);
    let old = all
        .iter()
        .position(|k| k.kind == want.kind && k.key == want.key)
        .map(|i| all.remove(i));
    all.push(Kept {
        kind: want.kind,
        key: want.key.clone(),
        name: want.at.clone(),
        mark: mark.to_owned(),
        size,
        at,
        told: !new && old.is_none_or(|k| k.told),
    });
    write_ledger(folder, &all)
}

/// A file that is no longer on Teams was put away.
pub fn dropped(folder: &Path, gone: &Kept) -> io::Result<()> {
    let _one = writing();
    let mut all = ledger(folder);
    all.retain(|k| k.kind != gone.kind || k.key != gone.key);
    write_ledger(folder, &all)
}

/// The file on this computer, when it is version `mark`; any version without one.
pub fn local_file(folder: &Path, kind: Kind, key: &str, mark: Option<&str>) -> Option<PathBuf> {
    let k = ledger(folder)
        .into_iter()
        .find(|k| k.kind == kind && k.key == key)?;
    let path = k.name.split('/').fold(folder.to_owned(), |p, n| p.join(n));
    (mark.is_none_or(|m| m == k.mark) && path.is_file()).then_some(path)
}

/// The file on this computer that the kept list calls `key`, when it is the version of that list.
pub fn listed_file(folder: &Path, account: &str, key: &str) -> Option<PathBuf> {
    let list = load_part(folder, Part::Files, account)?.data;
    let f = (list["tep"].as_array()?.iter()).find(|f| f["duong_dan"] == key)?;
    let mark = order_mark(
        f["kich_thuoc"].as_u64().unwrap_or_default(),
        f["thoi_gian"].as_str().unwrap_or_default(),
    );
    local_file(folder, Kind::Order, key, Some(&mark))
}

/// The files of the order that are here in an older version than the kept list has, or no longer
/// in it.
pub fn waiting(folder: &Path, account: &str) -> Vec<String> {
    let Some(list) = load_part(folder, Part::Files, account) else {
        return Vec::new();
    };
    let plan = plan(folder, Some(&list.data), None);
    let newer = (plan.fetch.iter())
        .filter(|w| target(folder, w).is_file())
        .map(|w| w.name.clone());
    newer.chain(plan.drop.into_iter().map(|k| k.name)).collect()
}

/// Whether `name` is a file of the order that this app fetched.
pub fn is_fetched(folder: &Path, name: &str) -> bool {
    (ledger(folder).iter())
        .any(|k| k.kind == Kind::Order && k.name.to_lowercase() == name.to_lowercase())
}

/// How the file `name` of `size` bytes, just read from Teams, takes the place of the one this app
/// fetched before. `None`: that one is this version already, and stays also when somebody worked
/// on it.
pub fn newer(folder: &Path, name: &str, size: u64) -> Option<Want> {
    let old = (ledger(folder).into_iter())
        .find(|k| k.kind == Kind::Order && k.name.to_lowercase() == name.to_lowercase())?;
    let start = order_mark(size, "");
    let list = read_copy(&Part::Files.file(folder));
    let next = (list.iter())
        .flat_map(|l| plan(folder, Some(&l.data), None).fetch)
        .find(|w| w.key == old.key && w.mark.starts_with(&start));
    if next.is_none() && list.is_some() && old.mark.starts_with(&start) {
        return None;
    }
    // Without a time the 60 second look finds out which version it is.
    Some(next.unwrap_or(Want {
        kind: Kind::Order,
        key: old.key,
        name: name.to_owned(),
        mark: start,
        at: old.name,
    }))
}

/// Copies the file that is where `want` goes, when this app did not fetch it: what comes from
/// Teams takes its place, and nobody has the old bytes then.
pub fn set_aside(folder: &Path, want: &Want) -> io::Result<Option<PathBuf>> {
    let at = target(folder, want);
    let known = ledger(folder).iter().any(|k| k.name == want.at);
    if known || !at.is_file() {
        return Ok(None);
    }
    let dir = folder.join(COPY_DIR).join("cu");
    fs::create_dir_all(&dir)?;
    let aside = dir.join(at.file_name().unwrap_or_default());
    fs::copy(&at, &aside)?;
    Ok(Some(aside))
}

/// The names of the files that came since this was last asked.
pub fn take_untold(folder: &Path) -> Vec<String> {
    let _one = writing();
    let mut all = ledger(folder);
    let mut names = Vec::new();
    for k in all.iter_mut().filter(|k| !k.told) {
        k.told = true;
        names.push(k.name.clone());
    }
    if !names.is_empty() && write_ledger(folder, &all).is_err() {
        // Told again next time, which is better than never.
        return names;
    }
    names.sort();
    names
}

/// Removes the text and pictures of every account that is not one of `keep`.
pub fn forget(folder: &Path, keep: &[String]) {
    let _one = writing();
    for part in Part::ALL {
        let path = part.file(folder);
        let theirs =
            read_copy(&path).is_some_and(|c| keep.iter().any(|k| k == account_of(&c.data)));
        if !theirs && path.exists() {
            let _ = fs::remove_file(&path);
            if part == Part::Chat {
                let _ = fs::remove_dir_all(pictures_dir(folder));
            }
        }
    }
}

// Lists.

/// Where the list of `source` as `view` shows it is kept.
pub fn view_file(data_dir: &Path, plugin: &str, source: &str, view: &str) -> PathBuf {
    views_dir(data_dir, plugin)
        .join(safe_part(source))
        .join(format!("{}.json", safe_part(view)))
}

/// The source and view an answer of the Orders tab is kept as: only a view as it is saved, not a
/// search, a tag, a filter of the moment or a later page (A7.3).
pub fn view_of(stdin: &Value, body: &TabBody) -> Option<(String, String)> {
    let TabBody::Orders(o) = body else {
        return None;
    };
    let more = ["tim", "tag", "con_tro", "ids", "gia_tri_cot"];
    if more.iter().any(|k| !stdin["truy_van"][*k].is_null()) {
        return None;
    }
    let own = o.views.iter().find(|v| v.name == o.view);
    let as_saved = own.map_or(o.applied.is_empty(), |v| v.query == o.applied);
    as_saved.then(|| (o.source.clone(), o.view.clone()))
}

pub(crate) fn views_dir(data_dir: &Path, plugin: &str) -> PathBuf {
    data_dir
        .join("don")
        .join(safe_part(plugin))
        .join("_danh-sach")
}
