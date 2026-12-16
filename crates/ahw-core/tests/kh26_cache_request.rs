//! KH-26, KH-27, KH-28 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B2; items 24, N2, N7): an
//! `anthropic` module that keeps asks for the cache of the start of the prompt; one that does
//! not, and an `openai` one, send what they sent before.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, MIN};
use serde_json::{Value, json};

fn script() -> Value {
    json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] })
}

fn rig(kind: ModelKind, over: Value) -> Kr {
    let mut cfg = json!({ "skills": ["s1"], "tools": null });
    cfg.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    let kr = Kr::new(kind, script(), &[("ai1", cfg)]);
    kr.skill("s1", "kỹ năng một");
    kr
}

fn count(v: &Value) -> usize {
    v.to_string().matches("cache_control").count()
}

fn strip(v: &mut Value) {
    match v {
        Value::Object(m) => {
            m.remove("cache_control");
            m.values_mut().for_each(strip);
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

#[test]
fn kh26_the_start_of_the_prompt_is_marked_for_the_cache() {
    for (warm, ttl) in [(false, "5m"), (true, "1h")] {
        let kr = rig(ModelKind::Anthropic, json!({ "keepwarm": warm }));
        kr.go("D-1");
        kr.go("D-1");
        let bodies = kr.bodies();
        let mark = json!({ "type": "ephemeral", "ttl": ttl });
        assert_eq!(
            bodies[0]["system"],
            json!([{ "type": "text", "text": "kỹ năng một", "cache_control": mark }])
        );
        // J2: the last message of the kept turns is marked too.
        let msgs = bodies[1]["messages"].as_array().unwrap();
        let last_kept = msgs[msgs.len() - 2]["content"].as_array().unwrap();
        assert_eq!(last_kept.last().unwrap()["cache_control"], mark);
        assert!(count(&bodies[1]) <= 4 && count(&bodies[0]) <= 4);
    }
}

#[test]
fn kh26_without_the_marks_the_request_is_the_plain_one() {
    let kept = rig(ModelKind::Anthropic, json!({}));
    let plain = rig(
        ModelKind::Anthropic,
        json!({ "keep": null, "keep_key": null }),
    );
    kept.go("D-1");
    plain.go("D-1");
    let mut body = kept.bodies().remove(0);
    let before = plain.bodies().remove(0);
    let text: String = body["system"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["text"].as_str().unwrap())
        .collect();
    assert_eq!(json!(text), before["system"]);
    strip(&mut body);
    body["system"] = json!(text);
    assert_eq!(body, before);
}

#[test]
fn kh27_the_second_call_reads_the_cache() {
    let kr = Kr::new(
        ModelKind::Anthropic,
        json!({ "steps": [
            { "text": "xong", "tokens_in": 5, "tokens_out": 2, "cache_write": 2000 },
            { "text": "xong", "tokens_in": 5, "tokens_out": 2, "cache_read": 2000 }] }),
        &[("ai1", json!({ "tools": null }))],
    );
    kr.go("D-1");
    kr.clock.advance(MIN);
    let j2 = kr.go("D-1");
    assert_eq!(kr.of_kind(&j2, "ai_cache")[0]["cache_read"], 2000);
}

#[test]
fn kh28_what_does_not_keep_asks_for_nothing() {
    let off = rig(
        ModelKind::Anthropic,
        json!({ "keep": null, "keep_key": null }),
    );
    off.go("D-1");
    let body = &off.bodies()[0];
    assert_eq!(count(body), 0);
    assert!(body["system"].is_string());

    let openai = rig(ModelKind::OpenAi, json!({}));
    openai.go("D-1");
    openai.go("D-1");
    for body in openai.bodies() {
        let keys: Vec<_> = body.as_object().unwrap().keys().cloned().collect();
        assert!(
            keys.iter()
                .all(|k| ["model", "messages", "tools"].contains(&k.as_str())),
            "{keys:?}"
        );
    }
}
