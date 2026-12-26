//! Taking an order off the list of those that run and wait (G24-03 and G24-04).

use std::collections::BTreeMap;
use std::path::Path;

use ahw_core::context::Context;
use ahw_core::donai::SendKind;
use ahw_core::donai::board::State;
use ahw_core::donai::inbox::{Delivery, Inbox, Job, Origin};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::outbox::{Draft, Outbox, Record, Status};
use ahw_core::donai::status::{self, Waiting};
use ahw_core::donai::tools::outbox_dir;

use super::hub::OrderAi;

fn order(id: &str) -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "S".into(),
        id: id.into(),
    }
}

fn work(id: &str, name: &str, not_before_ms: u64) -> Delivery {
    Delivery {
        id: name.into(),
        job: Job::Message,
        origin: Origin::Local,
        order: Some(order(id)),
        code: format!("13{id}"),
        text: "làm tiếp".into(),
        files: Vec::new(),
        sender_id: String::new(),
        at_ms: 1,
        not_before_ms,
        started: false,
    }
}

fn waits(dir: &Path) -> BTreeMap<String, Waiting> {
    (status::rows(dir, 10).unwrap().into_iter())
        .map(|r| (r.order.id, r.waiting))
        .collect()
}

/// Puts sends in the outbox, as the app wrote them.
fn send(dir: &Path, all: &[(&str, Status)]) {
    let record = |(id, status): &(&str, Status)| Record {
        id: format!("s{id}"),
        at_ms: 5,
        status: status.clone(),
        auto: false,
        level: 5,
        unsure_ms: None,
        draft: Draft {
            order: order(id).key(),
            kind: SendKind::Check,
            text: "Nhờ check".into(),
            tags: Vec::new(),
            files: Vec::new(),
            columns: BTreeMap::new(),
        },
    };
    let all: Vec<Record> = all.iter().map(record).collect();
    let text = serde_json::json!({ "records": all }).to_string();
    std::fs::write(outbox_dir(dir).join("outbox.json"), text).unwrap();
}

#[test]
fn g24_03_a_dropped_order_waits_for_nothing_and_stays_away_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let hub = OrderAi::new(dir, Context::default()).unwrap();
    let key = |id: &str| order(id).key();
    let set = |id: &str, state| hub.set_state(&key(id), state);
    // A question a closed app left, one that waits its turn, one held by the limit, a send that
    // waits for a yes, one that may have arrived, and one that stays.
    set("1", State::Waiting);
    set("2", State::Queued);
    set("4", State::Done);
    set("5", State::Done);
    set("6", State::Waiting);
    let inbox = Inbox::new(dir);
    inbox.push(work("2", "a", 0)).unwrap();
    inbox.push(work("3", "b", 99)).unwrap();
    inbox.push(work("6", "c", 0)).unwrap();
    send(dir, &[("4", Status::Waiting), ("5", Status::Unknown)]);
    let was = waits(dir);
    assert_eq!(was["1"], Waiting::Question);
    assert_eq!(was["3"], Waiting::Limit(99));
    assert_eq!((was["4"], was["5"]), (Waiting::Approval, Waiting::Check));
    for id in ["1", "2", "3", "4", "5"] {
        hub.drop_order(&key(id)).unwrap();
    }
    drop(hub);
    let hub = OrderAi::new(dir, Context::default()).unwrap();
    let now = waits(dir);
    for id in ["1", "2", "3", "4", "5"] {
        assert_eq!(now[id], Waiting::Stopped, "{id}");
    }
    assert_eq!(now["6"], Waiting::Question);
    let left: Vec<String> = inbox.pending().into_iter().map(|d| d.id).collect();
    assert_eq!(left, ["c"]);
    let sends = Outbox::open(&outbox_dir(dir)).unwrap().records();
    assert!(sends.iter().all(|r| r.status == Status::Rejected));
    // New work brings it back.
    inbox.push(work("1", "d", 99)).unwrap();
    assert_eq!(waits(dir)["1"], Waiting::Limit(99));
    drop(hub);
}

#[test]
fn g24_03_the_assistant_stops_what_waits_but_turns_no_send_down() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let hub = OrderAi::new(dir, Context::default()).unwrap();
    Inbox::new(dir).push(work("4", "a", 0)).unwrap();
    send(dir, &[("4", Status::Waiting)]);
    hub.clear_order(&order("4").key()).unwrap();
    assert!(Inbox::new(dir).pending().is_empty());
    assert_eq!(waits(dir)["4"], Waiting::Approval);
}

#[test]
fn g24_04_only_an_order_at_rest_settles() {
    let dir = tempfile::tempdir().unwrap();
    let hub = OrderAi::new(dir.path(), Context::default()).unwrap();
    let key = order("1").key();
    assert!(!hub.settle(&key), "never had a session");
    for (state, settles) in [
        (State::Running, false),
        (State::Queued, false),
        (State::Done, true),
        (State::Waiting, true),
    ] {
        hub.set_state(&key, state);
        assert_eq!(hub.settle(&key), settles, "{state:?}");
        assert_eq!(
            hub.board_state(&key) == Some(State::Stopped),
            settles,
            "{state:?}"
        );
    }
}
