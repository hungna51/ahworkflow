//! KH-34, KH-35 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B2; item 28, N4): the cost of a call
//! is each number times its own price; a call logged before G12 costs what it did.

use ahw_core::ai::cost::cost_report;
use ahw_core::events::{self, Event, EventKind};

fn log(dir: &std::path::Path, kinds: Vec<EventKind>) {
    for (i, kind) in kinds.into_iter().enumerate() {
        let e = Event {
            time_ms: 1000 + i as u64,
            job: "J".into(),
            block: "ai1".into(),
            kind,
        };
        events::append(dir, &e).unwrap();
    }
}

fn call() -> EventKind {
    EventKind::AiCall {
        model: "m1".into(),
        tokens_in: 2600,
        tokens_out: 40,
        price_in: 3.0,
        price_out: 15.0,
        duration_ms: 1,
    }
}

fn cache(write_1h: u64) -> EventKind {
    EventKind::AiCache {
        input: 100,
        cache_write: 2000,
        cache_write_1h: write_1h,
        cache_read: 500,
        output: 40,
        price_cache_read: 0.3,
        price_cache_write_5m: 3.75,
        price_cache_write_1h: 6.0,
    }
}

#[test]
fn kh34_each_number_has_its_price() {
    let dir = tempfile::tempdir().unwrap();
    log(dir.path(), vec![call(), cache(2000)]);
    let r = cost_report(dir.path(), 0).unwrap();
    assert!((r.total.usd - 0.01305).abs() < 1e-12, "{}", r.total.usd);
    assert_eq!((r.total.cache_read, r.total.cache_write), (500, 2000));

    let dir = tempfile::tempdir().unwrap();
    log(dir.path(), vec![call(), cache(0)]);
    let r = cost_report(dir.path(), 0).unwrap();
    assert!((r.total.usd - 0.00855).abs() < 1e-12, "{}", r.total.usd);
}

#[test]
fn kh35_an_old_run_costs_what_it_did() {
    let dir = tempfile::tempdir().unwrap();
    log(dir.path(), vec![call()]);
    let r = cost_report(dir.path(), 0).unwrap();
    let expect = (2600.0 * 3.0 + 40.0 * 15.0) / 1e6;
    assert!((r.total.usd - expect).abs() < 1e-12);
    assert_eq!((r.total.cache_read, r.total.cache_write), (0, 0));
}
