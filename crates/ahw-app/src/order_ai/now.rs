//! The orders whose sessions run or wait now, and how far each is (G20 spec 6b).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use ahw_core::assistant::session::Sessions;
use ahw_core::donai::board::State;
use ahw_core::donai::inbox::{Delivery, Inbox, Job};
use ahw_core::donai::order::{OrderRef, chat_of};
use ahw_core::donai::status::{self, OrderRow, Waiting};

use super::hub::words_of;
use crate::quy_trinh::chay::{Phase, Spot, Task, Track};

/// A session that stopped for the user longer ago than this is no longer listed, as at the bell.
const OLD: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// What the sessions of the orders say now; `running` are the keys and codes of those in a turn
/// and whether a card waits, `line` the keys in line and the messages they wait with.
pub struct Looked<'a> {
    pub running: Vec<(String, String, bool)>,
    pub line: Vec<(String, Option<String>)>,
    /// Whether an order at rest, by its key, is over and leaves the list (G24 item 16).
    pub over: &'a dyn Fn(&str) -> bool,
}

pub struct Now {
    data_dir: PathBuf,
    /// By order: when its chat was last written to, and what it told then. A long chat is not
    /// read again at every look.
    read: Mutex<BTreeMap<String, (SystemTime, Option<Track>)>>,
}

