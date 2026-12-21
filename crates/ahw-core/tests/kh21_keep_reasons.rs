//! KH-21 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; item 20): every job that meets a
//! module with a kept conversation logs one `ai_keep` event saying why it goes on or starts
//! fresh, and the text shown is the locked one.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use ahw_core::ai::keep::keep_text;
use ahw_core::ai::models::ModelKind;
use keep_rig::{HOUR, Kr, T0};
use serde_json::{Value, json};

fn text(t: &str) -> Value {
    json!({ "text": t, "tokens_in": 5, "tokens_out": 2 })
}

fn rig(steps: Vec<Value>, window: u64) -> Kr {
    let ai = [("ai1", json!({ "tools": ["read"] }))];
    Kr::with(ModelKind::OpenAi, json!({ "steps": steps }), &ai, window)
}

/// The `ai_keep` event of `job` as `(action, reason, shown text)`.
fn seen(kr: &Kr, job: &str) -> (String, String, String) {
    let (action, reason) = kr.keep_event(job);
    let e = &kr.of_kind(job, "ai_keep")[0];
    let (key, turns) = (
        e["key"].as_str().unwrap_or(""),
        e["turns"].as_u64().unwrap_or(0),
    );
    (
        action.clone(),
        reason.clone(),
        keep_text(&action, &reason, key, turns),
    )
}

fn check(got: (String, String, String), action: &str, reason: &str, shown: &str) {
    assert_eq!(got, (action.into(), reason.into(), shown.into()));
}

#[test]
fn kh21_resume_and_the_simple_fresh_starts() {
    let mut kr = rig(vec![text("xong")], 100_000);
    let j1 = kr.go("D-1");
    check(
        seen(&kr, &j1),
        "fresh",
        "none",
        "Bắt đầu mới: chưa có hội thoại",
    );
    let j2 = kr.go("D-1");
    check(
        seen(&kr, &j2),
        "resume",
        "",
        "Nối tiếp hội thoại D-1, 1 lượt cũ",
    );

    kr.clock.set(T0 + 9 * HOUR + 1);
    let j3 = kr.go("D-1");
    check(
        seen(&kr, &j3),
        "fresh",
        "expired",
        "Bắt đầu mới: hội thoại đã hết hạn",
    );

    kr.set_config("ai1", &json!({ "tools": ["read", "write"] }));
    let j4 = kr.go("D-1");
    check(
        seen(&kr, &j4),
        "fresh",
        "tools_changed",
        "Bắt đầu mới: đổi công cụ",
    );

    fs::write(kr.conv_path("ai1", "D-1"), "{").unwrap();
    let j5 = kr.go("D-1");
    check(
        seen(&kr, &j5),
        "fresh",
        "unreadable",
        "Bắt đầu mới: không đọc được tệp hội thoại",
    );
}

#[test]
fn kh21_model_changed_and_bad_key() {
    let mut kr = rig(vec![text("xong")], 100_000);
    kr.go("D-1");
    let mut m2 = keep_rig::model_def(ModelKind::OpenAi, &kr.fake.url, 100_000);
    m2.id = "m2".into();
    let models = ahw_core::ai::models::Models::open(kr.data().join("models.json"));
    ahw_core::command::add_model(&models, m2).unwrap();
    kr.set_config("ai1", &json!({ "model": "m2" }));
    let j2 = kr.go("D-1");
    check(
        seen(&kr, &j2),
        "fresh",
        "model_changed",
        "Bắt đầu mới: đổi model",
    );

    let j3 = kr.go("");
    check(
        seen(&kr, &j3),
        "off",
        "bad_key",
        "Không giữ hội thoại: khóa rỗng hoặc dài quá 200 ký tự",
    );
}

#[test]
fn kh21_too_long() {
    let kr = rig(
        vec![text("xong"), json!({ "status": 500 }), text("xong2")],
        1000,
    );
    kr.go("D-1");
    let mut conv = kr.conv("ai1", "D-1").unwrap();
    let turn = |n: u32| {
        [
            json!({ "role": "user", "text": format!("u{n}") }),
            json!({ "role": "assistant", "text": "b".repeat(1800), "tool_calls": [] }),
        ]
    };
    conv["turns"] = Value::Array(turn(1).into_iter().chain(turn(2)).collect());
    fs::write(kr.conv_path("ai1", "D-1"), conv.to_string()).unwrap();
    let j2 = kr.go("D-1");
    check(
        seen(&kr, &j2),
        "fresh",
        "too_long",
        "Bắt đầu mới: hội thoại quá dài, tóm tắt không được",
    );
}

#[test]
fn kh21_too_big_text() {
    assert_eq!(
        keep_text("off", "too_big", "D-1", 0),
        "Không lưu hội thoại: quá 10 MB"
    );
}
