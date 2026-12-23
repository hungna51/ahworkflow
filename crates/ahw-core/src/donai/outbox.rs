//! The only place that sends for the AI. Every send is written to `outbox.json` before it
//! is made, so the same thing is never sent twice, also across a restart.
//!
//! `outbox.lock` is held around every read and change of the file (never during a send), and
//! a send in flight holds a lock of its own: a record left `sending` with no holder was cut
//! off and its result is unknown.

use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Permit, Rules, SendKind, Verdict, difficulty, gate, lock_file, locked};
use crate::store::write_atomic;

const FILE: &str = "outbox.json";
/// Says that `outbox.json` was made here: with this and no file, what was sent is lost.
const MARK: &str = "outbox.created";
/// The copies of the files of the drafts.
const COPIES: &str = "outbox-files";

/// Something to send.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub order: String,
    pub kind: SendKind,
    pub text: String,
    /// Who is tagged.
    pub tags: Vec<String>,
    pub files: Vec<PathBuf>,
    /// The columns of the order that change with the send.
    pub columns: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// It may or may not have arrived.
    Unknown(String),
    /// It did not arrive.
    Refused(String),
}

/// Teams as the outbox needs it.
pub trait Sender {
    /// The text of the difficulty column of `order`, read now.
    fn difficulty(&self, order: &str) -> Result<String, String>;
    fn send(&self, permit: &Permit, draft: &Draft) -> Result<(), SendError>;
    /// Whether the thread of the order has this draft since `since_ms`.
    fn was_sent(&self, draft: &Draft, since_ms: u64) -> Result<bool, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// This very thing was sent before; nothing was done.
    AlreadySent,
    /// Waits for the PO; the id of the card.
    Waiting(String),
    /// Another call is sending it now.
    InProgress(String),
    /// Nobody knows whether it arrived; only a person sends it again.
    Unknown(String),
    /// Refused; it may be tried again.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Waiting,
    Sending,
    Sent,
    Failed,
    Unknown,
    Rejected,
}

/// One line of the status table and, while it waits, the card to approve. The fields of its
/// [`Draft`] are read through it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    /// When it was made, or last tried.
    pub at_ms: u64,
    pub status: Status,
    /// Sent by the gate without a person.
    pub auto: bool,
    /// The difficulty read at the last try.
    pub level: u8,
    /// Set while an earlier try may have arrived: since when to look for it.
    pub unsure_ms: Option<u64>,
    pub draft: Draft,
}

impl Deref for Record {
    type Target = Draft;
    fn deref(&self) -> &Draft {
        &self.draft
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    records: Vec<Record>,
}

impl Data {
    fn find(&mut self, id: &str) -> Option<&mut Record> {
        self.records.iter_mut().find(|r| r.id == id)
    }

    /// Whether another send of the order and kind of `draft` may have arrived. Turning its
    /// card down does not settle that; only a send that arrived after it does.
    fn unsettled(&self, id: &str, draft: &Draft) -> bool {
        let same = |r: &&Record| r.order.trim() == draft.order.trim() && r.kind == draft.kind;
        let sent = (self.records.iter().filter(same))
            .filter(|r| r.status == Status::Sent)
            .map(|r| r.at_ms)
            .max();
        self.records.iter().filter(same).any(|r| {
            r.id != id
                && r.unsure_ms.is_some()
                && (r.status != Status::Rejected || sent.is_none_or(|at| at <= r.at_ms))
        })
    }
}

impl Data {
    /// Whether the order was handed in by another send than `id`.
    fn handed_in(&self, id: &str, draft: &Draft) -> bool {
        draft.kind == SendKind::Submit
            && self.records.iter().any(|r| {
                r.id != id
                    && r.order.trim() == draft.order.trim()
                    && r.kind == SendKind::Submit
                    && r.status == Status::Sent
            })
    }