impl Now {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            read: Mutex::default(),
        }
    }

    /// What the chat of an order tells; `None` as well when it is older than `OLD` and only that
    /// would list it.
    fn track(&self, order: &OrderRef, any_age: bool) -> Option<Track> {
        let chat = chat_of(&self.data_dir, order)?;
        let log = (Sessions::new(&order.chat_root(&self.data_dir)).open(&chat)).ok()?;
        let changed = log.changed()?;
        if !any_age && changed.elapsed().is_ok_and(|age| age > OLD) {
            return None;
        }
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        let key = order.key();
        if let Some((at, track)) = read.get(&key)
            && *at == changed
        {
            return track.clone();
        }
        let track = Track::of(&log.events().ok()?);
        read.insert(key, (changed, track.clone()));
        track
    }

    pub fn orders(&self, looked: Looked, now_ms: u64) -> Vec<Task> {
        let pending = Inbox::new(&self.data_dir).pending();
        let rows = status::rows(&self.data_dir, now_ms).unwrap_or_default();
        let row = |key: &str| rows.iter().find(|r| r.key == key);
        let mut all = Vec::new();
        let mut seen = BTreeSet::new();
        for (key, code, asks) in looked.running {
            let phase = match row(&key).and_then(asked) {
                Some(words) => Phase::Asks(words),
                None if asks => Phase::Asks("qt.wait_answer"),
                None => Phase::Runs,
            };
            let track = OrderRef::from_key(&key).and_then(|o| self.track(&o, true));
            if let Some(track) = track {
                let turn = if asks { "qt.lose_card" } else { "qt.lose_turn" };
                let send = row(&key).and_then(lost_send);
                all.push(Task {
                    lost: [turn].into_iter().chain(send).collect(),
                    ..Task::new(code, track, Spot::Order(key.clone()), phase)
                });
            }
            seen.insert(key);
        }
        // Those with a place in line, then what the inbox has not handed out yet.
        let mut line = looked.line;
        let mut left: Vec<&Delivery> = (pending.iter())
            .filter(|d| matches!(d.job, Job::Start | Job::Message) && !d.started)
            .collect();
        left.sort_by_key(|d| d.at_ms);
        for d in &left {
            let key = d.order.as_ref().map(OrderRef::key).unwrap_or_default();
            if key.is_empty() || !line.iter().any(|(k, _)| *k == key) {
                line.push((key, Some(d.text.clone())));
            }
        }
        let mut place = 0;
        for (key, text) in line {
            let given = (left.iter()).find(|d| match &d.order {
                Some(o) => o.key() == key,
                None => key.is_empty() && Some(&d.text) == text.as_ref(),
            });
            if !key.is_empty() && !seen.insert(key.clone()) {
                continue;
            }
            let text = given.map(|d| words_of(d)).or(text);
            let old = OrderRef::from_key(&key).and_then(|o| self.track(&o, true));
            let Some(track) = Track::told(old, &text.unwrap_or_default()) else {
                continue;
            };
            let code = (given.map(|d| d.code.clone()))
                .or_else(|| row(&key).map(|r| r.code.clone()))
                .unwrap_or_default();
            let later = given.map(|d| d.not_before_ms).filter(|at| *at > now_ms);
            place += usize::from(later.is_none());
            // A new message in line does not hide a send that waits for the user.
            let asks = (row(&key).filter(|r| r.waiting != Waiting::Question)).and_then(asked);
            let phase = match (asks, later) {
                (Some(words), _) => Phase::Asks(words),
                (_, Some(at)) => Phase::Later(at),
                _ => Phase::Queued(place),
            };
            let spot = if key.is_empty() {
                Spot::None
            } else {
                Spot::Order(key)
            };
            let send = row(&key_of(&spot)).and_then(lost_send);
            all.push(Task {
                lost: ["qt.lose_queued"].into_iter().chain(send).collect(),
                ..Task::new(code, track, spot, phase)
            });
        }
        for r in &rows {
            if seen.contains(&r.key) {
                continue;
            }
            let phase = match (asked(r), r.waiting, r.state) {
                (Some(words), ..) => Phase::Asks(words),
                (_, Waiting::Limit(at), _) => Phase::Later(at),
                (_, Waiting::Nothing, Some(State::Done)) => Phase::Ended,
                _ => continue,
            };
            // A card that waits is among those that run; this one was left by a closed app.
            let any_age = !matches!(phase, Phase::Ended | Phase::Asks("qt.wait_answer"));
            if !any_age && (looked.over)(&r.key) {
                continue;
            }
            if let Some(track) = self.track(&r.order, any_age) {
                all.push(Task {
                    lost: lost_send(r).into_iter().collect(),
                    ..Task::new(r.code.clone(), track, Spot::Order(r.key.clone()), phase)
                });
            }
        }
        all
    }

    /// Whether an order, by its key, has a session of a skill, whatever became of it; `all` are
    /// the listed ones.
    pub fn begun<'s>(&'s self, all: &[Task], now_ms: u64) -> impl Fn(&str, &str) -> bool + use<'s> {
        let pending = Inbox::new(&self.data_dir).pending();
        let rows = status::rows(&self.data_dir, now_ms).unwrap_or_default();
        let listed: BTreeSet<String> = (all.iter())
            .filter_map(|w| match &w.spot {
                Spot::Order(key) => Some(key.clone()),
                _ => None,
            })
            .collect();
        move |key, skill| {
            let given = |d: &Delivery| {
                d.order.as_ref().is_some_and(|o| o.key() == key)
                    && Track::told(None, &d.text).is_some_and(|t| t.skill == skill)
            };
            // It runs, but its files are still on the way: the chat tells nothing yet.
            let opens = |r: &OrderRow| {
                r.key == key && r.state == Some(State::Running) && !listed.contains(key)
            };
            pending.iter().any(given)
                || rows.iter().any(opens)
                || (OrderRef::from_key(key).and_then(|o| self.track(&o, true)))
                    .is_some_and(|t| t.skills.contains(skill))
        }
    }
}

/// What the row of an order says the user is asked for.
fn asked(row: &OrderRow) -> Option<&'static str> {
    match row.waiting {
        Waiting::Question => Some("qt.wait_answer"),
        Waiting::Approval => Some("qt.wait_send"),
        Waiting::Check => Some("qt.wait_check"),
        _ => None,
    }
}

fn key_of(spot: &Spot) -> String {
    match spot {
        Spot::Order(key) => key.clone(),
        _ => String::new(),
    }
}

