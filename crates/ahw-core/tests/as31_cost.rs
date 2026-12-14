//! AS-31: the tokens and cost of the chat turns are kept in the chat log and add up in the
//! assistant's line of the cost report. A later price change leaves old turns as they were.

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::assistant::session::{SessionEvent, Sessions};
use ahw_core::command::add_model;

fn assistant(tokens_in: u64, tokens_out: u64, cost: f64) -> SessionEvent {
    SessionEvent::Assistant {
        text: "x".into(),
        tokens_in,
        tokens_out,
        cost,
    }
}

#[test]
fn as31_chat_costs_add_up_across_chats_and_ignore_later_prices() {
    let dir = tempfile::tempdir().unwrap();
    let price = |p: f64| ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "x".into(),
        endpoint: String::new(),
        key_env: String::new(),
        price_in: p,
        price_out: p,
        context_tokens: 1000,
        max_parallel: 1,
    };
    let models = Models::open(dir.path().join("models.json"));
    add_model(&models, price(1.0)).unwrap();

    let sessions = Sessions::new(dir.path());
    assert_eq!(sessions.cost().unwrap().usd, 0.0, "no chat yet");
    let a = sessions.create().unwrap();
    a.append(&assistant(100, 50, 0.5)).unwrap();
    a.append(&SessionEvent::User { text: "hi".into() }).unwrap();
    // A summary of a long chat costs too.
    a.append(&SessionEvent::Summary {
        upto: 2,
        text: "s".into(),
        tokens_in: 10,
        tokens_out: 5,
        cost: 0.25,
    })
    .unwrap();
    let b = sessions.create().unwrap();
    b.append(&assistant(1, 2, 0.125)).unwrap();

    let c = sessions.cost().unwrap();
    assert_eq!((c.tokens_in, c.tokens_out), (111, 57));
    assert!((c.usd - 0.875).abs() < 1e-12, "{}", c.usd);

    // Today's price changes; the turns already logged do not.
    std::fs::remove_file(dir.path().join("models.json")).unwrap();
    add_model(&models, price(1000.0)).unwrap();
    assert_eq!(sessions.cost().unwrap(), c);
}