    /// Turns down the cards that the newer one of `id` leaves behind, so none of them is
    /// approved on top of it: those waiting or refused of its kind (two questions are two
    /// things, so not those), and every one of the order once it is handed in. A send that
    /// may have arrived stays for a person to look at.
    fn supersede(&mut self, id: &str) {
        let Some(new) = self.records.iter().find(|r| r.id == id) else {
            return;
        };
        let (order, kind) = (new.order.trim().to_owned(), new.kind);
        let handed_in = kind == SendKind::Submit && new.status == Status::Sent;
        for r in &mut self.records {
            let old = r.id != id
                && r.order.trim() == order
                && matches!(r.status, Status::Waiting | Status::Failed);
            if old && (handed_in || (r.kind == kind && kind != SendKind::Question)) {
                r.status = Status::Rejected;
            }
        }
    }
}

/// The copies made for a draft, removed unless a record keeps them.
struct Staged(Option<PathBuf>);

impl Staged {
    fn keep(&mut self) {
        self.0 = None;
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if let Some(dir) = &self.0 {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

pub struct Outbox {
    dir: PathBuf,
    /// What [`Outbox::records`] answers when the file cannot be read.
    last: Mutex<Vec<Record>>,
}

/// The id of a draft: the same order, kind, text, tags, columns and contents of the files
/// give the same one. File names and the order of files and tags do not count.
fn key(draft: &Draft) -> Result<String, String> {
    let mut files = Vec::new();
    for path in &draft.files {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        files.push(hex(&Sha256::digest(bytes)));
    }
    files.sort();
    let mut tags: Vec<&str> = draft.tags.iter().map(|t| t.trim()).collect();
    tags.sort_unstable();
    let text = draft.text.replace("\r\n", "\n");
    let parts = (
        draft.order.trim(),
        draft.kind,
        text.trim(),
        tags,
        &draft.columns,
        files,
    );
    let bytes = serde_json::to_vec(&parts).map_err(|e| e.to_string())?;
    Ok(hex(&Sha256::digest(bytes)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn level_of(teams: &dyn Sender, order: &str) -> u8 {
    teams
        .difficulty(order)
        .map_or(super::STRICTEST, |t| difficulty(&t))
}

impl Outbox {
    /// Fails when the file is damaged or gone: an empty one would forget what was sent.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let out = Self {
            dir: dir.to_owned(),
            last: Mutex::default(),
        };
        {
            let _lock = out.lock()?;
            let file = dir.join(FILE);
            let mark = dir.join(MARK);
            if !file.exists() {
                if mark.exists() {
                    return Err(out.gone());
                }
                out.save(&Data::default())?;
            }
            if !mark.exists() {
                write_atomic(&mark, b"").map_err(|e| format!("{}: {e}", mark.display()))?;
            }
            out.load()?;
        }
        Ok(out)
    }

    fn gone(&self) -> String {
        format!(
            "{} đã mất: không biết đơn nào đã gửi, nên không gửi gì",
            self.dir.join(FILE).display()
        )
    }

    /// Held until dropped; shared by every thread, `Outbox` and process on this folder.
    fn lock(&self) -> Result<File, String> {
        locked(&self.dir.join("outbox.lock"))
    }

    /// The draft with its files copied into the outbox folder, under their own names: what is
    /// shown, hashed and sent is the copy, whatever happens to the original.
    fn stage(&self, draft: &Draft) -> Result<(Draft, Staged), String> {
        let mut copy = draft.clone();
        if draft.files.is_empty() {
            return Ok((copy, Staged(None)));
        }
        let dir = self
            .dir
            .join(COPIES)
            .join(ulid::Ulid::generate().to_string());
        let staged = Staged(Some(dir.clone()));
        for (i, (from, to)) in draft.files.iter().zip(&mut copy.files).enumerate() {
            let name = from
                .file_name()
                .ok_or_else(|| format!("{}: không phải tệp", from.display()))?;
            let folder = dir.join(i.to_string());
            *to = folder.join(name);
            fs::create_dir_all(&folder)
                .and_then(|()| fs::copy(from, &*to))
                .map_err(|e| format!("{}: {e}", from.display()))?;
        }
        Ok((copy, staged))
    }

    /// Removes the copies of a draft no record holds any more.
    fn discard(&self, files: &[PathBuf]) {
        let copies = self.dir.join(COPIES);
        let folder = files
            .first()
            .and_then(|f| f.parent())
            .and_then(Path::parent);
        if let Some(folder) = folder.filter(|f| f.parent() == Some(copies.as_path())) {
            let _ = fs::remove_dir_all(folder);
        }
    }

    /// The lock of the send of `id`; `None` while someone holds it.
    fn claim(&self, id: &str) -> Result<Option<File>, String> {
        let path = self.dir.join("outbox-sending").join(format!("{id}.lock"));
        let file = lock_file(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Reads the file (the lock is held) and turns the sends that were cut off to unknown.
    fn load(&self) -> Result<Data, String> {
        let path = self.dir.join(FILE);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(self.gone()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut data: Data = serde_json::from_slice(&bytes)
            .map_err(|e| format!("{} bị hỏng: {e}", path.display()))?;
        let mut cut = false;
        for r in &mut data.records {
            if r.status == Status::Sending && self.claim(&r.id)?.is_some() {
                r.status = Status::Unknown;
                r.unsure_ms = r.unsure_ms.or(Some(r.at_ms));
                cut = true;
            }
        }
        if cut {
            self.save(&data)?;
        }
        self.remember(&data);
        Ok(data)
    }

    fn remember(&self, data: &Data) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = data.records.clone();
    }

    fn save(&self, data: &Data) -> Result<(), String> {
        let path = self.dir.join(FILE);
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        write_atomic(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        self.remember(data);
        Ok(())
    }

    pub fn records(&self) -> Vec<Record> {
        // A failed read is reported by the next submit or approve.
        let _ = self.lock().and_then(|_lock| self.load());
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The AI asks to send `draft`: it goes now or waits for the PO, as the gate says.
    pub fn submit(
        &self,
        draft: &Draft,
        teams: &dyn Sender,
        auto_on: bool,
        rules: &Rules,
        now_ms: u64,
    ) -> Result<Outcome, String> {
        let (draft, mut staged) = self.stage(draft)?;
        let id = key(&draft)?;
        let level = level_of(teams, &draft.order);
        let mut verdict = gate(draft.kind, level, auto_on, rules);
        // Looked for in the thread before the lock, so a slow read holds nobody up.
        let unsure = {
            let _lock = self.lock()?;
            let mut data = self.load()?;
            data.find(&id)
                .filter(|r| !matches!(r.status, Status::Sending | Status::Sent))
                .and_then(|r| r.unsure_ms)
        };
        let found = unsure.map(|since| teams.was_sent(&draft, since));

        let lock = self.lock()?;
        let mut data = self.load()?;
        // Another send of this order whose end is not known: a person looks first.
        // And an order handed in is not handed in again on its own.
        if data.unsettled(&id, &draft) || data.handed_in(&id, &draft) {
            verdict = Verdict::Approve;
        }
        let mut record = Record {
            id: id.clone(),
            at_ms: now_ms,
            status: Status::Waiting,
            auto: false,
            level,
            unsure_ms: None,
            draft: draft.clone(),
        };
        let mut replaced = Vec::new();
        if let Some(old) = data.find(&id) {
            match old.status {
                Status::Sent => return Ok(Outcome::AlreadySent),
                Status::Sending => return Ok(Outcome::InProgress(id)),
                _ => {}
            }
            if matches!(found, Some(Ok(true))) {
                old.status = Status::Sent;
                old.unsure_ms = None;
                data.supersede(&id);
                self.save(&data)?;
                return Ok(Outcome::AlreadySent);
            }
            match old.status {
                Status::Unknown => return Ok(Outcome::Unknown(id)),
                Status::Waiting => {
                    // The same content, perhaps under other file names.
                    let before = std::mem::replace(&mut old.draft, draft);
                    self.save(&data)?;
                    staged.keep();
                    self.discard(&before.files);
                    return Ok(Outcome::Waiting(id));
                }
                // What the PO turned down never goes on its own.
                Status::Rejected => verdict = Verdict::Approve,
                _ => {}
            }
            record.unsure_ms = old.unsure_ms;
            replaced.clone_from(&old.draft.files);
        }
        data.records.retain(|r| r.id != id);
        let wait = verdict == Verdict::Approve || record.unsure_ms.is_some();
        record.auto = !wait;
        data.records.push(record);
        staged.keep();
        self.discard(&replaced);
        if wait {
            data.supersede(&id);
            self.save(&data)?;
            return Ok(Outcome::Waiting(id));
        }
        self.send(lock, data, &id, teams, now_ms)
    }

    /// The PO presses Send: it goes, whatever the difficulty.
    pub fn approve(&self, id: &str, teams: &dyn Sender, now_ms: u64) -> Result<Outcome, String> {
        let missing = || "không còn thẻ này".to_owned();
        let seen = {
            let _lock = self.lock()?;
            self.load()?.find(id).cloned().ok_or_else(missing)?
        };
        match seen.status {
            Status::Sent => return Ok(Outcome::AlreadySent),
            Status::Sending => return Ok(Outcome::InProgress(id.to_owned())),
            Status::Rejected => return Err("thẻ này đã bị từ chối".into()),
            _ => {}
        }
        if key(&seen.draft)? != seen.id {
            return Err("tệp đã đổi từ khi tạo thẻ: từ chối thẻ này và gửi lại".into());
        }
        let level = level_of(teams, &seen.order);
        let found = match seen.unsure_ms {
            Some(since) => teams
                .was_sent(&seen.draft, since)
                .map_err(|e| format!("không đọc được luồng tin nên chưa gửi lại: {e}"))?,
            None => false,
        };

        let lock = self.lock()?;
        let mut data = self.load()?;
        let record = data.find(id).ok_or_else(missing)?;
        match record.status {
            Status::Sent => return Ok(Outcome::AlreadySent),
            Status::Sending => return Ok(Outcome::InProgress(id.to_owned())),
            Status::Rejected => return Err("thẻ này đã bị từ chối".into()),
            _ => {}
        }
        // Someone else tried it in between: what was looked up is out of date.
        if record.at_ms != seen.at_ms || record.unsure_ms != seen.unsure_ms {
            return Err("thẻ vừa đổi, xem lại rồi bấm lại".into());
        }
        if found {
            record.status = Status::Sent;
            record.unsure_ms = None;
            data.supersede(id);
            self.save(&data)?;
            return Ok(Outcome::AlreadySent);
        }
        record.auto = false;
        record.level = level;
        self.send(lock, data, id, teams, now_ms)
    }

    /// The PO turns the card down.
    pub fn reject(&self, id: &str) -> Result<(), String> {
        let _lock = self.lock()?;
        let mut data = self.load()?;
        let record = data.find(id).ok_or("không còn thẻ này")?;
        if matches!(record.status, Status::Sent | Status::Sending) {
            return Err("đã gửi hoặc đang gửi, không từ chối được".into());
        }
        record.status = Status::Rejected;
        self.save(&data)
    }

    /// Writes `sending`, sends, writes what came of it. The only call of [`Sender::send`].
    fn send(
        &self,
        lock: File,
        mut data: Data,
        id: &str,
        teams: &dyn Sender,
        now_ms: u64,
    ) -> Result<Outcome, String> {
        let Some(_claim) = self.claim(id)? else {
            return Ok(Outcome::InProgress(id.to_owned()));
        };
        let record = data.find(id).ok_or("không còn thẻ này")?;
        // An earlier try may have arrived: a refusal of this one says nothing about that one.
        let was_unsure = record.unsure_ms.is_some();
        let since = record.unsure_ms.unwrap_or(now_ms);
        record.status = Status::Sending;
        record.at_ms = now_ms;
        record.unsure_ms = Some(since);
        let draft = record.draft.clone();
        self.save(&data)?;
        drop(lock);

        let (status, outcome) = match teams.send(&Permit(()), &draft) {
            Ok(()) => (Status::Sent, Outcome::Sent),
            Err(SendError::Refused(why)) => (Status::Failed, Outcome::Failed(why)),
            Err(SendError::Unknown(_)) => {
                if matches!(teams.was_sent(&draft, since), Ok(true)) {
                    (Status::Sent, Outcome::Sent)
                } else {
                    (Status::Unknown, Outcome::Unknown(id.to_owned()))
                }
            }
        };

        let _lock = self.lock()?;
        let mut data = self.load()?;
        let record = data.find(id).ok_or("không còn thẻ này")?;
        if status == Status::Sent || (status == Status::Failed && !was_unsure) {
            record.unsure_ms = None;
        }
        record.status = status;
        // Only what went out replaces the older cards here.
        if outcome == Outcome::Sent {
            data.supersede(id);
        }
        self.save(&data)?;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    #[derive(Default)]
    struct Teams {
        sent: AtomicUsize,
        unknown: bool,
        unreadable: bool,
        refused: bool,
        files: Mutex<Vec<String>>,
    }

    impl Sender for Teams {
        fn difficulty(&self, _order: &str) -> Result<String, String> {
            Ok("1".into())
        }

        fn send(&self, _permit: &Permit, draft: &Draft) -> Result<(), SendError> {
            for f in &draft.files {
                let text = std::fs::read_to_string(f).unwrap();
                self.files.lock().unwrap().push(text);
            }
            if self.refused {
                self.sent.fetch_add(1, Ordering::SeqCst);
                return Err(SendError::Refused("429".into()));
            }
            std::thread::sleep(Duration::from_millis(100));
            self.sent.fetch_add(1, Ordering::SeqCst);
            if self.unknown {
                return Err(SendError::Unknown("timeout".into()));
            }
            Ok(())
        }

        fn was_sent(&self, _draft: &Draft, _since_ms: u64) -> Result<bool, String> {
            if self.unreadable {
                return Err("offline".into());
            }
            Ok(false)
        }
    }

    fn draft(text: &str, files: &[&Path]) -> Draft {
        Draft {
            order: "7".into(),
            kind: SendKind::Check,
            text: text.into(),
            tags: vec![],
            files: files.iter().map(|p| p.to_path_buf()).collect(),
            columns: BTreeMap::new(),
        }
    }

    fn submit(out: &Outbox, d: &Draft, teams: &Teams) -> Result<Outcome, String> {
        out.submit(d, teams, true, &Rules::default(), 1)
    }

    #[test]
    fn two_threads_and_two_outboxes_send_a_draft_once() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::default();
        let d = draft("a", &[]);
        let start = Barrier::new(4);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    let out = Outbox::open(dir.path()).unwrap();
                    start.wait();
                    let got = submit(&out, &d, &teams).unwrap();
                    // Opening another one does not turn a send in flight into unknown.
                    assert!(
                        matches!(
                            got,
                            Outcome::Sent | Outcome::AlreadySent | Outcome::InProgress(_)
                        ),
                        "{got:?}"
                    );
                });
            }
        });
        assert_eq!(teams.sent.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn files_count_by_their_contents() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a.pdf"), dir.path().join("b.pdf"));
        std::fs::write(&a, "v1").unwrap();
        let teams = Teams::default();
        let out = Outbox::open(dir.path()).unwrap();
        assert_eq!(submit(&out, &draft("x", &[&a]), &teams), Ok(Outcome::Sent));
        std::fs::copy(&a, &b).unwrap();
        assert_eq!(
            submit(&out, &draft("x", &[&b]), &teams),
            Ok(Outcome::AlreadySent)
        );
        std::fs::write(&a, "v2").unwrap();
        assert_eq!(submit(&out, &draft("x", &[&a]), &teams), Ok(Outcome::Sent));
        assert!(submit(&out, &draft("x", &[Path::new("no-such-file")]), &teams).is_err());
    }

    #[test]
    fn after_an_unknown_send_a_reworded_one_waits() {
        let dir = tempfile::tempdir().unwrap();
        let mut teams = Teams {
            unknown: true,
            ..Teams::default()
        };
        let out = Outbox::open(dir.path()).unwrap();
        let Ok(Outcome::Unknown(id)) = submit(&out, &draft("a", &[]), &teams) else {
            panic!("unknown");
        };
        teams.unknown = false;
        assert!(matches!(
            submit(&out, &draft("a, reworded", &[]), &teams),
            Ok(Outcome::Waiting(_))
        ));
        // With the thread unreadable even the PO's press does not send it a second time.
        teams.unreadable = true;
        assert!(out.approve(&id, &teams, 2).is_err());
        // Turning the card down and asking again does not send it on its own either.
        out.reject(&id).unwrap();
        assert!(matches!(
            submit(&out, &draft("a", &[]), &teams),
            Ok(Outcome::Waiting(_))
        ));
        assert_eq!(teams.sent.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_damaged_or_lost_file_is_an_error_not_an_empty_outbox() {
        let dir = tempfile::tempdir().unwrap();
        let teams = Teams::default();
        let out = Outbox::open(dir.path()).unwrap();
        submit(&out, &draft("a", &[]), &teams).unwrap();
        std::fs::write(dir.path().join(FILE), "{").unwrap();
        assert!(Outbox::open(dir.path()).is_err());
        assert!(submit(&out, &draft("a", &[]), &teams).is_err());
        std::fs::remove_file(dir.path().join(FILE)).unwrap();
        assert!(Outbox::open(dir.path()).is_err());
        assert!(submit(&out, &draft("a", &[]), &teams).is_err());
        assert_eq!(out.records().len(), 1);
        assert_eq!(teams.sent.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn what_is_sent_is_what_the_card_showed() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.pdf");
        std::fs::write(&a, "v1").unwrap();
        let teams = Teams::default();
        let out = Outbox::open(&dir.path().join("out")).unwrap();
        let got = out.submit(&draft("x", &[&a]), &teams, false, &Rules::default(), 1);
        let Ok(Outcome::Waiting(id)) = got else {
            panic!("{got:?}");
        };
        std::fs::write(&a, "v2").unwrap();
        let shown = out.records()[0].files[0].clone();
        assert_eq!(shown.file_name(), a.file_name());
        assert_ne!(shown, a);
        assert_eq!(out.approve(&id, &teams, 2), Ok(Outcome::Sent));
        assert_eq!(*teams.files.lock().unwrap(), ["v1"]);
    }

    #[test]
    fn a_copy_changed_after_the_card_was_made_is_not_sent() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.pdf");
        std::fs::write(&a, "v1").unwrap();
        let teams = Teams::default();
        let out = Outbox::open(&dir.path().join("out")).unwrap();
        let got = out.submit(&draft("x", &[&a]), &teams, false, &Rules::default(), 1);
        let Ok(Outcome::Waiting(id)) = got else {
            panic!("{got:?}");
        };
        std::fs::write(&out.records()[0].files[0], "v2").unwrap();
        assert!(out.approve(&id, &teams, 2).is_err());
        assert_eq!(teams.sent.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_refusal_after_an_unknown_result_does_not_free_the_ai_to_send() {
        let dir = tempfile::tempdir().unwrap();
        let mut teams = Teams {
            unknown: true,
            ..Teams::default()
        };
        let out = Outbox::open(dir.path()).unwrap();
        let Ok(Outcome::Unknown(id)) = submit(&out, &draft("a", &[]), &teams) else {
            panic!("unknown");
        };
        teams.unknown = false;
        teams.refused = true;
        assert!(matches!(
            out.approve(&id, &teams, 2),
            Ok(Outcome::Failed(_))
        ));
        teams.refused = false;
        assert!(matches!(
            submit(&out, &draft("a", &[]), &teams),
            Ok(Outcome::Waiting(_))
        ));
        assert!(matches!(
            submit(&out, &draft("a.", &[]), &teams),
            Ok(Outcome::Waiting(_))
        ));
        assert_eq!(teams.sent.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_rejected_unknown_send_still_holds_the_order_until_a_later_one_arrived() {
        let dir = tempfile::tempdir().unwrap();
        let mut teams = Teams {
            unknown: true,
            ..Teams::default()
        };
        let out = Outbox::open(dir.path()).unwrap();
        let rules = Rules::default();
        let at = |text: &str, teams: &Teams, now| {
            out.submit(&draft(text, &[]), teams, true, &rules, now)
        };
        let Ok(Outcome::Unknown(id)) = at("a", &teams, 1) else {
            panic!("unknown");
        };
        teams.unknown = false;
        out.reject(&id).unwrap();
        let Ok(Outcome::Waiting(next)) = at("a.", &teams, 2) else {
            panic!("should wait");
        };
        assert_eq!(out.approve(&next, &teams, 3), Ok(Outcome::Sent));
        assert_eq!(at("b", &teams, 4), Ok(Outcome::Sent));
    }
}