/// The send that is lost when the order leaves the list.
fn lost_send(row: &OrderRow) -> Option<&'static str> {
    match row.waiting {
        Waiting::Approval => Some("qt.lose_send"),
        Waiting::Check => Some("qt.lose_check"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::assistant::session::SessionEvent as E;
    use ahw_core::donai::board::Board;
    use ahw_core::donai::inbox::Origin;
    use ahw_core::donai::order::ensure_chat;
    use ahw_core::donai::tools::outbox_dir;

    const NOW: u64 = 1_800_000_000_000;

    struct Rig {
        dir: tempfile::TempDir,
        board: Board,
        now: Now,
    }

    fn order(id: &str) -> OrderRef {
        OrderRef {
            plugin: "teams".into(),
            source: "S".into(),
            id: id.into(),
        }
    }

    impl Rig {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let at = outbox_dir(dir.path());
            std::fs::create_dir_all(&at).unwrap();
            Self {
                board: Board::open(&at.join("board.json")).unwrap(),
                now: Now::new(dir.path()),
                dir,
            }
        }

        fn says(&self, id: &str, words: &[&str]) {
            let chat = ensure_chat(self.dir.path(), &order(id)).unwrap();
            let log = Sessions::new(&order(id).chat_root(self.dir.path()))
                .open(&chat)
                .unwrap();
            log.append(&E::User {
                text: format!("/ohta-lamdon 13{id}"),
            })
            .unwrap();
            for w in words {
                log.append(&E::Assistant {
                    text: (*w).into(),
                    tokens_in: 0,
                    tokens_out: 0,
                    cost: 0.0,
                })
                .unwrap();
            }
        }

        fn gives(&self, id: Option<&str>, at_ms: u64, not_before_ms: u64) {
            let name = id.unwrap_or("viec");
            Inbox::new(self.dir.path())
                .push(Delivery {
                    id: format!("qt:{name}"),
                    job: Job::Start,
                    origin: Origin::Local,
                    order: id.map(order),
                    code: format!("13{name}"),
                    text: format!("/ohta-lamdon 13{name}"),
                    files: Vec::new(),
                    sender_id: String::new(),
                    at_ms,
                    not_before_ms,
                    started: false,
                })
                .unwrap();
        }

        fn look(&self, running: &[(&str, bool)]) -> Vec<(String, Phase)> {
            let looked = Looked {
                running: (running.iter())
                    .map(|(id, asks)| (order(id).key(), format!("13{id}"), *asks))
                    .collect(),
                line: (self.board.line().into_iter()).map(|k| (k, None)).collect(),
                over: &|_| false,
            };
            (self.now.orders(looked, NOW).into_iter())
                .map(|w| (w.live.name, w.phase))
                .collect()
        }
    }

    #[test]
    fn wf_104_each_order_is_listed_once_by_what_it_waits_for() {
        let r = Rig::new();
        r.says("1", &["▶ Bước 1", "▶ Bước 4"]);
        r.says("2", &[]);
        r.says("3", &["▶ Bước 2"]);
        for (id, state) in [
            ("1", State::Running),
            ("2", State::Running),
            ("3", State::Done),
            ("5", State::Queued),
            ("4", State::Queued),
        ] {
            r.board.set(&order(id).key(), state).unwrap();
        }
        // In line, given but not handed out, a job of no order, and one held by the limit.
        r.gives(Some("4"), 1, 0);
        r.gives(Some("5"), 2, 0);
        r.gives(Some("6"), 3, 0);
        r.gives(None, 4, 0);
        r.gives(Some("7"), 5, NOW + 1);
        let all = r.look(&[("1", false), ("2", true)]);
        let phase = |name: &str| {
            let mut found = all.iter().filter(|w| w.0 == name);
            let one = found.next().map(|w| w.1.clone());
            assert!(found.next().is_none(), "{name} twice");
            one
        };
        assert_eq!(phase("131"), Some(Phase::Runs));
        assert_eq!(phase("132"), Some(Phase::Asks("qt.wait_answer")));
        // Its code is not known here, so its id stands for it.
        assert_eq!(phase("3"), Some(Phase::Ended));
        assert_eq!(phase("135"), Some(Phase::Queued(1)));
        assert_eq!(phase("134"), Some(Phase::Queued(2)));
        assert_eq!(phase("136"), Some(Phase::Queued(3)));
        assert_eq!(phase("13viec"), Some(Phase::Queued(4)));
        assert_eq!(phase("137"), Some(Phase::Later(NOW + 1)));
        assert_eq!(all.len(), 8);
    }

    #[test]
    fn wf_113_an_order_held_by_the_limit_takes_no_place_in_line() {
        let r = Rig::new();
        r.gives(Some("7"), 1, NOW + 1);
        r.gives(None, 2, 0);
        let all = r.look(&[]);
        assert!(all.contains(&("13viec".into(), Phase::Queued(1))));
    }

    #[test]
    fn wf_114_a_session_that_ended_or_only_opens_still_counts_as_begun() {
        let r = Rig::new();
        r.says("1", &["▶ Bước 9"]);
        r.board.set(&order("1").key(), State::Stopped).unwrap();
        r.board.set(&order("2").key(), State::Running).unwrap();
        r.gives(Some("3"), 1, 0);
        assert!(r.look(&[]).iter().all(|w| w.0 != "131"), "not listed");
        let begun = r.now.begun(&[], NOW);
        let of = |id: &str, skill: &str| begun(&order(id).key(), skill);
        assert!(of("1", "ohta-lamdon") && of("2", "ohta-lamdon") && of("3", "ohta-lamdon"));
        assert!(!of("1", "ohta-check") && !of("3", "ohta-check") && !of("4", "ohta-lamdon"));
    }

    #[test]
    fn wf_105_a_chat_that_goes_on_is_read_again() {
        let r = Rig::new();
        r.says("1", &["▶ Bước 1"]);
        let step = || {
            let looked = Looked {
                running: vec![(order("1").key(), "131".into(), false)],
                line: Vec::new(),
                over: &|_| false,
            };
            r.now.orders(looked, NOW)[0].live.at.step
        };
        assert_eq!((step(), step()), (Some(1), Some(1)));
        // A file system may tell no times closer than this.
        std::thread::sleep(Duration::from_millis(30));
        r.says("1", &["▶ Bước 2"]);
        assert_eq!(step(), Some(2));
    }

    #[test]
    fn g24_04_only_what_is_left_at_rest_is_looked_up_as_over() {
        let r = Rig::new();
        for id in ["1", "2", "3", "4"] {
            r.says(id, &["▶ Bước 2"]);
        }
        for (id, state) in [
            ("1", State::Done),
            ("2", State::Waiting),
            ("3", State::Queued),
            ("4", State::Waiting),
        ] {
            r.board.set(&order(id).key(), state).unwrap();
        }
        r.gives(Some("5"), 1, NOW + 1);
        let looked = |over| Looked {
            // A card of this one can still be answered.
            running: vec![(order("4").key(), "134".into(), true)],
            line: (r.board.line().into_iter()).map(|k| (k, None)).collect(),
            over,
        };
        let asked = std::cell::RefCell::new(Vec::new());
        let over = |key: &str| {
            asked.borrow_mut().push(key.to_owned());
            true
        };
        let left = r.now.orders(looked(&over), NOW);
        assert_eq!(asked.take(), [order("1").key(), order("2").key()]);
        let spots: Vec<&Spot> = left.iter().map(|w| &w.spot).collect();
        let spot = |id: &str| Spot::Order(order(id).key());
        assert_eq!(spots, [&spot("4"), &spot("3"), &spot("5")]);
        let lost: Vec<_> = left.iter().map(|w| w.lost.clone()).collect();
        assert_eq!(
            lost,
            [
                vec!["qt.lose_card"],
                vec!["qt.lose_queued"],
                vec!["qt.lose_queued"]
            ]
        );
        // Lists not read, or an order still in work: all stay, and nothing hangs on the first two.
        let all = r.now.orders(looked(&|_| false), NOW);
        assert_eq!(all.len(), 5);
        assert!(all[3].lost.is_empty() && all[4].lost.is_empty());
    }
}
