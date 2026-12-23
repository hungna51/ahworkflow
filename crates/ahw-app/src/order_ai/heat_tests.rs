//! G19 converge: the hot or cold mark and "Giữ ấm chat này" in the AI tab of the order window
//! (items 60, 62 and 63), and a reply on the thread ending the warm keeping (item 65).
//! Claude Code and the Teams plugin are fakes; nothing leaves the machine.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::assistant::session::{SessionEvent as E, Sessions};
use ahw_core::claude::warm::Heat;
use ahw_core::context::Context;
use ahw_core::donai::order::{OrderRef, ensure_chat};
use ahw_core::donai::outbox::{Draft, Outbox, SendError, Sender};
use ahw_core::donai::teams::{PluginRun, Ran, RunError};
use ahw_core::donai::tools::outbox_dir;
use ahw_core::donai::{Permit, Rules, SendKind};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::hub::OrderAi;
use super::intake::Service;
use super::table::{StatusTable, TableRow};
use super::{AiPane, PaneAct, PaneView};
use crate::assistant::{Mark, order_chat_key};
use crate::assistant::{Rig, rig};

fn render(view: PaneView) -> String {
    #[component]
    fn Root(view: PaneView) -> Element {
        rsx! { AiPane { view, input: String::new(), on: move |_: PaneAct| {} } }
    }
    let mut dom = VirtualDom::new_with_props(Root, RootProps { view });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn view(heat: Heat, keep: bool, open: bool) -> PaneView {
    PaneView {
        started: true,
        mark: Some(Mark {
            engine: "claude",
            heat,
            keep,
        }),
        heat_open: open,
        warm_hours: 8,
        can_ping: true,
        ..PaneView::default()
    }
}

#[test]
fn g19_145_the_ai_tab_shows_fire_or_ice_and_the_keep_warm_switch() {
    let hot = render(view(Heat::Hot { left_min: 42 }, false, false));
    assert!(hot.contains("data-role=\"heat\""), "{hot}");
    assert!(hot.contains("còn 42 phút") && hot.contains("<svg"), "{hot}");
    assert!(
        !hot.contains("heat-popup") && !hot.contains("cold-note"),
        "{hot}"
    );

    let cold = render(view(Heat::Cold, false, false));
    assert!(
        cold.contains("Đã nguội") && cold.contains("data-role=\"cold-note\""),
        "{cold}"
    );

    let open = render(view(Heat::Hot { left_min: 42 }, true, true));
    for part in [
        "data-role=\"heat-popup\"",
        "Giữ ấm chat này",
        "data-role=\"keep-warm\"",
        "8 giờ",
        "Giữ ấm, còn 42 phút",
    ] {
        assert!(open.contains(part), "{part}: {open}");
    }
    assert!(
        crate::a11y::unnamed_controls(&open).is_empty(),
        "{:?}",
        crate::a11y::unnamed_controls(&open)
    );
    // No figure yet: no mark at all.
    assert!(!render(PaneView::default()).contains("data-role=\"heat\""));
}

fn order(id: &str) -> OrderRef {
    OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: id.into(),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// An order whose last turn of Claude Code ran just now.
fn warm_chat(r: &Rig, order: &OrderRef) {
    let data = r.assistant.data_dir();
    let chat = ensure_chat(data, order).unwrap();
    let log = Sessions::new(&order.chat_root(data)).open(&chat).unwrap();
    log.append(&E::User { text: "x".into() }).unwrap();
    log.append(&E::ClaudeSession {
        session: "s1".into(),
        cwd: r.dir.path().to_string_lossy().into_owned(),
        model: String::new(),
        at_ms: now_ms(),
        ttl_min: 60,
        total_cost: 0.0,
    })
    .unwrap();
}

struct Thread(Vec<(&'static str, &'static str)>);

impl PluginRun for Thread {
    fn run(&self, args: &[&str], _: &Value, _: Duration) -> Result<Ran, RunError> {
        let out = if args.contains(&"tai-khoan") {
            json!({"ai": {"id": "ai", "ten": "Máy AI"}})
        } else if args.contains(&"doc-chuoi") {
            json!({"result": {"tin": (self.0.iter())
                .enumerate()
                .map(|(i, (who, text))| json!({"nguoi": who, "luc": format!("2099-01-01T0{i}:00:00"), "noi_dung": text}))
                .collect::<Vec<_>>()}})
        } else {
            json!({"ai": {"id": "ai", "ten": "Máy AI"}, "tin": [], "giao": [], "loi": []})
        };
        Ok(Ran {
            code: Some(0),
            stdout: out.to_string(),
            stderr: String::new(),
        })
    }
}

#[test]
fn g19_146_the_tab_reads_the_heat_of_the_order_chat_and_keeps_it_warm() {
    let r = rig(vec![]);
    let data = r.assistant.data_dir().to_owned();
    let hub = OrderAi::new(&data, Context::default()).unwrap();
    hub.set_assistant(Arc::clone(&r.assistant));
    warm_chat(&r, &order("7"));
    let s = hub.session(order("7"), "AB-7", Arc::new(Thread(vec![])));
    let mark = hub.view(&s).mark.expect("a mark");
    assert!(
        matches!(mark.heat, Heat::Hot { .. }) && !mark.keep,
        "{mark:?}"
    );
    assert_eq!(hub.view(&s).warm_hours, 8);
    let key = order_chat_key(&order("7"));
    hub.act(&s, PaneAct::Keep(true)).unwrap();
    assert!(r.assistant.claude().keeping(&key));
    assert!(hub.view(&s).mark.unwrap().keep);
    // By hand: no waiting order is needed, and the look for waiting orders leaves it.
    r.assistant.sync_order_warm(&BTreeSet::new());
    assert!(r.assistant.claude().keeping(&key));
    hub.act(&s, PaneAct::Keep(false)).unwrap();
    assert!(!r.assistant.claude().keeping(&key));
}

struct Sent;

impl Sender for Sent {
    fn difficulty(&self, _: &str) -> Result<String, String> {
        Ok("1".into())
    }
    fn send(&self, _: &Permit, _: &Draft) -> Result<(), SendError> {
        Ok(())
    }
    fn was_sent(&self, _: &Draft, _: u64) -> Result<bool, String> {
        Ok(false)
    }
}

#[test]
fn g19_148_an_untagged_reply_on_the_thread_ends_the_warm_keeping() {
    let dir = tempfile::tempdir().unwrap();
    let hub = OrderAi::new(dir.path(), Context::default()).unwrap();
    let draft = Draft {
        order: order("7").key(),
        kind: SendKind::Check,
        text: "Nhờ check đơn".into(),
        tags: vec![],
        files: vec![],
        columns: Default::default(),
    };
    Outbox::open(&outbox_dir(dir.path()))
        .unwrap()
        .submit(&draft, &Sent, true, &Rules::default(), now_ms())
        .unwrap();
    let service = Service::new(dir.path(), hub);
    let waiting = BTreeSet::from([order("7").key()]);
    assert_eq!(service.warm_orders(), waiting);
    let tick = |now: u64, thread: Vec<(&'static str, &'static str)>| {
        let plugin = Arc::new(Thread(thread)) as Arc<dyn PluginRun>;
        service.tick(now, Some(("teams".into(), plugin)), &mut |_| Ok(()));
    };
    tick(now_ms(), vec![("Máy AI", "Nhờ check đơn")]);
    assert_eq!(service.warm_orders(), waiting, "only the check is there");
    tick(
        now_ms() + 120_000,
        vec![("Máy AI", "Nhờ check đơn"), ("Người Kiểm", "xem lại lỗ")],
    );
    // The reply is later than the check in the thread.
    assert_eq!(service.warm_orders(), BTreeSet::new());
}

#[test]
fn g19_149_a_reply_stops_and_a_switch_off_by_hand_holds() {
    let r = rig(vec![]);
    let a = &r.assistant;
    let key = order_chat_key(&order("7"));
    let waiting = BTreeSet::from([order("7").key()]);
    a.sync_order_warm(&waiting);
    assert!(a.claude().keeping(&key));
    // Turned off by hand: the next look does not turn it back on.
    a.set_keep(&key, false).unwrap();
    a.sync_order_warm(&waiting);
    assert!(!a.claude().keeping(&key));
    // The wait ends; the next check is kept warm again.
    a.sync_order_warm(&BTreeSet::new());
    a.sync_order_warm(&waiting);
    assert!(a.claude().keeping(&key));
    // Switched on by hand or not, the reply stops it.
    a.set_keep(&key, true).unwrap();
    a.sync_order_warm(&BTreeSet::new());
    assert!(!a.claude().keeping(&key));
}

#[test]
fn g19_150_the_status_table_draws_the_icon_with_the_words() {
    #[component]
    fn Root() -> Element {
        let rows = vec![TableRow {
            key: "k".into(),
            code: "AB-7".into(),
            level: "2".into(),
            state: "Đang chờ".into(),
            wait: false,
            sends: String::new(),
            heat: Some(("Đã nguội".into(), true)),
        }];
        rsx! { StatusTable { rows, on_open: move |_| {} } }
    }
    let mut dom = VirtualDom::new(Root);
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    let at = h.find("data-role=\"status-heat\"").expect("the mark");
    assert!(
        h[at..].contains("<svg") && h[at..].contains("Đã nguội"),
        "{h}"
    );
}
